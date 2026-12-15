use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use serde::{Deserialize, Serialize};

/// Exact 17 built-in studio themes in exact menu order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    System,
    Light,
    Dark,
    ZT47,
    HighContrast,
    MidnightBlue,
    AmberTerminal,
    SolarizedLight,
    Forest,
    Plum,
    Rosewood,
    Arctic,
    Coffee,
    NordicFrost,
    GruvboxWarm,
    PhosphorGreen,
    PaperSepia,
}

impl ThemeId {
    pub const ALL: [ThemeId; 17] = [
        ThemeId::System,
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::ZT47,
        ThemeId::HighContrast,
        ThemeId::MidnightBlue,
        ThemeId::AmberTerminal,
        ThemeId::SolarizedLight,
        ThemeId::Forest,
        ThemeId::Plum,
        ThemeId::Rosewood,
        ThemeId::Arctic,
        ThemeId::Coffee,
        ThemeId::NordicFrost,
        ThemeId::GruvboxWarm,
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
            ThemeId::MidnightBlue => "Midnight Blue",
            ThemeId::AmberTerminal => "Amber Terminal",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::Forest => "Forest",
            ThemeId::Plum => "Plum",
            ThemeId::Rosewood => "Rosewood",
            ThemeId::Arctic => "Arctic",
            ThemeId::Coffee => "Coffee",
            ThemeId::NordicFrost => "Nordic Frost",
            ThemeId::GruvboxWarm => "Gruvbox Warm",
            ThemeId::PhosphorGreen => "Phosphor Green",
            ThemeId::PaperSepia => "Paper Sepia",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub panel_bg: Color32,
    pub editor_bg: Color32,
    pub card_bg: Color32,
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
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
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
            // 2. Light — Clean neutral base surfaces with dark-green #165b37 selection & #cde8d8 trace highlights
            ThemeId::Light => ThemePalette {
                is_dark: false,
                panel_bg: rgb(0xf1f3f5),
                editor_bg: rgb(0xfcfdfd),
                card_bg: rgb(0xffffff),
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
                syntax_label: rgb(0x6c2878),
                syntax_comment: rgb(0x6b767e),
                syntax_auto_bp: rgb(0xb02330),
                caption_bg: 0xf1f3f5,
                caption_fg: 0x1b2226,
                caption_border: 0xb8c0c7,
            },
            // 3. Dark — Neutral charcoal surfaces with dark-green #185c37 selection & #164a2e trace highlights
            ThemeId::Dark => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x1e2226),
                editor_bg: rgb(0x14171a),
                card_bg: rgb(0x181c20),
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
                error: rgb(0xff858f),
                warning: rgb(0xfbbf24),
                syntax_mnemonic: rgb(0x4ade80),
                syntax_directive: rgb(0x34d399),
                syntax_register: rgb(0x7dd3fc),
                syntax_number: rgb(0xfbbf24),
                syntax_label: rgb(0xc4b5fd),
                syntax_comment: rgb(0x77828c),
                syntax_auto_bp: rgb(0xfb7185),
                caption_bg: 0x1e2226,
                caption_fg: 0xe8ecee,
                caption_border: 0x3a4046,
            },
            // 4. ZT47 — Deep Web-Emerald Crystal Glass (immediately after Dark)
            ThemeId::ZT47 => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x071b12),
                editor_bg: rgb(0x04110b),
                card_bg: rgb(0x0a2519),
                gutter_bg: rgb(0x061810),
                gutter_fg: rgb(0x52a882),
                fg: rgb(0xecfdf5),
                muted_fg: rgb(0x86cfa9),
                border: rgb(0x1c593b),
                accent: rgb(0x34d399),
                selection_bg: rgb(0x165b37),
                selection_fg: rgb(0xffffff),
                trace_bg: rgb(0x145334),
                trace_fg: rgb(0xecfdf5),
                changed_bg: rgb(0x12482d),
                changed_fg: rgb(0xecfdf5),
                mem_used_bg: rgb(0x0d3020),
                mem_used_fg: rgb(0xa7f3d0),
                error: rgb(0xfca5a5),
                warning: rgb(0xfcd34d),
                syntax_mnemonic: rgb(0x34d399),
                syntax_directive: rgb(0x6ee7b7),
                syntax_register: rgb(0xa7f3d0),
                syntax_number: rgb(0xfcd34d),
                syntax_label: rgb(0x5eead4),
                syntax_comment: rgb(0x4a8f6f),
                syntax_auto_bp: rgb(0xfda4af),
                caption_bg: 0x071b12,
                caption_fg: 0xecfdf5,
                caption_border: 0x1c593b,
            },
            // 5. High Contrast — Pure Pitch-Black #000000 with Neon Green #39ff7a/#00ff66
            ThemeId::HighContrast => ThemePalette {
                is_dark: true,
                panel_bg: rgb(0x000000),
                editor_bg: rgb(0x000000),
                card_bg: rgb(0x000000),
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
            // 6. Midnight Blue
            ThemeId::MidnightBlue => make_studio_palette(
                true, 0x1b2940, 0x121c2f, 0x142035, 0x1b2940, 0xa9bcd7, 0xeaf1ff, 0x58708f,
                0x9dd0ff, 0x255387, 0xffffff, 0x284d72, 0xf0f8ff, 0x253951, 0xffb2be,
            ),
            // 7. Amber Terminal
            ThemeId::AmberTerminal => make_studio_palette(
                true, 0x2c2110, 0x19160f, 0x20190f, 0x2c2110, 0xd0ad72, 0xffe1a0, 0x946d37,
                0xffd176, 0x674518, 0xfff4d6, 0x553815, 0xfff1c4, 0x352a18, 0xffb1ab,
            ),
            // 8. Solarized Light
            ThemeId::SolarizedLight => make_studio_palette(
                false, 0xeee8d5, 0xfdf6e3, 0xfdf8ea, 0xeee8d5, 0x4b666a, 0x324c56, 0x7a8a85,
                0x155775, 0x185d7b, 0xffffff, 0xd5e7df, 0x17433e, 0xebe7d5, 0xa62931,
            ),
            // 9. Forest
            ThemeId::Forest => make_studio_palette(
                true, 0x203027, 0x141f18, 0x17241c, 0x203027, 0xa5c3ae, 0xe6f2e8, 0x597966,
                0xa8dea9, 0x2d5e3f, 0xffffff, 0x3a5441, 0xedfbe7, 0x26382d, 0xffa8a8,
            ),
            // 10. Plum
            ThemeId::Plum => make_studio_palette(
                true, 0x31243d, 0x21182a, 0x291e34, 0x31243d, 0xbca6cf, 0xf4eafa, 0x805f90,
                0xe3baff, 0x5e3b7a, 0xffffff, 0x54345f, 0xffeaff, 0x382947, 0xff9eb5,
            ),
            // 11. Rosewood
            ThemeId::Rosewood => make_studio_palette(
                false, 0xf3e0dc, 0xfcf4f2, 0xf7e8e5, 0xf3e0dc, 0x7d5860, 0x4a2e37, 0x9f6972,
                0x833449, 0x833449, 0xffffff, 0xecd1cc, 0x642239, 0xf0dcd8, 0xb01e35,
            ),
            // 12. Arctic
            ThemeId::Arctic => make_studio_palette(
                false, 0xdfedf5, 0xf4f9fc, 0xeaf3f8, 0xdfedf5, 0x52718a, 0x1f3b52, 0x6d8eaa,
                0x18587d, 0x18587d, 0xffffff, 0xc4e1ee, 0x193b4f, 0xdcebf4, 0xb02330,
            ),
            // 13. Coffee
            ThemeId::Coffee => make_studio_palette(
                true, 0x342725, 0x231a18, 0x2b201e, 0x342725, 0xc4aba4, 0xf7ede4, 0x917168,
                0xf3b99d, 0x6b473d, 0xffffff, 0x633f35, 0xfff2e8, 0x3c2d2a, 0xffa3a3,
            ),
            // 14. Nordic Frost
            ThemeId::NordicFrost => make_studio_palette(
                true, 0x283040, 0x1e2430, 0x212836, 0x283040, 0xa5b4cb, 0xeceff4, 0x596b88,
                0x88c0d0, 0x3b5b8c, 0xffffff, 0x334d66, 0xeff8ff, 0x2f3b4f, 0xff9ea8,
            ),
            // 15. Gruvbox Warm
            ThemeId::GruvboxWarm => make_studio_palette(
                true, 0x282828, 0x1d2021, 0x212324, 0x282828, 0xbdae93, 0xebdbb2, 0x665c54,
                0xfabd2f, 0x665c54, 0xfff8e3, 0x504945, 0xfbf1c7, 0x32302f, 0xfb4934,
            ),
            // 16. Phosphor Green
            ThemeId::PhosphorGreen => make_studio_palette(
                true, 0x132419, 0x0b160f, 0x102016, 0x132419, 0x5fa876, 0x9ef7b2, 0x3a754d,
                0x6dff9e, 0x1e5c35, 0xeaffef, 0x204a30, 0xe4ffea, 0x163320, 0xff8585,
            ),
            // 17. Paper Sepia
            ThemeId::PaperSepia => make_studio_palette(
                false, 0xefe7d6, 0xf8f2e4, 0xf2ead9, 0xefe7d6, 0x6e5f4d, 0x2c241b, 0x9c896d,
                0x8a3b12, 0x795548, 0xffffff, 0xe8d6b9, 0x23190f, 0xe9dfc9, 0xa62323,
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
    let accent = rgb(accent_hex);
    ThemePalette {
        is_dark,
        panel_bg: panel,
        editor_bg: rgb(editor_hex),
        card_bg: rgb(card_hex),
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
        syntax_register: if is_dark {
            blend(fg, rgb(0x7dd3fc), 0.55)
        } else {
            blend(fg, rgb(0x0b5394), 0.65)
        },
        syntax_number: if is_dark {
            blend(fg, rgb(0xfbbf24), 0.65)
        } else {
            blend(fg, rgb(0x9c4221), 0.70)
        },
        syntax_label: if is_dark {
            blend(accent, rgb(0xc4b5fd), 0.45)
        } else {
            blend(accent, rgb(0x6b21a8), 0.55)
        },
        syntax_comment: rgb(gutter_fg_hex),
        syntax_auto_bp: rgb(err_hex),
        caption_bg: panel_hex,
        caption_fg: fg_hex,
        caption_border: border_hex,
    }
}

pub fn apply_palette_to_egui(ctx: &egui::Context, p: &ThemePalette) {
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

    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);

    v.widgets.noninteractive.bg_fill = p.card_bg;
    v.widgets.noninteractive.weak_bg_fill = p.panel_bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    let inactive_fill = blend(p.card_bg, p.panel_bg, 0.25);
    v.widgets.inactive.bg_fill = inactive_fill;
    v.widgets.inactive.weak_bg_fill = inactive_fill;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.inactive.corner_radius = CornerRadius::same(5);

    let hover_fill = blend(p.card_bg, p.accent, 0.16);
    v.widgets.hovered.bg_fill = hover_fill;
    v.widgets.hovered.weak_bg_fill = hover_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.fg);
    v.widgets.hovered.corner_radius = CornerRadius::same(5);

    v.widgets.active.bg_fill = p.selection_bg;
    v.widgets.active.weak_bg_fill = p.selection_bg;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.2_f32, p.selection_fg);
    v.widgets.active.corner_radius = CornerRadius::same(5);

    v.widgets.open.bg_fill = hover_fill;
    v.widgets.open.weak_bg_fill = hover_fill;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.fg);
    v.widgets.open.corner_radius = CornerRadius::same(5);

    ctx.set_visuals(v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_exact_17_themes_order_and_contrast_palettes() {
        assert_eq!(ThemeId::ALL.len(), 17);
        assert_eq!(ThemeId::ALL[0], ThemeId::System);
        assert_eq!(ThemeId::ALL[1], ThemeId::Light);
        assert_eq!(ThemeId::ALL[2], ThemeId::Dark);
        assert_eq!(ThemeId::ALL[3], ThemeId::ZT47);
        assert_eq!(ThemeId::ALL[4], ThemeId::HighContrast);
        assert_eq!(ThemeId::ALL[16], ThemeId::PaperSepia);

        // Light must be neutral light base with dark-green #165b37 selection
        let light = ThemeId::Light.palette(false);
        assert!(!light.is_dark);
        assert_eq!(light.editor_bg, Color32::from_rgb(0xfc, 0xfd, 0xfd));
        assert_eq!(light.selection_bg, Color32::from_rgb(0x16, 0x5b, 0x37));

        // ZT47 must have deep web-emerald crystal palette
        let zt47 = ThemeId::ZT47.palette(true);
        assert!(zt47.is_dark);
        assert_eq!(zt47.editor_bg, Color32::from_rgb(0x04, 0x11, 0x0b));
        assert_eq!(zt47.panel_bg, Color32::from_rgb(0x07, 0x1b, 0x12));
        assert_eq!(zt47.accent, Color32::from_rgb(0x34, 0xd3, 0x99));

        // High Contrast must be pure pitch-black #000000 with neon green #39ff7a / #00ff66
        let hc = ThemeId::HighContrast.palette(true);
        assert!(hc.is_dark);
        assert_eq!(hc.panel_bg, Color32::BLACK);
        assert_eq!(hc.editor_bg, Color32::BLACK);
        assert_eq!(hc.card_bg, Color32::BLACK);
        assert_eq!(hc.fg, Color32::from_rgb(0x39, 0xff, 0x7a));
        assert_eq!(hc.accent, Color32::from_rgb(0x00, 0xff, 0x66));
        assert_eq!(hc.selection_fg, Color32::BLACK);
    }
}
