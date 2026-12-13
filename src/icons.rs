use gpui::{AssetSource, Hsla, IntoElement, Result, SharedString, Styled, px, svg};
use std::borrow::Cow;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    PanelLeft { open: bool },
    PanelRight { open: bool },
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Refresh,
    Folder,
    Sun,
    Moon,
    Check,
    Plus,
    Minus,
    Close,
    Settings,
    Sparkles,
    Send,
    WindowMaximize,
    WindowRestore,
}

impl IconKind {
    fn asset_path(self) -> &'static str {
        match self {
            IconKind::PanelLeft { open: true } => "icons/panel_left_open.svg",
            IconKind::PanelLeft { open: false } => "icons/panel_left_closed.svg",
            IconKind::PanelRight { open: true } => "icons/panel_right_open.svg",
            IconKind::PanelRight { open: false } => "icons/panel_right_closed.svg",
            IconKind::ArrowLeft => "icons/arrow_left.svg",
            IconKind::ArrowRight => "icons/arrow_right.svg",
            IconKind::ArrowUp => "icons/arrow_up.svg",
            IconKind::Refresh => "icons/refresh.svg",
            IconKind::Folder => "icons/folder.svg",
            IconKind::Sun => "icons/sun.svg",
            IconKind::Moon => "icons/moon.svg",
            IconKind::Check => "icons/check.svg",
            IconKind::Plus => "icons/plus.svg",
            IconKind::Minus => "icons/minus.svg",
            IconKind::Close => "icons/close.svg",
            IconKind::Settings => "icons/settings.svg",
            IconKind::Sparkles => "icons/sparkles.svg",
            IconKind::Send => "icons/send.svg",
            IconKind::WindowMaximize => "icons/win_max.svg",
            IconKind::WindowRestore => "icons/win_restore.svg",
        }
    }
}

/// Renders a crisp, anti-aliased 64x64 SVG icon (8px grid, round caps/joins)
/// cached directly in GPUI's GPU monochrome texture atlas.
pub fn icon(kind: IconKind, size_px: f32, color: impl Into<Hsla>) -> impl IntoElement {
    let color: Hsla = color.into();
    svg()
        .path(kind.asset_path())
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .text_color(color)
}

/// Embedded in-memory AssetSource so Diskk remains a single standalone `.exe`.
pub struct DiskkAssets;

impl AssetSource for DiskkAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "icons/panel_left_open.svg" => Some(SVG_PANEL_LEFT_OPEN.as_bytes()),
            "icons/panel_left_closed.svg" => Some(SVG_PANEL_LEFT_CLOSED.as_bytes()),
            "icons/panel_right_open.svg" => Some(SVG_PANEL_RIGHT_OPEN.as_bytes()),
            "icons/panel_right_closed.svg" => Some(SVG_PANEL_RIGHT_CLOSED.as_bytes()),
            "icons/arrow_left.svg" => Some(SVG_ARROW_LEFT.as_bytes()),
            "icons/arrow_right.svg" => Some(SVG_ARROW_RIGHT.as_bytes()),
            "icons/arrow_up.svg" => Some(SVG_ARROW_UP.as_bytes()),
            "icons/refresh.svg" => Some(SVG_REFRESH.as_bytes()),
            "icons/folder.svg" => Some(SVG_FOLDER.as_bytes()),
            "icons/sun.svg" => Some(SVG_SUN.as_bytes()),
            "icons/moon.svg" => Some(SVG_MOON.as_bytes()),
            "icons/check.svg" => Some(SVG_CHECK.as_bytes()),
            "icons/plus.svg" => Some(SVG_PLUS.as_bytes()),
            "icons/minus.svg" => Some(SVG_MINUS.as_bytes()),
            "icons/close.svg" => Some(SVG_CLOSE.as_bytes()),
            "icons/settings.svg" => Some(SVG_SETTINGS.as_bytes()),
            "icons/sparkles.svg" => Some(SVG_SPARKLES.as_bytes()),
            "icons/send.svg" => Some(SVG_SEND.as_bytes()),
            "icons/win_max.svg" => Some(SVG_WIN_MAX.as_bytes()),
            "icons/win_restore.svg" => Some(SVG_WIN_RESTORE.as_bytes()),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

// ============================================================================
// Hand-crafted 64x64 SVG Icons aligned to an 8px grid (8, 16, 24, 32, 40, 48, 56)
// Uniform stroke-width="4.5", round linecaps & linejoins for crisp Zed aesthetic.
// ============================================================================

const SVG_PANEL_LEFT_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="10" y="14" width="14" height="36" rx="3" fill="#ffffff" fill-opacity="0.40"/>
  <rect x="8" y="12" width="48" height="40" rx="6" stroke="#ffffff" stroke-width="4.5" stroke-linejoin="round"/>
  <path d="M24 12V52" stroke="#ffffff" stroke-width="4.5"/>
</svg>"##;

const SVG_PANEL_LEFT_CLOSED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="8" y="12" width="48" height="40" rx="6" stroke="#ffffff" stroke-width="4.5" stroke-linejoin="round"/>
  <path d="M24 12V52" stroke="#ffffff" stroke-width="4.5"/>
</svg>"##;

const SVG_PANEL_RIGHT_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="40" y="14" width="14" height="36" rx="3" fill="#ffffff" fill-opacity="0.40"/>
  <rect x="8" y="12" width="48" height="40" rx="6" stroke="#ffffff" stroke-width="4.5" stroke-linejoin="round"/>
  <path d="M40 12V52" stroke="#ffffff" stroke-width="4.5"/>
</svg>"##;

const SVG_PANEL_RIGHT_CLOSED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="8" y="12" width="48" height="40" rx="6" stroke="#ffffff" stroke-width="4.5" stroke-linejoin="round"/>
  <path d="M40 12V52" stroke="#ffffff" stroke-width="4.5"/>
</svg>"##;

const SVG_ARROW_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M52 32H12M28 16L12 32L28 48" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_ARROW_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M12 32H52M36 16L52 32L36 48" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_ARROW_UP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M32 52V12M16 28L32 12L48 28" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M52 32A20 20 0 1 1 46.14 17.86L54 24" stroke="#ffffff" stroke-width="4.6" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M54 10V24H40" stroke="#ffffff" stroke-width="4.6" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_FOLDER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M8 18C8 14.69 10.69 12 14 12H25.5C27.1 12 28.6 12.7 29.7 13.9L33.5 18H50C53.31 18 56 20.69 56 24V46C56 49.31 53.31 52 50 52H14C10.69 52 8 49.31 8 46V18Z" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_SUN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <circle cx="32" cy="32" r="10" stroke="#ffffff" stroke-width="4.5"/>
  <path d="M32 8V14M32 50V56M8 32H14M50 32H56M15.03 15.03L19.27 19.27M44.73 44.73L48.97 48.97M48.97 15.03L44.73 19.27M19.27 44.73L15.03 48.97" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>
</svg>"##;

const SVG_MOON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M50 38A18 18 0 1 1 26 14A14 14 0 0 0 50 38Z" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M14 34L26 46L50 18" stroke="#ffffff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M32 14V50M14 32H50" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round"/>
</svg>"##;

const SVG_MINUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M14 32H50" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round"/>
</svg>"##;

const SVG_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M16 16L48 48M48 16L16 48" stroke="#ffffff" stroke-width="4.8" stroke-linecap="round"/>
</svg>"##;

const SVG_SETTINGS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <circle cx="32" cy="32" r="8" stroke="#ffffff" stroke-width="4.5"/>
  <path d="M26.4 8.8H37.6L39.4 15.6C41.2 16.2 42.9 17.2 44.4 18.4L51.1 16.4L56.7 26.1L51.7 31C51.9 32.3 51.9 33.7 51.7 35L56.7 39.9L51.1 49.6L44.4 47.6C42.9 48.8 41.2 49.8 39.4 50.4L37.6 55.2H26.4L24.6 50.4C22.8 49.8 21.1 48.8 19.6 47.6L12.9 49.6L7.3 39.9L12.3 35C12.1 33.7 12.1 32.3 12.3 31L7.3 26.1L12.9 16.4L19.6 18.4C21.1 17.2 22.8 16.2 24.6 15.6L26.4 8.8Z" stroke="#ffffff" stroke-width="4.3" stroke-linejoin="round"/>
</svg>"##;

const SVG_SPARKLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M26 10Q26 28 44 32Q26 36 26 54Q26 36 8 32Q26 28 26 10Z" stroke="#ffffff" stroke-width="4.4" stroke-linejoin="round"/>
  <path d="M49 10V22M43 16H55" stroke="#ffffff" stroke-width="4.2" stroke-linecap="round"/>
</svg>"##;

const SVG_SEND: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <path d="M54 10L28 36" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M54 10L38 54L28 36L10 26L54 10Z" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const SVG_WIN_MAX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="14" y="14" width="36" height="36" rx="4" stroke="#ffffff" stroke-width="4.5"/>
</svg>"##;

const SVG_WIN_RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none">
  <rect x="12" y="20" width="32" height="32" rx="4" stroke="#ffffff" stroke-width="4.5"/>
  <path d="M22 20V16C22 13.8 23.8 12 26 12H48C50.2 12 52 13.8 52 16V38C52 40.2 50.2 42 48 42H44" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round"/>
</svg>"##;
