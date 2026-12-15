#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod common;

use crate::common::{
    apply_emerald_wizard_theme, decode_logo_rgba, default_install_dir, format_bytes,
    init_process_app_id, is_elevated_admin, load_window_icon, query_available_disk_space,
    sync_wizard_window_chrome, ACCENT_BTN, ACCENT_EMERALD, APP_VERSION, BG_CARD, BG_DEEP,
    BG_INPUT, BG_SIDEBAR, BORDER_GLASS, ICON_ICO_BYTES, INSTALLER_APP_ID, TEXT_ERR, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_WARN,
};
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke};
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
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            install_dir: default_install_dir(false),
            all_users: false,
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
            associate_asm: true,
            add_to_path: false,
            force_close_running: true,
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
    Step(f32, String),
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
    status_text: String,
    log_lines: Vec<String>,
    install_error: Option<String>,
    rx: Option<Receiver<InstallProgressMsg>>,

    // Step 4 Post-install actions
    launch_studio_on_finish: bool,
    open_guide_on_finish: bool,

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

        // Estimate unpacked footprint (~2.6x compressed tar.gz, minimum 6.5 MB reserve)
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
            status_text: "Preparing installation...".to_string(),
            log_lines: Vec::new(),
            install_error: None,
            rx: None,
            launch_studio_on_finish: true,
            open_guide_on_finish: false,
            logo_tex,
            hwnd_bound: false,
            estimated_unpacked_bytes: est,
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
        self.log_lines.clear();
        self.status_text = "Initializing ZT47-8085-Sim pure-Rust deployment...".to_string();

        let opts_clone = self.opts.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let res = perform_install(&opts_clone, |pct, msg| {
                let _ = tx.send(InstallProgressMsg::Step(pct, msg.to_string()));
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
                    InstallProgressMsg::Step(p, line) => {
                        self.progress = p;
                        self.status_text = line.clone();
                        self.log_lines.push(line);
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

        // Left 4-Step Sidebar (Clean — NO clutter feature pills!)
        egui::SidePanel::left("zt47_setup_sidebar")
            .resizable(false)
            .exact_width(215.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(18, 22))
                    .stroke(Stroke::new(1.0_f32, BORDER_GLASS)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::Vec2::new(76.0, 76.0)));
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("ZT47-8085-Sim")
                            .strong()
                            .size(17.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(format!("v{}  \u{00b7}  Setup Wizard", APP_VERSION))
                            .size(12.0)
                            .color(ACCENT_EMERALD),
                    );
                });

                ui.add_space(28.0);

                let steps = [
                    (WizardStep::WelcomeLicense, "1. Welcome & License"),
                    (WizardStep::InstallOptions, "2. Install Options"),
                    (WizardStep::Installing, "3. Installing"),
                    (WizardStep::ReadyToLaunch, "4. Ready to Launch"),
                ];

                for (st, label) in steps {
                    let is_cur = self.step == st;
                    let is_done = (self.step as u8) > (st as u8);
                    let bg = if is_cur {
                        BG_CARD
                    } else {
                        Color32::TRANSPARENT
                    };
                    let border = if is_cur {
                        ACCENT_EMERALD
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if is_cur {
                        ACCENT_EMERALD
                    } else if is_done {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    };

                    egui::Frame::NONE
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(egui::CornerRadius::same(7))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let prefix = if is_done { "\u{2713}  " } else { "" };
                            ui.label(
                                RichText::new(format!("{}{}", prefix, label))
                                    .strong()
                                    .size(12.5)
                                    .color(fg),
                            );
                        });
                    ui.add_space(6.0);
                }
            });

        // Main Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_DEEP)
                    .inner_margin(egui::Margin::symmetric(26, 22)),
            )
            .show(ctx, |ui| match self.step {
                WizardStep::WelcomeLicense => self.render_step_welcome(ui, ctx),
                WizardStep::InstallOptions => self.render_step_options(ui, ctx),
                WizardStep::Installing => self.render_step_installing(ui, ctx),
                WizardStep::ReadyToLaunch => self.render_step_ready(ui, ctx),
            });
    }
}

impl SetupWizardApp {
    fn render_step_welcome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(
            RichText::new("Welcome to ZT47-8085-Sim Setup")
                .size(22.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "This wizard will install ZT47-8085-Sim (100% Pure-Rust Intel 8085 Microprocessor Simulator, Macro Assembler & Bus Debugger) on your computer.",
            )
            .size(13.0)
            .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        ui.label(
            RichText::new("License Agreement (GNU General Public License v2.0+)")
                .strong()
                .size(12.5)
                .color(ACCENT_EMERALD),
        );
        ui.add_space(4.0);

        egui::Frame::NONE
            .fill(BG_INPUT)
            .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("zt47_license_scroll")
                    .max_height(225.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(LICENSE_TEXT)
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(TEXT_MUTED),
                        );
                    });
            });

        ui.add_space(10.0);
        ui.checkbox(
            &mut self.accepted_license,
            RichText::new("I accept the terms of the GNU General Public License (GPL-2.0+)")
                .strong()
                .size(13.0),
        );

        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
            ui.horizontal(|ui| {
                let next_btn = egui::Button::new(
                    RichText::new("Next")
                        .strong()
                        .size(13.5)
                        .color(Color32::WHITE),
                )
                .fill(ACCENT_BTN)
                .stroke(Stroke::new(1.0_f32, ACCENT_EMERALD))
                .min_size(egui::Vec2::new(120.0, 34.0));

                if ui.add_enabled(self.accepted_license, next_btn).clicked() {
                    self.step = WizardStep::InstallOptions;
                }
                if ui
                    .add_sized([96.0, 34.0], egui::Button::new("Cancel"))
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }

    fn render_step_options(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(
            RichText::new("Installation Scope & Options")
                .size(21.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Choose where to install ZT47-8085-Sim and select system shortcuts.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);

        // Scope Card
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Installation Scope")
                        .strong()
                        .size(12.5)
                        .color(ACCENT_EMERALD),
                );
                ui.horizontal(|ui| {
                    if ui
                        .radio(
                            !self.opts.all_users,
                            "Current User (Recommended — No Admin Required)",
                        )
                        .clicked()
                        && self.opts.all_users
                    {
                        self.opts.all_users = false;
                        if !self.custom_dir_edited {
                            self.dir_input =
                                default_install_dir(false).to_string_lossy().to_string();
                        }
                    }
                    if ui
                        .radio(self.opts.all_users, "All Users (System-Wide)")
                        .clicked()
                        && !self.opts.all_users
                    {
                        self.opts.all_users = true;
                        if !self.custom_dir_edited {
                            self.dir_input =
                                default_install_dir(true).to_string_lossy().to_string();
                        }
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Destination Folder")
                        .strong()
                        .size(12.5)
                        .color(ACCENT_EMERALD),
                );
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.dir_input)
                            .desired_width(ui.available_width() - 92.0)
                            .font(FontId::new(12.5, FontFamily::Monospace)),
                    );
                    if resp.changed() {
                        self.custom_dir_edited = true;
                    }
                    if ui.add_sized([84.0, 26.0], egui::Button::new("Browse...")).clicked() {
                        if let Some(picked) = rfd::FileDialog::new()
                            .set_title("Select Destination Directory")
                            .pick_folder()
                        {
                            let final_dir = if picked
                                .file_name()
                                .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("zt47"))
                            {
                                picked
                            } else {
                                picked.join("ZT47-8085-Sim")
                            };
                            self.dir_input = final_dir.to_string_lossy().to_string();
                            self.custom_dir_edited = true;
                        }
                    }
                });

                // Real-time Disk Space Detection
                let target_path = PathBuf::from(self.dir_input.trim());
                let free_opt = query_available_disk_space(&target_path);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Required Space: {}",
                            format_bytes(self.estimated_unpacked_bytes)
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                    ui.separator();
                    match free_opt {
                        Some(free_b) => {
                            let enough = free_b > self.estimated_unpacked_bytes;
                            ui.label(
                                RichText::new(format!(
                                    "Available Disk Space: {}",
                                    format_bytes(free_b)
                                ))
                                .strong()
                                .size(12.0)
                                .color(if enough { ACCENT_EMERALD } else { TEXT_ERR }),
                            );
                        }
                        None => {
                            ui.label(
                                RichText::new("Available Disk Space: Checking drive...")
                                    .size(12.0)
                                    .color(TEXT_WARN),
                            );
                        }
                    }
                });
            });

        ui.add_space(10.0);

        // Integration Options Card
        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Desktop & Shell Integration")
                        .strong()
                        .size(12.5)
                        .color(ACCENT_EMERALD),
                );
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.opts.create_desktop_shortcut,
                    "Create Desktop Shortcut",
                );
                ui.checkbox(
                    &mut self.opts.create_start_menu_shortcut,
                    "Create Start Menu / Applications Shortcut",
                );
                ui.checkbox(
                    &mut self.opts.associate_asm,
                    "Associate .asm Intel 8085 Assembly files with ZT47-8085-Sim",
                );
                ui.checkbox(
                    &mut self.opts.add_to_path,
                    "Add ZT47-8085-Sim bin directory to user PATH",
                );
            });

        if let Some(err) = &self.install_error {
            ui.add_space(6.0);
            ui.label(RichText::new(err).size(12.0).color(TEXT_ERR));
        }

        let target_path = PathBuf::from(self.dir_input.trim());
        let disk_ok = !self.dir_input.trim().is_empty()
            && query_available_disk_space(&target_path)
                .map_or(true, |free| free > self.estimated_unpacked_bytes);

        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
            ui.horizontal(|ui| {
                let install_lbl = if self.opts.all_users && !is_elevated_admin() {
                    "Install (Admin)"
                } else {
                    "Install"
                };
                let inst_btn = egui::Button::new(
                    RichText::new(install_lbl)
                        .strong()
                        .size(13.5)
                        .color(Color32::WHITE),
                )
                .fill(ACCENT_BTN)
                .stroke(Stroke::new(1.0_f32, ACCENT_EMERALD))
                .min_size(egui::Vec2::new(130.0, 34.0));

                if ui.add_enabled(disk_ok, inst_btn).clicked() {
                    self.start_installation();
                }
                if ui
                    .add_sized([96.0, 34.0], egui::Button::new("Back"))
                    .clicked()
                {
                    self.step = WizardStep::WelcomeLicense;
                }
                if ui
                    .add_sized([96.0, 34.0], egui::Button::new("Cancel"))
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }

    fn render_step_installing(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(
            RichText::new("Installing ZT47-8085-Sim...")
                .size(21.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(&self.status_text)
                .size(13.0)
                .color(ACCENT_EMERALD),
        );
        ui.add_space(12.0);

        ui.add(
            egui::ProgressBar::new(self.progress)
                .show_percentage()
                .animate(self.install_error.is_none()),
        );
        ui.add_space(12.0);

        egui::Frame::NONE
            .fill(BG_INPUT)
            .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(210.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for line in &self.log_lines {
                            ui.label(
                                RichText::new(format!("\u{2022}  {}", line))
                                    .monospace()
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                        if let Some(err) = &self.install_error {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("ERROR: {}", err))
                                    .monospace()
                                    .strong()
                                    .color(TEXT_ERR),
                            );
                        }
                    });
            });

        if self.install_error.is_some() {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([96.0, 34.0], egui::Button::new("Close"))
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui
                        .add_sized([110.0, 34.0], egui::Button::new("Back to Options"))
                        .clicked()
                    {
                        self.step = WizardStep::InstallOptions;
                    }
                });
            });
        }
    }

    fn render_step_ready(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(
            RichText::new("ZT47-8085-Sim Is Ready to Launch")
                .size(22.0)
                .strong()
                .color(ACCENT_EMERALD),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Installation completed cleanly. The pure-Rust Intel 8085 Studio, bundled examples, and offline documentation are ready.",
            )
            .size(13.0)
            .color(TEXT_MUTED),
        );
        ui.add_space(14.0);

        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
            .corner_radius(egui::CornerRadius::same(9))
            .inner_margin(egui::Margin::symmetric(16, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Installed Location:")
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
                ui.label(
                    RichText::new(self.opts.install_dir.to_string_lossy())
                        .monospace()
                        .strong()
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(14.0);
                ui.checkbox(
                    &mut self.launch_studio_on_finish,
                    RichText::new("Launch ZT47-8085-Sim Studio").strong().size(13.5),
                );
                ui.add_space(4.0);
                // Strictly NO "Glassy" word here!
                ui.checkbox(
                    &mut self.open_guide_on_finish,
                    RichText::new("Open HTML User Guide & Full Options Tour")
                        .strong()
                        .size(13.5),
                );
                ui.label(
                    RichText::new("      Open the offline dark-emerald interactive documentation & options tour in your browser")
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            });

        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
            // Strictly NO star symbol on Finish & Launch / Finish!
            let btn_text = if self.launch_studio_on_finish || self.open_guide_on_finish {
                "Finish & Launch"
            } else {
                "Finish"
            };
            let finish_btn = egui::Button::new(
                RichText::new(btn_text)
                    .strong()
                    .size(13.5)
                    .color(Color32::WHITE),
            )
            .fill(ACCENT_BTN)
            .stroke(Stroke::new(1.0_f32, ACCENT_EMERALD))
            .min_size(egui::Vec2::new(152.0, 36.0));

            if ui.add(finish_btn).clicked() {
                self.finish_and_close(ctx);
            }
        });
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
    mut on_step: impl FnMut(f32, &str),
) -> Result<(), String> {
    let dest = &opts.install_dir;
    if opts.force_close_running {
        on_step(0.08, "Checking for running ZT47-Simulator processes...");
        #[cfg(target_os = "windows")]
        {
            run_hidden_cmd("taskkill", &["/F", "/IM", "ZT47-Simulator.exe"]);
            run_hidden_cmd("taskkill", &["/F", "/IM", "ZT47-8085-Sim.exe"]);
        }
    }

    on_step(
        0.15,
        &format!("Creating destination directory '{}'...", dest.display()),
    );
    std::fs::create_dir_all(dest)
        .map_err(|e| format!("Failed to create destination '{}': {}", dest.display(), e))?;

    // Extract embedded compressed tar.gz payload
    on_step(0.30, "Extracting pure-Rust ZT47-Simulator & offline guide...");
    let gz = GzDecoder::new(std::io::Cursor::new(PAYLOAD_TAR_GZ));
    let mut archive = tar::Archive::new(gz);
    if let Ok(entries) = archive.entries() {
        for entry_res in entries {
            let mut entry =
                entry_res.map_err(|e| format!("Corrupt installer archive entry: {}", e))?;
            entry
                .unpack_in(dest)
                .map_err(|e| format!("Failed extracting file into '{}': {}", dest.display(), e))?;
        }
    }

    // Write crisp green-chip .ico into share/icons/zt47-logo.ico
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

        on_step(0.62, "Creating Windows Start Menu & Desktop shortcuts...");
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

        on_step(0.78, "Registering Installed Apps & .asm file association...");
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
            ("QuietUninstallString", "REG_SZ", &format!("{} /SILENT", uninst_cmd)),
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

        // Register Windows 10/11 DirectX Power-Saving iGPU preference so hybrid laptops never wake dGPU for 2D editor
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
        on_step(0.75, "Creating freedesktop .desktop launcher...");
        let apps_dir = dest.join("share/applications");
        let _ = std::fs::create_dir_all(&apps_dir);
        let bin_exec = dest.join("bin/ZT47-Simulator");
        let desktop_entry = format!(
            "[Desktop Entry]\nType=Application\nName=ZT47-8085-Sim\nGenericName=Intel 8085 Microprocessor Simulator\nComment=Pure-Rust Intel 8085 Simulator, Macro Assembler & Bus Debugger\nExec=\"{}\" %F\nIcon=gnusim8085\nTerminal=false\nCategories=Development;IDE;Education;Electronics;\nMimeType=text/x-asm;\nStartupWMClass=zt47-8085-sim\n",
            bin_exec.display()
        );
        let _ = std::fs::write(apps_dir.join("zt47-8085-sim.desktop"), desktop_entry);
    }

    on_step(0.92, "Writing installation manifest & refreshing icon cache...");
    if let Ok(json) = serde_json::to_string_pretty(&manifest) {
        let _ = std::fs::write(dest.join("install-manifest.json"), json.as_bytes());
    }

    #[cfg(target_os = "windows")]
    common::win32::notify_shell_icon_refresh();

    on_step(1.0, "ZT47-8085-Sim installed successfully.");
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

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let up = a.to_ascii_uppercase();
        match up.as_str() {
            "/S" | "/SILENT" | "/QUIET" | "--SILENT" | "-S" => silent = true,
            "/AUTOSTART" => autostart = true,
            "/ALLUSERS" | "--ALL-USERS" => opts.all_users = true,
            "/CURRENTUSER" | "--CURRENT-USER" => opts.all_users = false,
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

    opts.install_dir = custom_dir.unwrap_or_else(|| default_install_dir(opts.all_users));
    if silent {
        // In silent tests/CI, don't pollute user Desktop unless explicitly interactive
        if args.iter().any(|x| x.starts_with("/DIR=") || x.starts_with("--prefix")) {
            opts.create_desktop_shortcut = false;
            opts.create_start_menu_shortcut = false;
            opts.associate_asm = false;
        }
    }
    (opts, silent, autostart)
}

fn main() -> eframe::Result<()> {
    init_process_app_id(INSTALLER_APP_ID);

    let (opts, silent, autostart) = parse_cli_args();
    if silent {
        if let Err(err) = perform_install(&opts, |_, _| {}) {
            eprintln!("ZT47 Silent Install Error: {}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZT47-8085-Sim Setup")
        .with_inner_size([760.0, 500.0])
        .with_min_inner_size([720.0, 470.0])
        .with_resizable(false);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ZT47-8085-Sim Setup",
        options,
        Box::new(move |cc| Ok(Box::new(SetupWizardApp::new(cc, opts, autostart)))),
    )
}
