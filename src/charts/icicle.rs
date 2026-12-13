use crate::tree::DirTree;

/// Zero-allocation icicle bar (labels borrowed from `DirTree` during paint).
#[derive(Debug, Clone, Copy)]
pub struct IcicleBar {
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
    pub has_hidden_children: bool,
}

impl IcicleBar {
    pub fn label<'a>(&self, tree: &'a DirTree) -> &'a str {
        if self.is_free_space {
            "Free Space"
        } else if let Some(nid) = self.node_id {
            tree.node_name(nid)
        } else {
            ""
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct IcicleLayout {
    pub bars: Vec<IcicleBar>,
}

impl IcicleLayout {
    pub fn compute(
        tree: &DirTree,
        focus_id: u32,
        width: f32,
        height: f32,
        draw_depth: u16,
        show_free_space: bool,
    ) -> Self {
        let Some(focus) = tree.node(focus_id) else {
            return Self::default();
        };
        if width < 20.0 || height < 20.0 {
            return Self::default();
        }

        let pad = 12.0;
        let inner_w = (width - pad * 2.0).max(1.0);
        let inner_h = (height - pad * 2.0).max(1.0);
        let levels = (draw_depth.max(2) + 1) as f32;
        let row_gap = 3.0;
        let row_h = ((inner_h - row_gap * (levels - 1.0)) / levels).clamp(24.0, 56.0);

        let include_free = show_free_space && focus_id == 0 && tree.free_space.unwrap_or(0) > 0;
        let free_bytes = if include_free {
            tree.free_space.unwrap_or(0)
        } else {
            0
        };
        let total_bytes = focus.total_size.saturating_add(free_bytes).max(1);

        let mut bars = Vec::with_capacity(256);

        bars.push(IcicleBar {
            node_id: Some(focus_id),
            size: focus.total_size,
            depth: 0,
            x: pad,
            y: pad,
            w: inner_w,
            h: row_h,
            color_t: 0.0,
            size_fraction: 1.0,
            is_free_space: false,
            has_hidden_children: false,
        });

        let mut cur_x = pad;
        if include_free && free_bytes > 0 {
            let frac = free_bytes as f32 / total_bytes as f32;
            let w = inner_w * frac;
            bars.push(IcicleBar {
                node_id: None,
                size: free_bytes,
                depth: 1,
                x: cur_x,
                y: pad + (row_h + row_gap),
                w,
                h: row_h,
                color_t: 0.0,
                size_fraction: frac,
                is_free_space: true,
                has_hidden_children: false,
            });
            cur_x += w;
        }

        let used_w = inner_w * (focus.total_size as f32 / total_bytes as f32);

        #[allow(clippy::too_many_arguments)]
        fn populate(
            tree: &DirTree,
            parent_id: u32,
            depth: u16,
            max_depth: u16,
            start_x: f32,
            parent_w: f32,
            parent_size: u64,
            total_bytes: u64,
            pad: f32,
            inner_w: f32,
            row_h: f32,
            row_gap: f32,
            bars: &mut Vec<IcicleBar>,
        ) {
            let children = tree.children_of(parent_id);
            if children.is_empty() || parent_size == 0 || depth > max_depth {
                return;
            }

            let y = pad + (depth as f32) * (row_h + row_gap);
            let mut x = start_x;
            const MIN_W: f32 = 2.0;

            for &cid in children {
                let Some(child) = tree.node(cid) else {
                    continue;
                };
                if child.total_size == 0 {
                    continue;
                }
                let w = parent_w * (child.total_size as f32 / parent_size as f32);
                if w < MIN_W {
                    break;
                }

                let mid_x = (x + w * 0.5 - pad) / inner_w;
                let color_t = mid_x.clamp(0.0, 1.0);
                let size_fraction = child.total_size as f32 / total_bytes as f32;
                let child_children = tree.children_of(cid);
                let has_hidden = depth == max_depth && !child_children.is_empty();

                bars.push(IcicleBar {
                    node_id: Some(cid),
                    size: child.total_size,
                    depth,
                    x,
                    y,
                    w,
                    h: row_h,
                    color_t,
                    size_fraction,
                    is_free_space: false,
                    has_hidden_children: has_hidden,
                });

                if depth < max_depth && !child_children.is_empty() {
                    populate(
                        tree,
                        cid,
                        depth + 1,
                        max_depth,
                        x,
                        w,
                        child.total_size,
                        total_bytes,
                        pad,
                        inner_w,
                        row_h,
                        row_gap,
                        bars,
                    );
                }

                x += w;
            }
        }

        populate(
            tree,
            focus_id,
            1,
            draw_depth.max(2),
            cur_x,
            used_w,
            focus.total_size,
            total_bytes,
            pad,
            inner_w,
            row_h,
            row_gap,
            &mut bars,
        );

        Self { bars }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        for (idx, b) in self.bars.iter().enumerate() {
            if x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h {
                return Some(idx);
            }
        }
        None
    }
}
