use gpui::{Hsla, Rgba, hsla, rgb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    OneDark,
    CatppuccinMocha,
    CatppuccinMacchiato,
    CatppuccinLatte,
    TokyoNight,
    TokyoNightStorm,
    GruvboxDark,
    GruvboxLight,
    Nord,
    RosePine,
    Dracula,
    KanagawaWave,
    EverforestDark,
    SolarizedDark,
    SolarizedLight,
    AyuDark,
    MonokaiPro,
    GitHubDark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 20] = [
        ThemeMode::Dark,
        ThemeMode::Light,
        ThemeMode::OneDark,
        ThemeMode::GitHubDark,
        ThemeMode::CatppuccinMocha,
        ThemeMode::CatppuccinMacchiato,
        ThemeMode::CatppuccinLatte,
        ThemeMode::TokyoNight,
        ThemeMode::TokyoNightStorm,
        ThemeMode::Dracula,
        ThemeMode::KanagawaWave,
        ThemeMode::GruvboxDark,
        ThemeMode::GruvboxLight,
        ThemeMode::EverforestDark,
        ThemeMode::Nord,
        ThemeMode::RosePine,
        ThemeMode::AyuDark,
        ThemeMode::MonokaiPro,
        ThemeMode::SolarizedDark,
        ThemeMode::SolarizedLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Obsidian Dark",
            ThemeMode::Light => "Paper Light",
            ThemeMode::OneDark => "One Dark",
            ThemeMode::GitHubDark => "GitHub Dark",
            ThemeMode::CatppuccinMocha => "Catppuccin Mocha",
            ThemeMode::CatppuccinMacchiato => "Catppuccin Macchiato",
            ThemeMode::CatppuccinLatte => "Catppuccin Latte",
            ThemeMode::TokyoNight => "Tokyo Night",
            ThemeMode::TokyoNightStorm => "Tokyo Night Storm",
            ThemeMode::Dracula => "Dracula",
            ThemeMode::KanagawaWave => "Kanagawa Wave",
            ThemeMode::GruvboxDark => "Gruvbox Dark",
            ThemeMode::GruvboxLight => "Gruvbox Light",
            ThemeMode::EverforestDark => "Everforest Dark",
            ThemeMode::Nord => "Nord",
            ThemeMode::RosePine => "Rosé Pine",
            ThemeMode::AyuDark => "Ayu Dark",
            ThemeMode::MonokaiPro => "Monokai Pro",
            ThemeMode::SolarizedDark => "Solarized Dark",
            ThemeMode::SolarizedLight => "Solarized Light",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(
            self,
            ThemeMode::Light
                | ThemeMode::CatppuccinLatte
                | ThemeMode::GruvboxLight
                | ThemeMode::SolarizedLight
        )
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartMode {
    Sunburst,
    Treemap,
    Icicle,
    List,
}

impl ChartMode {
    pub fn label(self) -> &'static str {
        match self {
            ChartMode::Sunburst => "Sunburst",
            ChartMode::Treemap => "Treemap",
            ChartMode::Icicle => "Icicle",
            ChartMode::List => "List",
        }
    }

    pub const ALL: [ChartMode; 4] = [
        ChartMode::Sunburst,
        ChartMode::Treemap,
        ChartMode::Icicle,
        ChartMode::List,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorStyle {
    Rainbow,
    ZedAccent,
    Heat,
    Ocean,
}

impl ColorStyle {
    pub fn label(self) -> &'static str {
        match self {
            ColorStyle::Rainbow => "Rainbow",
            ColorStyle::ZedAccent => "Cobalt",
            ColorStyle::Heat => "Heat",
            ColorStyle::Ocean => "Ocean",
        }
    }

    pub const ALL: [ColorStyle; 4] = [
        ColorStyle::Rainbow,
        ColorStyle::ZedAccent,
        ColorStyle::Heat,
        ColorStyle::Ocean,
    ];
}

/// Neutral charcoal/obsidian Dark & crisp Light theme tokens.
#[derive(Debug, Clone, Copy)]
pub struct ZedTheme {
    pub mode: ThemeMode,
    /// Deepest editor / canvas / active-tab surface (`#0f1114`)
    pub bg_editor: Rgba,
    /// Sidebars, tab bar, status bar (`#1c1e22`)
    pub bg_panel: Rgba,
    /// Top titlebar strip (`#232529`)
    pub bg_titlebar: Rgba,
    /// Elevated popovers, menus, inline buttons (`#282b30`)
    pub bg_elevated: Rgba,
    /// Subtle hover fill (`#2e3138`)
    pub bg_hover: Rgba,
    /// Selected / active element (`#353942`)
    pub bg_selected: Rgba,
    /// Control / button border (`#363a42`)
    pub border: Rgba,
    /// Razor-thin pane divider (`#282b30`)
    pub border_subtle: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_bg: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
    pub sector_border: Rgba,
}

impl ZedTheme {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                mode,
                bg_editor: rgb(0x0f1114),
                bg_panel: rgb(0x1c1e22),
                bg_titlebar: rgb(0x232529),
                bg_elevated: rgb(0x282b30),
                bg_hover: rgb(0x2e3138),
                bg_selected: rgb(0x353942),
                border: rgb(0x363a42),
                border_subtle: rgb(0x282b30),
                text_primary: rgb(0xd5d8de),
                text_secondary: rgb(0x9ca1ab),
                text_muted: rgb(0x686d76),
                accent: rgb(0x5b9cf6),
                accent_bg: rgb(0x1f2d40),
                danger: rgb(0xe06c75),
                warning: rgb(0xe5c07b),
                sector_border: rgb(0x0a0c0e),
            },
            ThemeMode::Light => Self {
                mode,
                bg_editor: rgb(0xffffff),
                bg_panel: rgb(0xf3f4f6),
                bg_titlebar: rgb(0xe9ebef),
                bg_elevated: rgb(0xe5e7eb),
                bg_hover: rgb(0xdde0e6),
                bg_selected: rgb(0xd2d6df),
                border: rgb(0xc8cdd6),
                border_subtle: rgb(0xdfe2e8),
                text_primary: rgb(0x1f2328),
                text_secondary: rgb(0x57606a),
                text_muted: rgb(0x848d97),
                accent: rgb(0x2f6fed),
                accent_bg: rgb(0xe5eeff),
                danger: rgb(0xd93848),
                warning: rgb(0xc27d0e),
                sector_border: rgb(0x1f2328),
            },
            ThemeMode::OneDark => Self {
                mode,
                bg_editor: rgb(0x282c34),
                bg_panel: rgb(0x21252b),
                bg_titlebar: rgb(0x1e2228),
                bg_elevated: rgb(0x2c313a),
                bg_hover: rgb(0x323842),
                bg_selected: rgb(0x3a404d),
                border: rgb(0x3e4451),
                border_subtle: rgb(0x2e333c),
                text_primary: rgb(0xdce0e5),
                text_secondary: rgb(0xabb2bf),
                text_muted: rgb(0x6e7685),
                accent: rgb(0x61afef),
                accent_bg: rgb(0x26384d),
                danger: rgb(0xe06c75),
                warning: rgb(0xe5c07b),
                sector_border: rgb(0x1b1e24),
            },
            ThemeMode::CatppuccinMocha => Self {
                mode,
                bg_editor: rgb(0x1e1e2e),
                bg_panel: rgb(0x181825),
                bg_titlebar: rgb(0x11111b),
                bg_elevated: rgb(0x313244),
                bg_hover: rgb(0x3b3d52),
                bg_selected: rgb(0x45475a),
                border: rgb(0x45475a),
                border_subtle: rgb(0x2a2b3d),
                text_primary: rgb(0xcdd6f4),
                text_secondary: rgb(0xa6adc8),
                text_muted: rgb(0x6c7086),
                accent: rgb(0x89b4fa),
                accent_bg: rgb(0x26314c),
                danger: rgb(0xf38ba8),
                warning: rgb(0xf9e2af),
                sector_border: rgb(0x11111b),
            },
            ThemeMode::TokyoNight => Self {
                mode,
                bg_editor: rgb(0x1a1b26),
                bg_panel: rgb(0x16161e),
                bg_titlebar: rgb(0x13131a),
                bg_elevated: rgb(0x24283b),
                bg_hover: rgb(0x292e42),
                bg_selected: rgb(0x333952),
                border: rgb(0x363b54),
                border_subtle: rgb(0x222536),
                text_primary: rgb(0xc0caf5),
                text_secondary: rgb(0x9aa5ce),
                text_muted: rgb(0x565f89),
                accent: rgb(0x7aa2f7),
                accent_bg: rgb(0x222c4a),
                danger: rgb(0xf7768e),
                warning: rgb(0xe0af68),
                sector_border: rgb(0x12131a),
            },
            ThemeMode::GruvboxDark => Self {
                mode,
                bg_editor: rgb(0x1d2021),
                bg_panel: rgb(0x282828),
                bg_titlebar: rgb(0x242424),
                bg_elevated: rgb(0x3c3836),
                bg_hover: rgb(0x45403d),
                bg_selected: rgb(0x504945),
                border: rgb(0x504945),
                border_subtle: rgb(0x363230),
                text_primary: rgb(0xebdbb2),
                text_secondary: rgb(0xbdae93),
                text_muted: rgb(0x928374),
                accent: rgb(0xfabd2f),
                accent_bg: rgb(0x3d3320),
                danger: rgb(0xfb4934),
                warning: rgb(0xfe8019),
                sector_border: rgb(0x141617),
            },
            ThemeMode::Nord => Self {
                mode,
                bg_editor: rgb(0x2e3440),
                bg_panel: rgb(0x272c36),
                bg_titlebar: rgb(0x22262f),
                bg_elevated: rgb(0x3b4252),
                bg_hover: rgb(0x434c5e),
                bg_selected: rgb(0x4c566a),
                border: rgb(0x4c566a),
                border_subtle: rgb(0x373e4d),
                text_primary: rgb(0xeceff4),
                text_secondary: rgb(0xd8dee9),
                text_muted: rgb(0x818ea3),
                accent: rgb(0x88c0d0),
                accent_bg: rgb(0x2e414d),
                danger: rgb(0xbf616a),
                warning: rgb(0xebcb8b),
                sector_border: rgb(0x1f242d),
            },
            ThemeMode::RosePine => Self {
                mode,
                bg_editor: rgb(0x191724),
                bg_panel: rgb(0x1f1d2e),
                bg_titlebar: rgb(0x171522),
                bg_elevated: rgb(0x26233a),
                bg_hover: rgb(0x2f2b46),
                bg_selected: rgb(0x393552),
                border: rgb(0x403d52),
                border_subtle: rgb(0x2a273d),
                text_primary: rgb(0xe0def4),
                text_secondary: rgb(0x908caa),
                text_muted: rgb(0x6e6a86),
                accent: rgb(0xebbcba),
                accent_bg: rgb(0x3a2a34),
                danger: rgb(0xeb6f92),
                warning: rgb(0xf6c177),
                sector_border: rgb(0x12101b),
            },
            ThemeMode::GitHubDark => Self {
                mode,
                bg_editor: rgb(0x0d1117),
                bg_panel: rgb(0x161b22),
                bg_titlebar: rgb(0x12161c),
                bg_elevated: rgb(0x21262d),
                bg_hover: rgb(0x292f38),
                bg_selected: rgb(0x30363d),
                border: rgb(0x30363d),
                border_subtle: rgb(0x21262d),
                text_primary: rgb(0xe6edf3),
                text_secondary: rgb(0x9198a1),
                text_muted: rgb(0x656c76),
                accent: rgb(0x58a6ff),
                accent_bg: rgb(0x192b40),
                danger: rgb(0xf85149),
                warning: rgb(0xd29922),
                sector_border: rgb(0x080b0f),
            },
            ThemeMode::CatppuccinMacchiato => Self {
                mode,
                bg_editor: rgb(0x24273a),
                bg_panel: rgb(0x1e2030),
                bg_titlebar: rgb(0x181926),
                bg_elevated: rgb(0x363a4f),
                bg_hover: rgb(0x40455e),
                bg_selected: rgb(0x494d64),
                border: rgb(0x494d64),
                border_subtle: rgb(0x2e3147),
                text_primary: rgb(0xcad3f5),
                text_secondary: rgb(0xa5adcb),
                text_muted: rgb(0x6e738d),
                accent: rgb(0x8aadf4),
                accent_bg: rgb(0x293550),
                danger: rgb(0xed8796),
                warning: rgb(0xeed49f),
                sector_border: rgb(0x161824),
            },
            ThemeMode::CatppuccinLatte => Self {
                mode,
                bg_editor: rgb(0xeff1f5),
                bg_panel: rgb(0xe6e9ef),
                bg_titlebar: rgb(0xdce0e8),
                bg_elevated: rgb(0xdce0e8),
                bg_hover: rgb(0xd0d5e0),
                bg_selected: rgb(0xc4cad7),
                border: rgb(0xbcc0cc),
                border_subtle: rgb(0xd4d8e2),
                text_primary: rgb(0x4c4f69),
                text_secondary: rgb(0x6c6f85),
                text_muted: rgb(0x8c8fa1),
                accent: rgb(0x1e66f5),
                accent_bg: rgb(0xd8e4fb),
                danger: rgb(0xd20f39),
                warning: rgb(0xdf8e1d),
                sector_border: rgb(0x4c4f69),
            },
            ThemeMode::TokyoNightStorm => Self {
                mode,
                bg_editor: rgb(0x24283b),
                bg_panel: rgb(0x1f2335),
                bg_titlebar: rgb(0x1b1e2e),
                bg_elevated: rgb(0x2f354e),
                bg_hover: rgb(0x363d59),
                bg_selected: rgb(0x3d4666),
                border: rgb(0x414868),
                border_subtle: rgb(0x2c3148),
                text_primary: rgb(0xc0caf5),
                text_secondary: rgb(0xa9b1d6),
                text_muted: rgb(0x565f89),
                accent: rgb(0x7aa2f7),
                accent_bg: rgb(0x283457),
                danger: rgb(0xf7768e),
                warning: rgb(0xe0af68),
                sector_border: rgb(0x181b28),
            },
            ThemeMode::Dracula => Self {
                mode,
                bg_editor: rgb(0x282a36),
                bg_panel: rgb(0x21222c),
                bg_titlebar: rgb(0x1c1d26),
                bg_elevated: rgb(0x343746),
                bg_hover: rgb(0x3c4052),
                bg_selected: rgb(0x44475a),
                border: rgb(0x44475a),
                border_subtle: rgb(0x313341),
                text_primary: rgb(0xf8f8f2),
                text_secondary: rgb(0xc5c8d6),
                text_muted: rgb(0x6272a4),
                accent: rgb(0xbd93f9),
                accent_bg: rgb(0x392f4d),
                danger: rgb(0xff5555),
                warning: rgb(0xf1fa8c),
                sector_border: rgb(0x191a21),
            },
            ThemeMode::KanagawaWave => Self {
                mode,
                bg_editor: rgb(0x1f1f28),
                bg_panel: rgb(0x16161d),
                bg_titlebar: rgb(0x14141a),
                bg_elevated: rgb(0x2a2a37),
                bg_hover: rgb(0x333343),
                bg_selected: rgb(0x363646),
                border: rgb(0x3c3c4f),
                border_subtle: rgb(0x262632),
                text_primary: rgb(0xdcd7ba),
                text_secondary: rgb(0xaba791),
                text_muted: rgb(0x727169),
                accent: rgb(0x7e9cd8),
                accent_bg: rgb(0x263147),
                danger: rgb(0xe82424),
                warning: rgb(0xff9e3b),
                sector_border: rgb(0x111117),
            },
            ThemeMode::GruvboxLight => Self {
                mode,
                bg_editor: rgb(0xfbf1c7),
                bg_panel: rgb(0xf2e5bc),
                bg_titlebar: rgb(0xebdbb2),
                bg_elevated: rgb(0xebdbb2),
                bg_hover: rgb(0xdfd0a7),
                bg_selected: rgb(0xd5c4a1),
                border: rgb(0xc5b493),
                border_subtle: rgb(0xe0d1a8),
                text_primary: rgb(0x3c3836),
                text_secondary: rgb(0x504945),
                text_muted: rgb(0x7c6f64),
                accent: rgb(0xb57614),
                accent_bg: rgb(0xf0dfb0),
                danger: rgb(0xcc241d),
                warning: rgb(0xd65d0e),
                sector_border: rgb(0x3c3836),
            },
            ThemeMode::EverforestDark => Self {
                mode,
                bg_editor: rgb(0x2d353b),
                bg_panel: rgb(0x232a2e),
                bg_titlebar: rgb(0x1e2428),
                bg_elevated: rgb(0x343f44),
                bg_hover: rgb(0x3d484d),
                bg_selected: rgb(0x475258),
                border: rgb(0x475258),
                border_subtle: rgb(0x343e43),
                text_primary: rgb(0xd3c6aa),
                text_secondary: rgb(0xa7b0a5),
                text_muted: rgb(0x7a8478),
                accent: rgb(0xa7c080),
                accent_bg: rgb(0x374536),
                danger: rgb(0xe67e80),
                warning: rgb(0xdbbc7f),
                sector_border: rgb(0x1b2024),
            },
            ThemeMode::AyuDark => Self {
                mode,
                bg_editor: rgb(0x0b0e14),
                bg_panel: rgb(0x0f131a),
                bg_titlebar: rgb(0x0d1017),
                bg_elevated: rgb(0x171c26),
                bg_hover: rgb(0x1e2532),
                bg_selected: rgb(0x252d3d),
                border: rgb(0x262d3a),
                border_subtle: rgb(0x171c25),
                text_primary: rgb(0xbfbdb6),
                text_secondary: rgb(0x8a8e99),
                text_muted: rgb(0x565b66),
                accent: rgb(0xe6b450),
                accent_bg: rgb(0x2b2416),
                danger: rgb(0xd95757),
                warning: rgb(0xff8f40),
                sector_border: rgb(0x06080c),
            },
            ThemeMode::MonokaiPro => Self {
                mode,
                bg_editor: rgb(0x2d2a2e),
                bg_panel: rgb(0x221f22),
                bg_titlebar: rgb(0x1c1a1c),
                bg_elevated: rgb(0x38343a),
                bg_hover: rgb(0x423e44),
                bg_selected: rgb(0x4b464e),
                border: rgb(0x4a454d),
                border_subtle: rgb(0x353137),
                text_primary: rgb(0xfcfcfa),
                text_secondary: rgb(0xc1c0c0),
                text_muted: rgb(0x727072),
                accent: rgb(0xffd866),
                accent_bg: rgb(0x3f3723),
                danger: rgb(0xff6188),
                warning: rgb(0xfc9867),
                sector_border: rgb(0x19171a),
            },
            ThemeMode::SolarizedDark => Self {
                mode,
                bg_editor: rgb(0x002b36),
                bg_panel: rgb(0x073642),
                bg_titlebar: rgb(0x052e38),
                bg_elevated: rgb(0x0d4352),
                bg_hover: rgb(0x124d5d),
                bg_selected: rgb(0x175869),
                border: rgb(0x1c5968),
                border_subtle: rgb(0x0d404d),
                text_primary: rgb(0x93a1a1),
                text_secondary: rgb(0x839496),
                text_muted: rgb(0x586e75),
                accent: rgb(0x268bd2),
                accent_bg: rgb(0x0a3b52),
                danger: rgb(0xdc322f),
                warning: rgb(0xb58900),
                sector_border: rgb(0x001f27),
            },
            ThemeMode::SolarizedLight => Self {
                mode,
                bg_editor: rgb(0xfdf6e3),
                bg_panel: rgb(0xeee8d5),
                bg_titlebar: rgb(0xe5dfc9),
                bg_elevated: rgb(0xe5dfc9),
                bg_hover: rgb(0xdad3bc),
                bg_selected: rgb(0xcfc7ae),
                border: rgb(0xc7bfa5),
                border_subtle: rgb(0xded7c0),
                text_primary: rgb(0x586e75),
                text_secondary: rgb(0x657b83),
                text_muted: rgb(0x93a1a1),
                accent: rgb(0x268bd2),
                accent_bg: rgb(0xdbeaf2),
                danger: rgb(0xdc322f),
                warning: rgb(0xb58900),
                sector_border: rgb(0x586e75),
            },
        }
    }

    pub fn is_dark(&self) -> bool {
        self.mode.is_dark()
    }
}

/// Computes the fill color for a chart sector/tile given the active `ColorStyle`.
pub fn sector_color(
    style: ColorStyle,
    color_t: f32,
    depth: u16,
    size_fraction: f32,
    is_dark: bool,
    is_free_space: bool,
    hovered: bool,
) -> Hsla {
    if is_free_space {
        let base_l: f32 = if is_dark { 0.20 } else { 0.84 };
        let l = if hovered {
            (base_l + 0.08).min(0.95)
        } else {
            base_l
        };
        return hsla(0.61, 0.08, l, 1.0);
    }

    if depth == 0 {
        let l = if is_dark {
            if hovered { 0.56 } else { 0.46 }
        } else {
            if hovered { 0.62 } else { 0.54 }
        };
        return hsla(0.53, 0.70, l, 1.0);
    }

    let depth_shift = ((depth.saturating_sub(1)) as f32 * 0.025).min(0.16);
    let (h, s, mut l) = match style {
        ColorStyle::Rainbow => {
            let h = (0.28 - color_t * 0.96).rem_euclid(1.0);
            let s = if is_dark { 0.74 } else { 0.80 };
            let l = if is_dark {
                (0.45 - depth_shift * 0.45).clamp(0.26, 0.58)
            } else {
                (0.54 - depth_shift * 0.35).clamp(0.38, 0.68)
            };
            (h, s, l)
        }
        ColorStyle::ZedAccent => {
            const PALETTE_HUES: [f32; 8] = [0.57, 0.30, 0.78, 0.10, 0.96, 0.48, 0.14, 0.64];
            let idx = ((color_t * PALETTE_HUES.len() as f32).floor() as usize) % PALETTE_HUES.len();
            let h = (PALETTE_HUES[idx] + (depth as f32) * 0.015).rem_euclid(1.0);
            let s = if is_dark { 0.50 } else { 0.58 };
            let l = if is_dark {
                (0.43 - depth_shift * 0.5).clamp(0.25, 0.56)
            } else {
                (0.58 - depth_shift * 0.4).clamp(0.40, 0.70)
            };
            (h, s, l)
        }
        ColorStyle::Heat => {
            let heat = size_fraction.sqrt().clamp(0.0, 1.0);
            let h = (0.16 - heat * 0.15).rem_euclid(1.0);
            let s = 0.54 + heat * 0.32;
            let l = if is_dark {
                (0.34 + heat * 0.20 - depth_shift * 0.3).clamp(0.24, 0.58)
            } else {
                (0.64 - heat * 0.16 - depth_shift * 0.25).clamp(0.40, 0.72)
            };
            (h, s, l)
        }
        ColorStyle::Ocean => {
            let h = (0.50 + color_t * 0.20).rem_euclid(1.0);
            let s = if is_dark { 0.60 } else { 0.66 };
            let l = if is_dark {
                (0.44 - depth_shift * 0.55).clamp(0.24, 0.56)
            } else {
                (0.56 - depth_shift * 0.45).clamp(0.36, 0.68)
            };
            (h, s, l)
        }
    };

    if hovered {
        l = if is_dark {
            (l + 0.12).min(0.74)
        } else {
            (l + 0.08).min(0.80)
        };
    }

    hsla(h, s, l, 1.0)
}

pub fn contrasting_text_color(bg: Hsla) -> Hsla {
    let hue_boost = if (0.10..=0.45).contains(&bg.h) {
        0.10
    } else {
        0.0
    };
    if bg.l + hue_boost > 0.52 {
        hsla(0.0, 0.0, 0.08, 0.94)
    } else {
        hsla(0.0, 0.0, 0.97, 0.96)
    }
}
