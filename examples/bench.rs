use diskk::charts::icicle::IcicleLayout;
use diskk::charts::sunburst::{SunburstConfig, SunburstLayout};
use diskk::charts::treemap::TreemapLayout;
use diskk::scanner::{ScanOptions, ScanProgress, scan_directory};
use diskk::tree::{DirNode, DirTree, format_bytes, format_count};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

fn std_read_dir_walk(root: &PathBuf) -> (u64, u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut dirs = 1u64;
    let mut queue = VecDeque::new();
    queue.push_back(root.clone());

    while let Some(dir) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                dirs += 1;
                queue.push_back(entry.path());
            } else if ft.is_file() {
                files += 1;
                if let Ok(meta) = entry.metadata() {
                    bytes = bytes.saturating_add(meta.len());
                }
            }
        }
    }
    (bytes, files, dirs)
}

fn tree_heap_bytes(tree: &DirTree) -> usize {
    tree.nodes.len() * std::mem::size_of::<DirNode>()
        + tree.children_pool.len() * std::mem::size_of::<u32>()
        + tree.name_buf.len()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let scan_only = args.iter().any(|a| a == "--scan-only");
    let mut custom_threads: Option<usize> = None;
    let mut target: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--scan-only" {
            i += 1;
        } else if args[i] == "--threads" && i + 1 < args.len() {
            custom_threads = args[i + 1].parse().ok();
            i += 2;
        } else {
            target = Some(PathBuf::from(&args[i]));
            i += 1;
        }
    }
    let target = target.unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));

    if scan_only {
        let mut opts = ScanOptions::default();
        if let Some(t) = custom_threads {
            opts.thread_count = t;
        }
        let threads_used = opts.thread_count;
        let t = Instant::now();
        let tree = scan_directory(target, opts, Arc::new(ScanProgress::new()));
        let dt = t.elapsed().as_secs_f64();
        let r = tree.root().expect("Target root missing");
        println!(
            "Diskk ({}T): {:.3}s | {} | {} files | {} dirs | {} nodes ({:.2} KB arena)",
            threads_used,
            dt,
            format_bytes(r.total_size),
            format_count(r.file_count as u64),
            format_count(r.dir_count as u64),
            format_count(tree.nodes.len() as u64),
            tree_heap_bytes(&tree) as f64 / 1024.0
        );
        return;
    }

    println!("=== Diskk Benchmark Suite ===");
    println!("Target: {}", target.display());
    println!(
        "DirNode size: {} bytes | logical CPUs: {}",
        std::mem::size_of::<DirNode>(),
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    );

    // Warm-up pass so OS directory/MFT cache is consistent across runs
    let warmup_opts = ScanOptions {
        ignore_reparse_points: true,
        thread_count: 8,
        max_store_depth: 7,
        ..ScanOptions::default()
    };
    let warmup_tree = scan_directory(target.clone(), warmup_opts, Arc::new(ScanProgress::new()));
    let root = warmup_tree.root().expect("Target root missing");
    let total_entries = root.file_count as u64 + root.dir_count as u64;
    println!(
        "Dataset: {} | {} files | {} dirs | {} total entries\n",
        format_bytes(root.total_size),
        format_count(root.file_count as u64),
        format_count(root.dir_count as u64),
        format_count(total_entries)
    );

    // 1. Baseline: single-threaded std::fs::read_dir + metadata()
    let t0 = Instant::now();
    let (b_bytes, b_files, b_dirs) = std_read_dir_walk(&target);
    let std_secs = t0.elapsed().as_secs_f64();
    let std_rate = (b_files + b_dirs) as f64 / std_secs.max(1e-6);
    println!(
        "[Baseline std::fs::read_dir 1T] {:.3}s | {:.0} entries/s | {} ({} files, {} dirs)",
        std_secs,
        std_rate,
        format_bytes(b_bytes),
        format_count(b_files),
        format_count(b_dirs)
    );

    // 2. Diskk scanner thread scaling
    let mut final_tree: Option<DirTree> = None;
    for threads in [1usize, 2, 4, 8] {
        let mut best_secs = f64::MAX;
        let mut last_tree = None;
        for _ in 0..3 {
            let opts = ScanOptions {
                ignore_reparse_points: true,
                thread_count: threads,
                max_store_depth: 7,
                ..ScanOptions::default()
            };
            let t = Instant::now();
            let tree = scan_directory(target.clone(), opts, Arc::new(ScanProgress::new()));
            let dt = t.elapsed().as_secs_f64();
            if dt < best_secs {
                best_secs = dt;
            }
            last_tree = Some(tree);
        }
        let tree = last_tree.unwrap();
        let r = tree.root().unwrap();
        let entries = r.file_count as u64 + r.dir_count as u64;
        let rate = entries as f64 / best_secs.max(1e-6);
        let speedup = std_secs / best_secs.max(1e-6);
        println!(
            "[Diskk Win32/Native {}T]       {:.3}s | {:.0} entries/s | {:.2}x vs std::fs | {} nodes ({:.2} KB arena)",
            threads,
            best_secs,
            rate,
            speedup,
            format_count(tree.nodes.len() as u64),
            tree_heap_bytes(&tree) as f64 / 1024.0
        );
        if threads == 8 {
            final_tree = Some(tree);
        }
    }

    // 3. Memory comparison: default max_store_depth=7 + pruning vs unpruned depth=64
    let tree_default = final_tree.unwrap();
    let tree_full = scan_directory(
        target.clone(),
        ScanOptions {
            ignore_reparse_points: true,
            thread_count: 8,
            max_store_depth: 64,
            ..ScanOptions::default()
        },
        Arc::new(ScanProgress::new()),
    );
    let r_full = tree_full.root().unwrap();
    let mem_default = tree_heap_bytes(&tree_default);
    let mem_full = tree_heap_bytes(&tree_full);
    println!(
        "\n[Memory] Default (depth=7 + sub-pixel pruning): {} DirNodes, {:.2} KB ({:.2} bytes/total-dir)",
        format_count(tree_default.nodes.len() as u64),
        mem_default as f64 / 1024.0,
        mem_default as f64 / (r_full.dir_count.max(1) as f64)
    );
    println!(
        "[Memory] Unpruned (depth=64):                   {} DirNodes, {:.2} KB ({:.2}x larger)",
        format_count(tree_full.nodes.len() as u64),
        mem_full as f64 / 1024.0,
        mem_full as f64 / (mem_default.max(1) as f64)
    );

    // 4. Chart layout timings (average over 200 frames at 1280x800)
    let iters = 200u32;
    let t_sun = Instant::now();
    let mut sun_count = 0usize;
    for _ in 0..iters {
        let layout = SunburstLayout::compute(
            &tree_default,
            0,
            1280.0,
            800.0,
            SunburstConfig::default(),
        );
        sun_count = layout.sectors.len();
    }
    let sun_us = t_sun.elapsed().as_secs_f64() * 1e6 / iters as f64;

    let t_tree = Instant::now();
    let mut tile_count = 0usize;
    for _ in 0..iters {
        let layout = TreemapLayout::compute(&tree_default, 0, 1280.0, 800.0, 5, false);
        tile_count = layout.tiles.len();
    }
    let tree_us = t_tree.elapsed().as_secs_f64() * 1e6 / iters as f64;

    let t_ici = Instant::now();
    let mut bar_count = 0usize;
    for _ in 0..iters {
        let layout = IcicleLayout::compute(&tree_default, 0, 1280.0, 800.0, 5, false);
        bar_count = layout.bars.len();
    }
    let ici_us = t_ici.elapsed().as_secs_f64() * 1e6 / iters as f64;

    println!("\n[Chart Layouts @ 1280x800 (avg over {} runs)]", iters);
    println!("  Sunburst ({} sectors): {:.1} us", sun_count, sun_us);
    println!("  Treemap  ({} tiles):   {:.1} us", tile_count, tree_us);
    println!("  Icicle   ({} bars):    {:.1} us", bar_count, ici_us);
}
