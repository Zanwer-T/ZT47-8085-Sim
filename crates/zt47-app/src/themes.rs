use eframe::egui::{self, Color32, CornerRadius, Stroke, Vec2, Visuals};
use serde::{Deserialize, Serialize};

/// All 25 built-in themes from the C version (`src/gui-theme.c`):
/// 5 Core + 10 Top Famous + 10 Studio presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    System,
    Light,
    Dark,
    #[default]
    ZT47,
    HighContrast,
    // Top 10 Famous Themes (quick-switch in View -> Theme)
    OneDarkPro,
    Dracula,
    TokyoNight,
    Catppuccin,
    GitHubTheme,
    #[serde(alias = "GruvboxWarm")]
    Gruvbox,
    #[serde(alias = "NordicFrost")]
    Nord,
    MonokaiPro,
    SolarizedDark,
    NightOwl,
    // 10 Studio Presets (accessible in All Themes in Settings...)
    MidnightBlue,
    AmberTerminal,
    SolarizedLight,
    Forest,
    Plum,
    Rosewood,
    Arctic,
    Coffee,
    PhosphorGreen,
    PaperSepia,
}

impl ThemeId {
    pub const CORE_5: [ThemeId; 5] = [
        ThemeId::System,
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::ZT47,
        ThemeId::HighContrast,
    ];

    pub const TOP_10_FAMOUS: [ThemeId; 10] = [
        ThemeId::OneDarkPro,
        ThemeId::Dracula,
        ThemeId::TokyoNight,
        ThemeId::Catppuccin,
        ThemeId::GitHubTheme,
        ThemeId::Gruvbox,
        ThemeId::Nord,
        ThemeId::MonokaiPro,
        ThemeId::SolarizedDark,
        ThemeId::NightOwl,
    ];

    pub const ALL: [ThemeId; 25] = [
        ThemeId::System,
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::ZT47,
        ThemeId::HighContrast,
        ThemeId::OneDarkPro,
        ThemeId::Dracula,
        ThemeId::TokyoNight,
        ThemeId::Catppuccin,
        ThemeId::GitHubTheme,
        ThemeId::Gruvbox,
        ThemeId::Nord,
        ThemeId::MonokaiPro,
        ThemeId::SolarizedDark,
        ThemeId::NightOwl,
        ThemeId::MidnightBlue,
        ThemeId::AmberTerminal,
        ThemeId::SolarizedLight,
        ThemeId::Forest,
        ThemeId::Plum,
        ThemeId::Rosewood,
        ThemeId::Arctic,
        ThemeId::Coffee,
        ThemeId::PhosphorGreen,
        ThemeId::PaperSepia,
    ];

    pub const fn display_name(self) -> &'static str {
        match self {
            ThemeId::System => "System",
            ThemeId::Light => "Light",
            ThemeId::Dark => "Dark",
            ThemeId::ZT47 => "ZT47",
            ThemeId::HighContrast => "High Contrast",
            ThemeId::OneDarkPro => "One Dark Pro",
            ThemeId::Dracula => "Dracula",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::Catppuccin => "Catppuccin",
            ThemeId::GitHubTheme => "GitHub Theme",
            ThemeId::Gruvbox => "Gruvbox",
            ThemeId::Nord => "Nord",
            ThemeId::MonokaiPro => "Monokai Pro",
            ThemeId::SolarizedDark => "Solarized",
            ThemeId::NightOwl => "Night Owl",
            ThemeId::MidnightBlue => "Midnight Blue",
            ThemeId::AmberTerminal => "Amber Terminal",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::Forest => "Forest",
            ThemeId::Plum => "Plum",
            ThemeId::Rosewood => "Rosewood",
            ThemeId::Arctic => "Arctic",
            ThemeId::Coffee => "Coffee",
            ThemeId::PhosphorGreen => "Phosphor Green",
            ThemeId::PaperSepia => "Paper Sepia",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            ThemeId::System
            | ThemeId::Light
            | ThemeId::Dark
            | ThemeId::ZT47
            | ThemeId::HighContrast => "Core",
            ThemeId::OneDarkPro
            | ThemeId::Dracula
            | ThemeId::TokyoNight
            | ThemeId::Catppuccin
            | ThemeId::GitHubTheme
            | ThemeId::Gruvbox
            | ThemeId::Nord
            | ThemeId::MonokaiPro
            | ThemeId::SolarizedDark
            | ThemeId::NightOwl => "Top 10 Famous",
            _ => "Studio",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub panel_bg: Color32,
    pub editor_bg: Color32,
    pub card_bg: Color32,
    pub pair_card_bg: Color32,
    pub gutter_bg: Color32,
    pub gutter_fg: Color32,
    pub fg: Color32,
    pub muted_fg: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub selection_bg: Color32,
    pub selection_fg: Color32,
    pub trace_bg: Color32,
    pub trace_fg: Color32,
    pub changed_bg: Color32,
    pub changed_fg: Color32,
    pub mem_used_bg: Color32,
    pub mem_used_fg: Color32,
    pub error: Color32,
    pub warning: Color32,

    // Syntax highlighting tokens
    pub syntax_mnemonic: Color32,
    pub syntax_directive: Color32,
    pub syntax_register: Color32,
    pub syntax_number: Color32,
    pub syntax_label: Color32,
    pub syntax_comment: Color32,
    pub syntax_auto_bp: Color32,

    // Native OS window titlebar RGB (0xRRGGBB)
    pub caption_bg: u32,
    pub caption_fg: u32,
    pub caption_border: u32,
}

#[inline]
const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

#[inline]
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let inv = 1.0 - t;
    Color32::from_rgb(
        (a.r() as f32 * inv + b.r() as f32 * t) as u8,
        (a.g() as f32 * inv + b.g() as f32 * t) as u8,
        (a.b() as f32 * inv + b.b() as f32 * t) as u8,
    )
}

impl ThemeId {
    pub fn palette(self, os_prefers_dark: bool) -> ThemePalette {
        match self {
            ThemeId::System => {
                if os_prefers_dark {
                    let mut p = ThemeId::Dark.palette(true);
                    p.selection_bg = rgb(0x165b37);
                    p
                } else {
                    ThemeId::Light.palette(false)
                }
            }
            // Light — Clean neutral base surfaces with dark-green #165b37 selection & #cde8d8 trace
            ThemeId::Light => ThemePalette {
                is_dark: false,
                panel_bg: rgb(0xf1f3f5),
                editor_bg: rgb(0xfcfdfd),
                card_bg: rgb(0xffffff),
                pair_card_bg: rgb(0xf6f8fa),
                gutter_bg: rgb(0xf1f3f5),
                gutter_fg: rgb(0x5c666d),
                fg: rgb(0x1b2226),
                muted_fg: rgb(0x58636b),
                border: rgb(0xb8c0c7),
                accent: rgb(0x145a35),
                selection_bg: rgb(0x165b37),
                selection_fg: rgb(0xffffff),
                trace_bg: rgb(0xcde8d8),
                trace_fg: rgb(0x0b3d22),
                changed_bg: rgb(0xcde8d8),
                changed_fg: rgb(0x0b3d22),
                mem_used_bg: rgb(0xe6f2eb),
                mem_used_fg: rgb(0x123d25),
                error: rgb(0xb02330),
                warning: rgb(0x9a5b00),
                syntax_mnemonic: rgb(0x0d5c33),
                syntax_directive: rgb(0x0f6b58),
                syntax_register: rgb(0x1b4f72),
                syntax_number: rgb(0x8a3b12),
                syntax_label: rgb(0x0d5c33),
                syntax_comment: rgb(0x6b767e),
                syntax_auto_bp: rgb(0xb02330),
                caption_bg: 0xf1f3f5,
                caption_fg: 0x1b2226,
                caption_border: 0xb8c0c7,
            },
            // Dark — Neutral charcoal surfaces with dark-green #185c37 selection & #164a2e trace
            ThemeId::Dark => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x1e2226),
                editor_bg: rgb(0x14171a),
                card_bg: rgb(0x181c20),
                pair_card_bg: rgb(0x1b1f24),
                gutter_bg: rgb(0x1b1f23),
                gutter_fg: rgb(0x8d969e),
                fg: rgb(0xe8ecee),
                muted_fg: rgb(0x9aa3ab),
                border: rgb(0x3a4046),
                accent: rgb(0x4ade80),
                selection_bg: rgb(0x185c37),
                selection_fg: rgb(0xffffff),
                trace_bg: rgb(0x164a2e),
                trace_fg: rgb(0xecfdf3),
                changed_bg: rgb(0x164a2e),
                changed_fg: rgb(0xecfdf3),
                mem_used_bg: rgb(0x182c21),
                mem_used_fg: rgb(0xe8ecee),
                error: rgb(0xff9aa2),
                warning: rgb(0xfbbf24),
                syntax_mnemonic: rgb(0x4ade80),
                syntax_directive: rgb(0x34d399),
                syntax_register: rgb(0xe8ecee),
                syntax_number: rgb(0xfbbf24),
                syntax_label: rgb(0xe8ecee),
                syntax_comment: rgb(0x77828c),
                syntax_auto_bp: rgb(0xfb7185),
                caption_bg: 0x1e2226,
                caption_fg: 0xe8ecee,
                caption_border: 0x3a4046,
            },
            // ZT47 — Exact signature Deep Web-Emerald Crystal Glass from `live_workbench.png` & `src/gui-theme.c`
            ThemeId::ZT47 => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x071b12),
                editor_bg: rgb(0x04110b),
                card_bg: rgb(0x0b2a1c),
                pair_card_bg: rgb(0x082116),
                gutter_bg: rgb(0x061810),
                gutter_fg: rgb(0x8bbba2),
                fg: rgb(0xecfdf5),
                muted_fg: rgb(0x7ab898),
                border: rgb(0x1f5f3f),
                accent: rgb(0x34d399),
                selection_bg: rgb(0x165b37),
                selection_fg: rgb(0xffffff),
                trace_bg: rgb(0x145334),
                trace_fg: rgb(0xecfdf5),
                changed_bg: rgb(0x145334),
                changed_fg: rgb(0xecfdf5),
                mem_used_bg: rgb(0x0d3020),
                mem_used_fg: rgb(0xa7f3d0),
                error: rgb(0xfca5a5),
                warning: rgb(0xfcd34d),
                syntax_mnemonic: rgb(0x34d399),
                syntax_directive: rgb(0x6ee7b7),
                syntax_register: rgb(0xecfdf5),
                syntax_number: rgb(0xa7f3d0),
                syntax_label: rgb(0xecfdf5),
                syntax_comment: rgb(0x699e84),
                syntax_auto_bp: rgb(0xfda4af),
                caption_bg: 0x071b12,
                caption_fg: 0xecfdf5,
                caption_border: 0x1c593b,
            },
            // High Contrast — Pure Pitch-Black #000000 with Neon Green #39ff7a/#00ff66
            ThemeId::HighContrast => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x000000),
                editor_bg: rgb(0x000000),
                card_bg: rgb(0x000000),
                pair_card_bg: rgb(0x000000),
                gutter_bg: rgb(0x000000),
                gutter_fg: rgb(0x00c853),
                fg: rgb(0x39ff7a),
                muted_fg: rgb(0x00d959),
                border: rgb(0x00b347),
                accent: rgb(0x00ff66),
                selection_bg: rgb(0x00e65c),
                selection_fg: rgb(0x000000),
                trace_bg: rgb(0x004d1f),
                trace_fg: rgb(0x7dffaa),
                changed_bg: rgb(0x004d1f),
                changed_fg: rgb(0x7dffaa),
                mem_used_bg: rgb(0x002910),
                mem_used_fg: rgb(0x7dffaa),
                error: rgb(0xff4d4d),
                warning: rgb(0xffe600),
                syntax_mnemonic: rgb(0x00ff66),
                syntax_directive: rgb(0x7dffaa),
                syntax_register: rgb(0x9effc2),
                syntax_number: rgb(0xc8ff66),
                syntax_label: rgb(0x52ff9a),
                syntax_comment: rgb(0x00a843),
                syntax_auto_bp: rgb(0xff5252),
                caption_bg: 0x000000,
                caption_fg: 0x00ff66,
                caption_border: 0x00c853,
            },
            // One Dark Pro..Night Owl (high-contrast selection_bg / selection_fg >= 6.5:1)
            ThemeId::OneDarkPro => make_studio_palette(
                true, 0x21252b, 0x282c34, 0x2c313c, 0x21252b, 0x5c6370, 0xabb2bf, 0x3e4451,
                0x61afef, 0x264f78, 0xffffff, 0x323846, 0xe5ecf7, 0x2c313c, 0xe06c75,
            ),
            ThemeId::Dracula => make_studio_palette(
                true, 0x21222c, 0x282a36, 0x343746, 0x21222c, 0x6272a4, 0xf8f8f2, 0x44475a,
                0xbd93f9, 0xbd93f9, 0x191a21, 0x44475a, 0xf8f8f2, 0x343746, 0xff5555,
            ),
            ThemeId::TokyoNight => make_studio_palette(
                true, 0x16161e, 0x1a1b26, 0x24283b, 0x16161e, 0x565f89, 0xc0caf5, 0x2f3549,
                0x7aa2f7, 0x2e4a8a, 0xffffff, 0x283457, 0xc0caf5, 0x24283b, 0xf7768e,
            ),
            ThemeId::Catppuccin => make_studio_palette(
                true, 0x181825, 0x1e1e2e, 0x2a2b3d, 0x181825, 0x6c7086, 0xcdd6f4, 0x45475a,
                0xcba6f7, 0x89b4fa, 0x11111b, 0x313244, 0xcdd6f4, 0x2a2b3d, 0xf38ba8,
            ),
            ThemeId::GitHubTheme => make_studio_palette(
                true, 0x0d1117, 0x0d1117, 0x161b22, 0x0d1117, 0x6e7681, 0xe6edf3, 0x30363d,
                0x58a6ff, 0x164e9e, 0xffffff, 0x1c3c6b, 0xe6edf3, 0x161b22, 0xff7b72,
            ),
            ThemeId::Gruvbox => make_studio_palette(
                true, 0x282828, 0x1d2021, 0x212324, 0x282828, 0xbdae93, 0xebdbb2, 0x665c54,
                0xfabd2f, 0x574e47, 0xfff8e3, 0x504945, 0xfbf1c7, 0x32302f, 0xfb4934,
            ),
            ThemeId::Nord => make_studio_palette(
                true, 0x283040, 0x1e2430, 0x212836, 0x283040, 0xa5b4cb, 0xeceff4, 0x596b88,
                0x88c0d0, 0x324f7a, 0xffffff, 0x334d66, 0xeff8ff, 0x2f3b4f, 0xff9ea8,
            ),
            ThemeId::MonokaiPro => make_studio_palette(
                true, 0x221f22, 0x2d2a2e, 0x383539, 0x221f22, 0x727072, 0xfcfcfa, 0x5b595c,
                0xffd866, 0xffd866, 0x19171a, 0x49464b, 0xfcfcfa, 0x383539, 0xff6188,
            ),
            ThemeId::SolarizedDark => make_studio_palette(
                true, 0x00212b, 0x002b36, 0x073642, 0x00212b, 0x586e75, 0x93a1a1, 0x1b4b59,
                0x268bd2, 0x13537e, 0xfdf6e3, 0x073642, 0xfdf6e3, 0x073642, 0xdc322f,
            ),
            ThemeId::NightOwl => make_studio_palette(
                true, 0x01111d, 0x011627, 0x0b253a, 0x01111d, 0x4b6479, 0xd6deeb, 0x1d3b53,
                0x82aaff, 0x234d70, 0xffffff, 0x1d3b53, 0xd6deeb, 0x0b253a, 0xef5350,
            ),
            // --- 10 Studio Presets (exact hex match to `src/gui-theme.c`) ---
            ThemeId::MidnightBlue => make_studio_palette(
                true, 0x1b2940, 0x121c2f, 0x142035, 0x1b2940, 0xa9bcd7, 0xeaf1ff, 0x58708f,
                0x9dd0ff, 0x255387, 0xffffff, 0x284d72, 0xf0f8ff, 0x253951, 0xffb2be,
            ),
            ThemeId::AmberTerminal => make_studio_palette(
                true, 0x2c2110, 0x19160f, 0x20190f, 0x2c2110, 0xd0ad72, 0xffe1a0, 0x946d37,
                0xffd176, 0x674518, 0xfff4d6, 0x553815, 0xfff1c4, 0x352a18, 0xffb1ab,
            ),
            ThemeId::SolarizedLight => make_studio_palette(
                false, 0xeee8d5, 0xfdf6e3, 0xfdf8ea, 0xeee8d5, 0x4b666a, 0x324c56, 0x7a8a85,
                0x155775, 0x185d7b, 0xffffff, 0xd5e7df, 0x17433e, 0xebe7d5, 0xa62931,
            ),
            ThemeId::Forest => make_studio_palette(
                true, 0x203027, 0x141f18, 0x17241c, 0x203027, 0xa7beac, 0xe6f2e8, 0x597966,
                0xa8dea9, 0x2c593d, 0xffffff, 0x3a5441, 0xedfbe7, 0x2b3e31, 0xffb4ab,
            ),
            ThemeId::Plum => make_studio_palette(
                true, 0x31243d, 0x211829, 0x261b30, 0x31243d, 0xbeabd0, 0xf4eafa, 0x805f90,
                0xe3baff, 0x574173, 0xffffff, 0x54345f, 0xffeaff, 0x3e2f48, 0xffb4be,
            ),
            ThemeId::Rosewood => make_studio_palette(
                false, 0xf3e0dc, 0xfff2ef, 0xfff6f4, 0xf3e0dc, 0x73505b, 0x4a2e37, 0x9f6972,
                0x833449, 0x873d53, 0xffffff, 0xecd1cc, 0x642239, 0xf5e4df, 0xa62338,
            ),
            ThemeId::Arctic => make_studio_palette(
                false, 0xdfedf5, 0xf4fbff, 0xf8fcff, 0xdfedf5, 0x486478, 0x1f3b52, 0x6d8eaa,
                0x18587d, 0x1f5678, 0xffffff, 0xc4e1ee, 0x193b4f, 0xe4f0f8, 0x982735,
            ),
            ThemeId::Coffee => make_studio_palette(
                true, 0x342725, 0x241b1a, 0x2a201e, 0x342725, 0xc6aba1, 0xf7ede4, 0x917168,
                0xf3b99d, 0x69463b, 0xfff5ee, 0x633f35, 0xfff2e8, 0x463631, 0xffb7b4,
            ),
            ThemeId::PhosphorGreen => make_studio_palette(
                true, 0x132419, 0x0c1610, 0x0f1c14, 0x132419, 0x74c989, 0x9ef7b2, 0x3a754d,
                0x6dff9e, 0x1d5c33, 0xf2fff5, 0x204a30, 0xe4ffea, 0x183222, 0xff9c9c,
            ),
            ThemeId::PaperSepia => make_studio_palette(
                false, 0xefe7d6, 0xfbf7ef, 0xfdfaf4, 0xefe7d6, 0x5f5140, 0x2c241b, 0x9c896d,
                0x8a3b12, 0x7d4620, 0xffffff, 0xe8d6b9, 0x23190f, 0xeee3ce, 0x9e211b,
            ),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_studio_palette(
    is_dark: bool,
    panel_hex: u32,
    editor_hex: u32,
    card_hex: u32,
    gutter_bg_hex: u32,
    gutter_fg_hex: u32,
    fg_hex: u32,
    border_hex: u32,
    accent_hex: u32,
    sel_bg_hex: u32,
    sel_fg_hex: u32,
    trace_bg_hex: u32,
    trace_fg_hex: u32,
    mem_used_hex: u32,
    err_hex: u32,
) -> ThemePalette {
    let fg = rgb(fg_hex);
    let panel = rgb(panel_hex);
    let card = rgb(card_hex);
    let accent = rgb(accent_hex);
    ThemePalette {
        is_dark,
        panel_bg: panel,
        editor_bg: rgb(editor_hex),
        card_bg: card,
        pair_card_bg: blend(card, panel, 0.55),
        gutter_bg: rgb(gutter_bg_hex),
        gutter_fg: rgb(gutter_fg_hex),
        fg,
        muted_fg: blend(fg, panel, 0.35),
        border: rgb(border_hex),
        accent,
        selection_bg: rgb(sel_bg_hex),
        selection_fg: rgb(sel_fg_hex),
        trace_bg: rgb(trace_bg_hex),
        trace_fg: rgb(trace_fg_hex),
        changed_bg: rgb(trace_bg_hex),
        changed_fg: rgb(trace_fg_hex),
        mem_used_bg: rgb(mem_used_hex),
        mem_used_fg: fg,
        error: rgb(err_hex),
        warning: if is_dark { rgb(0xfbbf24) } else { rgb(0x9a5b00) },
        syntax_mnemonic: accent,
        syntax_directive: blend(accent, fg, 0.25),
        syntax_register: fg,
        syntax_number: if is_dark {
            blend(fg, rgb(0xfbbf24), 0.65)
        } else {
            blend(fg, rgb(0x9c4221), 0.70)
        },
        syntax_label: fg,
        syntax_comment: rgb(gutter_fg_hex),
        syntax_auto_bp: rgb(err_hex),
        caption_bg: panel_hex,
        caption_fg: fg_hex,
        caption_border: border_hex,
    }
}

pub fn apply_palette_to_egui(ctx: &egui::Context, p: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(10.0, 4.5);
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);

    let mut v = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.panel_fill = p.panel_bg;
    v.window_fill = p.panel_bg;
    v.extreme_bg_color = p.editor_bg;
    v.faint_bg_color = p.card_bg;
    v.code_bg_color = p.card_bg;
    v.override_text_color = Some(p.fg);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;

    v.selection.bg_fill = p.selection_bg;
    v.selection.stroke = Stroke::new(1.0_f32, p.selection_fg);
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent);
    v.text_cursor.preview = false;

    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(7);
    v.menu_corner_radius = CornerRadius::same(6);

    // Match C GTK CSS: `button { background-color: @az47_panel; border: 1px solid @az47_border; border-radius: 5px; }`
    v.widgets.noninteractive.bg_fill = p.panel_bg;
    v.widgets.noninteractive.weak_bg_fill = p.panel_bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    v.widgets.inactive.bg_fill = p.panel_bg;
    v.widgets.inactive.weak_bg_fill = p.panel_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.inactive.corner_radius = CornerRadius::same(5);

    v.widgets.hovered.bg_fill = p.changed_bg;
    v.widgets.hovered.weak_bg_fill = p.changed_bg;
    v.widgets.hovered.bg_stroke = Stroke::new(1.1_f32, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.1_f32, p.changed_fg);
    v.widgets.hovered.corner_radius = CornerRadius::same(5);

    v.widgets.active.bg_fill = p.selection_bg;
    v.widgets.active.weak_bg_fill = p.selection_bg;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.2_f32, p.selection_fg);
    v.widgets.active.corner_radius = CornerRadius::same(5);

    v.widgets.open.bg_fill = p.changed_bg;
    v.widgets.open.weak_bg_fill = p.changed_bg;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.changed_fg);
    v.widgets.open.corner_radius = CornerRadius::same(5);

    style.visuals = v;
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_exact_25_themes_order_and_contrast_palettes() {
        assert_eq!(ThemeId::ALL.len(), 25);
        assert_eq!(ThemeId::ALL[0], ThemeId::System);
        assert_eq!(ThemeId::ALL[1], ThemeId::Light);
        assert_eq!(ThemeId::ALL[2], ThemeId::Dark);
        assert_eq!(ThemeId::ALL[3], ThemeId::ZT47);
        assert_eq!(ThemeId::ALL[4], ThemeId::HighContrast);
        assert_eq!(ThemeId::ALL[24], ThemeId::PaperSepia);

        let light = ThemeId::Light.palette(false);
        assert!(!light.is_dark);
        assert_eq!(light.editor_bg, Color32::from_rgb(0xfc, 0xfd, 0xfd));
        assert_eq!(light.selection_bg, Color32::from_rgb(0x16, 0x5b, 0x37));

        let zt47 = ThemeId::ZT47.palette(true);
        assert!(zt47.is_dark);
        assert_eq!(zt47.editor_bg, Color32::from_rgb(0x04, 0x11, 0x0b));
        assert_eq!(zt47.panel_bg, Color32::from_rgb(0x07, 0x1b, 0x12));
        assert_eq!(zt47.accent, Color32::from_rgb(0x34, 0xd3, 0x99));

        let hc = ThemeId::HighContrast.palette(true);
        assert!(hc.is_dark);
        assert_eq!(hc.panel_bg, Color32::BLACK);
        assert_eq!(hc.editor_bg, Color32::BLACK);
        assert_eq!(hc.card_bg, Color32::BLACK);
        assert_eq!(hc.fg, Color32::from_rgb(0x39, 0xff, 0x7a));
        assert_eq!(hc.accent, Color32::from_rgb(0x00, 0xff, 0x66));
        assert_eq!(hc.selection_fg, Color32::BLACK);

        // Verify high WCAG text selection contrast (>= 6.0:1) across ALL 25 themes!
        fn rel_lum(c: Color32) -> f64 {
            let chan = |u: u8| -> f64 {
                let s = (u as f64) / 255.0;
                if s <= 0.03928 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
        }

        for th in ThemeId::ALL {
            for os_dark in [false, true] {
                let p = th.palette(os_dark);
                let l1 = rel_lum(p.selection_bg);
                let l2 = rel_lum(p.selection_fg);
                let ratio = (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05);
                assert!(
                    ratio >= 6.0,
                    "Theme {:?} (os_dark={}) has insufficient selection contrast {:.2}:1 (bg={:?}, fg={:?})",
                    th,
                    os_dark,
                    ratio,
                    p.selection_bg,
                    p.selection_fg
                );
            }
        }
    }
}
