use crate::tree::DirTree;
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Debug, Clone, Copy)]
pub struct SunburstConfig {
    pub draw_depth: u16,
    pub auto_expand: bool,
    pub show_dotted_arcs: bool,
    pub show_free_space: bool,
    pub show_labels: bool,
}

impl Default for SunburstConfig {
    fn default() -> Self {
        Self {
            draw_depth: 5,
            auto_expand: true,
            show_dotted_arcs: true,
            show_free_space: false,
            show_labels: true,
        }
    }
}

/// Zero-allocation sector record (labels are borrowed from `DirTree::name_buf` during paint).
#[derive(Debug, Clone, Copy)]
pub struct SunburstSector {
    pub node_id: Option<u32>,
    pub size: u64,
    pub depth: u16,
    pub start_angle: f32,
    pub end_angle: f32,
    pub inner_r: f32,
    pub outer_r: f32,
    pub has_hidden_children: bool,
    pub is_free_space: bool,
    pub color_t: f32,
    pub size_fraction: f32,
}

impl SunburstSector {
    pub fn sweep(&self) -> f32 {
        self.end_angle - self.start_angle
    }

    pub fn mid_angle(&self) -> f32 {
        (self.start_angle + self.end_angle) * 0.5
    }

    pub fn mid_radius(&self) -> f32 {
        (self.inner_r + self.outer_r) * 0.5
    }

    pub fn screen_angle(clockwise_from_top: f32) -> f32 {
        clockwise_from_top - FRAC_PI_2
    }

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
pub struct SunburstLayout {
    pub center_x: f32,
    pub center_y: f32,
    pub center_radius: f32,
    #[allow(dead_code)]
    pub ring_width: f32,
    pub sectors: Vec<SunburstSector>,
}

impl SunburstLayout {
    pub fn compute(
        tree: &DirTree,
        focus_id: u32,
        width: f32,
        height: f32,
        cfg: SunburstConfig,
    ) -> Self {
        let Some(focus) = tree.node(focus_id) else {
            return Self::default();
        };

        let center_x = width * 0.5;
        let center_y = height * 0.5;
        let min_dim = width.min(height).max(80.0);
        let base_rings = cfg.draw_depth.max(2) as f32;
        let max_base_radius = (min_dim * 0.45).max(40.0);
        let center_radius = (max_base_radius * 0.22).clamp(32.0, 74.0);
        let ring_width = ((max_base_radius - center_radius) / base_rings).max(16.0);

        let include_free = cfg.show_free_space && focus_id == 0 && tree.free_space.unwrap_or(0) > 0;
        let free_bytes = if include_free {
            tree.free_space.unwrap_or(0)
        } else {
            0
        };
        let total_circle_bytes = focus.total_size.saturating_add(free_bytes);

        let mut sectors = Vec::with_capacity(256);

        sectors.push(SunburstSector {
            node_id: Some(focus_id),
            size: focus.total_size,
            depth: 0,
            start_angle: 0.0,
            end_angle: TAU,
            inner_r: 0.0,
            outer_r: center_radius,
            has_hidden_children: false,
            is_free_space: false,
            color_t: 0.0,
            size_fraction: 1.0,
        });

        if total_circle_bytes == 0 {
            return Self {
                center_x,
                center_y,
                center_radius,
                ring_width,
                sectors,
            };
        }

        let mut cur_angle: f32 = 0.0;

        if include_free && free_bytes > 0 {
            let frac = free_bytes as f32 / total_circle_bytes as f32;
            let sweep = frac * TAU;
            sectors.push(SunburstSector {
                node_id: None,
                size: free_bytes,
                depth: 1,
                start_angle: cur_angle,
                end_angle: cur_angle + sweep,
                inner_r: center_radius,
                outer_r: center_radius + ring_width,
                has_hidden_children: false,
                is_free_space: true,
                color_t: 0.0,
                size_fraction: frac,
            });
            cur_angle += sweep;
        }

        // Minimum visible angular sweep (~0.5 deg) & hard sector cap so tiny slivers never bloat GPU path vertices
        const MIN_SWEEP: f32 = 0.0085;
        const MAX_SECTORS: usize = 512;
        let max_auto_depth = if cfg.auto_expand {
            cfg.draw_depth.saturating_add(4)
        } else {
            cfg.draw_depth
        };

        #[allow(clippy::too_many_arguments)]
        fn populate(
            tree: &DirTree,
            parent_id: u32,
            depth: u16,
            start_angle: f32,
            parent_sweep: f32,
            parent_size: u64,
            total_circle_bytes: u64,
            center_radius: f32,
            ring_width: f32,
            cfg: SunburstConfig,
            max_auto_depth: u16,
            sectors: &mut Vec<SunburstSector>,
        ) {
            let children = tree.children_of(parent_id);
            if children.is_empty() || parent_size == 0 {
                return;
            }

            let inner_r = center_radius + (depth.saturating_sub(1) as f32) * ring_width;
            let outer_r = inner_r + ring_width;
            let mut angle = start_angle;

            for &child_id in children {
                if sectors.len() >= MAX_SECTORS {
                    return;
                }
                let Some(child) = tree.node(child_id) else {
                    continue;
                };
                if child.total_size == 0 {
                    continue;
                }
                let child_sweep = parent_sweep * (child.total_size as f32 / parent_size as f32);
                if child_sweep < MIN_SWEEP {
                    break;
                }

                let end_angle = angle + child_sweep;
                let mid = (angle + end_angle) * 0.5;
                let color_t = (mid / TAU).clamp(0.0, 1.0);
                let size_fraction = child.total_size as f32 / total_circle_bytes as f32;

                let can_recurse = if depth < cfg.draw_depth {
                    true
                } else if cfg.auto_expand && depth < max_auto_depth {
                    child_sweep >= 0.14
                } else {
                    false
                };

                let child_children = tree.children_of(child_id);
                let has_visible_sub = !child_children.is_empty()
                    && child_children
                        .first()
                        .and_then(|&cid| tree.node(cid))
                        .map(|c| {
                            child_sweep * (c.total_size as f32 / child.total_size.max(1) as f32)
                                >= MIN_SWEEP
                        })
                        .unwrap_or(false);

                let has_hidden_children = !can_recurse && has_visible_sub;

                sectors.push(SunburstSector {
                    node_id: Some(child_id),
                    size: child.total_size,
                    depth,
                    start_angle: angle,
                    end_angle,
                    inner_r,
                    outer_r,
                    has_hidden_children,
                    is_free_space: false,
                    color_t,
                    size_fraction,
                });

                if can_recurse && !child_children.is_empty() {
                    populate(
                        tree,
                        child_id,
                        depth + 1,
                        angle,
                        child_sweep,
                        child.total_size,
                        total_circle_bytes,
                        center_radius,
                        ring_width,
                        cfg,
                        max_auto_depth,
                        sectors,
                    );
                }

                angle = end_angle;
            }
        }

        let used_sweep = (focus.total_size as f32 / total_circle_bytes as f32) * TAU;
        populate(
            tree,
            focus_id,
            1,
            cur_angle,
            used_sweep,
            focus.total_size,
            total_circle_bytes,
            center_radius,
            ring_width,
            cfg,
            max_auto_depth,
            &mut sectors,
        );

        Self {
            center_x,
            center_y,
            center_radius,
            ring_width,
            sectors,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let dx = x - self.center_x;
        let dy = y - self.center_y;
        let r = (dx * dx + dy * dy).sqrt();

        if r <= self.center_radius {
            return if self.sectors.is_empty() {
                None
            } else {
                Some(0)
            };
        }

        let mut angle = dy.atan2(dx) + FRAC_PI_2;
        if angle < 0.0 {
            angle += TAU;
        }

        for (idx, s) in self.sectors.iter().enumerate().skip(1) {
            if r >= s.inner_r && r <= s.outer_r && angle >= s.start_angle && angle <= s.end_angle {
                return Some(idx);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{NO_PARENT, make_test_tree};

    #[test]
    fn test_sunburst_layout_and_hit_test() {
        let tree = make_test_tree(
            "C:\\",
            &[
                ("C:\\", NO_PARENT, 1000, 0, 10, 2, 0, &[1, 2]),
                ("Alpha", 0, 600, 600, 6, 0, 1, &[]),
                ("Beta", 0, 400, 400, 4, 0, 1, &[]),
            ],
        );

        let layout = SunburstLayout::compute(&tree, 0, 800.0, 600.0, SunburstConfig::default());
        assert_eq!(layout.sectors.len(), 3);
        assert_eq!(layout.hit_test(400.0, 300.0), Some(0));
        let r = layout.center_radius + layout.ring_width * 0.5;
        let hit = layout.hit_test(400.0 + r, 300.0);
        assert_eq!(hit, Some(1));
    }
}
