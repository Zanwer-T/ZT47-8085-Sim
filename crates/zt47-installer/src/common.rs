#![allow(dead_code)]

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::{Path, PathBuf};

pub const INSTALLER_APP_ID: &str = "ZT47.Installer.PureRust.v15";
pub const UNINSTALLER_APP_ID: &str = "ZT47.Uninstaller.PureRust.v15";
pub const APP_VERSION: &str = "1.5.0";

pub static ICON_PNG_BYTES: &[u8] = include_bytes!("../../../pixmaps/gnusim8085.png");
pub static ICON_ICO_BYTES: &[u8] = include_bytes!("../../../pixmaps/gnusim8085.ico");

// Signature Dark-Emerald Glassy Wizard Colors
pub const BG_DEEP: Color32 = Color32::from_rgb(0x04, 0x11, 0x0b);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x06, 0x19, 0x10);
pub const BG_CARD: Color32 = Color32::from_rgb(0x0a, 0x25, 0x19);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x05, 0x15, 0x0e);
pub const BORDER_GLASS: Color32 = Color32::from_rgb(0x1c, 0x59, 0x3b);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
pub const ACCENT_BTN: Color32 = Color32::from_rgb(0x16, 0x65, 0x3e);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xec, 0xfd, 0xf5);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x86, 0xcf, 0xa9);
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
    v.window_corner_radius = CornerRadius::same(10);

    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_GLASS);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    v.widgets.inactive.bg_fill = BG_CARD;
    v.widgets.inactive.weak_bg_fill = BG_CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_GLASS);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x11, 0x3b, 0x28);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x11, 0x3b, 0x28);
    v.widgets.hovered.bg_stroke = Stroke::new(1.3_f32, ACCENT_EMERALD);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);

    v.widgets.active.bg_fill = ACCENT_BTN;
    v.widgets.active.weak_bg_fill = ACCENT_BTN;
    v.widgets.active.bg_stroke = Stroke::new(1.3_f32, ACCENT_EMERALD);
    v.widgets.active.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(7);

    ctx.set_visuals(v);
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
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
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

/// Accurately detect available free disk bytes for `target_path` by walking up to the nearest existing directory/root.
pub fn query_available_disk_space(target_path: &Path) -> Option<u64> {
    let mut probe = target_path.to_path_buf();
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
        // If only a drive prefix like `C:` remains, append `\`
        let mut s = probe.to_string_lossy().to_string();
        if s.len() == 2 && s.ends_with(':') {
            s.push('\\');
        }
        return win32::disk_free_bytes(&s);
    }
    #[cfg(unix)]
    {
        return unix_fs::disk_free_bytes(&probe);
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = probe;
        None
    }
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
        fn IsUserAnAdmin() -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
        fn SHChangeNotify(w_event_id: i32, u_flags: u32, dw_item1: *const c_void, dw_item2: *const c_void);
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

    pub fn disk_free_bytes(dir_path: &str) -> Option<u64> {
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
        if ok != 0 {
            Some(avail)
        } else {
            None
        }
    }

    pub fn bind_wizard_hwnd(hwnd_val: usize, _app_id: &str) {
        let hwnd = hwnd_val as *mut c_void;
        let dark: i32 = 1;
        // BGR COLORREF for caption #061910 -> 0x00101906, text #ecfdf5 -> 0x00f5fdec, border #1c593b -> 0x003b591c
        let caption_ref: u32 = 0x0010_1906;
        let text_ref: u32 = 0x00f5_fdec;
        let border_ref: u32 = 0x003b_591c;
        let sz = std::mem::size_of::<u32>() as u32;

        unsafe {
            if DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), sz) != 0 {
                let _ = DwmSetWindowAttribute(hwnd, 19, (&dark as *const i32).cast(), sz);
            }
            let _ = DwmSetWindowAttribute(hwnd, 34, (&border_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 35, (&caption_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 36, (&text_ref as *const u32).cast(), sz);

            let hmod = GetModuleHandleW(std::ptr::null());
            let res_id_1 = 1usize as *const u16;
            let big = LoadImageW(hmod, res_id_1, 1, 64, 64, 0x8000);
            let small = LoadImageW(hmod, res_id_1, 1, 24, 24, 0x8000);
            if !small.is_null() {
                let _ = SendMessageW(hwnd, 0x0080, 0, small as isize);
            }
            if !big.is_null() {
                let _ = SendMessageW(hwnd, 0x0080, 1, big as isize);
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
            // SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0x0000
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

    pub fn disk_free_bytes(path: &Path) -> Option<u64> {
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
            Some(st.f_bavail.saturating_mul(block_sz))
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

        // Even for a deeply nested non-existent destination directory, free space must detect accurately!
        let candidate = default_install_dir(false)
            .join("non_existent_subdir_1")
            .join("non_existent_subdir_2");
        let free = query_available_disk_space(&candidate)
            .expect("Disk free space must resolve via nearest existing ancestor");
        assert!(free > 10_000_000, "Detected free bytes: {}", free);
        assert!(format_bytes(1024 * 1024 * 15).contains("MB"));
    }
}
