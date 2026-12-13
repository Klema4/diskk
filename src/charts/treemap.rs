use crate::tree::DirTree;

/// Zero-allocation treemap tile (labels borrowed from `DirTree` during paint).
#[derive(Debug, Clone, Copy)]
pub struct TreemapTile {
    pub node_id: Option<u32>,
    pub size: u64,
    pub depth: u16,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color_t: f32,
    pub size_fraction: f32,
    pub is_free_space: bool,
    pub is_direct_files: bool,
    pub is_container: bool,
}

impl TreemapTile {
    pub fn label<'a>(&self, tree: &'a DirTree) -> &'a str {
        if self.is_free_space {
            "Free Space"
        } else if self.is_direct_files {
            "(Direct files)"
        } else if let Some(nid) = self.node_id {
            tree.node_name(nid)
        } else {
            ""
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TreemapLayout {
    pub tiles: Vec<TreemapTile>,
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Debug, Clone, Copy)]
struct InputItem {
    node_id: Option<u32>,
    size: u64,
    is_free_space: bool,
    is_direct_files: bool,
}

impl TreemapLayout {
    pub fn compute(
        tree: &DirTree,
        focus_id: u32,
        width: f32,
        height: f32,
        max_depth: u16,
        show_free_space: bool,
    ) -> Self {
        let Some(focus) = tree.node(focus_id) else {
            return Self::default();
        };
        if width < 10.0 || height < 10.0 {
            return Self::default();
        }

        let pad = 8.0;
        let bounds = Rect {
            x: pad,
            y: pad,
            w: (width - pad * 2.0).max(1.0),
            h: (height - pad * 2.0).max(1.0),
        };

        let include_free = show_free_space && focus_id == 0 && tree.free_space.unwrap_or(0) > 0;
        let free_bytes = if include_free {
            tree.free_space.unwrap_or(0)
        } else {
            0
        };
        let root_total = focus.total_size.saturating_add(free_bytes).max(1);

        let mut items = Vec::new();
        for &cid in tree.children_of(focus_id) {
            if let Some(c) = tree.node(cid) {
                if c.total_size > 0 {
                    items.push(InputItem {
                        node_id: Some(cid),
                        size: c.total_size,
                        is_free_space: false,
                        is_direct_files: false,
                    });
                }
            }
        }
        if include_free && free_bytes > 0 {
            items.push(InputItem {
                node_id: None,
                size: free_bytes,
                is_free_space: true,
                is_direct_files: false,
            });
        }
        if focus.own_files_size > 0 && !items.is_empty() {
            items.push(InputItem {
                node_id: Some(focus_id),
                size: focus.own_files_size,
                is_free_space: false,
                is_direct_files: true,
            });
        }

        items.sort_unstable_by(|a, b| b.size.cmp(&a.size));

        let mut tiles = Vec::with_capacity(256);
        let nest_limit = max_depth.clamp(1, 3);
        layout_level(tree, &items, bounds, 1, nest_limit, root_total, 0.0, 1.0, &mut tiles);

        Self { tiles }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        for (idx, t) in self.tiles.iter().enumerate().rev() {
            if x >= t.x && x <= t.x + t.w && y >= t.y && y <= t.y + t.h {
                return Some(idx);
            }
        }
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_level(
    tree: &DirTree,
    items: &[InputItem],
    rect: Rect,
    depth: u16,
    max_depth: u16,
    root_total: u64,
    color_start: f32,
    color_span: f32,
    out: &mut Vec<TreemapTile>,
) {
    if items.is_empty() || rect.w < 3.0 || rect.h < 3.0 {
        return;
    }

    let total: f64 = items.iter().map(|i| i.size as f64).sum();
    if total <= 0.0 {
        return;
    }

    let placed = squarify(items, rect, total);
    let count = placed.len().max(1) as f32;

    for (idx, (item, r)) in placed.into_iter().enumerate() {
        if r.w < 2.0 || r.h < 2.0 {
            continue;
        }
        let t_start = color_start + (idx as f32 / count) * color_span;
        let t_span = color_span / count;
        let color_t = (t_start + t_span * 0.5).clamp(0.0, 1.0);
        let size_fraction = item.size as f32 / root_total as f32;

        let can_nest = depth < max_depth
            && !item.is_free_space
            && !item.is_direct_files
            && r.w >= 72.0
            && r.h >= 54.0
            && item
                .node_id
                .map(|id| !tree.children_of(id).is_empty())
                .unwrap_or(false);

        out.push(TreemapTile {
            node_id: item.node_id,
            size: item.size,
            depth,
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            color_t,
            size_fraction,
            is_free_space: item.is_free_space,
            is_direct_files: item.is_direct_files,
            is_container: can_nest,
        });

        if can_nest {
            if let Some(nid) = item.node_id {
                if let Some(node) = tree.node(nid) {
                    let header_h = 20.0;
                    let inset = 3.0;
                    let inner = Rect {
                        x: r.x + inset,
                        y: r.y + header_h,
                        w: (r.w - inset * 2.0).max(0.0),
                        h: (r.h - header_h - inset).max(0.0),
                    };
                    if inner.w >= 16.0 && inner.h >= 16.0 {
                        let mut sub_items: Vec<InputItem> = tree
                            .children_of(nid)
                            .iter()
                            .filter_map(|&cid| tree.node(cid).map(|c| (cid, c)))
                            .filter(|(_, c)| c.total_size > 0)
                            .take(64)
                            .map(|(cid, c)| InputItem {
                                node_id: Some(cid),
                                size: c.total_size,
                                is_free_space: false,
                                is_direct_files: false,
                            })
                            .collect();
                        if node.own_files_size > 0 && !sub_items.is_empty() {
                            sub_items.push(InputItem {
                                node_id: Some(nid),
                                size: node.own_files_size,
                                is_free_space: false,
                                is_direct_files: true,
                            });
                            sub_items.sort_unstable_by(|a, b| b.size.cmp(&a.size));
                        }
                        layout_level(
                            tree,
                            &sub_items,
                            inner,
                            depth + 1,
                            max_depth,
                            root_total,
                            t_start,
                            t_span,
                            out,
                        );
                    }
                }
            }
        }
    }
}

fn squarify(items: &[InputItem], mut rect: Rect, total_size: f64) -> Vec<(InputItem, Rect)> {
    let mut result = Vec::with_capacity(items.len());
    let mut remaining = items;
    let mut rem_size = total_size;

    while !remaining.is_empty() && rect.w > 0.5 && rect.h > 0.5 && rem_size > 0.0 {
        let short_side = rect.w.min(rect.h) as f64;
        let area_scale = (rect.w as f64 * rect.h as f64) / rem_size;

        let mut row_end = 1usize;
        let mut row_area = remaining[0].size as f64 * area_scale;
        let mut best_worst = worst_aspect(remaining, 1, row_area, short_side, area_scale);

        while row_end < remaining.len() {
            let next_area = row_area + remaining[row_end].size as f64 * area_scale;
            let next_worst = worst_aspect(remaining, row_end + 1, next_area, short_side, area_scale);
            if next_worst <= best_worst {
                row_end += 1;
                row_area = next_area;
                best_worst = next_worst;
            } else {
                break;
            }
        }

        let row = &remaining[..row_end];
        let row_size_sum: f64 = row.iter().map(|i| i.size as f64).sum();
        let horizontal = rect.w >= rect.h;

        if horizontal {
            let strip_w = ((row_area / rect.h as f64) as f32).clamp(0.0, rect.w);
            let mut cy = rect.y;
            for &item in row {
                let frac = if row_size_sum > 0.0 {
                    item.size as f64 / row_size_sum
                } else {
                    0.0
                };
                let h = (rect.h as f64 * frac) as f32;
                result.push((
                    item,
                    Rect {
                        x: rect.x,
                        y: cy,
                        w: strip_w,
                        h,
                    },
                ));
                cy += h;
            }
            rect.x += strip_w;
            rect.w = (rect.w - strip_w).max(0.0);
        } else {
            let strip_h = ((row_area / rect.w as f64) as f32).clamp(0.0, rect.h);
            let mut cx = rect.x;
            for &item in row {
                let frac = if row_size_sum > 0.0 {
                    item.size as f64 / row_size_sum
                } else {
                    0.0
                };
                let w = (rect.w as f64 * frac) as f32;
                result.push((
                    item,
                    Rect {
                        x: cx,
                        y: rect.y,
                        w,
                        h: strip_h,
                    },
                ));
                cx += w;
            }
            rect.y += strip_h;
            rect.h = (rect.h - strip_h).max(0.0);
        }

        rem_size -= row_size_sum;
        remaining = &remaining[row_end..];
    }

    result
}

fn worst_aspect(
    items: &[InputItem],
    len: usize,
    row_area: f64,
    short_side: f64,
    area_scale: f64,
) -> f64 {
    if len == 0 || row_area <= 0.0 || short_side <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = short_side * short_side;
    let a2 = row_area * row_area;
    let mut worst = 0.0f64;
    for item in &items[..len] {
        let a = (item.size as f64 * area_scale).max(1e-6);
        let r1 = (s2 * a) / a2;
        let r2 = a2 / (s2 * a);
        worst = worst.max(r1.max(r2));
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{NO_PARENT, make_test_tree};

    #[test]
    fn test_treemap_compute_and_hit() {
        let tree = make_test_tree(
            "C:\\",
            &[
                ("Root", NO_PARENT, 1000, 0, 10, 2, 0, &[1, 2]),
                ("Big", 0, 700, 700, 7, 0, 1, &[]),
                ("Small", 0, 300, 300, 3, 0, 1, &[]),
            ],
        );

        let layout = TreemapLayout::compute(&tree, 0, 800.0, 500.0, 2, false);
        assert_eq!(layout.tiles.len(), 2);
        assert!(layout.hit_test(50.0, 50.0).is_some());
    }
}
