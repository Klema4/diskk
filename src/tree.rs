use std::path::PathBuf;

pub const NO_PARENT: u32 = u32::MAX;

/// Ultra-compact 48-byte directory node with ZERO per-node heap allocations.
/// Names live in `DirTree::name_buf` and child lists live in `DirTree::children_pool` (CSR).
#[derive(Debug, Clone, Copy)]
pub struct DirNode {
    /// Total size of own files + all descendant subdirectories (bytes)
    pub total_size: u64,
    /// Size of files directly inside this directory (bytes)
    pub own_files_size: u64,
    pub parent: u32,
    pub name_start: u32,
    pub children_start: u32,
    pub children_len: u32,
    /// Total number of files in this subtree
    pub file_count: u32,
    /// Number of files directly inside this directory
    pub own_file_count: u32,
    /// Total number of subdirectories in this subtree
    pub dir_count: u32,
    pub name_len: u16,
    /// Depth from scan root (root = 0)
    pub depth: u16,
}

#[derive(Debug, Clone)]
pub struct DirTree {
    pub nodes: Vec<DirNode>,
    /// Single contiguous UTF-8 arena holding all directory names
    pub name_buf: String,
    /// Compressed Sparse Row (CSR) pool of child NodeIds, sorted by `total_size` descending per parent
    pub children_pool: Vec<u32>,
    pub root_path: PathBuf,
    pub free_space: Option<u64>,
    pub scan_duration_secs: f64,
    pub access_denied_count: u32,
}

impl DirTree {
    pub fn root(&self) -> Option<&DirNode> {
        self.nodes.first()
    }

    #[inline]
    pub fn node(&self, id: u32) -> Option<&DirNode> {
        self.nodes.get(id as usize)
    }

    #[inline]
    pub fn node_name(&self, id: u32) -> &str {
        let Some(n) = self.nodes.get(id as usize) else {
            return "";
        };
        let start = n.name_start as usize;
        let end = start + n.name_len as usize;
        self.name_buf.get(start..end).unwrap_or("")
    }

    #[inline]
    pub fn children_of(&self, id: u32) -> &[u32] {
        let Some(n) = self.nodes.get(id as usize) else {
            return &[];
        };
        let start = n.children_start as usize;
        let end = start + n.children_len as usize;
        self.children_pool.get(start..end).unwrap_or(&[])
    }

    /// Reconstructs the full filesystem path of a node by walking parent pointers.
    pub fn full_path(&self, id: u32) -> PathBuf {
        let mut parts: Vec<&str> = Vec::new();
        let mut cur = id;
        while cur != NO_PARENT {
            if let Some(n) = self.nodes.get(cur as usize) {
                if n.parent == NO_PARENT {
                    break;
                }
                parts.push(self.node_name(cur));
                cur = n.parent;
            } else {
                break;
            }
        }
        let mut path = self.root_path.clone();
        for part in parts.into_iter().rev() {
            path.push(part);
        }
        path
    }

    /// Returns chain of NodeIds from root (0) down to `id` (inclusive).
    pub fn ancestors(&self, id: u32) -> Vec<u32> {
        let mut chain = Vec::new();
        let mut cur = id;
        while cur != NO_PARENT {
            chain.push(cur);
            if let Some(n) = self.nodes.get(cur as usize) {
                cur = n.parent;
            } else {
                break;
            }
        }
        chain.reverse();
        chain
    }

    pub fn is_descendant_of(&self, id: u32, ancestor: u32) -> bool {
        let mut cur = id;
        while cur != NO_PARENT {
            if cur == ancestor {
                return true;
            }
            if let Some(n) = self.nodes.get(cur as usize) {
                cur = n.parent;
            } else {
                break;
            }
        }
        false
    }

    /// Removes a deleted directory from its parent's CSR slice and propagates deltas up to root.
    pub fn remove_node(&mut self, id: u32) {
        if id == 0 {
            return;
        }
        let (parent, size_delta, file_delta, dir_delta) = match self.nodes.get(id as usize) {
            Some(n) => (n.parent, n.total_size, n.file_count, n.dir_count + 1),
            None => return,
        };

        // Compact parent's CSR slice in-place by shifting left and decrementing `children_len`
        if parent != NO_PARENT {
            if let Some(p) = self.nodes.get_mut(parent as usize) {
                let start = p.children_start as usize;
                let len = p.children_len as usize;
                let slice = &mut self.children_pool[start..start + len];
                if let Some(pos) = slice.iter().position(|&c| c == id) {
                    slice.copy_within(pos + 1..len, pos);
                    p.children_len -= 1;
                }
            }
        }

        // Subtract deltas up the ancestor chain
        let mut cur = parent;
        while cur != NO_PARENT {
            if let Some(n) = self.nodes.get_mut(cur as usize) {
                n.total_size = n.total_size.saturating_sub(size_delta);
                n.file_count = n.file_count.saturating_sub(file_delta);
                n.dir_count = n.dir_count.saturating_sub(dir_delta);
                cur = n.parent;
            } else {
                break;
            }
        }

        // Re-sort affected ancestor child slices in-place
        let mut cur = parent;
        while cur != NO_PARENT {
            let (start, len, next_parent) = match self.nodes.get(cur as usize) {
                Some(n) => (n.children_start as usize, n.children_len as usize, n.parent),
                None => break,
            };
            if len > 1 {
                let nodes_ref = &self.nodes;
                self.children_pool[start..start + len].sort_unstable_by(|&a, &b| {
                    let sa = nodes_ref.get(a as usize).map(|n| n.total_size).unwrap_or(0);
                    let sb = nodes_ref.get(b as usize).map(|n| n.total_size).unwrap_or(0);
                    sb.cmp(&sa)
                });
            }
            cur = next_parent;
        }

        if let Some(free) = &mut self.free_space {
            *free = free.saturating_add(size_delta);
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &ch) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch as char);
    }
    out
}

#[cfg(test)]
pub fn make_test_tree(
    root_path: &str,
    entries: &[(&str, u32, u64, u64, u32, u32, u16, &[u32])],
) -> DirTree {
    let mut name_buf = String::new();
    let mut children_pool = Vec::new();
    let mut nodes = Vec::with_capacity(entries.len());

    for &(name, parent, total_size, own_files_size, file_count, dir_count, depth, children) in
        entries
    {
        let name_start = name_buf.len() as u32;
        name_buf.push_str(name);
        let name_len = name.len() as u16;
        let children_start = children_pool.len() as u32;
        children_pool.extend_from_slice(children);
        let children_len = children.len() as u32;

        nodes.push(DirNode {
            total_size,
            own_files_size,
            parent,
            name_start,
            children_start,
            children_len,
            file_count,
            own_file_count: file_count,
            dir_count,
            name_len,
            depth,
        });
    }

    DirTree {
        nodes,
        name_buf,
        children_pool,
        root_path: PathBuf::from(root_path),
        free_space: Some(1000),
        scan_duration_secs: 0.01,
        access_denied_count: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dir_node_is_compact() {
        assert_eq!(std::mem::size_of::<DirNode>(), 48);
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024 * 250), "250.00 MB");
        assert_eq!(format_bytes(1024_u64.pow(3) * 10), "10.00 GB");
    }

    #[test]
    fn test_format_count() {
        assert_eq!(format_count(42), "42");
        assert_eq!(format_count(1234), "1,234");
        assert_eq!(format_count(1234567), "1,234,567");
    }

    #[test]
    fn test_tree_paths_and_removal() {
        let root = if cfg!(windows) { "C:\\" } else { "/" };
        let mut tree = make_test_tree(
            root,
            &[
                (root, NO_PARENT, 300, 50, 10, 2, 0, &[1]),
                ("Users", 0, 250, 50, 8, 1, 1, &[2]),
                ("Games", 1, 200, 200, 5, 0, 2, &[]),
            ],
        );

        assert_eq!(
            tree.full_path(2),
            PathBuf::from(root).join("Users").join("Games")
        );
        assert_eq!(tree.ancestors(2), vec![0, 1, 2]);
        assert!(tree.is_descendant_of(2, 0));

        tree.remove_node(2);
        assert_eq!(tree.nodes[0].total_size, 100);
        assert_eq!(tree.nodes[1].total_size, 50);
        assert_eq!(tree.children_of(1).len(), 0);
        assert_eq!(tree.free_space, Some(1200));
    }
}
