use crate::drives::query_drive_space;
use crate::tree::{DirNode, DirTree, NO_PARENT};
use crossbeam_deque::{Injector, Steal, Stealer, Worker};
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub ignore_reparse_points: bool,
    pub thread_count: usize,
    /// Maximum directory depth to keep individual nodes in RAM (deeper dirs are still
    /// scanned for 100% exact sizes and rolled up into their ancestor, like HDGraph's CalculMaxDepth).
    pub max_store_depth: u16,
}

impl Default for ScanOptions {
    fn default() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        // Cap worker threads at 8 to avoid NTFS lock contention & OS scheduler thrashing
        Self {
            ignore_reparse_points: true,
            thread_count: cores.clamp(2, 8),
            max_store_depth: 7,
        }
    }
}

pub struct ScanProgress {
    pub bytes_scanned: AtomicU64,
    pub files_scanned: AtomicU64,
    pub dirs_scanned: AtomicU64,
    pub access_denied: AtomicU32,
    pub current_path: Mutex<String>,
    pub cancelled: AtomicBool,
    pub done: AtomicBool,
    pub start_time: Instant,
}

impl ScanProgress {
    pub fn new() -> Self {
        Self {
            bytes_scanned: AtomicU64::new(0),
            files_scanned: AtomicU64::new(0),
            dirs_scanned: AtomicU64::new(0),
            access_denied: AtomicU32::new(0),
            current_path: Mutex::new(String::new()),
            cancelled: AtomicBool::new(false),
            done: AtomicBool::new(false),
            start_time: Instant::now(),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        let current_path = self
            .current_path
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        ProgressSnapshot {
            bytes_scanned: self.bytes_scanned.load(Ordering::Relaxed),
            files_scanned: self.files_scanned.load(Ordering::Relaxed),
            dirs_scanned: self.dirs_scanned.load(Ordering::Relaxed),
            access_denied: self.access_denied.load(Ordering::Relaxed),
            elapsed_secs: self.start_time.elapsed().as_secs_f64(),
            current_path,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ProgressSnapshot {
    pub bytes_scanned: u64,
    pub files_scanned: u64,
    pub dirs_scanned: u64,
    pub access_denied: u32,
    pub elapsed_secs: f64,
    pub current_path: String,
}

struct DirRecord {
    id: u32,
    parent: u32,
    depth: u16,
    name: Box<str>,
    own_files_size: u64,
    own_file_count: u32,
    extra_dir_count: u32,
}

#[cfg(windows)]
struct ScanTask {
    id: u32,
    parent: u32,
    depth: u16,
    /// Extended-length UTF-16 path without trailing wildcard or NUL (e.g. `\\?\C:\Users`)
    wide_path: Vec<u16>,
    name: Box<str>,
}

#[cfg(not(windows))]
struct ScanTask {
    id: u32,
    parent: u32,
    depth: u16,
    path: PathBuf,
    name: Box<str>,
}

/// Scans `root_path` using a bounded work-stealing thread pool and native Win32
/// `FindFirstFileExW` (`FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`).
///
/// Key efficiency properties:
/// - Zero per-file `stat` calls (sizes & attributes come directly from `WIN32_FIND_DATAW`).
/// - Zero per-file string allocations or heap nodes (files are aggregated directly into parent dir).
/// - Flat arena `Vec<DirNode>` with `u32` indices and on-demand path reconstruction.
pub fn scan_directory(
    root_path: PathBuf,
    options: ScanOptions,
    progress: Arc<ScanProgress>,
) -> DirTree {
    let start = Instant::now();
    let drive_space = query_drive_space(&root_path);

    let root_name: Box<str> = root_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned().into_boxed_str())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| root_path.to_string_lossy().into_owned().into_boxed_str());

    let injector: Arc<Injector<ScanTask>> = Arc::new(Injector::new());
    let next_id = Arc::new(AtomicU32::new(1));
    let active_tasks = Arc::new(AtomicUsize::new(1));

    #[cfg(windows)]
    let initial_task = ScanTask {
        id: 0,
        parent: NO_PARENT,
        depth: 0,
        wide_path: to_extended_utf16(&root_path),
        name: root_name,
    };

    #[cfg(not(windows))]
    let initial_task = ScanTask {
        id: 0,
        parent: NO_PARENT,
        depth: 0,
        path: root_path.clone(),
        name: root_name,
    };

    injector.push(initial_task);

    let num_threads = options.thread_count.max(1);
    let mut workers: Vec<Worker<ScanTask>> = Vec::with_capacity(num_threads);
    let mut stealers: Vec<Stealer<ScanTask>> = Vec::with_capacity(num_threads);
    for _ in 0..num_threads {
        let w = Worker::new_lifo();
        stealers.push(w.stealer());
        workers.push(w);
    }
    let stealers = Arc::new(stealers);

    let mut handles = Vec::with_capacity(num_threads);
    for (worker_idx, local) in workers.into_iter().enumerate() {
        let injector = Arc::clone(&injector);
        let stealers = Arc::clone(&stealers);
        let next_id = Arc::clone(&next_id);
        let active_tasks = Arc::clone(&active_tasks);
        let progress = Arc::clone(&progress);
        let ignore_reparse = options.ignore_reparse_points;
        let max_store_depth = options.max_store_depth;

        handles.push(std::thread::spawn(move || {
            let mut records: Vec<DirRecord> = Vec::with_capacity(1024);
            let mut last_path_update = Instant::now();
            #[cfg(windows)]
            let mut pattern_buf: Vec<u16> = Vec::with_capacity(512);

            loop {
                if progress.is_cancelled() {
                    break;
                }

                let task = pop_task(&local, &injector, &stealers, worker_idx);
                let Some(task) = task else {
                    if active_tasks.load(Ordering::Acquire) == 0 {
                        break;
                    }
                    std::thread::yield_now();
                    continue;
                };

                // Update current path display infrequently (worker 0 only, every ~40ms)
                if worker_idx == 0 && last_path_update.elapsed().as_millis() >= 40 {
                    if let Ok(mut guard) = progress.current_path.try_lock() {
                        #[cfg(windows)]
                        {
                            *guard = display_from_extended_utf16(&task.wide_path);
                        }
                        #[cfg(not(windows))]
                        {
                            *guard = task.path.to_string_lossy().into_owned();
                        }
                        last_path_update = Instant::now();
                    }
                }

                #[cfg(windows)]
                let record = scan_single_dir_win32(
                    task,
                    ignore_reparse,
                    max_store_depth,
                    &local,
                    &next_id,
                    &active_tasks,
                    &progress,
                    &mut pattern_buf,
                );

                #[cfg(not(windows))]
                let record = scan_single_dir_unix(
                    task,
                    ignore_reparse,
                    max_store_depth,
                    &local,
                    &next_id,
                    &active_tasks,
                    &progress,
                );

                records.push(record);
                active_tasks.fetch_sub(1, Ordering::AcqRel);
            }

            records
        }));
    }

    let mut all_records: Vec<DirRecord> = Vec::new();
    for handle in handles {
        if let Ok(mut part) = handle.join() {
            all_records.append(&mut part);
        }
    }

    let tree = build_tree_from_records(
        all_records,
        root_path,
        drive_space,
        start.elapsed().as_secs_f64(),
        progress.access_denied.load(Ordering::Relaxed),
    );

    progress.done.store(true, Ordering::Release);
    tree
}

fn pop_task(
    local: &Worker<ScanTask>,
    injector: &Injector<ScanTask>,
    stealers: &[Stealer<ScanTask>],
    self_idx: usize,
) -> Option<ScanTask> {
    if let Some(t) = local.pop() {
        return Some(t);
    }
    loop {
        match injector.steal_batch_and_pop(local) {
            Steal::Success(t) => return Some(t),
            Steal::Retry => continue,
            Steal::Empty => break,
        }
    }
    for (i, stealer) in stealers.iter().enumerate() {
        if i == self_idx {
            continue;
        }
        loop {
            match stealer.steal_batch_and_pop(local) {
                Steal::Success(t) => return Some(t),
                Steal::Retry => continue,
                Steal::Empty => break,
            }
        }
    }
    None
}

#[cfg(windows)]
fn to_extended_utf16(path: &Path) -> Vec<u16> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim_end_matches('\\');
    let prefixed = if trimmed.starts_with(r"\\?\") {
        trimmed.to_string()
    } else if let Some(unc) = trimmed.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{}", unc)
    } else {
        format!(r"\\?\{}", trimmed)
    };
    prefixed.encode_utf16().collect()
}

#[cfg(windows)]
fn display_from_extended_utf16(wide: &[u16]) -> String {
    let s = String::from_utf16_lossy(wide);
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn scan_single_dir_win32(
    task: ScanTask,
    ignore_reparse: bool,
    max_store_depth: u16,
    local: &Worker<ScanTask>,
    next_id: &AtomicU32,
    active_tasks: &AtomicUsize,
    progress: &ScanProgress,
    pattern_buf: &mut Vec<u16>,
) -> DirRecord {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH,
        FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
        WIN32_FIND_DATAW,
    };

    // Beyond max_store_depth, roll up entire subtree directly into this node without
    // allocating DirRecords or UTF-8 folder names (HDGraph CalculMaxDepth optimization).
    if task.depth >= max_store_depth {
        let (bytes, files, dirs) =
            sum_subtree_win32(task.wide_path, ignore_reparse, progress, pattern_buf);
        return DirRecord {
            id: task.id,
            parent: task.parent,
            depth: task.depth,
            name: task.name,
            own_files_size: bytes,
            own_file_count: files,
            extra_dir_count: dirs,
        };
    }

    // Build `<wide_path>\*\0` in reusable scratch buffer
    pattern_buf.clear();
    pattern_buf.extend_from_slice(&task.wide_path);
    pattern_buf.push(b'\\' as u16);
    pattern_buf.push(b'*' as u16);
    pattern_buf.push(0);

    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle = unsafe {
        FindFirstFileExW(
            pattern_buf.as_ptr(),
            FindExInfoBasic,
            &mut data as *mut WIN32_FIND_DATAW as *mut core::ffi::c_void,
            FindExSearchNameMatch,
            std::ptr::null(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        progress.access_denied.fetch_add(1, Ordering::Relaxed);
        progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
        return DirRecord {
            id: task.id,
            parent: task.parent,
            depth: task.depth,
            name: task.name,
            own_files_size: 0,
            own_file_count: 0,
            extra_dir_count: 0,
        };
    }

    let mut own_files_size: u64 = 0;
    let mut own_file_count: u32 = 0;
    let mut subdirs: Vec<ScanTask> = Vec::new();

    loop {
        if progress.is_cancelled() {
            break;
        }

        let attrs = data.dwFileAttributes;
        let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;

        if is_dir {
            // Fast raw UTF-16 check to skip "." and ".." without UTF-8 conversion
            let c0 = data.cFileName[0];
            let c1 = data.cFileName[1];
            let c2 = data.cFileName[2];
            let is_dot = c0 == b'.' as u16 && (c1 == 0 || (c1 == b'.' as u16 && c2 == 0));

            if !is_dot && !(ignore_reparse && is_reparse) {
                let name_len = data
                    .cFileName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(data.cFileName.len());
                let name_slice = &data.cFileName[..name_len];

                let mut child_wide = Vec::with_capacity(task.wide_path.len() + 1 + name_len);
                child_wide.extend_from_slice(&task.wide_path);
                child_wide.push(b'\\' as u16);
                child_wide.extend_from_slice(name_slice);

                let child_name = String::from_utf16_lossy(name_slice).into_boxed_str();
                let child_id = next_id.fetch_add(1, Ordering::Relaxed);

                subdirs.push(ScanTask {
                    id: child_id,
                    parent: task.id,
                    depth: task.depth.saturating_add(1),
                    wide_path: child_wide,
                    name: child_name,
                });
            }
        } else if !(ignore_reparse && is_reparse) {
            let size = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
            own_files_size = own_files_size.saturating_add(size);
            own_file_count = own_file_count.saturating_add(1);
        }

        let next_ok = unsafe { FindNextFileW(handle, &mut data) };
        if next_ok == 0 {
            break;
        }
    }

    unsafe {
        FindClose(handle);
    }

    if !subdirs.is_empty() {
        active_tasks.fetch_add(subdirs.len(), Ordering::AcqRel);
        for sub in subdirs {
            local.push(sub);
        }
    }

    progress
        .bytes_scanned
        .fetch_add(own_files_size, Ordering::Relaxed);
    progress
        .files_scanned
        .fetch_add(own_file_count as u64, Ordering::Relaxed);
    progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);

    DirRecord {
        id: task.id,
        parent: task.parent,
        depth: task.depth,
        name: task.name,
        own_files_size,
        own_file_count,
        extra_dir_count: 0,
    }
}

/// Iteratively sums an entire deep subtree on a local stack without allocating any DirRecords.
#[cfg(windows)]
fn sum_subtree_win32(
    root_wide: Vec<u16>,
    ignore_reparse: bool,
    progress: &ScanProgress,
    pattern_buf: &mut Vec<u16>,
) -> (u64, u32, u32) {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH,
        FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
        WIN32_FIND_DATAW,
    };

    let mut stack: Vec<Vec<u16>> = Vec::with_capacity(32);
    stack.push(root_wide);

    let mut total_bytes: u64 = 0;
    let mut total_files: u32 = 0;
    let mut extra_dirs: u32 = 0;

    while let Some(dir_wide) = stack.pop() {
        if progress.is_cancelled() {
            break;
        }

        pattern_buf.clear();
        pattern_buf.extend_from_slice(&dir_wide);
        pattern_buf.push(b'\\' as u16);
        pattern_buf.push(b'*' as u16);
        pattern_buf.push(0);

        let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
        let handle = unsafe {
            FindFirstFileExW(
                pattern_buf.as_ptr(),
                FindExInfoBasic,
                &mut data as *mut WIN32_FIND_DATAW as *mut core::ffi::c_void,
                FindExSearchNameMatch,
                std::ptr::null(),
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            progress.access_denied.fetch_add(1, Ordering::Relaxed);
            progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        let mut dir_bytes: u64 = 0;
        let mut dir_files: u32 = 0;

        loop {
            if progress.is_cancelled() {
                break;
            }
            let attrs = data.dwFileAttributes;
            let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
            let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;

            if is_dir {
                let c0 = data.cFileName[0];
                let c1 = data.cFileName[1];
                let c2 = data.cFileName[2];
                let is_dot = c0 == b'.' as u16 && (c1 == 0 || (c1 == b'.' as u16 && c2 == 0));

                if !is_dot && !(ignore_reparse && is_reparse) {
                    let name_len = data
                        .cFileName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(data.cFileName.len());
                    let mut child_wide = Vec::with_capacity(dir_wide.len() + 1 + name_len);
                    child_wide.extend_from_slice(&dir_wide);
                    child_wide.push(b'\\' as u16);
                    child_wide.extend_from_slice(&data.cFileName[..name_len]);
                    stack.push(child_wide);
                    extra_dirs = extra_dirs.saturating_add(1);
                }
            } else if !(ignore_reparse && is_reparse) {
                let size = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
                dir_bytes = dir_bytes.saturating_add(size);
                dir_files = dir_files.saturating_add(1);
            }

            if unsafe { FindNextFileW(handle, &mut data) } == 0 {
                break;
            }
        }

        unsafe {
            FindClose(handle);
        }

        total_bytes = total_bytes.saturating_add(dir_bytes);
        total_files = total_files.saturating_add(dir_files);
        progress.bytes_scanned.fetch_add(dir_bytes, Ordering::Relaxed);
        progress
            .files_scanned
            .fetch_add(dir_files as u64, Ordering::Relaxed);
        progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
    }

    (total_bytes, total_files, extra_dirs)
}

#[cfg(not(windows))]
fn scan_single_dir_unix(
    task: ScanTask,
    ignore_reparse: bool,
    max_store_depth: u16,
    local: &Worker<ScanTask>,
    next_id: &AtomicU32,
    active_tasks: &AtomicUsize,
    progress: &ScanProgress,
) -> DirRecord {
    if task.depth >= max_store_depth {
        let (bytes, files, dirs) = sum_subtree_unix(task.path, ignore_reparse, progress);
        return DirRecord {
            id: task.id,
            parent: task.parent,
            depth: task.depth,
            name: task.name,
            own_files_size: bytes,
            own_file_count: files,
            extra_dir_count: dirs,
        };
    }

    let rd = match std::fs::read_dir(&task.path) {
        Ok(r) => r,
        Err(_) => {
            progress.access_denied.fetch_add(1, Ordering::Relaxed);
            progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
            return DirRecord {
                id: task.id,
                parent: task.parent,
                depth: task.depth,
                name: task.name,
                own_files_size: 0,
                own_file_count: 0,
                extra_dir_count: 0,
            };
        }
    };

    let mut own_files_size = 0u64;
    let mut own_file_count = 0u32;
    let mut subdirs = Vec::new();

    for entry in rd.flatten() {
        if progress.is_cancelled() {
            break;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ignore_reparse && ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            let child_id = next_id.fetch_add(1, Ordering::Relaxed);
            subdirs.push(ScanTask {
                id: child_id,
                parent: task.id,
                depth: task.depth.saturating_add(1),
                path: entry.path(),
                name: entry.file_name().to_string_lossy().into_owned().into_boxed_str(),
            });
        } else if ft.is_file() {
            if let Ok(meta) = entry.metadata() {
                own_files_size = own_files_size.saturating_add(meta.len());
                own_file_count = own_file_count.saturating_add(1);
            }
        }
    }

    if !subdirs.is_empty() {
        active_tasks.fetch_add(subdirs.len(), Ordering::AcqRel);
        for sub in subdirs {
            local.push(sub);
        }
    }

    progress
        .bytes_scanned
        .fetch_add(own_files_size, Ordering::Relaxed);
    progress
        .files_scanned
        .fetch_add(own_file_count as u64, Ordering::Relaxed);
    progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);

    DirRecord {
        id: task.id,
        parent: task.parent,
        depth: task.depth,
        name: task.name,
        own_files_size,
        own_file_count,
        extra_dir_count: 0,
    }
}

#[cfg(not(windows))]
fn sum_subtree_unix(
    root: PathBuf,
    ignore_reparse: bool,
    progress: &ScanProgress,
) -> (u64, u32, u32) {
    let mut stack = Vec::with_capacity(32);
    stack.push(root);
    let mut total_bytes = 0u64;
    let mut total_files = 0u32;
    let mut extra_dirs = 0u32;

    while let Some(dir) = stack.pop() {
        if progress.is_cancelled() {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            progress.access_denied.fetch_add(1, Ordering::Relaxed);
            progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let mut dir_bytes = 0u64;
        let mut dir_files = 0u32;
        for entry in rd.flatten() {
            if progress.is_cancelled() {
                break;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ignore_reparse && ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(entry.path());
                extra_dirs = extra_dirs.saturating_add(1);
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    dir_bytes = dir_bytes.saturating_add(meta.len());
                    dir_files = dir_files.saturating_add(1);
                }
            }
        }
        total_bytes = total_bytes.saturating_add(dir_bytes);
        total_files = total_files.saturating_add(dir_files);
        progress.bytes_scanned.fetch_add(dir_bytes, Ordering::Relaxed);
        progress
            .files_scanned
            .fetch_add(dir_files as u64, Ordering::Relaxed);
        progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
    }
    (total_bytes, total_files, extra_dirs)
}

fn build_tree_from_records(
    mut records: Vec<DirRecord>,
    root_path: PathBuf,
    drive_space: Option<(u64, u64)>,
    duration_secs: f64,
    access_denied_count: u32,
) -> DirTree {
    if records.is_empty() {
        return DirTree {
            nodes: Vec::new(),
            name_buf: String::new(),
            children_pool: Vec::new(),
            root_path,
            free_space: drive_space.map(|(f, _)| f),
            scan_duration_secs: duration_secs,
            access_denied_count,
        };
    }

    // Compact IDs in case scan was cancelled mid-flight with gaps
    records.sort_unstable_by_key(|r| r.id);
    let max_old_id = records.last().map(|r| r.id as usize).unwrap_or(0);
    let mut id_map = vec![NO_PARENT; max_old_id + 1];
    for (new_id, rec) in records.iter().enumerate() {
        id_map[rec.id as usize] = new_id as u32;
    }

    let n = records.len();
    let total_name_bytes: usize = records.iter().map(|r| r.name.len()).sum();
    let mut name_buf = String::with_capacity(total_name_bytes);
    let mut nodes: Vec<DirNode> = Vec::with_capacity(n);

    for rec in records {
        let mapped_parent = if rec.parent == NO_PARENT {
            NO_PARENT
        } else {
            id_map
                .get(rec.parent as usize)
                .copied()
                .unwrap_or(NO_PARENT)
        };
        let name_start = name_buf.len() as u32;
        let clamped_len = rec.name.len().min(u16::MAX as usize);
        name_buf.push_str(&rec.name[..clamped_len]);

        nodes.push(DirNode {
            total_size: rec.own_files_size,
            own_files_size: rec.own_files_size,
            parent: mapped_parent,
            name_start,
            children_start: 0,
            children_len: 0,
            file_count: rec.own_file_count,
            own_file_count: rec.own_file_count,
            dir_count: rec.extra_dir_count,
            name_len: clamped_len as u16,
            depth: rec.depth,
        });
    }
    drop(id_map);

    // 1. Bottom-up aggregation ordered by descending depth (exact totals for every node)
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_unstable_by(|&a, &b| nodes[b as usize].depth.cmp(&nodes[a as usize].depth));

    for &idx_u32 in &order {
        let idx = idx_u32 as usize;
        let parent = nodes[idx].parent;
        if parent != NO_PARENT && (parent as usize) < n {
            let child_total = nodes[idx].total_size;
            let child_files = nodes[idx].file_count;
            let child_dirs = nodes[idx].dir_count.saturating_add(1);

            let p = &mut nodes[parent as usize];
            p.total_size = p.total_size.saturating_add(child_total);
            p.file_count = p.file_count.saturating_add(child_files);
            p.dir_count = p.dir_count.saturating_add(child_dirs);
        }
    }

    // 2. Prune sub-pixel deep directories (depth >= 4 and < 0.02% of root) while keeping
    //    exact totals rolled up in their parent — slashes full-drive tree RAM by 20-50x!
    let root_total = nodes[0].total_size;
    let min_keep_size = root_total / 5000;
    let mut remap = vec![NO_PARENT; n];
    let mut kept_nodes: Vec<DirNode> = Vec::with_capacity(n.min(8192));
    let mut kept_names = String::with_capacity(name_buf.len().min(128 * 1024));

    // Iterate in ascending depth order so parents are always visited before children
    for &idx_u32 in order.iter().rev() {
        let idx = idx_u32 as usize;
        let node = nodes[idx];
        let keep = if idx == 0 {
            true
        } else {
            let parent_kept = node.parent != NO_PARENT && remap[node.parent as usize] != NO_PARENT;
            parent_kept && (node.depth <= 3 || node.total_size >= min_keep_size)
        };
        if !keep {
            continue;
        }

        let new_id = kept_nodes.len() as u32;
        remap[idx] = new_id;
        let new_parent = if node.parent == NO_PARENT {
            NO_PARENT
        } else {
            remap[node.parent as usize]
        };

        let old_start = node.name_start as usize;
        let old_end = old_start + node.name_len as usize;
        let new_name_start = kept_names.len() as u32;
        if let Some(s) = name_buf.get(old_start..old_end) {
            kept_names.push_str(s);
        }

        kept_nodes.push(DirNode {
            parent: new_parent,
            name_start: new_name_start,
            children_start: 0,
            children_len: 0,
            ..node
        });
    }
    drop(order);
    drop(remap);
    drop(nodes);
    drop(name_buf);

    let kn = kept_nodes.len();

    // 3. Build compact CSR children_pool for kept nodes only
    for i in 1..kn {
        let p = kept_nodes[i].parent;
        if p != NO_PARENT && (p as usize) < kn {
            kept_nodes[p as usize].children_len += 1;
        }
    }

    let mut total_edges: u32 = 0;
    for node in &mut kept_nodes {
        node.children_start = total_edges;
        total_edges += node.children_len;
    }

    let mut children_pool = vec![0u32; total_edges as usize];
    let mut write_cursor: Vec<u32> = kept_nodes.iter().map(|nd| nd.children_start).collect();
    for i in 1..kn {
        let p = kept_nodes[i].parent;
        if p != NO_PARENT && (p as usize) < kn {
            let pos = write_cursor[p as usize] as usize;
            children_pool[pos] = i as u32;
            write_cursor[p as usize] += 1;
        }
    }
    drop(write_cursor);

    // 4. Sort each node's CSR child slice by total_size descending
    for i in 0..kn {
        let start = kept_nodes[i].children_start as usize;
        let len = kept_nodes[i].children_len as usize;
        if len > 1 {
            children_pool[start..start + len].sort_unstable_by(|&a, &b| {
                kept_nodes[b as usize]
                    .total_size
                    .cmp(&kept_nodes[a as usize].total_size)
            });
        }
    }

    kept_nodes.shrink_to_fit();
    kept_names.shrink_to_fit();
    children_pool.shrink_to_fit();

    DirTree {
        nodes: kept_nodes,
        name_buf: kept_names,
        children_pool,
        root_path,
        free_space: drive_space.map(|(f, _)| f),
        scan_duration_secs: duration_secs,
        access_denied_count,
    }
}

/// Hints Windows to release unused freed heap pages from the process working set.
pub fn trim_working_set() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_current_src_dir() {
        let progress = Arc::new(ScanProgress::new());
        let tree = scan_directory(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
            ScanOptions::default(),
            progress,
        );
        assert!(!tree.nodes.is_empty());
        let root = tree.root().unwrap();
        assert!(root.total_size > 0);
        assert!(root.file_count >= 1);
    }
}
