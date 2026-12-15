#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod common;

use crate::common::{
    apply_emerald_wizard_theme, decode_logo_rgba, draw_glass_titlebar, glass_action_pill,
    init_process_app_id, load_window_icon, paint_aurora_glass_backdrop,
    paint_liquid_emerald_progress, sync_wizard_window_chrome, ACCENT_EMERALD_BRIGHT,
    ACCENT_MINT_LIGHT, TEXT_ERR, TEXT_MUTED, UNINSTALLER_APP_ID,
};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, UiBuilder, Vec2,
};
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
            status_line:
                "Ready to remove installed simulator files, shortcuts, and registry entries."
                    .to_string(),
            error_msg: None,
            rx: None,
            logo_tex,
            hwnd_bound: false,
        }
    }

    fn begin_uninstall(&mut self) {
        self.phase = UninstallPhase::Running;
        self.progress = 0.06;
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
                                    "ZT47-8085-Sim was completely removed. Click Finish to close."
                                        .to_string();
                                self.error_msg = None;
                            }
                            Err(e) => {
                                self.status_line = format!("Error: {}", e);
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
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                paint_aurora_glass_backdrop(ctx, full_rect, true);

                // Row 0: 44px Custom Draggable Glass Titlebar (`ZT47-8085-Sim Uninstaller`, `—`, `✕`)
                if draw_glass_titlebar(ui, ctx, "ZT47-8085-Sim Uninstaller", None)
                    && self.phase != UninstallPhase::Running
                {
                    if self.phase == UninstallPhase::Finished && self.error_msg.is_none() {
                        schedule_final_dir_cleanup(&self.install_dir);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                // Row 1: Center Frosted Glass Card (`Margin(22, 6, 22, 8)`)
                let footer_h = 62.0;
                let card_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 22.0, full_rect.top() + 50.0),
                    Pos2::new(full_rect.right() - 22.0, full_rect.bottom() - footer_h - 4.0),
                );
                let footer_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 22.0, full_rect.bottom() - footer_h),
                    Pos2::new(full_rect.right() - 22.0, full_rect.bottom() - 10.0),
                );

                ui.painter().rect_filled(
                    card_rect,
                    CornerRadius::same(16),
                    Color32::from_rgba_unmultiplied(14, 42, 29, 178),
                );
                ui.painter().rect_stroke(
                    card_rect,
                    CornerRadius::same(16),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(135, 238, 192, 76)),
                    StrokeKind::Inside,
                );

                let inner = card_rect.shrink2(Vec2::new(22.0, 17.0));
                let mut card_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                card_ui.set_clip_rect(inner.expand(2.0));

                // Hero Row: 58x58 Rounded Glass Logo Frame + "Remove ZT47-8085-Sim" + Install Path
                card_ui.horizontal(|ui| {
                    let (ico_rect, _) =
                        ui.allocate_exact_size(Vec2::new(58.0, 58.0), Sense::hover());
                    ui.painter().rect_filled(
                        ico_rect,
                        CornerRadius::same(14),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                    );
                    ui.painter().rect_stroke(
                        ico_rect,
                        CornerRadius::same(14),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
                        StrokeKind::Inside,
                    );
                    if let Some(tex) = &self.logo_tex {
                        ui.painter().image(
                            tex.id(),
                            ico_rect.shrink(5.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new("Remove ZT47-8085-Sim")
                                .strong()
                                .size(18.5)
                                .color(Color32::WHITE),
                        );
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(self.install_dir.to_string_lossy())
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(ACCENT_MINT_LIGHT),
                        );
                    });
                });

                card_ui.add_space(16.0);

                if self.phase == UninstallPhase::Confirm {
                    card_ui.checkbox(
                        &mut self.remove_user_prefs,
                        RichText::new("Also remove saved user theme & keybinding preferences")
                            .size(11.8)
                            .color(TEXT_MUTED),
                    );
                    card_ui.add_space(10.0);
                } else {
                    card_ui.add_space(18.0);
                }

                // Status & Percentage Row
                let pct_num = (self.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
                let status_col = if self.error_msg.is_some() {
                    TEXT_ERR
                } else if self.phase == UninstallPhase::Finished {
                    ACCENT_MINT_LIGHT
                } else {
                    Color32::from_rgb(226, 242, 233)
                };

                card_ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status_line).size(12.0).color(status_col));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}%", pct_num))
                                .strong()
                                .size(12.2)
                                .color(ACCENT_EMERALD_BRIGHT),
                        );
                    });
                });

                card_ui.add_space(7.0);
                paint_liquid_emerald_progress(
                    &mut card_ui,
                    ctx,
                    12.0,
                    self.progress,
                    self.phase == UninstallPhase::Running,
                );

                // Row 2: Footer Pill Buttons (`Cancel` + `Uninstall Now` / `Finish` — NO star symbol!)
                let mut foot_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(footer_rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                foot_ui.spacing_mut().item_spacing.x = 10.0;

                match self.phase {
                    UninstallPhase::Confirm => {
                        if glass_action_pill(&mut foot_ui, "btn_uninst_now", "Uninstall Now", true, true)
                        {
                            self.begin_uninstall();
                        }
                        if glass_action_pill(&mut foot_ui, "btn_uninst_cancel", "Cancel", false, true)
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    UninstallPhase::Running => {
                        let _ = glass_action_pill(
                            &mut foot_ui,
                            "btn_uninst_busy",
                            "Uninstall Now",
                            true,
                            false,
                        );
                        let _ = glass_action_pill(
                            &mut foot_ui,
                            "btn_uninst_cancel_busy",
                            "Cancel",
                            false,
                            false,
                        );
                    }
                    UninstallPhase::Finished => {
                        if self.error_msg.is_some() {
                            if glass_action_pill(&mut foot_ui, "btn_uninst_close", "Close", false, true)
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        } else if glass_action_pill(&mut foot_ui, "btn_uninst_finish", "Finish", true, true)
                        {
                            schedule_final_dir_cleanup(&self.install_dir);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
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

    // Exact 560x340 frameless glass uninstaller window matching installer/Uninstaller.cs
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Uninstall ZT47-8085-Sim")
        .with_decorations(false)
        .with_inner_size([560.0, 340.0])
        .with_min_inner_size([560.0, 340.0])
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
        "Uninstall ZT47-8085-Sim",
        options,
        Box::new(move |cc| Ok(Box::new(UninstallerApp::new(cc, install_dir)))),
    )
}
