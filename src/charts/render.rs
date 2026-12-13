use crate::charts::icicle::IcicleLayout;
use crate::charts::sunburst::{SunburstConfig, SunburstLayout, SunburstSector};
use crate::charts::treemap::TreemapLayout;
use crate::theme::{ColorStyle, ZedTheme, contrasting_text_color, sector_color};
use crate::tree::{DirTree, format_bytes};
use gpui::{
    Bounds, FontWeight, Hsla, PathBuilder, SharedString, TextRun, Window, fill, point, px, size,
};

/// Draws the complete HDGraph-style Sunburst chart into the GPUI `Window`.
#[allow(clippy::too_many_arguments)]
pub fn paint_sunburst(
    tree: &DirTree,
    layout: &SunburstLayout,
    origin_x: f32,
    origin_y: f32,
    hovered_idx: Option<usize>,
    cfg: SunburstConfig,
    color_style: ColorStyle,
    theme: &ZedTheme,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let cx_pt = origin_x + layout.center_x;
    let cy_pt = origin_y + layout.center_y;

    let hover_border: Hsla = theme.accent.into();
    let is_dark = theme.is_dark();

    // 1. Paint filled sectors with a 0.6px visual gap instead of calling PathBuilder::stroke()
    //    on every sector (avoids millions of Lyon stroke vertices in GPUI's DirectX path buffer).
    for (idx, s) in layout.sectors.iter().enumerate() {
        let is_hovered = hovered_idx == Some(idx);
        let bg = sector_color(
            color_style,
            s.color_t,
            s.depth,
            s.size_fraction,
            is_dark,
            s.is_free_space,
            is_hovered,
        );

        if s.depth == 0 {
            paint_circle(cx_pt, cy_pt, (s.outer_r - 0.8).max(1.0), bg, window);
        } else {
            paint_annular_sector(cx_pt, cy_pt, s, bg, window);

            // HDGraph signature dotted outer arc indicating deeper hidden subdirectories
            if cfg.show_dotted_arcs && s.has_hidden_children && s.sweep() >= 0.03 {
                paint_dotted_outer_arc(
                    cx_pt,
                    cy_pt,
                    s.outer_r + 3.5,
                    s.start_angle,
                    s.end_angle,
                    theme.text_muted.into(),
                    window,
                );
            }
        }
    }

    // Only stroke the SINGLE hovered sector so GPU path vertex count stays tiny (< 1 MB)
    if let Some(idx) = hovered_idx {
        if let Some(s) = layout.sectors.get(idx) {
            if s.depth == 0 {
                stroke_circle(cx_pt, cy_pt, s.outer_r, hover_border, 2.2, window);
            } else {
                stroke_annular_sector(cx_pt, cy_pt, s, hover_border, 2.0, window);
            }
        }
    }

    // 2. Paint labels on top
    if cfg.show_labels {
        for (idx, s) in layout.sectors.iter().enumerate() {
            let is_hovered = hovered_idx == Some(idx);
            let bg = sector_color(
                color_style,
                s.color_t,
                s.depth,
                s.size_fraction,
                is_dark,
                s.is_free_space,
                is_hovered,
            );
            let fg = contrasting_text_color(bg);

            if s.depth == 0 {
                let max_w = (s.outer_r * 1.72).max(24.0);
                let name = truncate_label(s.label(tree), (max_w / 6.8) as usize);
                let size_str = format_bytes(s.size);
                paint_centered_text(cx_pt, cy_pt - 7.5, &name, 12.0, FontWeight::SEMIBOLD, fg, window, cx);
                paint_centered_text(cx_pt, cy_pt + 7.5, &size_str, 11.0, FontWeight::NORMAL, fg, window, cx);
            } else {
                let mid_r = s.mid_radius();
                let arc_len = s.sweep() * mid_r;
                let radial_h = s.outer_r - s.inner_r;
                if arc_len < 42.0 || radial_h < 22.0 {
                    continue;
                }

                let screen_a = SunburstSector::screen_angle(s.mid_angle());
                let lx = cx_pt + mid_r * screen_a.cos();
                let ly = cy_pt + mid_r * screen_a.sin();

                let max_chars = ((arc_len.min(130.0)) / 6.6).floor() as usize;
                if max_chars < 3 {
                    continue;
                }
                let name = truncate_label(s.label(tree), max_chars);
                if radial_h >= 34.0 && arc_len >= 54.0 {
                    let size_str = format_bytes(s.size);
                    paint_centered_text(lx, ly - 6.5, &name, 11.0, FontWeight::MEDIUM, fg, window, cx);
                    paint_centered_text(lx, ly + 6.5, &size_str, 10.0, FontWeight::NORMAL, fg, window, cx);
                } else {
                    paint_centered_text(lx, ly, &name, 10.5, FontWeight::MEDIUM, fg, window, cx);
                }
            }
        }
    }
}

/// Draws the Squarified Treemap chart into the GPUI `Window`.
#[allow(clippy::too_many_arguments)]
pub fn paint_treemap(
    tree: &DirTree,
    layout: &TreemapLayout,
    origin_x: f32,
    origin_y: f32,
    hovered_idx: Option<usize>,
    show_labels: bool,
    color_style: ColorStyle,
    theme: &ZedTheme,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let is_dark = theme.is_dark();
    let border_col: Hsla = theme.sector_border.into();
    let hover_col: Hsla = theme.accent.into();

    for (idx, t) in layout.tiles.iter().enumerate() {
        let is_hovered = hovered_idx == Some(idx);
        let bg = sector_color(
            color_style,
            t.color_t,
            t.depth,
            t.size_fraction,
            is_dark,
            t.is_free_space,
            is_hovered,
        );

        let rect = Bounds {
            origin: point(px(origin_x + t.x), px(origin_y + t.y)),
            size: size(px(t.w), px(t.h)),
        };

        window.paint_quad(
            fill(rect, bg)
                .border_widths(px(if is_hovered { 2.0 } else { 1.0 }))
                .border_color(if is_hovered { hover_col } else { border_col })
                .corner_radii(px(3.0)),
        );

        if show_labels {
            let fg = contrasting_text_color(bg);
            let lbl = t.label(tree);
            if t.is_container {
                if t.w >= 54.0 {
                    let header = format!("{}  {}", lbl, format_bytes(t.size));
                    let max_chars = ((t.w - 10.0) / 6.3).floor() as usize;
                    let text = truncate_label(&header, max_chars.max(3));
                    paint_left_text(
                        origin_x + t.x + 6.0,
                        origin_y + t.y + 4.0,
                        &text,
                        11.0,
                        FontWeight::SEMIBOLD,
                        fg,
                        window,
                        cx,
                    );
                }
            } else if t.w >= 46.0 && t.h >= 20.0 {
                let max_chars = ((t.w - 10.0) / 6.5).floor() as usize;
                if max_chars >= 3 {
                    let name = truncate_label(lbl, max_chars);
                    if t.h >= 38.0 {
                        let size_str = format_bytes(t.size);
                        paint_centered_text(
                            origin_x + t.x + t.w * 0.5,
                            origin_y + t.y + t.h * 0.5 - 6.5,
                            &name,
                            11.5,
                            FontWeight::MEDIUM,
                            fg,
                            window,
                            cx,
                        );
                        paint_centered_text(
                            origin_x + t.x + t.w * 0.5,
                            origin_y + t.y + t.h * 0.5 + 7.0,
                            &size_str,
                            10.0,
                            FontWeight::NORMAL,
                            fg,
                            window,
                            cx,
                        );
                    } else {
                        paint_centered_text(
                            origin_x + t.x + t.w * 0.5,
                            origin_y + t.y + t.h * 0.5,
                            &name,
                            10.5,
                            FontWeight::MEDIUM,
                            fg,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    }
}

/// Draws the Icicle / Flame hierarchy chart into the GPUI `Window`.
#[allow(clippy::too_many_arguments)]
pub fn paint_icicle(
    tree: &DirTree,
    layout: &IcicleLayout,
    origin_x: f32,
    origin_y: f32,
    hovered_idx: Option<usize>,
    show_labels: bool,
    color_style: ColorStyle,
    theme: &ZedTheme,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let is_dark = theme.is_dark();
    let border_col: Hsla = theme.sector_border.into();
    let hover_col: Hsla = theme.accent.into();

    for (idx, b) in layout.bars.iter().enumerate() {
        let is_hovered = hovered_idx == Some(idx);
        let bg = sector_color(
            color_style,
            b.color_t,
            b.depth,
            b.size_fraction,
            is_dark,
            b.is_free_space,
            is_hovered,
        );

        let rect = Bounds {
            origin: point(px(origin_x + b.x), px(origin_y + b.y)),
            size: size(px(b.w), px(b.h)),
        };

        window.paint_quad(
            fill(rect, bg)
                .border_widths(px(if is_hovered { 2.0 } else { 1.0 }))
                .border_color(if is_hovered { hover_col } else { border_col })
                .corner_radii(px(3.0)),
        );

        if b.has_hidden_children && b.w >= 10.0 {
            let dot_strip = Bounds {
                origin: point(px(origin_x + b.x + 2.0), px(origin_y + b.y + b.h - 2.5)),
                size: size(px((b.w - 4.0).max(2.0)), px(2.0)),
            };
            window.paint_quad(fill(dot_strip, theme.text_muted));
        }

        if show_labels && b.w >= 36.0 && b.h >= 18.0 {
            let fg = contrasting_text_color(bg);
            let lbl = b.label(tree);
            let combined = format!("{}  ({})", lbl, format_bytes(b.size));
            let max_chars = ((b.w - 10.0) / 6.4).floor() as usize;
            if max_chars >= 3 {
                let text = if max_chars >= combined.len() {
                    combined
                } else {
                    truncate_label(lbl, max_chars)
                };
                paint_left_text(
                    origin_x + b.x + 6.0,
                    origin_y + b.y + (b.h - 14.0) * 0.5,
                    &text,
                    11.0,
                    if b.depth == 0 {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    },
                    fg,
                    window,
                    cx,
                );
            }
        }
    }
}

fn arc_steps(sweep: f32, _radius: f32) -> usize {
    // Lean adaptive subdivision: smooth circles with <= 32 segments, tiny slivers use 2
    ((sweep * 14.0).ceil() as usize).clamp(2, 32)
}

fn paint_circle(cx: f32, cy: f32, r: f32, color: Hsla, window: &mut Window) {
    let mut pb = PathBuilder::fill();
    let steps = 40usize;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn stroke_circle(cx: f32, cy: f32, r: f32, color: Hsla, width: f32, window: &mut Window) {
    let mut pb = PathBuilder::stroke(px(width));
    let steps = 40usize;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_annular_sector(cx: f32, cy: f32, s: &SunburstSector, color: Hsla, window: &mut Window) {
    let inner_r = (s.inner_r + 0.55).min(s.outer_r);
    let outer_r = (s.outer_r - 0.55).max(inner_r + 0.5);
    let mid_r = (inner_r + outer_r) * 0.5;
    let ang_pad = if mid_r > 1.0 {
        (0.5 / mid_r).min(s.sweep() * 0.22)
    } else {
        0.0
    };
    let start_a = s.start_angle + ang_pad;
    let sweep = (s.sweep() - ang_pad * 2.0).max(0.001);

    let steps = arc_steps(sweep, outer_r);
    let mut pb = PathBuilder::fill();

    // Outer arc (clockwise from start_a to start_a + sweep)
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = SunburstSector::screen_angle(start_a + t * sweep);
        let pt = point(px(cx + outer_r * a.cos()), px(cy + outer_r * a.sin()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }

    // Inner arc (reverse back to start_a)
    for i in (0..=steps).rev() {
        let t = i as f32 / steps as f32;
        let a = SunburstSector::screen_angle(start_a + t * sweep);
        let pt = point(px(cx + inner_r * a.cos()), px(cy + inner_r * a.sin()));
        pb.line_to(pt);
    }

    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn stroke_annular_sector(
    cx: f32,
    cy: f32,
    s: &SunburstSector,
    color: Hsla,
    width: f32,
    window: &mut Window,
) {
    let steps = arc_steps(s.sweep(), s.outer_r);
    let mut pb = PathBuilder::stroke(px(width));

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = SunburstSector::screen_angle(s.start_angle + t * s.sweep());
        let pt = point(px(cx + s.outer_r * a.cos()), px(cy + s.outer_r * a.sin()));
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    for i in (0..=steps).rev() {
        let t = i as f32 / steps as f32;
        let a = SunburstSector::screen_angle(s.start_angle + t * s.sweep());
        let pt = point(px(cx + s.inner_r * a.cos()), px(cy + s.inner_r * a.sin()));
        pb.line_to(pt);
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_dotted_outer_arc(
    cx: f32,
    cy: f32,
    r: f32,
    start_angle: f32,
    end_angle: f32,
    color: Hsla,
    window: &mut Window,
) {
    let sweep = end_angle - start_angle;
    let arc_len = sweep * r;
    let dot_spacing = 5.5;
    let count = (arc_len / dot_spacing).floor() as usize;
    if count < 2 {
        return;
    }
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let a = SunburstSector::screen_angle(start_angle + t * sweep);
        let x = cx + r * a.cos();
        let y = cy + r * a.sin();
        let dot = Bounds {
            origin: point(px(x - 1.1), px(y - 1.1)),
            size: size(px(2.2), px(2.2)),
        };
        window.paint_quad(fill(dot, color).corner_radii(px(1.1)));
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_centered_text(
    center_x: f32,
    center_y: f32,
    text: &str,
    font_size: f32,
    weight: FontWeight,
    color: Hsla,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    if text.is_empty() {
        return;
    }
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(font_size),
        &[run],
        None,
    );
    let line_h = px(font_size * 1.25);
    let origin = point(
        px(center_x) - shaped.width * 0.5,
        px(center_y) - line_h * 0.5,
    );
    let _ = shaped.paint(origin, line_h, window, cx);
}

#[allow(clippy::too_many_arguments)]
fn paint_left_text(
    x: f32,
    y: f32,
    text: &str,
    font_size: f32,
    weight: FontWeight,
    color: Hsla,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    if text.is_empty() {
        return;
    }
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(font_size),
        &[run],
        None,
    );
    let line_h = px(font_size * 1.25);
    let _ = shaped.paint(point(px(x), px(y)), line_h, window, cx);
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else if max_chars <= 2 {
        chars.into_iter().take(max_chars).collect()
    } else {
        let mut out: String = chars.into_iter().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}
