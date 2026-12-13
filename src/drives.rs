#[derive(Debug, Clone)]
pub struct DriveInfo {
    #[allow(dead_code)]
    pub letter: char,
    pub root_path: String,
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

impl DriveInfo {
    pub fn used_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }

    pub fn display_name(&self) -> String {
        #[cfg(windows)]
        {
            if self.label.is_empty() {
                format!("Local Disk ({}:)", self.letter)
            } else {
                format!("{} ({}:)", self.label, self.letter)
            }
        }
        #[cfg(not(windows))]
        {
            if self.label.is_empty() {
                self.root_path.clone()
            } else if self.root_path == "/" {
                format!("{} (/)", self.label)
            } else {
                self.label.clone()
            }
        }
    }
}

#[cfg(windows)]
pub fn list_drives() -> Vec<DriveInfo> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOTE: u32 = 4;
    const DRIVE_RAMDISK: u32 = 6;

    let mut drives = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root_path = format!("{}:\\", letter);
        let wide: Vec<u16> = root_path.encode_utf16().chain(std::iter::once(0)).collect();

        let drive_type = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if !matches!(
            drive_type,
            DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_REMOTE | DRIVE_RAMDISK
        ) {
            continue;
        }

        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut total_free,
            )
        };
        if ok == 0 || total == 0 {
            continue;
        }

        let mut vol_name = [0u16; 261];
        let label = unsafe {
            let res = GetVolumeInformationW(
                wide.as_ptr(),
                vol_name.as_mut_ptr(),
                vol_name.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            if res != 0 {
                let len = vol_name.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&vol_name[..len])
            } else {
                String::new()
            }
        };

        drives.push(DriveInfo {
            letter,
            root_path,
            label,
            total_bytes: total,
            free_bytes: total_free,
            used_bytes: total.saturating_sub(total_free),
        });
    }
    drives
}

#[cfg(windows)]
pub fn query_drive_space(path: &std::path::Path) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let s = path.to_string_lossy();
    let trimmed = s.trim_end_matches('\\');
    if trimmed.len() != 2 || !trimmed.ends_with(':') {
        return None;
    }
    let root = format!("{}\\", trimmed);
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total,
            &mut total_free,
        )
    };
    if ok != 0 && total > 0 {
        Some((total_free, total))
    } else {
        None
    }
}

#[cfg(unix)]
fn statvfs_space(path: &str) -> Option<(u64, u64)> {
    use std::ffi::CString;
    let c_path = CString::new(path).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let res = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
    if res != 0 {
        return None;
    }
    let frag = if st.f_frsize > 0 {
        st.f_frsize as u64
    } else {
        st.f_bsize as u64
    };
    let total = (st.f_blocks as u64).saturating_mul(frag);
    let free = (st.f_bavail as u64).saturating_mul(frag);
    if total > 0 {
        Some((free, total))
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
pub fn list_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();
    if let Some((free, total)) = statvfs_space("/") {
        drives.push(DriveInfo {
            letter: '/',
            root_path: "/".to_string(),
            label: "Macintosh HD".to_string(),
            total_bytes: total,
            free_bytes: free,
            used_bytes: total.saturating_sub(free),
        });
    }
    if let Ok(entries) = std::fs::read_dir("/Volumes") {
        for entry in entries.flatten() {
            let path = entry.path();
            // Skip symlink pointing to `/`
            if std::fs::read_link(&path)
                .map(|t| t == std::path::Path::new("/"))
                .unwrap_or(false)
            {
                continue;
            }
            if !path.is_dir() {
                continue;
            }
            let path_str = path.to_string_lossy().into_owned();
            if let Some((free, total)) = statvfs_space(&path_str) {
                let label = entry.file_name().to_string_lossy().into_owned();
                drives.push(DriveInfo {
                    letter: '/',
                    root_path: path_str,
                    label,
                    total_bytes: total,
                    free_bytes: free,
                    used_bytes: total.saturating_sub(free),
                });
            }
        }
    }
    drives
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn list_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        const REAL_FS: &[&str] = &[
            "ext2", "ext3", "ext4", "btrfs", "xfs", "zfs", "ntfs", "ntfs3", "fuseblk", "vfat",
            "exfat", "f2fs", "jfs", "reiserfs", "cifs", "smb3", "nfs", "nfs4", "apfs",
        ];
        for line in mounts.lines() {
            let mut parts = line.split_whitespace();
            let Some(_dev) = parts.next() else { continue };
            let Some(mount_raw) = parts.next() else { continue };
            let Some(fs_type) = parts.next() else { continue };

            if !REAL_FS.contains(&fs_type) {
                continue;
            }
            let mount = mount_raw.replace("\\040", " ");
            if mount.starts_with("/snap/")
                || mount.starts_with("/boot")
                || !seen.insert(mount.clone())
            {
                continue;
            }
            if let Some((free, total)) = statvfs_space(&mount) {
                let label = if mount == "/" {
                    "Root".to_string()
                } else {
                    std::path::Path::new(&mount)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| mount.clone())
                };
                drives.push(DriveInfo {
                    letter: '/',
                    root_path: mount,
                    label,
                    total_bytes: total,
                    free_bytes: free,
                    used_bytes: total.saturating_sub(free),
                });
            }
        }
    }

    if drives.is_empty() {
        let (free, total) = statvfs_space("/").unwrap_or((0, 0));
        drives.push(DriveInfo {
            letter: '/',
            root_path: "/".to_string(),
            label: "Root".to_string(),
            total_bytes: total,
            free_bytes: free,
            used_bytes: total.saturating_sub(free),
        });
    }
    drives
}

#[cfg(unix)]
pub fn query_drive_space(path: &std::path::Path) -> Option<(u64, u64)> {
    let s = path.to_string_lossy();
    // Return volume free space when scanning `/` or a mount point under `/Volumes` / `/mnt` / `/media`
    if s == "/" || s.starts_with("/Volumes/") || s.starts_with("/mnt/") || s.starts_with("/media/") {
        statvfs_space(&s)
    } else {
        None
    }
}
