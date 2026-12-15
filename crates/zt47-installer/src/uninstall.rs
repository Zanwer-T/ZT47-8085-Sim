#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod common;

use crate::common::{
    apply_emerald_wizard_theme, decode_logo_rgba, init_process_app_id, load_window_icon,
    sync_wizard_window_chrome, ACCENT_BTN, ACCENT_EMERALD, APP_VERSION, BG_CARD, BG_DEEP,
    BORDER_GLASS, TEXT_ERR, TEXT_MUTED, TEXT_PRIMARY, UNINSTALLER_APP_ID,
};
use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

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
enum UninstallMsg {
    Progress(f32, String),
    Done(Result<(), String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UninstallPhase {
    Confirm,
    Running,
    Finished,
}

struct UninstallerApp {
    install_dir: PathBuf,
    remove_user_prefs: bool,
    phase: UninstallPhase,
    progress: f32,
    status_line: String,
    error_msg: Option<String>,
    rx: Option<Receiver<UninstallMsg>>,
    logo_tex: Option<egui::TextureHandle>,
    hwnd_bound: bool,
}

impl UninstallerApp {
    fn new(cc: &eframe::CreationContext<'_>, install_dir: PathBuf) -> Self {
        apply_emerald_wizard_theme(&cc.egui_ctx);
        let logo_tex = decode_logo_rgba().map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("zt47_uninst_logo", img, egui::TextureOptions::LINEAR)
        });

        Self {
            install_dir,
            remove_user_prefs: false,
            phase: UninstallPhase::Confirm,
            progress: 0.0,
            status_line: "Ready to uninstall.".to_string(),
            error_msg: None,
            rx: None,
            logo_tex,
            hwnd_bound: false,
        }
    }

    fn begin_uninstall(&mut self) {
        self.phase = UninstallPhase::Running;
        self.progress = 0.05;
        self.status_line = "Stopping running ZT47-Simulator instances...".to_string();
        let dir = self.install_dir.clone();
        let purge_prefs = self.remove_user_prefs;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let res = perform_uninstall(&dir, purge_prefs, |p, msg| {
                let _ = tx.send(UninstallMsg::Progress(p, msg.to_string()));
            });
            let _ = tx.send(UninstallMsg::Done(res));
        });
    }
}

impl eframe::App for UninstallerApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        sync_wizard_window_chrome(frame, &mut self.hwnd_bound, UNINSTALLER_APP_ID);

        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    UninstallMsg::Progress(p, s) => {
                        self.progress = p;
                        self.status_line = s;
                    }
                    UninstallMsg::Done(res) => {
                        self.progress = 1.0;
                        match res {
                            Ok(()) => {
                                self.status_line =
                                    "ZT47-8085-Sim has been completely uninstalled.".to_string();
                                self.error_msg = None;
                            }
                            Err(e) => {
                                self.error_msg = Some(e);
                            }
                        }
                        self.phase = UninstallPhase::Finished;
                    }
                }
            }
        }
        if self.phase == UninstallPhase::Running {
            ctx.request_repaint();
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_DEEP)
                    .inner_margin(egui::Margin::symmetric(24, 20)),
            )
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::Vec2::new(56.0, 56.0)));
                        ui.add_space(8.0);
                    }
                    ui.vertical(|ui| {
                        ui.heading(
                            RichText::new("Uninstall ZT47-8085-Sim")
                                .size(21.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Version {}  \u{00b7}  Pure-Rust Native Studio",
                                APP_VERSION
                            ))
                            .size(12.5)
                            .color(ACCENT_EMERALD),
                        );
                    });
                });

                ui.add_space(16.0);

                egui::Frame::NONE
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_GLASS))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match self.phase {
                            UninstallPhase::Confirm => {
                                ui.label(
                                    RichText::new("Target Installation Directory:")
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.label(
                                    RichText::new(self.install_dir.to_string_lossy())
                                        .monospace()
                                        .strong()
                                        .size(13.0)
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(
                                        "This will remove ZT47-Simulator, shortcuts, file associations, and bundled documentation from your computer.",
                                    )
                                    .size(12.5)
                                    .color(TEXT_MUTED),
                                );
                                ui.add_space(12.0);
                                ui.checkbox(
                                    &mut self.remove_user_prefs,
                                    "Also delete saved user theme/keybinding preferences",
                                );
                            }
                            UninstallPhase::Running => {
                                ui.label(
                                    RichText::new("Removing ZT47-8085-Sim...")
                                        .strong()
                                        .size(14.5)
                                        .color(ACCENT_EMERALD),
                                );
                                ui.add_space(10.0);
                                ui.add(
                                    egui::ProgressBar::new(self.progress)
                                        .show_percentage()
                                        .animate(true),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(&self.status_line)
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                            }
                            UninstallPhase::Finished => {
                                if let Some(err) = &self.error_msg {
                                    ui.label(
                                        RichText::new("Uninstall encountered an issue:")
                                            .strong()
                                            .color(TEXT_ERR),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(RichText::new(err).size(12.0).color(TEXT_ERR));
                                } else {
                                    ui.label(
                                        RichText::new("Uninstallation Complete")
                                            .strong()
                                            .size(16.0)
                                            .color(ACCENT_EMERALD),
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(
                                            "All ZT47-8085-Sim application files, shortcuts, and system registrations have been removed.",
                                        )
                                        .size(12.5)
                                        .color(TEXT_MUTED),
                                    );
                                }
                            }
                        }
                    });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                    ui.horizontal(|ui| {
                        match self.phase {
                            UninstallPhase::Confirm => {
                                let uninst_btn = egui::Button::new(
                                    RichText::new("Uninstall")
                                        .strong()
                                        .size(13.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0x99, 0x1b, 0x1b))
                                .stroke(Stroke::new(1.0_f32, TEXT_ERR))
                                .min_size(egui::Vec2::new(124.0, 34.0));

                                if ui.add(uninst_btn).clicked() {
                                    self.begin_uninstall();
                                }
                                if ui
                                    .add_sized([96.0, 34.0], egui::Button::new("Cancel"))
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                            UninstallPhase::Running => {
                                ui.add_enabled(
                                    false,
                                    egui::Button::new("Uninstalling...")
                                        .min_size(egui::Vec2::new(124.0, 34.0)),
                                );
                            }
                            UninstallPhase::Finished => {
                                // Clean "Finish" button with NO star logo!
                                let finish_btn = egui::Button::new(
                                    RichText::new("Finish")
                                        .strong()
                                        .size(13.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT_BTN)
                                .stroke(Stroke::new(1.0_f32, ACCENT_EMERALD))
                                .min_size(egui::Vec2::new(124.0, 34.0));

                                if ui.add(finish_btn).clicked() {
                                    schedule_final_dir_cleanup(&self.install_dir);
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                        }
                    });
                });
            });
    }
}

fn run_hidden_command(prog: &str, args: &[&str]) {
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

fn perform_uninstall(
    install_dir: &Path,
    remove_user_prefs: bool,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<(), String> {
    on_progress(0.12, "Closing running ZT47-Simulator processes...");
    #[cfg(target_os = "windows")]
    {
        run_hidden_command("taskkill", &["/F", "/IM", "ZT47-Simulator.exe"]);
        run_hidden_command("taskkill", &["/F", "/IM", "ZT47-8085-Sim.exe"]);
    }

    let manifest_path = install_dir.join("install-manifest.json");
    let manifest: Option<InstallManifest> = std::fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    on_progress(0.35, "Removing desktop and launcher shortcuts...");
    if let Some(m) = &manifest {
        if let Some(desk) = &m.desktop_shortcut {
            let _ = std::fs::remove_file(desk);
        }
        if let Some(sm) = &m.start_menu_dir {
            let _ = std::fs::remove_dir_all(sm);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            let _ = std::fs::remove_file(
                PathBuf::from(&userprofile)
                    .join("Desktop")
                    .join("ZT47-8085-Sim.lnk"),
            );
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            let _ = std::fs::remove_dir_all(
                PathBuf::from(appdata)
                    .join("Microsoft\\Windows\\Start Menu\\Programs\\ZT47-8085-Sim"),
            );
        }

        on_progress(0.55, "Cleaning Windows Registry & file associations...");
        let main_exe_win = install_dir.join("bin").join("ZT47-Simulator.exe");
        run_hidden_command(
            "reg",
            &[
                "delete",
                "HKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences",
                "/v",
                &main_exe_win.to_string_lossy(),
                "/f",
            ],
        );

        let scopes = ["HKCU", "HKLM"];
        for hive in scopes {
            run_hidden_command(
                "reg",
                &[
                    "delete",
                    &format!(
                        "{}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ZT47-8085-Sim",
                        hive
                    ),
                    "/f",
                ],
            );
            run_hidden_command(
                "reg",
                &["delete", &format!("{}\\Software\\Classes\\ZT47.ASMFile", hive), "/f"],
            );
        }

        if let Some(added_bin) = manifest.as_ref().and_then(|m| m.added_path_entry.as_deref()) {
            let ps_clean = format!(
                "$old = [Environment]::GetEnvironmentVariable('Path','User'); if ($old) {{ $parts = $old.Split(';') | Where-Object {{ $_ -and ($_.TrimEnd('\\') -ne '{}'.TrimEnd('\\')) }}; [Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User') }}",
                added_bin.replace('\'', "''")
            );
            run_hidden_command(
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", &ps_clean],
            );
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = std::fs::remove_file(install_dir.join("bin/zt47-8085-sim"));
        let _ = std::fs::remove_file(install_dir.join("bin/ZT47-Simulator"));
        let _ = std::fs::remove_file(install_dir.join("bin/zt47-8085-sim-uninstall"));
        let _ = std::fs::remove_dir_all(install_dir.join("share/doc/gnusim8085"));
        let _ = std::fs::remove_file(install_dir.join("share/applications/zt47-8085-sim.desktop"));
        for sz in ["32x32", "48x48", "64x64", "128x128", "256x256", "scalable"] {
            let ext = if sz == "scalable" { "svg" } else { "png" };
            let _ = std::fs::remove_file(install_dir.join(format!(
                "share/icons/hicolor/{}/apps/gnusim8085.{}",
                sz, ext
            )));
        }
    }

    if remove_user_prefs {
        on_progress(0.70, "Removing user preferences...");
        #[cfg(target_os = "windows")]
        if let Ok(appdata) = std::env::var("APPDATA") {
            let _ = std::fs::remove_dir_all(PathBuf::from(appdata).join("zt47-8085-sim"));
        }
        #[cfg(not(target_os = "windows"))]
        if let Ok(home) = std::env::var("HOME") {
            let _ = std::fs::remove_dir_all(PathBuf::from(home).join(".config/zt47-8085-sim"));
        }
    }

    on_progress(0.85, "Removing installed application files...");
    if install_dir.exists() {
        // Delete subdirectories & files inside install_dir (skipping our own running executable until exit)
        let self_exe = std::env::current_exe().ok();
        remove_dir_contents_except(install_dir, self_exe.as_deref());
    }

    #[cfg(target_os = "windows")]
    common::win32::notify_shell_icon_refresh();

    on_progress(1.0, "Uninstall finished.");
    Ok(())
}

fn remove_dir_contents_except(dir: &Path, skip_exe: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Some(skip) = skip_exe {
            if same_path(&p, skip) {
                continue;
            }
        }
        if p.is_dir() {
            remove_dir_contents_except(&p, skip_exe);
            let _ = std::fs::remove_dir(&p);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

fn schedule_final_dir_cleanup(install_dir: &Path) {
    if !install_dir.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Guard against removing root or shared system dirs
        let s = install_dir.to_string_lossy();
        if s.len() > 10 && s.to_ascii_lowercase().contains("zt47") {
            let cmd_line = format!(
                "ping 127.0.0.1 -n 2 >nul & rmdir /S /Q \"{}\"",
                s.replace('"', "")
            );
            let _ = std::process::Command::new("cmd.exe")
                .args(["/C", &cmd_line])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
}

fn detect_target_install_dir(args: &[String]) -> PathBuf {
    for (idx, a) in args.iter().enumerate() {
        if let Some(val) = a.strip_prefix("/DIR=").or_else(|| a.strip_prefix("--dir=")) {
            return PathBuf::from(val.trim_matches('"'));
        }
        if (a == "--dir" || a == "--prefix") && idx + 1 < args.len() {
            return PathBuf::from(args[idx + 1].trim_matches('"'));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.file_name().is_some_and(|n| n == "bin") {
                if let Some(grand) = parent.parent() {
                    return grand.to_path_buf();
                }
            }
            return parent.to_path_buf();
        }
    }
    common::default_install_dir(false)
}

fn main() -> eframe::Result<()> {
    init_process_app_id(UNINSTALLER_APP_ID);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| {
        matches!(
            a.to_ascii_uppercase().as_str(),
            "/S" | "/SILENT" | "/QUIET" | "--SILENT" | "-S"
        )
    });
    let purge_prefs = args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("/PURGE") || a.eq_ignore_ascii_case("--purge"));
    let install_dir = detect_target_install_dir(&args);

    if silent {
        let res = perform_uninstall(&install_dir, purge_prefs, |_, _| {});
        schedule_final_dir_cleanup(&install_dir);
        if let Err(err) = res {
            eprintln!("ZT47 Uninstall error: {}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Uninstall ZT47-8085-Sim")
        .with_inner_size([540.0, 350.0])
        .with_min_inner_size([500.0, 330.0])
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
        "Uninstall ZT47-8085-Sim",
        options,
        Box::new(move |cc| Ok(Box::new(UninstallerApp::new(cc, install_dir)))),
    )
}
