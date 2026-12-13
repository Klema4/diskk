use crate::tree::{DirTree, format_bytes, format_count};

/// Builds a concise, token-efficient textual summary of the scanned disk & focused directory
/// so an ACP AI agent can recommend what to uninstall, clean, or archive.
pub fn build_graph_context(tree: &DirTree, focus_id: u32) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("[Diskk Disk Usage Snapshot]\n");
    out.push_str(&format!("Scan Root: {}\n", tree.root_path.display()));
    if let Some(root) = tree.root() {
        out.push_str(&format!(
            "Root Used: {} ({} files, {} folders)\n",
            format_bytes(root.total_size),
            format_count(root.file_count as u64),
            format_count(root.dir_count as u64)
        ));
    }
    if let Some(free) = tree.free_space {
        out.push_str(&format!("Drive Free Space: {}\n", format_bytes(free)));
    }

    let Some(focus) = tree.node(focus_id) else {
        return out;
    };
    let focus_path = tree.full_path(focus_id);
    out.push_str(&format!(
        "Focused Directory: {} ({}, {} files, {} folders)\n",
        focus_path.display(),
        format_bytes(focus.total_size),
        format_count(focus.file_count as u64),
        format_count(focus.dir_count as u64)
    ));
    if focus.own_files_size > 0 {
        out.push_str(&format!(
            "Direct files in focused dir: {} ({} files)\n",
            format_bytes(focus.own_files_size),
            format_count(focus.own_file_count as u64)
        ));
    }

    out.push_str("\nLargest subdirectories (sorted by size):\n");
    let focus_total = focus.total_size.max(1) as f64;
    let top_children = tree.children_of(focus_id);
    for &cid in top_children.iter().take(18) {
        let Some(c) = tree.node(cid) else {
            continue;
        };
        let pct = (c.total_size as f64 / focus_total) * 100.0;
        out.push_str(&format!(
            "- {} : {} ({:.1}%, {} files)\n",
            tree.node_name(cid),
            format_bytes(c.total_size),
            pct,
            format_count(c.file_count as u64)
        ));

        // Include top 4 nested children for prominent branches (>= 2% of focus)
        if pct >= 2.0 {
            let sub_children = tree.children_of(cid);
            for &scid in sub_children.iter().take(4) {
                if let Some(sc) = tree.node(scid) {
                    let spct = (sc.total_size as f64 / focus_total) * 100.0;
                    if spct >= 0.5 {
                        out.push_str(&format!(
                            "  - {}/{} : {} ({:.1}%)\n",
                            tree.node_name(cid),
                            tree.node_name(scid),
                            format_bytes(sc.total_size),
                            spct
                        ));
                    }
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{NO_PARENT, make_test_tree};

    #[test]
    fn test_build_graph_context() {
        let tree = make_test_tree(
            "C:\\",
            &[
                ("C:\\", NO_PARENT, 1000, 100, 10, 2, 0, &[1, 2]),
                ("Games", 0, 700, 700, 7, 0, 1, &[]),
                ("Cache", 0, 200, 200, 2, 0, 1, &[]),
            ],
        );
        let ctx = build_graph_context(&tree, 0);
        assert!(ctx.contains("Scan Root: C:\\"));
        assert!(ctx.contains("Games"));
        assert!(ctx.contains("Cache"));
    }
}
