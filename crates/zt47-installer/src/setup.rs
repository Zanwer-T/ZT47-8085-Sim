#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod common;

use crate::common::{
    apply_emerald_wizard_theme, decode_logo_rgba, default_install_dir, detect_existing_install,
    draw_glass_titlebar, format_bytes, frosted_surface_frame, glass_action_pill, glass_scope_card,
    glass_toggle_card, init_process_app_id, is_elevated_admin, load_window_icon,
    paint_aurora_glass_backdrop, paint_liquid_emerald_progress, query_disk_space_full,
    sync_wizard_window_chrome, ACCENT_EMERALD, ACCENT_EMERALD_BRIGHT, ACCENT_MINT_LIGHT,
    ACCENT_PRIMARY_FILL, APP_VERSION, ICON_ICO_BYTES, INSTALLER_APP_ID, TEXT_ERR,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_WARN,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, UiBuilder, Vec2,
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

static PAYLOAD_TAR_GZ: &[u8] = include_bytes!(env!("ZT47_RESOLVED_PAYLOAD"));
static LICENSE_TEXT: &str = include_str!("../../../COPYING");

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct InstallManifest {
    pub install_dir: String,
    pub all_users: bool,
    pub desktop_shortcut: Option<String>,
    pub start_menu_dir: Option<String>,
    pub assoc_asm: bool,
    pub added_path_entry: Option<String>,
}

#[derive(Clone, Debug)]
struct InstallOptions {
    pub install_dir: PathBuf,
    pub all_users: bool,
    pub create_desktop_shortcut: bool,
    pub create_start_menu_shortcut: bool,
    pub associate_asm: bool,
    pub add_to_path: bool,
    pub force_close_running: bool,
    pub existing_detected: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        if let Some((existing_dir, all_users)) = detect_existing_install() {
            Self {
                install_dir: existing_dir,
                all_users,
                create_desktop_shortcut: true,
                create_start_menu_shortcut: true,
                associate_asm: false,
                add_to_path: false,
                force_close_running: true,
                existing_detected: true,
            }
        } else {
            Self {
                install_dir: default_install_dir(false),
                all_users: false,
                create_desktop_shortcut: true,
                create_start_menu_shortcut: true,
                associate_asm: false,
                add_to_path: false,
                force_close_running: true,
                existing_detected: false,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WizardStep {
    WelcomeLicense = 0,
    InstallOptions = 1,
    Installing = 2,
    ReadyToLaunch = 3,
}

#[derive(Clone, Debug)]
enum InstallProgressMsg {
    Step(f32, String, String),
    Done(Result<(), String>),
}

struct SetupWizardApp {
    step: WizardStep,
    accepted_license: bool,
    opts: InstallOptions,
    dir_input: String,
    custom_dir_edited: bool,
    auto_start_install: bool,

    // Step 3 Progress
    progress: f32,
    counter_text: String,
    current_file_text: String,
    install_error: Option<String>,
    rx: Option<Receiver<InstallProgressMsg>>,

    // Step 4 Post-install actions
    launch_studio_on_finish: bool,
    open_guide_on_finish: bool,

    // In-window frosted exit confirmation modal
    show_exit_confirm: bool,

    // Visual handles
    logo_tex: Option<egui::TextureHandle>,
    hwnd_bound: bool,
    estimated_unpacked_bytes: u64,
}

impl SetupWizardApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        initial_opts: InstallOptions,
        auto_start_install: bool,
    ) -> Self {
        apply_emerald_wizard_theme(&cc.egui_ctx);
        let logo_tex = decode_logo_rgba().map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("zt47_setup_logo", img, egui::TextureOptions::LINEAR)
        });

        let est = ((PAYLOAD_TAR_GZ.len() as u64) * 26 / 10).max(6_800_000);
        let dir_input = initial_opts.install_dir.to_string_lossy().to_string();

        Self {
            step: if auto_start_install {
                WizardStep::InstallOptions
            } else {
                WizardStep::WelcomeLicense
            },
            accepted_license: auto_start_install,
            opts: initial_opts,
            dir_input,
            custom_dir_edited: auto_start_install,
            auto_start_install,
            progress: 0.0,
            counter_text: "Preparing archive...".to_string(),
            current_file_text: "Initializing setup engine...".to_string(),
            install_error: None,
            rx: None,
            launch_studio_on_finish: true,
            open_guide_on_finish: false,
            show_exit_confirm: false,
            logo_tex,
            hwnd_bound: false,
            estimated_unpacked_bytes: est,
        }
    }

    fn set_scope(&mut self, all_users: bool) {
        if self.opts.all_users == all_users {
            return;
        }
        self.opts.all_users = all_users;
        let cur = self.dir_input.trim();
        let def_user = default_install_dir(false).to_string_lossy().to_string();
        let def_all = default_install_dir(true).to_string_lossy().to_string();
        if !self.custom_dir_edited
            || cur.is_empty()
            || cur.eq_ignore_ascii_case(&def_user)
            || cur.eq_ignore_ascii_case(&def_all)
        {
            self.dir_input = if all_users { def_all } else { def_user };
            self.custom_dir_edited = false;
        }
    }

    fn request_cancel_or_close(&mut self, ctx: &egui::Context) {
        if self.step == WizardStep::ReadyToLaunch {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.step == WizardStep::Installing && self.install_error.is_none() {
            // Do not interrupt mid-extraction write
        } else {
            self.show_exit_confirm = true;
        }
    }

    fn start_installation(&mut self) {
        self.opts.install_dir = PathBuf::from(self.dir_input.trim());

        #[cfg(target_os = "windows")]
        if self.opts.all_users && !is_elevated_admin() {
            let mut args = vec![
                "/AUTOSTART".to_string(),
                "/ALLUSERS".to_string(),
                format!("/DIR={}", self.opts.install_dir.display()),
            ];
            if !self.opts.create_desktop_shortcut {
                args.push("/NODESKTOP".to_string());
            }
            if !self.opts.create_start_menu_shortcut {
                args.push("/NOSTARTMENU".to_string());
            }
            if self.opts.associate_asm {
                args.push("/ASSOC".to_string());
            }
            if self.opts.add_to_path {
                args.push("/ADDPATH".to_string());
            }
            if common::relaunch_elevated_windows(&args) {
                std::process::exit(0);
            } else {
                self.install_error = Some(
                    "Administrator UAC elevation was declined. Switch to 'Current User' or approve elevation."
                        .to_string(),
                );
                return;
            }
        }

        self.step = WizardStep::Installing;
        self.progress = 0.04;
        self.install_error = None;
        self.counter_text = "Preparing archive...".to_string();
        self.current_file_text = "Initializing ZT47-8085-Sim pure-Rust deployment...".to_string();

        let opts_clone = self.opts.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let res = perform_install(&opts_clone, |pct, counter, detail| {
                let _ = tx.send(InstallProgressMsg::Step(
                    pct,
                    counter.to_string(),
                    detail.to_string(),
                ));
            });
            let _ = tx.send(InstallProgressMsg::Done(res));
        });
    }

    fn finish_and_close(&self, ctx: &egui::Context) {
        let install_dir = &self.opts.install_dir;
        if self.open_guide_on_finish {
            let guide_candidates = [
                install_dir.join("share/doc/gnusim8085/help/userguide.htm"),
                install_dir.join("Contents/Resources/share/doc/gnusim8085/help/userguide.htm"),
            ];
            for g in &guide_candidates {
                if g.is_file() {
                    let _ = open::that_detached(g);
                    break;
                }
            }
        }
        if self.launch_studio_on_finish {
            let bin_candidates = [
                install_dir.join("bin/ZT47-Simulator.exe"),
                install_dir.join("ZT47-Simulator.exe"),
                install_dir.join("bin/ZT47-Simulator"),
                install_dir.join("bin/zt47-8085-sim"),
                install_dir.join("Contents/MacOS/ZT47-Simulator"),
            ];
            for b in &bin_candidates {
                if b.is_file() {
                    let _ = std::process::Command::new(b).current_dir(install_dir).spawn();
                    break;
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for SetupWizardApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        sync_wizard_window_chrome(frame, &mut self.hwnd_bound, INSTALLER_APP_ID);

        if self.auto_start_install {
            self.auto_start_install = false;
            self.start_installation();
        }

        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    InstallProgressMsg::Step(p, counter, detail) => {
                        self.progress = p;
                        self.counter_text = counter;
                        self.current_file_text = detail;
                    }
                    InstallProgressMsg::Done(res) => {
                        self.progress = 1.0;
                        match res {
                            Ok(()) => {
                                self.step = WizardStep::ReadyToLaunch;
                            }
                            Err(e) => {
                                self.install_error = Some(e);
                            }
                        }
                    }
                }
            }
        }
        if self.step == WizardStep::Installing && self.install_error.is_none() {
            ctx.request_repaint();
        }

        // Keyboard navigation (Escape / Enter) matching Setup.cs
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.show_exit_confirm {
                self.show_exit_confirm = false;
            } else {
                self.request_cancel_or_close(ctx);
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                paint_aurora_glass_backdrop(ctx, full_rect, false);

                // Row 0: 44px Custom Draggable Glass Titlebar
                let ver_badge = format!("v{} \u{2022} x64", APP_VERSION);
                if draw_glass_titlebar(ui, ctx, "ZT47-8085-Sim Setup", Some(&ver_badge)) {
                    self.request_cancel_or_close(ctx);
                }

                // Row 1: 2-Column Layout -> Left 252px Frosted Sidebar Rail | Right Stage + Nav Bar
                let body_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left(), full_rect.top() + 44.0),
                    full_rect.max,
                );
                let left_col_w = 252.0;
                let left_outer = Rect::from_min_max(
                    Pos2::new(body_rect.left() + 16.0, body_rect.top() + 4.0),
                    Pos2::new(body_rect.left() + left_col_w - 8.0, body_rect.bottom() - 16.0),
                );
                let right_outer = Rect::from_min_max(
                    Pos2::new(body_rect.left() + left_col_w + 8.0, body_rect.top() + 4.0),
                    Pos2::new(body_rect.right() - 18.0, body_rect.bottom() - 16.0),
                );

                // Left Frosted Sidebar Rail
                let mut left_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(left_outer)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                self.render_frosted_sidebar(&mut left_ui);

                // Right Stage Card + 54px Bottom Navigation Pill Bar
                let nav_h = 48.0;
                let stage_rect = Rect::from_min_max(
                    right_outer.min,
                    Pos2::new(right_outer.max.x, right_outer.max.y - nav_h - 10.0),
                );
                let nav_rect = Rect::from_min_max(
                    Pos2::new(right_outer.min.x, right_outer.max.y - nav_h),
                    right_outer.max,
                );

                let mut stage_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(stage_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                stage_ui.set_clip_rect(stage_rect.expand(3.0));
                self.render_active_stage_card(&mut stage_ui, stage_rect, ctx);

                let mut nav_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(nav_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                self.render_bottom_navigation(&mut nav_ui, ctx);

                if self.show_exit_confirm {
                    self.render_exit_confirm_modal(ui, full_rect, ctx);
                }
            });
    }
}

impl SetupWizardApp {
    fn render_frosted_sidebar(&self, ui: &mut egui::Ui) {
        let rail_rect = ui.max_rect();
        let p = ui.painter();

        // Frosted rail card surface & border
        p.rect_filled(
            rail_rect,
            CornerRadius::same(18),
            Color32::from_rgba_unmultiplied(15, 44, 30, 172),
        );
        p.rect_stroke(
            rail_rect,
            CornerRadius::same(18),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(145, 242, 198, 78)),
            StrokeKind::Inside,
        );

        let inner = rail_rect.shrink2(Vec2::new(16.0, 18.0));
        let mut col = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );

        // 92x92 Glowing Emerald Logo Pedestal
        let (ped_rect, _) = col.allocate_exact_size(Vec2::new(92.0, 92.0), Sense::hover());
        col.painter().rect_filled(
            ped_rect.expand(4.0),
            CornerRadius::same(25),
            Color32::from_rgba_unmultiplied(16, 185, 129, 32),
        );
        col.painter().rect_filled(
            ped_rect,
            CornerRadius::same(22),
            Color32::from_rgba_unmultiplied(24, 72, 49, 175),
        );
        col.painter().rect_stroke(
            ped_rect,
            CornerRadius::same(22),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(167, 243, 208, 105)),
            StrokeKind::Inside,
        );
        if let Some(tex) = &self.logo_tex {
            let img_rect = ped_rect.shrink(8.0);
            col.painter().image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        col.add_space(12.0);
        col.label(
            RichText::new("ZT47-8085-Sim")
                .strong()
                .size(18.5)
                .color(Color32::WHITE),
        );
        col.add_space(2.0);
        col.label(
            RichText::new("Intel 8085 Microprocessor")
                .size(11.3)
                .color(TEXT_MUTED),
        );
        col.label(
            RichText::new("Simulator & Live Debugger")
                .size(11.3)
                .color(TEXT_MUTED),
        );

        col.add_space(22.0);

        // 4-Step Circular Stepper Timeline (matching Setup.cs — NO clutter feature pills!)
        let steps = [
            (
                WizardStep::WelcomeLicense,
                "Welcome & License",
                "GPL-2.0+ open license",
            ),
            (
                WizardStep::InstallOptions,
                "Location & Options",
                "Scope, path & shortcuts",
            ),
            (
                WizardStep::Installing,
                "Installing Package",
                "Pure-Rust archive extraction",
            ),
            (
                WizardStep::ReadyToLaunch,
                "Ready to Launch",
                "Launch app & user guide",
            ),
        ];

        for (idx, (st, title, sub)) in steps.iter().enumerate() {
            let is_cur = self.step == *st;
            let is_done = (self.step as u8) > (*st as u8);
            let row_w = col.available_width();
            let (row_rect, _) = col.allocate_exact_size(Vec2::new(row_w, 44.0), Sense::hover());
            let rp = col.painter();

            if is_cur {
                rp.rect_filled(
                    row_rect,
                    CornerRadius::same(11),
                    Color32::from_rgba_unmultiplied(16, 185, 129, 36),
                );
                rp.rect_stroke(
                    row_rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(52, 211, 153, 105)),
                    StrokeKind::Inside,
                );
            }

            // 26x26 Circular Badge (`1..4` or `✓`)
            let badge_center = Pos2::new(row_rect.left() + 21.0, row_rect.center().y);
            if is_cur {
                rp.circle_filled(
                    badge_center,
                    15.5,
                    Color32::from_rgba_unmultiplied(52, 211, 153, 42),
                );
                rp.circle_filled(badge_center, 13.0, ACCENT_PRIMARY_FILL);
                rp.circle_stroke(badge_center, 13.0, Stroke::new(1.0_f32, ACCENT_MINT_LIGHT));
                rp.text(
                    badge_center,
                    Align2::CENTER_CENTER,
                    format!("{}", idx + 1),
                    FontId::new(11.5, FontFamily::Proportional),
                    Color32::WHITE,
                );
            } else if is_done {
                rp.circle_filled(
                    badge_center,
                    13.0,
                    Color32::from_rgba_unmultiplied(16, 185, 129, 68),
                );
                rp.circle_stroke(badge_center, 13.0, Stroke::new(1.0_f32, ACCENT_EMERALD));
                rp.text(
                    badge_center,
                    Align2::CENTER_CENTER,
                    "\u{2713}",
                    FontId::new(12.0, FontFamily::Proportional),
                    ACCENT_MINT_LIGHT,
                );
            } else {
                rp.circle_filled(
                    badge_center,
                    13.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                );
                rp.circle_stroke(
                    badge_center,
                    13.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
                );
                rp.text(
                    badge_center,
                    Align2::CENTER_CENTER,
                    format!("{}", idx + 1),
                    FontId::new(11.5, FontFamily::Proportional),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 145),
                );
            }

            let text_x = row_rect.left() + 43.0;
            let title_col = if is_cur {
                Color32::WHITE
            } else if is_done {
                TEXT_PRIMARY
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 155)
            };
            rp.text(
                Pos2::new(text_x, row_rect.center().y - 7.0),
                Align2::LEFT_CENTER,
                *title,
                FontId::new(12.2, FontFamily::Proportional),
                title_col,
            );
            rp.text(
                Pos2::new(text_x, row_rect.center().y + 8.5),
                Align2::LEFT_CENTER,
                *sub,
                FontId::new(10.2, FontFamily::Proportional),
                Color32::from_rgba_unmultiplied(209, 250, 229, 138),
            );

            col.add_space(6.0);
        }
    }

    fn render_active_stage_card(
        &mut self,
        ui: &mut egui::Ui,
        stage_rect: Rect,
        ctx: &egui::Context,
    ) {
        let p = ui.painter();
        p.rect_filled(
            stage_rect,
            CornerRadius::same(16),
            Color32::from_rgba_unmultiplied(14, 42, 29, 178),
        );
        p.rect_stroke(
            stage_rect,
            CornerRadius::same(16),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(135, 238, 192, 76)),
            StrokeKind::Inside,
        );

        let inner = stage_rect.shrink2(Vec2::new(22.0, 17.0));
        let mut card_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        card_ui.set_clip_rect(inner.expand(2.0));

        match self.step {
            WizardStep::WelcomeLicense => self.render_step_welcome(&mut card_ui),
            WizardStep::InstallOptions => self.render_step_options(&mut card_ui),
            WizardStep::Installing => self.render_step_installing(&mut card_ui, ctx),
            WizardStep::ReadyToLaunch => self.render_step_ready(&mut card_ui),
        }
    }

    fn render_step_welcome(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Welcome to ZT47-8085-Sim")
                .strong()
                .size(21.0)
                .color(Color32::WHITE),
        );
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "Install ZT47-8085-Sim v1.5.0 — Pure-Rust Intel 8085 Studio, toggleable Vim Mode, 25 themes, two-pass macro assembler & live bus debugger.",
            )
            .size(12.2)
            .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        let lic_h = (ui.available_height() - 70.0).max(150.0);
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(3, 10, 6, 165))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, 46),
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("zt47_license_scroll")
                    .max_height(lic_h - 20.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(LICENSE_TEXT)
                                .font(FontId::new(11.0, FontFamily::Monospace))
                                .color(Color32::from_rgb(218, 240, 228)),
                        );
                    });
            });

        ui.add_space(12.0);
        glass_toggle_card(
            ui,
            "tgl_accept_gpl",
            &mut self.accepted_license,
            "I accept the GNU General Public License (GPL-2.0+)",
            "Toggle on to unlock installation settings",
            true,
        );
    }

    fn render_step_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Installation Scope & Destination")
                    .strong()
                    .size(19.5)
                    .color(Color32::WHITE),
            );
            if self.opts.existing_detected {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 40))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(52, 211, 153, 120),
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(9, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("\u{21bb} Existing Install Detected")
                                    .strong()
                                    .size(10.8)
                                    .color(ACCENT_MINT_LIGHT),
                            );
                        });
                });
            }
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new("Select per-user or system-wide setup and customize shortcuts.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        // 2 Side-by-Side Glass Scope Cards
        let total_w = ui.available_width();
        let gap = 10.0;
        let half_w = ((total_w - gap) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if glass_scope_card(
                ui,
                "scope_current_user",
                !self.opts.all_users,
                "Current User",
                "Recommended \u{2022} No Admin Prompt",
                half_w,
            ) {
                self.set_scope(false);
            }
            if glass_scope_card(
                ui,
                "scope_all_users",
                self.opts.all_users,
                "All Users",
                "Program Files \u{2022} UAC Elevation",
                half_w,
            ) {
                self.set_scope(true);
            }
        });

        ui.add_space(11.0);

        // Frosted Glass Folder Picker Card + 90px Visual Disk Space Meter
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 17))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, 45),
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(13, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let browse_w = 104.0;
                    let edit_w = (ui.available_width() - browse_w - 8.0).max(140.0);
                    let resp = ui.add_sized(
                        [edit_w, 32.0],
                        egui::TextEdit::singleline(&mut self.dir_input)
                            .font(FontId::new(12.2, FontFamily::Monospace)),
                    );
                    if resp.changed() {
                        self.custom_dir_edited = true;
                    }
                    if glass_action_pill(ui, "btn_browse_dir", "Browse\u{2026}", false, true) {
                        if let Some(picked) = rfd::FileDialog::new()
                            .set_title("Choose destination folder for ZT47-8085-Sim")
                            .pick_folder()
                        {
                            let final_dir = if picked.file_name().is_some_and(|n| {
                                n.to_string_lossy().to_ascii_lowercase().contains("zt47")
                            }) {
                                picked
                            } else {
                                picked.join("ZT47-8085-Sim")
                            };
                            self.dir_input = final_dir.to_string_lossy().to_string();
                            self.custom_dir_edited = true;
                        }
                    }
                });

                ui.add_space(8.0);

                // 90px Visual Disk Space Meter + Summary Text
                let target_path = PathBuf::from(self.dir_input.trim());
                let space_info = query_disk_space_full(&target_path);
                let req_str = format!("{} required", format_bytes(self.estimated_unpacked_bytes));

                ui.horizontal(|ui| {
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(90.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(
                        bar_rect,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                    );

                    match space_info {
                        Some((free_b, total_b, vol)) => {
                            let used_ratio =
                                (1.0 - (free_b as f64 / total_b.max(1) as f64)).clamp(0.06, 1.0);
                            let enough = free_b >= self.estimated_unpacked_bytes;
                            let fill_rect = Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new((90.0 * used_ratio as f32).clamp(6.0, 90.0), 6.0),
                            );
                            ui.painter().rect_filled(
                                fill_rect,
                                CornerRadius::same(3),
                                if enough {
                                    ACCENT_EMERALD
                                } else {
                                    Color32::from_rgb(248, 113, 113)
                                },
                            );

                            let vol_tag = if vol.is_empty() {
                                String::new()
                            } else {
                                format!(" on {}", vol)
                            };
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "{}  \u{2022}  {} free of {}{}",
                                    req_str,
                                    format_bytes(free_b),
                                    format_bytes(total_b),
                                    vol_tag
                                ))
                                .size(11.2)
                                .color(if enough { ACCENT_MINT_LIGHT } else { TEXT_ERR }),
                            );
                        }
                        None => {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "{}  \u{2022}  Select an existing drive",
                                    req_str
                                ))
                                .size(11.2)
                                .color(TEXT_WARN),
                            );
                        }
                    }
                });
            });

        ui.add_space(11.0);

        // 2x2 Grid of Glass Toggle Cards matching Setup.cs
        let grid_w = ui.available_width();
        let col_w = ((grid_w - gap) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 54.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    glass_toggle_card(
                        ui,
                        "tgl_start_menu",
                        &mut self.opts.create_start_menu_shortcut,
                        "Start Menu",
                        "App, Guide & Uninstall",
                        true,
                    );
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 54.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    glass_toggle_card(
                        ui,
                        "tgl_desktop",
                        &mut self.opts.create_desktop_shortcut,
                        "Desktop Icon",
                        "Quick launch shortcut",
                        true,
                    );
                },
            );
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 54.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    glass_toggle_card(
                        ui,
                        "tgl_assoc_asm",
                        &mut self.opts.associate_asm,
                        ".asm Files",
                        "Open assembly files",
                        true,
                    );
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 54.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    glass_toggle_card(
                        ui,
                        "tgl_add_path",
                        &mut self.opts.add_to_path,
                        "Add to PATH",
                        "CLI access in terminal",
                        true,
                    );
                },
            );
        });

        if let Some(err) = &self.install_error {
            ui.add_space(8.0);
            ui.label(RichText::new(err).size(11.5).color(TEXT_ERR));
        }
    }

    fn render_step_installing(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(48.0);
        ui.label(
            RichText::new("DEPLOYING CRYSTAL ARCHIVE")
                .strong()
                .size(11.0)
                .color(ACCENT_EMERALD_BRIGHT),
        );
        ui.add_space(3.0);
        ui.label(
            RichText::new("Installing ZT47-8085-Sim")
                .strong()
                .size(22.5)
                .color(Color32::WHITE),
        );
        ui.add_space(22.0);

        let pct_num = (self.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}%", pct_num))
                    .strong()
                    .size(34.0)
                    .color(ACCENT_MINT_LIGHT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::BOTTOM), |ui| {
                ui.label(
                    RichText::new(&self.counter_text)
                        .font(FontId::new(12.0, FontFamily::Monospace))
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(8.0);
        paint_liquid_emerald_progress(
            ui,
            ctx,
            16.0,
            self.progress,
            self.install_error.is_none(),
        );
        ui.add_space(16.0);

        // Frosted live console pill
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(3, 10, 6, 160))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(110, 231, 183, 45),
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(err) = &self.install_error {
                    ui.label(
                        RichText::new(format!("ERROR: {}", err))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .strong()
                            .color(TEXT_ERR),
                    );
                } else {
                    ui.label(
                        RichText::new(&self.current_file_text)
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(ACCENT_MINT_LIGHT),
                    );
                }
            });
    }

    fn render_step_ready(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);

        // 64x64 Glowing Emerald Glass Success Medallion (`✓`)
        let (med_rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 64.0), Sense::hover());
        let mp = ui.painter();
        mp.circle_filled(
            med_rect.center(),
            36.0,
            Color32::from_rgba_unmultiplied(16, 185, 129, 36),
        );
        mp.circle_filled(
            med_rect.center(),
            31.0,
            Color32::from_rgba_unmultiplied(26, 148, 98, 130),
        );
        mp.circle_stroke(
            med_rect.center(),
            31.0,
            Stroke::new(1.5_f32, ACCENT_EMERALD_BRIGHT),
        );
        mp.text(
            med_rect.center(),
            Align2::CENTER_CENTER,
            "\u{2713}",
            FontId::new(28.0, FontFamily::Proportional),
            Color32::WHITE,
        );

        ui.add_space(12.0);
        ui.label(
            RichText::new("ZT47-8085-Sim is Ready!")
                .strong()
                .size(23.0)
                .color(Color32::WHITE),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "All pure-Rust simulator binaries, themes, 8085 examples, and offline documentation have been installed.",
            )
            .size(12.0)
            .color(TEXT_MUTED),
        );
        ui.add_space(14.0);

        // Installed path summary pill
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(3, 10, 6, 160))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(110, 231, 183, 48),
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(13, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!(
                        "Installed Location: {}",
                        self.opts.install_dir.display()
                    ))
                    .font(FontId::new(11.5, FontFamily::Monospace))
                    .color(ACCENT_MINT_LIGHT),
                );
            });

        ui.add_space(14.0);

        glass_toggle_card(
            ui,
            "tgl_launch_now",
            &mut self.launch_studio_on_finish,
            "Launch ZT47-8085-Sim Workbench",
            "Start the Intel 8085 simulator, assembler, and live debugger",
            false,
        );
        ui.add_space(10.0);
        // Strictly NO "Glassy" word here!
        glass_toggle_card(
            ui,
            "tgl_open_guide",
            &mut self.open_guide_on_finish,
            "Open HTML User Guide & Full Options Tour",
            "Launch the interactive documentation, guidelines, tips & tricks in your browser",
            false,
        );
    }

    fn render_bottom_navigation(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.step {
            WizardStep::WelcomeLicense => {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if glass_action_pill(
                        ui,
                        "nav_continue",
                        "Continue \u{2192}",
                        true,
                        self.accepted_license,
                    ) {
                        self.step = WizardStep::InstallOptions;
                    }
                    if glass_action_pill(ui, "nav_cancel_1", "Cancel", false, true) {
                        self.request_cancel_or_close(ctx);
                    }
                });
            }
            WizardStep::InstallOptions => {
                if glass_action_pill(ui, "nav_back", "\u{2190} Back", false, true) {
                    self.step = WizardStep::WelcomeLicense;
                }
                let target_path = PathBuf::from(self.dir_input.trim());
                let disk_ok = !self.dir_input.trim().is_empty()
                    && query_disk_space_full(&target_path)
                        .map_or(true, |(free, _, _)| free >= self.estimated_unpacked_bytes);

                let primary_lbl = if self.opts.existing_detected {
                    "Update Now"
                } else {
                    "Install Now"
                };

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if glass_action_pill(ui, "nav_install", primary_lbl, true, disk_ok) {
                        self.start_installation();
                    }
                    if glass_action_pill(ui, "nav_cancel_2", "Cancel", false, true) {
                        self.request_cancel_or_close(ctx);
                    }
                });
            }
            WizardStep::Installing => {
                if self.install_error.is_some() {
                    if glass_action_pill(
                        ui,
                        "nav_back_err",
                        "\u{2190} Back to Options",
                        false,
                        true,
                    ) {
                        self.step = WizardStep::InstallOptions;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glass_action_pill(ui, "nav_close_err", "Close", false, true) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                } else {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let _ = glass_action_pill(ui, "nav_cancel_busy", "Cancel", false, false);
                    });
                }
            }
            WizardStep::ReadyToLaunch => {
                // Strictly NO star symbol on Finish & Launch / Finish!
                let btn_text = if self.launch_studio_on_finish || self.open_guide_on_finish {
                    "Finish & Launch"
                } else {
                    "Finish"
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_pill(ui, "nav_finish", btn_text, true, true) {
                        self.finish_and_close(ctx);
                    }
                });
            }
        }
    }

    fn render_exit_confirm_modal(
        &mut self,
        ui: &mut egui::Ui,
        full_rect: Rect,
        ctx: &egui::Context,
    ) {
        let backdrop_resp = ui.interact(
            full_rect,
            ui.id().with("zt47_exit_modal_backdrop"),
            Sense::click(),
        );
        ui.painter().rect_filled(
            full_rect,
            CornerRadius::same(12),
            Color32::from_rgba_unmultiplied(2, 8, 5, 185),
        );

        let modal_size = Vec2::new(430.0, 178.0);
        let modal_rect = Rect::from_center_size(full_rect.center(), modal_size);
        let _ = ui.interact(
            modal_rect,
            ui.id().with("zt47_exit_modal_card_block"),
            Sense::click(),
        );

        let mut modal_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(modal_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        frosted_surface_frame(24, 20, 18)
            .fill(Color32::from_rgba_unmultiplied(9, 28, 19, 248))
            .stroke(Stroke::new(
                1.2_f32,
                Color32::from_rgba_unmultiplied(110, 231, 183, 130),
            ))
            .show(&mut modal_ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Exit ZT47-8085-Sim Setup?")
                        .strong()
                        .size(17.0)
                        .color(Color32::WHITE),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Installation is not complete. If you exit now, ZT47-8085-Sim will not be installed.",
                    )
                    .size(12.2)
                    .color(TEXT_MUTED),
                );
                ui.add_space(20.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if glass_action_pill(ui, "modal_exit_confirm", "Exit Setup", true, true) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if glass_action_pill(ui, "modal_stay", "Stay in Setup", false, true) {
                        self.show_exit_confirm = false;
                    }
                });
            });

        if backdrop_resp.clicked() && !modal_rect.contains(backdrop_resp.interact_pointer_pos().unwrap_or_default()) {
            self.show_exit_confirm = false;
        }
    }
}

fn run_hidden_cmd(prog: &str, args: &[&str]) {
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.output();
}

fn perform_install(
    opts: &InstallOptions,
    mut on_step: impl FnMut(f32, &str, &str),
) -> Result<(), String> {
    let dest = &opts.install_dir;
    if opts.force_close_running {
        on_step(
            0.08,
            "Checking processes",
            "Checking for running ZT47-Simulator instances...",
        );
        #[cfg(target_os = "windows")]
        {
            run_hidden_cmd("taskkill", &["/F", "/IM", "ZT47-Simulator.exe"]);
            run_hidden_cmd("taskkill", &["/F", "/IM", "ZT47-8085-Sim.exe"]);
        }
    }

    on_step(
        0.15,
        "Preparing folder",
        &format!("Creating destination directory '{}'...", dest.display()),
    );
    std::fs::create_dir_all(dest)
        .map_err(|e| format!("Failed to create destination '{}': {}", dest.display(), e))?;

    // Extract embedded compressed tar.gz payload with live file progress
    on_step(
        0.24,
        "Extracting archive",
        "Unpacking ZT47-Simulator & offline documentation...",
    );
    let gz = GzDecoder::new(std::io::Cursor::new(PAYLOAD_TAR_GZ));
    let mut archive = tar::Archive::new(gz);
    if let Ok(entries) = archive.entries() {
        let mut count = 0usize;
        for entry_res in entries {
            let mut entry =
                entry_res.map_err(|e| format!("Corrupt installer archive entry: {}", e))?;
            let rel_name = entry
                .path()
                .ok()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "payload".to_string());
            entry
                .unpack_in(dest)
                .map_err(|e| format!("Failed extracting file into '{}': {}", dest.display(), e))?;
            count += 1;
            let pct = (0.24 + (count as f32 * 0.02)).min(0.56);
            on_step(
                pct,
                &format!("Extracted {} files", count),
                &format!("Extracting {}", rel_name),
            );
        }
    }

    let icons_dir = dest.join("share").join("icons");
    let _ = std::fs::create_dir_all(&icons_dir);
    let ico_path = icons_dir.join("zt47-logo.ico");
    let _ = std::fs::write(&ico_path, ICON_ICO_BYTES);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for rel in [
            "bin/ZT47-Simulator",
            "bin/zt47-8085-sim",
            "bin/Uninstall-ZT47",
            "bin/zt47-8085-sim-uninstall",
            "Uninstall-ZT47",
        ] {
            let p = dest.join(rel);
            if p.is_file() {
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
            }
        }
    }

    let mut manifest = InstallManifest {
        install_dir: dest.to_string_lossy().to_string(),
        all_users: opts.all_users,
        desktop_shortcut: None,
        start_menu_dir: None,
        assoc_asm: opts.associate_asm,
        added_path_entry: None,
    };

    #[cfg(target_os = "windows")]
    {
        let main_exe = dest.join("bin").join("ZT47-Simulator.exe");
        let uninst_exe = dest.join("Uninstall-ZT47.exe");
        let guide_htm = dest
            .join("share")
            .join("doc")
            .join("gnusim8085")
            .join("help")
            .join("userguide.htm");

        on_step(
            0.64,
            "Creating shortcuts",
            "Creating Windows Start Menu & Desktop shortcuts...",
        );
        let start_menu_base = if opts.all_users {
            std::env::var("ProgramData")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("C:\\ProgramData"))
                .join("Microsoft\\Windows\\Start Menu\\Programs\\ZT47-8085-Sim")
        } else {
            std::env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("Microsoft\\Windows\\Start Menu\\Programs\\ZT47-8085-Sim")
        };

        if opts.create_start_menu_shortcut {
            let _ = std::fs::create_dir_all(&start_menu_base);
            create_windows_lnk(
                &start_menu_base.join("ZT47-8085-Sim.lnk"),
                &main_exe,
                dest,
                &ico_path,
                "ZT47-8085-Sim — Pure-Rust Intel 8085 Studio",
            );
            if guide_htm.is_file() {
                create_windows_lnk(
                    &start_menu_base.join("ZT47 User Guide & Options Tour.lnk"),
                    &guide_htm,
                    dest,
                    &ico_path,
                    "ZT47-8085-Sim Offline Interactive HTML User Guide",
                );
            }
            if uninst_exe.is_file() {
                create_windows_lnk(
                    &start_menu_base.join("Uninstall ZT47-8085-Sim.lnk"),
                    &uninst_exe,
                    dest,
                    &ico_path,
                    "Uninstall ZT47-8085-Sim",
                );
            }
            manifest.start_menu_dir = Some(start_menu_base.to_string_lossy().to_string());
        }

        if opts.create_desktop_shortcut {
            let desk_base = if opts.all_users {
                std::env::var("PUBLIC")
                    .map(|p| PathBuf::from(p).join("Desktop"))
                    .unwrap_or_else(|_| PathBuf::from("C:\\Users\\Public\\Desktop"))
            } else {
                std::env::var("USERPROFILE")
                    .map(|p| PathBuf::from(p).join("Desktop"))
                    .unwrap_or_else(|_| PathBuf::from("."))
            };
            let lnk = desk_base.join("ZT47-8085-Sim.lnk");
            create_windows_lnk(
                &lnk,
                &main_exe,
                dest,
                &ico_path,
                "ZT47-8085-Sim — Pure-Rust Intel 8085 Studio",
            );
            manifest.desktop_shortcut = Some(lnk.to_string_lossy().to_string());
        }

        on_step(
            0.80,
            "System registration",
            "Registering Installed Apps & .asm file association...",
        );
        let hive = if opts.all_users { "HKLM" } else { "HKCU" };
        let uninst_key = format!(
            "{}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ZT47-8085-Sim",
            hive
        );
        let disp_icon = format!("{},0", ico_path.display());
        let uninst_cmd = format!("\"{}\"", uninst_exe.display());
        let est_kb = ((PAYLOAD_TAR_GZ.len() * 26 / 10) / 1024).max(1024).to_string();

        for (vname, vtype, vdata) in [
            ("DisplayName", "REG_SZ", "ZT47-8085-Sim"),
            ("DisplayVersion", "REG_SZ", APP_VERSION),
            ("Publisher", "REG_SZ", "Zanwer-T & ZT47 Open Source"),
            ("DisplayIcon", "REG_SZ", disp_icon.as_str()),
            ("InstallLocation", "REG_SZ", &dest.to_string_lossy()),
            ("UninstallString", "REG_SZ", uninst_cmd.as_str()),
            (
                "QuietUninstallString",
                "REG_SZ",
                &format!("{} /SILENT", uninst_cmd),
            ),
            ("EstimatedSize", "REG_DWORD", est_kb.as_str()),
            ("NoModify", "REG_DWORD", "1"),
            ("NoRepair", "REG_DWORD", "1"),
        ] {
            run_hidden_cmd(
                "reg",
                &[
                    "add",
                    &uninst_key,
                    "/v",
                    vname,
                    "/t",
                    vtype,
                    "/d",
                    vdata,
                    "/f",
                ],
            );
        }

        run_hidden_cmd(
            "reg",
            &[
                "add",
                "HKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences",
                "/v",
                &main_exe.to_string_lossy(),
                "/t",
                "REG_SZ",
                "/d",
                "GpuPreference=1;",
                "/f",
            ],
        );

        if opts.associate_asm {
            let classes = format!("{}\\Software\\Classes", hive);
            run_hidden_cmd(
                "reg",
                &[
                    "add",
                    &format!("{}\\.asm", classes),
                    "/ve",
                    "/t",
                    "REG_SZ",
                    "/d",
                    "ZT47.ASMFile",
                    "/f",
                ],
            );
            run_hidden_cmd(
                "reg",
                &[
                    "add",
                    &format!("{}\\ZT47.ASMFile", classes),
                    "/ve",
                    "/t",
                    "REG_SZ",
                    "/d",
                    "Intel 8085 Assembly Source (.asm)",
                    "/f",
                ],
            );
            run_hidden_cmd(
                "reg",
                &[
                    "add",
                    &format!("{}\\ZT47.ASMFile\\DefaultIcon", classes),
                    "/ve",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &disp_icon,
                    "/f",
                ],
            );
            let open_cmd = format!("\"{}\" \"%1\"", main_exe.display());
            run_hidden_cmd(
                "reg",
                &[
                    "add",
                    &format!("{}\\ZT47.ASMFile\\shell\\open\\command", classes),
                    "/ve",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &open_cmd,
                    "/f",
                ],
            );
        }

        if opts.add_to_path {
            let bin_dir = dest.join("bin").to_string_lossy().to_string();
            let ps_add = format!(
                "$b = '{}'; $cur = [Environment]::GetEnvironmentVariable('Path','User'); if (-not $cur) {{ $cur = '' }}; $parts = $cur.Split(';') | Where-Object {{ $_ }}; if ($parts -notcontains $b) {{ [Environment]::SetEnvironmentVariable('Path', (($parts + $b) -join ';'), 'User') }}",
                bin_dir.replace('\'', "''")
            );
            run_hidden_cmd(
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", &ps_add],
            );
            manifest.added_path_entry = Some(bin_dir);
        }
    }

    #[cfg(target_os = "linux")]
    if opts.create_start_menu_shortcut {
        on_step(
            0.78,
            "Desktop launcher",
            "Creating freedesktop .desktop launcher...",
        );
        let apps_dir = dest.join("share/applications");
        let _ = std::fs::create_dir_all(&apps_dir);
        let bin_exec = dest.join("bin/ZT47-Simulator");
        let desktop_entry = format!(
            "[Desktop Entry]\nType=Application\nName=ZT47-8085-Sim\nGenericName=Intel 8085 Microprocessor Simulator\nComment=Pure-Rust Intel 8085 Simulator, Macro Assembler & Bus Debugger\nExec=\"{}\" %F\nIcon=gnusim8085\nTerminal=false\nCategories=Development;IDE;Education;Electronics;\nMimeType=text/x-asm;\nStartupWMClass=zt47-8085-sim\n",
            bin_exec.display()
        );
        let _ = std::fs::write(apps_dir.join("zt47-8085-sim.desktop"), desktop_entry);
    }

    on_step(
        0.94,
        "Finalizing",
        "Writing installation manifest & refreshing shell icon cache...",
    );
    if let Ok(json) = serde_json::to_string_pretty(&manifest) {
        let _ = std::fs::write(dest.join("install-manifest.json"), json.as_bytes());
    }

    #[cfg(target_os = "windows")]
    common::win32::notify_shell_icon_refresh();

    on_step(
        1.0,
        "Complete",
        "ZT47-8085-Sim installed successfully.",
    );
    Ok(())
}

#[cfg(target_os = "windows")]
fn create_windows_lnk(
    lnk_path: &Path,
    target: &Path,
    working_dir: &Path,
    icon_file: &Path,
    desc: &str,
) {
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Description = '{}'; $s.Save()",
        esc(lnk_path),
        esc(target),
        esc(working_dir),
        esc(icon_file),
        desc.replace('\'', "''")
    );
    run_hidden_cmd(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    );
}

fn parse_cli_args() -> (InstallOptions, bool, bool) {
    let mut opts = InstallOptions::default();
    let mut silent = false;
    let mut autostart = false;
    let mut custom_dir: Option<PathBuf> = None;
    let mut scope_explicit = false;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let up = a.to_ascii_uppercase();
        match up.as_str() {
            "/S" | "/SILENT" | "/QUIET" | "--SILENT" | "-S" => silent = true,
            "/AUTOSTART" => autostart = true,
            "/ALLUSERS" | "--ALL-USERS" => {
                opts.all_users = true;
                scope_explicit = true;
            }
            "/CURRENTUSER" | "--CURRENT-USER" => {
                opts.all_users = false;
                scope_explicit = true;
            }
            "/NODESKTOP" | "--NO-DESKTOP" => opts.create_desktop_shortcut = false,
            "/NOSTARTMENU" | "--NO-START-MENU" => opts.create_start_menu_shortcut = false,
            "/ASSOC" | "--ASSOC" => opts.associate_asm = true,
            "/NOASSOC" | "--NO-ASSOC" => opts.associate_asm = false,
            "/ADDPATH" | "--ADD-PATH" => opts.add_to_path = true,
            "/FORCECLOSE" => opts.force_close_running = true,
            "--PREFIX" | "--DIR" if i + 1 < args.len() => {
                custom_dir = Some(PathBuf::from(args[i + 1].trim_matches('"')));
                i += 1;
            }
            _ => {
                if let Some(d) = a
                    .strip_prefix("/DIR=")
                    .or_else(|| a.strip_prefix("/dir="))
                    .or_else(|| a.strip_prefix("--prefix="))
                    .or_else(|| a.strip_prefix("--dir="))
                {
                    custom_dir = Some(PathBuf::from(d.trim_matches('"')));
                }
            }
        }
        i += 1;
    }

    if let Some(dir) = custom_dir {
        opts.install_dir = dir;
        opts.existing_detected = opts.install_dir.join("install-manifest.json").is_file();
    } else if scope_explicit {
        opts.install_dir = default_install_dir(opts.all_users);
    }

    if silent
        && args
            .iter()
            .any(|x| x.starts_with("/DIR=") || x.starts_with("--prefix"))
    {
        opts.create_desktop_shortcut = false;
        opts.create_start_menu_shortcut = false;
        opts.associate_asm = false;
    }
    (opts, silent, autostart)
}

fn main() -> eframe::Result<()> {
    init_process_app_id(INSTALLER_APP_ID);

    let (opts, silent, autostart) = parse_cli_args();
    if silent {
        if let Err(err) = perform_install(&opts, |_, _, _| {}) {
            eprintln!("ZT47 Silent Install Error: {}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    // Exact 880x585 frameless glass window matching installer/Setup.cs
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZT47-8085-Sim Setup")
        .with_decorations(false)
        .with_inner_size([880.0, 585.0])
        .with_min_inner_size([880.0, 585.0])
        .with_resizable(false);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "ZT47-8085-Sim Setup",
        options,
        Box::new(move |cc| Ok(Box::new(SetupWizardApp::new(cc, opts, autostart)))),
    )
}
