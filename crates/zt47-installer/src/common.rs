#![allow(dead_code)]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, Vec2, Visuals,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::{Path, PathBuf};

pub const INSTALLER_APP_ID: &str = "ZT47.Installer.PureRust.v15";
pub const UNINSTALLER_APP_ID: &str = "ZT47.Uninstaller.PureRust.v15";
pub const APP_VERSION: &str = "1.5.0";

pub static ICON_PNG_BYTES: &[u8] = include_bytes!("../../../pixmaps/gnusim8085.png");
pub static ICON_ICO_BYTES: &[u8] = include_bytes!("../../../pixmaps/gnusim8085.ico");

// Signature Dark-Emerald Glassy Wizard Colors (1:1 match with installer/Setup.cs & Uninstaller.cs)
pub const BG_DEEP: Color32 = Color32::from_rgb(0x05, 0x12, 0x0c);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x08, 0x1d, 0x13);
pub const BG_CARD: Color32 = Color32::from_rgb(0x0b, 0x24, 0x18);
pub const BG_CARD_ELEVATED: Color32 = Color32::from_rgb(0x0f, 0x2f, 0x1f);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x03, 0x0b, 0x07);
pub const BORDER_GLASS: Color32 = Color32::from_rgb(0x23, 0x5c, 0x40);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgba_premultiplied(38, 62, 50, 145);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
pub const ACCENT_EMERALD_BRIGHT: Color32 = Color32::from_rgb(0x6e, 0xe7, 0xb7);
pub const ACCENT_MINT_LIGHT: Color32 = Color32::from_rgb(0xa7, 0xf3, 0xd0);
pub const ACCENT_PRIMARY_FILL: Color32 = Color32::from_rgb(0x10, 0xb9, 0x81);
pub const ACCENT_PRIMARY_HOVER: Color32 = Color32::from_rgb(0x15, 0xc9, 0x8d);
pub const ACCENT_BTN: Color32 = Color32::from_rgb(0x0e, 0x94, 0x63);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf4, 0xff, 0xf9);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xb6, 0xe3, 0xcd);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x7c, 0xb5, 0x9a);
pub const TEXT_WARN: Color32 = Color32::from_rgb(0xfc, 0xd3, 0x4d);
pub const TEXT_ERR: Color32 = Color32::from_rgb(0xfc, 0xa5, 0xa5);

pub fn apply_emerald_wizard_theme(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG_DEEP;
    v.window_fill = BG_CARD;
    v.extreme_bg_color = BG_INPUT;
    v.faint_bg_color = BG_CARD;
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = ACCENT_BTN;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.window_stroke = Stroke::new(1.0_f32, BORDER_GLASS);
    v.window_corner_radius = CornerRadius::same(12);

    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_GLASS);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = BG_INPUT;
    v.widgets.inactive.weak_bg_fill = BG_CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_GLASS);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x11, 0x3b, 0x28);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x11, 0x3b, 0x28);
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, ACCENT_EMERALD);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = ACCENT_BTN;
    v.widgets.active.weak_bg_fill = ACCENT_BTN;
    v.widgets.active.bg_stroke = Stroke::new(1.3_f32, ACCENT_EMERALD_BRIGHT);
    v.widgets.active.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    let mut style = (*ctx.style()).clone();
    style.spacing.scroll.bar_width = 7.0;
    style.visuals = v;
    ctx.set_style(style);

    // Load crisp native OS proportional & monospace fonts (with built-in fallback for Unicode symbols)
    let mut fonts = egui::FontDefinitions::default();
    for path in [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "zt47_wiz_prop".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "zt47_wiz_prop".to_owned());
            }
            break;
        }
    }
    for path in [
        "C:\\Windows\\Fonts\\consola.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "zt47_wiz_mono".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "zt47_wiz_mono".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

/// Paint the translucent dark-emerald glass canvas, soft drifting aurora glow orbs,
/// and outer 1px specular glass border matching `Setup.cs` & `Uninstaller.cs`.
pub fn paint_aurora_glass_backdrop(ctx: &egui::Context, screen_rect: Rect, uninstaller_layout: bool) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(screen_rect, CornerRadius::same(12), BG_DEEP);

    let t = ctx.input(|i| i.time) as f32;
    let drift_x = (t * 0.55).sin() * 14.0;
    let drift_y = (t * 0.42).cos() * 11.0;

    // 1. Top-left luminous emerald aurora orb
    let c1 = Pos2::new(
        screen_rect.left() + 70.0 + drift_x,
        screen_rect.top() + 65.0 + drift_y,
    );
    paint_soft_radial_orb(&painter, c1, if uninstaller_layout { 170.0 } else { 245.0 }, (52, 211, 153), 26);

    // 2. Center-right teal-mint glass glow
    if !uninstaller_layout {
        let c2 = Pos2::new(
            screen_rect.right() - 150.0,
            screen_rect.top() + 210.0 - drift_y * 0.8,
        );
        paint_soft_radial_orb(&painter, c2, 215.0, (45, 212, 191), 18);

        // 3. Bottom-left warm 8085 gold pin-accent glow
        let c3 = Pos2::new(screen_rect.left() + 195.0, screen_rect.bottom() - 65.0);
        paint_soft_radial_orb(&painter, c3, 165.0, (251, 191, 36), 13);
    } else {
        let c2 = Pos2::new(screen_rect.right() - 70.0, screen_rect.bottom() - 55.0);
        paint_soft_radial_orb(&painter, c2, 135.0, (245, 158, 11), 15);
    }

    // Outer 1px specular glass rim
    painter.rect_stroke(
        screen_rect.shrink(0.5),
        CornerRadius::same(12),
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(135, 240, 195, 92),
        ),
        StrokeKind::Inside,
    );
}

fn paint_soft_radial_orb(
    painter: &egui::Painter,
    center: Pos2,
    max_radius: f32,
    rgb: (u8, u8, u8),
    peak_alpha: u8,
) {
    const STEPS: usize = 9;
    for i in 0..STEPS {
        let frac = 1.0 - (i as f32 / STEPS as f32);
        let r = max_radius * frac;
        let alpha = ((peak_alpha as f32) * (1.0 - frac * 0.78) / (STEPS as f32 * 0.45))
            .clamp(1.0, 40.0) as u8;
        painter.circle_filled(
            center,
            r,
            Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha),
        );
    }
}

/// Custom 44px frameless draggable glass titlebar with glowing emerald pulse dot,
/// optional `v1.5.0 • x64` badge, working `—` Minimize button, and crimson-hover `✕` Close button.
/// Returns `true` when the user clicks `✕`.
pub fn draw_glass_titlebar(
    ui: &mut Ui,
    ctx: &egui::Context,
    title: &str,
    version_badge: Option<&str>,
) -> bool {
    let mut close_clicked = false;
    let bar_h = 44.0;
    let full_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, bar_h), Sense::hover());

    let controls_w = 92.0;
    let drag_rect = Rect::from_min_max(
        bar_rect.min,
        Pos2::new((bar_rect.max.x - controls_w).max(bar_rect.min.x + 40.0), bar_rect.max.y),
    );
    let drag_resp = ui.interact(
        drag_rect,
        ui.id().with("zt47_glass_titlebar_drag"),
        Sense::click_and_drag(),
    );
    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    let p = ui.painter();
    let cy = bar_rect.center().y;

    // Glowing emerald dot
    let dot_center = Pos2::new(bar_rect.left() + 22.0, cy);
    p.circle_filled(
        dot_center,
        7.5,
        Color32::from_rgba_unmultiplied(52, 211, 153, 45),
    );
    p.circle_filled(dot_center, 4.0, ACCENT_EMERALD);

    // Title text
    let title_galley = p.layout_no_wrap(
        title.to_string(),
        FontId::new(13.0, FontFamily::Proportional),
        TEXT_PRIMARY,
    );
    let title_pos = Pos2::new(dot_center.x + 13.0, cy - title_galley.size().y * 0.5);
    let title_end_x = title_pos.x + title_galley.size().x;
    p.galley(title_pos, title_galley, TEXT_PRIMARY);

    // Optional rounded version badge (`v1.5.0 • x64`)
    if let Some(ver_txt) = version_badge {
        let badge_galley = p.layout_no_wrap(
            ver_txt.to_string(),
            FontId::new(10.8, FontFamily::Monospace),
            ACCENT_MINT_LIGHT,
        );
        let bw = badge_galley.size().x + 14.0;
        let bh = 19.0;
        let badge_rect = Rect::from_min_size(
            Pos2::new(title_end_x + 10.0, cy - bh * 0.5),
            Vec2::new(bw, bh),
        );
        p.rect_filled(
            badge_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(52, 211, 153, 28),
        );
        p.rect_stroke(
            badge_rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(52, 211, 153, 85)),
            StrokeKind::Inside,
        );
        p.galley(
            Pos2::new(
                badge_rect.center().x - badge_galley.size().x * 0.5,
                badge_rect.center().y - badge_galley.size().y * 0.5,
            ),
            badge_galley,
            ACCENT_MINT_LIGHT,
        );
    }

    // Right window control buttons: `—` (Minimize) and `✕` (Close)
    let btn_w = 34.0;
    let btn_h = 28.0;
    let close_rect = Rect::from_min_size(
        Pos2::new(bar_rect.right() - 12.0 - btn_w, cy - btn_h * 0.5),
        Vec2::new(btn_w, btn_h),
    );
    let min_rect = Rect::from_min_size(
        Pos2::new(close_rect.left() - 6.0 - btn_w, cy - btn_h * 0.5),
        Vec2::new(btn_w, btn_h),
    );

    if draw_window_chrome_btn(ui, min_rect, "zt47_win_min", "\u{2014}", false) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
    if draw_window_chrome_btn(ui, close_rect, "zt47_win_close", "\u{2715}", true) {
        close_clicked = true;
    }

    close_clicked
}

fn draw_window_chrome_btn(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    glyph: &str,
    is_close: bool,
) -> bool {
    let resp = ui.interact(rect, ui.id().with(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.is_pointer_button_down_on() {
        if is_close {
            Color32::from_rgba_unmultiplied(185, 28, 28, 245)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 72)
        }
    } else if resp.hovered() {
        if is_close {
            Color32::from_rgba_unmultiplied(220, 38, 38, 225)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 48)
        }
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    };
    let border = if resp.hovered() && is_close {
        Color32::from_rgba_unmultiplied(252, 165, 165, 175)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(12.0, FontFamily::Proportional),
        if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(245, 255, 250, 225)
        },
    );

    resp.clicked()
}

/// Frosted dark-emerald surface card matching `CreateGlassSurfaceCard` in `Setup.cs`.
pub fn frosted_surface_frame(pad_x: i8, pad_y: i8, radius: u8) -> egui::Frame {
    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(14, 42, 29, 178))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(135, 238, 192, 76),
        ))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::symmetric(pad_x, pad_y))
}

/// Reusable animated Glass Toggle Card (`GlassToggleCard` in `Setup.cs`) with
/// title + subtitle on the left and a `40×22` pill switch + sliding `16×16` white knob on the right.
pub fn glass_toggle_card(
    ui: &mut Ui,
    id_salt: &str,
    checked: &mut bool,
    title: &str,
    subtitle: &str,
    compact: bool,
) -> bool {
    let h = if subtitle.is_empty() {
        42.0
    } else if compact {
        54.0
    } else {
        58.0
    };
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut toggled = false;
    if resp.clicked() {
        *checked = !*checked;
        toggled = true;
    }

    let anim_t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(id_salt), *checked, 0.14);

    let bg = if *checked {
        if resp.hovered() {
            Color32::from_rgba_unmultiplied(18, 92, 62, 168)
        } else {
            Color32::from_rgba_unmultiplied(16, 78, 52, 148)
        }
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 26)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 15)
    };

    let border = if *checked {
        Color32::from_rgba_unmultiplied(52, 211, 153, 150)
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 72)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let pad_x = if compact { 13.0 } else { 15.0 };
    let track_w = 40.0;
    let track_h = 22.0;
    let track_rect = Rect::from_min_size(
        Pos2::new(rect.right() - pad_x - track_w, rect.center().y - track_h * 0.5),
        Vec2::new(track_w, track_h),
    );

    // Switch pill track
    let track_fill = if *checked {
        ACCENT_PRIMARY_FILL
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    };
    let track_border = if *checked {
        Color32::from_rgba_unmultiplied(167, 243, 208, 170)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 58)
    };
    p.rect_filled(track_rect, CornerRadius::same(11), track_fill);
    p.rect_stroke(
        track_rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, track_border),
        StrokeKind::Inside,
    );

    // Sliding white circular knob (16x16)
    let knob_x = track_rect.left() + 11.0 + 18.0 * anim_t;
    let knob_center = Pos2::new(knob_x, track_rect.center().y);
    p.circle_filled(
        Pos2::new(knob_center.x, knob_center.y + 1.0),
        8.2,
        Color32::from_rgba_unmultiplied(0, 0, 0, 75),
    );
    p.circle_filled(knob_center, 8.0, Color32::WHITE);

    // Left title & subtitle clipped neatly before switch track
    let text_max_w = (track_rect.left() - rect.left() - pad_x - 10.0).max(40.0);
    let text_clip = Rect::from_min_size(
        Pos2::new(rect.left() + pad_x, rect.top() + 4.0),
        Vec2::new(text_max_w, rect.height() - 8.0),
    );
    let tp = p.with_clip_rect(text_clip);
    let title_font = FontId::new(if compact { 12.5 } else { 13.0 }, FontFamily::Proportional);
    if subtitle.is_empty() {
        tp.text(
            Pos2::new(rect.left() + pad_x, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            title_font,
            Color32::WHITE,
        );
    } else {
        tp.text(
            Pos2::new(rect.left() + pad_x, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            title,
            title_font,
            Color32::WHITE,
        );
        tp.text(
            Pos2::new(rect.left() + pad_x, rect.center().y + 9.5),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::new(11.0, FontFamily::Proportional),
            TEXT_MUTED,
        );
    }

    toggled
}

/// Clickable Scope selector card (`Current User` / `All Users`) matching `BuildScopeOptionCard` in `Setup.cs`.
pub fn glass_scope_card(
    ui: &mut Ui,
    id_salt: &str,
    active: bool,
    title: &str,
    subtitle: &str,
    width: f32,
) -> bool {
    let h = 58.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let _ = id_salt;

    let bg = if active {
        Color32::from_rgba_unmultiplied(16, 108, 72, 165)
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 26)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 15)
    };
    let stroke = if active {
        Stroke::new(1.5_f32, ACCENT_EMERALD)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 78))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42))
    };

    let p = ui.painter();
    if active {
        p.rect_filled(
            rect.expand(1.5),
            CornerRadius::same(13),
            Color32::from_rgba_unmultiplied(52, 211, 153, 28),
        );
    }
    p.rect_filled(rect, CornerRadius::same(12), bg);
    p.rect_stroke(rect, CornerRadius::same(12), stroke, StrokeKind::Inside);

    let tp = p.with_clip_rect(rect.shrink(6.0));
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.center().y - 8.5),
        Align2::LEFT_CENTER,
        title,
        FontId::new(13.2, FontFamily::Proportional),
        Color32::WHITE,
    );
    tp.text(
        Pos2::new(rect.left() + 14.0, rect.center().y + 9.5),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::new(11.0, FontFamily::Proportional),
        if active { ACCENT_MINT_LIGHT } else { TEXT_MUTED },
    );

    resp.clicked()
}

/// Rounded glass action pill button (`CreateActionPill` in `Setup.cs` / `CreateGlassButton` in `Uninstaller.cs`).
pub fn glass_action_pill(
    ui: &mut Ui,
    id_salt: &str,
    text: &str,
    primary: bool,
    enabled: bool,
) -> bool {
    let font = FontId::new(13.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let w = (galley.size().x + 44.0).max(if primary { 132.0 } else { 98.0 });
    let h = 38.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
    let _ = id_salt;

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let alpha_mul = if enabled { 1.0_f32 } else { 0.42_f32 };
    let scale_a = |c: Color32| -> Color32 {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        Color32::from_rgba_unmultiplied(r, g, b, ((a as f32) * alpha_mul) as u8)
    };

    let (fill, border) = if primary {
        let base = if enabled && resp.is_pointer_button_down_on() {
            Color32::from_rgb(0x0b, 0x84, 0x58)
        } else if enabled && resp.hovered() {
            ACCENT_PRIMARY_HOVER
        } else {
            ACCENT_PRIMARY_FILL
        };
        (
            scale_a(base),
            scale_a(Color32::from_rgba_unmultiplied(167, 243, 208, 195)),
        )
    } else {
        let base = if enabled && resp.is_pointer_button_down_on() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 48)
        } else if enabled && resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 34)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        };
        (
            scale_a(base),
            scale_a(Color32::from_rgba_unmultiplied(255, 255, 255, 58)),
        )
    };

    let p = ui.painter();
    if primary && enabled {
        p.rect_filled(
            rect.expand(2.0),
            CornerRadius::same(13),
            Color32::from_rgba_unmultiplied(16, 185, 129, 44),
        );
    }
    p.rect_filled(rect, CornerRadius::same(11), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        scale_a(Color32::WHITE),
    );

    enabled && resp.clicked()
}

/// Liquid-emerald rounded progress bar with an animated gliding white shimmer streak.
pub fn paint_liquid_emerald_progress(
    ui: &mut Ui,
    ctx: &egui::Context,
    height: f32,
    progress: f32,
    animate_shimmer: bool,
) {
    let w = ui.available_width().max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let radius = CornerRadius::same((height * 0.5) as u8);
    let p = ui.painter();

    p.rect_filled(
        rect,
        radius,
        Color32::from_rgba_unmultiplied(255, 255, 255, 28),
    );
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
        StrokeKind::Inside,
    );

    let clamped = progress.clamp(0.0, 1.0);
    if clamped > 0.005 {
        let fill_w = (rect.width() * clamped).max(height);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w.min(rect.width()), height));
        p.rect_filled(fill_rect, radius, ACCENT_PRIMARY_FILL);

        // Bright emerald leading highlight
        let hi_w = (fill_rect.width() * 0.45).max(8.0);
        let hi_rect = Rect::from_min_max(
            Pos2::new(fill_rect.right() - hi_w, fill_rect.top()),
            fill_rect.max,
        );
        let fp = p.with_clip_rect(fill_rect);
        fp.rect_filled(
            hi_rect,
            radius,
            Color32::from_rgba_unmultiplied(110, 231, 183, 95),
        );

        if animate_shimmer {
            let t = (ctx.input(|i| i.time) as f32 * 0.68).fract();
            let shim_w = 96.0_f32;
            let x = rect.left() - shim_w + (rect.width() + shim_w * 2.0) * t;
            let shim_rect = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(shim_w, height));
            fp.rect_filled(
                shim_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(255, 255, 255, 72),
            );
            ctx.request_repaint();
        }
    }
}

pub fn decode_logo_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG_BYTES));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for c in bytes.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let (width, height, rgba) = decode_logo_rgba()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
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
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn default_install_dir(all_users: bool) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if all_users {
            if let Ok(pf) = std::env::var("ProgramFiles") {
                return PathBuf::from(pf).join("ZT47-8085-Sim");
            }
            return PathBuf::from("C:\\Program Files\\ZT47-8085-Sim");
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Programs").join("ZT47-8085-Sim");
        }
        return PathBuf::from("C:\\ZT47-8085-Sim");
    }
    #[cfg(target_os = "macos")]
    {
        if all_users {
            return PathBuf::from("/Applications/ZT47-8085-Sim.app");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Applications")
                .join("ZT47-8085-Sim.app");
        }
        return PathBuf::from("/Applications/ZT47-8085-Sim.app");
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if all_users {
            return PathBuf::from("/opt/zt47-8085-sim");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local");
        }
        PathBuf::from("/tmp/zt47-8085-sim")
    }
}

/// Detect whether ZT47-8085-Sim is already installed on this machine, returning `(install_dir, all_users)`.
pub fn detect_existing_install() -> Option<(PathBuf, bool)> {
    for all_users in [false, true] {
        let candidate = default_install_dir(all_users);
        if candidate.join("install-manifest.json").is_file()
            || candidate.join("install-manifest.ini").is_file()
            || candidate.join("bin").join("ZT47-Simulator.exe").is_file()
            || candidate.join("bin").join("ZT47-Simulator").is_file()
        {
            return Some((candidate, all_users));
        }
    }
    None
}

/// Query `(free_bytes, total_bytes, volume_label)` for `target_path` by walking up to the nearest existing ancestor.
pub fn query_disk_space_full(target_path: &Path) -> Option<(u64, u64, String)> {
    let trimmed = target_path.to_string_lossy().trim().trim_matches('"').to_string();
    if trimmed.is_empty() {
        return None;
    }
    let mut probe = PathBuf::from(&trimmed);
    while !probe.exists() {
        if let Some(parent) = probe.parent() {
            if parent == probe || parent.as_os_str().is_empty() {
                break;
            }
            probe = parent.to_path_buf();
        } else {
            break;
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut s = probe.to_string_lossy().to_string();
        if s.len() == 2 && s.ends_with(':') {
            s.push('\\');
        }
        let vol = trimmed
            .get(0..2)
            .filter(|p| p.ends_with(':'))
            .map(|p| p.to_ascii_uppercase())
            .unwrap_or_default();
        let (avail, total) = win32::disk_space_bytes(&s)?;
        return Some((avail, total, vol));
    }
    #[cfg(unix)]
    {
        let (avail, total) = unix_fs::disk_space_bytes(&probe)?;
        return Some((avail, total, "/".to_string()));
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = probe;
        None
    }
}

/// Accurately detect available free disk bytes for `target_path`.
pub fn query_available_disk_space(target_path: &Path) -> Option<u64> {
    query_disk_space_full(target_path).map(|(free, _, _)| free)
}

pub fn init_process_app_id(app_id: &str) {
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("SHIM_MCCOMPAT").is_none() {
            std::env::set_var("SHIM_MCCOMPAT", "0x800000000");
        }
        win32::set_process_app_id(app_id);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = app_id;
}

pub fn sync_wizard_window_chrome(frame: &eframe::Frame, bound_once: &mut bool, app_id: &str) {
    if *bound_once {
        return;
    }
    let Ok(wh) = frame.window_handle() else {
        return;
    };
    #[cfg(target_os = "windows")]
    if let RawWindowHandle::Win32(h) = wh.as_raw() {
        let hwnd = h.hwnd.get() as usize;
        win32::bind_wizard_hwnd(hwnd, app_id);
        *bound_once = true;
        return;
    }
    let _ = (wh, app_id);
    *bound_once = true;
}

pub fn is_elevated_admin() -> bool {
    #[cfg(target_os = "windows")]
    {
        return win32::is_user_an_admin();
    }
    #[cfg(unix)]
    {
        return unix_fs::geteuid_is_root();
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
pub fn relaunch_elevated_windows(extra_args: &[String]) -> bool {
    win32::shell_execute_runas(extra_args)
}

#[cfg(target_os = "windows")]
pub mod win32 {
    use std::ffi::c_void;
    use std::path::Path;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        r1: u16,
        r2: u16,
        r3: u16,
        val_ptr: *const u16,
        pad: usize,
    }

    #[repr(C)]
    struct IPropertyStoreVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut IPropertyStore) -> u32,
        get_count: usize,
        get_at: usize,
        get_value: usize,
        set_value: unsafe extern "system" fn(
            *mut IPropertyStore,
            *const PropertyKey,
            *const PropVariant,
        ) -> i32,
        commit: unsafe extern "system" fn(*mut IPropertyStore) -> i32,
    }

    #[repr(C)]
    struct IPropertyStore {
        vtbl: *const IPropertyStoreVtbl,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
        fn SHGetPropertyStoreForWindow(
            hwnd: *mut c_void,
            riid: *const Guid,
            ppv: *mut *mut IPropertyStore,
        ) -> i32;
        fn IsUserAnAdmin() -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
        fn SHChangeNotify(
            w_event_id: i32,
            u_flags: u32,
            dw_item1: *const c_void,
            dw_item2: *const c_void,
        );
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
        fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn LoadImageW(
            hinst: *mut c_void,
            name: *const u16,
            type_: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> *mut c_void;
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn SetClassLongPtrW(hwnd: *mut c_void, index: i32, new_long: isize) -> usize;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_process_app_id(app_id: &str) {
        let w = to_wide(app_id);
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(w.as_ptr());
        }
    }

    pub fn is_user_an_admin() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn disk_space_bytes(dir_path: &str) -> Option<(u64, u64)> {
        if !Path::new(dir_path).exists() {
            return None;
        }
        let w = to_wide(dir_path);
        let mut avail: u64 = 0;
        let mut total: u64 = 0;
        let mut free_all: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free_all)
        };
        if ok != 0 && total > 0 {
            Some((avail, total))
        } else {
            None
        }
    }

    pub fn bind_wizard_hwnd(hwnd_val: usize, app_id: &str) {
        let hwnd = hwnd_val as *mut c_void;
        let dark: i32 = 1;
        let round: i32 = 2; // DWMWCP_ROUND (Windows 11 native rounded corners)
        let caption_ref: u32 = 0x000c_1205;
        let text_ref: u32 = 0x00f9_fff4;
        let border_ref: u32 = 0x0040_5c23;
        let sz = std::mem::size_of::<u32>() as u32;

        unsafe {
            if DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), sz) != 0 {
                let _ = DwmSetWindowAttribute(hwnd, 19, (&dark as *const i32).cast(), sz);
            }
            // DWMWA_WINDOW_CORNER_PREFERENCE = 33 -> DWMWCP_ROUND = 2
            let _ = DwmSetWindowAttribute(hwnd, 33, (&round as *const i32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 34, (&border_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 35, (&caption_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 36, (&text_ref as *const u32).cast(), sz);

            // Write fresh green-chip .ico to %TEMP% and bind Windows 11 RelaunchIconResource
            let temp_ico = std::env::temp_dir().join("zt47-pure-rust-wizard-v15.ico");
            let _ = std::fs::write(&temp_ico, super::ICON_ICO_BYTES);

            let iid_prop_store = Guid {
                data1: 0x886D_8EEB,
                data2: 0x8CF2,
                data3: 0x4446,
                data4: [0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99],
            };
            let fmt_app_user_model = Guid {
                data1: 0x9F4C_2855,
                data2: 0x9F79,
                data3: 0x4B39,
                data4: [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3],
            };

            let mut store: *mut IPropertyStore = std::ptr::null_mut();
            if SHGetPropertyStoreForWindow(hwnd, &iid_prop_store, &mut store) >= 0
                && !store.is_null()
            {
                let vtbl = &*(*store).vtbl;
                let w_app_id = to_wide(app_id);
                let pv_id = PropVariant {
                    vt: 31, // VT_LPWSTR
                    r1: 0,
                    r2: 0,
                    r3: 0,
                    val_ptr: w_app_id.as_ptr(),
                    pad: 0,
                };
                let pk_id = PropertyKey {
                    fmtid: fmt_app_user_model,
                    pid: 5, // PKEY_AppUserModel_ID
                };
                let _ = (vtbl.set_value)(store, &pk_id, &pv_id);

                if temp_ico.is_file() {
                    let ico_ref = format!("{},0", temp_ico.display());
                    let w_ico = to_wide(&ico_ref);
                    let pv_ico = PropVariant {
                        vt: 31,
                        r1: 0,
                        r2: 0,
                        r3: 0,
                        val_ptr: w_ico.as_ptr(),
                        pad: 0,
                    };
                    let pk_ico = PropertyKey {
                        fmtid: fmt_app_user_model,
                        pid: 3, // PKEY_AppUserModel_RelaunchIconResource
                    };
                    let _ = (vtbl.set_value)(store, &pk_ico, &pv_ico);
                }
                let _ = (vtbl.commit)(store);
                let _ = (vtbl.release)(store);
            }

            let hmod = GetModuleHandleW(std::ptr::null());
            let res_id_1 = 1usize as *const u16;
            let mut big = LoadImageW(hmod, res_id_1, 1, 64, 64, 0x8000);
            let mut small = LoadImageW(hmod, res_id_1, 1, 24, 24, 0x8000);
            if (big.is_null() || small.is_null()) && temp_ico.is_file() {
                let w_path = to_wide(&temp_ico.to_string_lossy());
                if big.is_null() {
                    big = LoadImageW(std::ptr::null_mut(), w_path.as_ptr(), 1, 64, 64, 0x0010);
                }
                if small.is_null() {
                    small = LoadImageW(std::ptr::null_mut(), w_path.as_ptr(), 1, 24, 24, 0x0010);
                }
            }
            if !small.is_null() {
                let _ = SendMessageW(hwnd, 0x0080, 0, small as isize);
                let _ = SetClassLongPtrW(hwnd, -34, small as isize);
            }
            if !big.is_null() {
                let _ = SendMessageW(hwnd, 0x0080, 1, big as isize);
                let _ = SetClassLongPtrW(hwnd, -14, big as isize);
            }
        }
    }

    pub fn shell_execute_runas(args: &[String]) -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let joined = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{}\"", a)
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let op = to_wide("runas");
        let file = to_wide(&exe.to_string_lossy());
        let params = to_wide(&joined);
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                1,
            )
        };
        rc > 32
    }

    pub fn notify_shell_icon_refresh() {
        unsafe {
            SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null());
        }
        let _ = std::process::Command::new("ie4uinit.exe")
            .arg("-ClearIconCache")
            .spawn();
    }
}

#[cfg(unix)]
mod unix_fs {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    #[repr(C)]
    struct Statvfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        _pad: [u64; 16],
    }

    extern "C" {
        fn statvfs(path: *const std::ffi::c_char, buf: *mut Statvfs) -> i32;
        fn geteuid() -> u32;
    }

    pub fn disk_space_bytes(path: &Path) -> Option<(u64, u64)> {
        let cpath = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut st = Statvfs {
            f_bsize: 0,
            f_frsize: 0,
            f_blocks: 0,
            f_bfree: 0,
            f_bavail: 0,
            _pad: [0; 16],
        };
        let rc = unsafe { statvfs(cpath.as_ptr(), &mut st) };
        if rc == 0 {
            let block_sz = if st.f_frsize > 0 {
                st.f_frsize
            } else {
                st.f_bsize
            };
            let avail = st.f_bavail.saturating_mul(block_sz);
            let total = st.f_blocks.saturating_mul(block_sz);
            Some((avail, total.max(avail)))
        } else {
            None
        }
    }

    pub fn geteuid_is_root() -> bool {
        unsafe { geteuid() == 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_disk_space_detection_and_logo_decoding() {
        let (w, h, rgba) = decode_logo_rgba().expect("Green chip logo PNG must decode");
        assert!(w >= 64 && h >= 64);
        assert_eq!(rgba.len(), (w * h * 4) as usize);

        let candidate = default_install_dir(false)
            .join("non_existent_subdir_1")
            .join("non_existent_subdir_2");
        let (free, total, _vol) = query_disk_space_full(&candidate)
            .expect("Disk free & total space must resolve via nearest existing ancestor");
        assert!(free > 10_000_000, "Detected free bytes: {}", free);
        assert!(total >= free, "Total bytes {} must be >= free {}", total, free);
        assert!(format_bytes(1024 * 1024 * 15).contains("MB"));
    }
}
