use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::PathBuf;

pub const APP_USER_MODEL_ID: &str = "ZT47.Simulator.PureRust.v15";

pub static ICON_PNG_BYTES: &[u8] = include_bytes!("../../../pixmaps/gnusim8085.png");
pub static ICON_SVG_STR: &str = include_str!("../../../pixmaps/gnusim8085.svg");
pub static EMBEDDED_USERGUIDE_HTML: &str = include_str!("../../../doc/help/userguide.htm");

/// Decode `pixmaps/gnusim8085.png` into RGBA8 pixels using pure-Rust `png`.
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
            for chunk in bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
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

/// Platform user configuration directory (`%APPDATA%/zt47-8085-sim`, `~/.config/zt47-8085-sim`, `~/Library/Application Support/zt47-8085-sim`).
pub fn user_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("zt47-8085-sim");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("zt47-8085-sim");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("zt47-8085-sim");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("zt47-8085-sim");
    }
    std::env::temp_dir().join("zt47-8085-sim")
}

/// Locate or materialize `userguide.htm` (with sibling `pixmaps/gnusim8085.svg`) and open it in the default browser.
pub fn open_offline_user_guide() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            // Installed layout: <prefix>/bin/ZT47-Simulator -> <prefix>/share/doc/gnusim8085/help/userguide.htm
            // Or macOS bundle: Contents/MacOS/ZT47-Simulator -> Contents/Resources/share/doc/gnusim8085/help/userguide.htm
            // Or workspace build: target/.../ZT47-Simulator -> doc/help/userguide.htm
            let candidates = [
                exe_dir.join("../share/doc/gnusim8085/help/userguide.htm"),
                exe_dir.join("share/doc/gnusim8085/help/userguide.htm"),
                exe_dir.join("../Resources/share/doc/gnusim8085/help/userguide.htm"),
                exe_dir.join("../../doc/help/userguide.htm"),
                exe_dir.join("../../../doc/help/userguide.htm"),
                exe_dir.join("../../../../doc/help/userguide.htm"),
            ];
            for c in &candidates {
                if c.is_file() {
                    let canonical = std::fs::canonicalize(c).unwrap_or_else(|_| c.clone());
                    open::that_detached(&canonical)
                        .map_err(|e| format!("Failed to open browser for guide: {}", e))?;
                    return Ok(canonical);
                }
            }
        }
    }

    // Portable single-executable fallback: materialize offline guide + SVG logo into user config dir!
    let guide_root = user_config_dir().join("offline-guide");
    let help_dir = guide_root.join("doc").join("help");
    let pixmaps_dir = guide_root.join("pixmaps");
    std::fs::create_dir_all(&help_dir)
        .map_err(|e| format!("Could not prepare offline guide directory: {}", e))?;
    std::fs::create_dir_all(&pixmaps_dir)
        .map_err(|e| format!("Could not prepare offline guide pixmaps: {}", e))?;

    let guide_file = help_dir.join("userguide.htm");
    let svg_file = pixmaps_dir.join("gnusim8085.svg");
    let _ = std::fs::write(&svg_file, ICON_SVG_STR.as_bytes());
    std::fs::write(&guide_file, EMBEDDED_USERGUIDE_HTML.as_bytes())
        .map_err(|e| format!("Could not write offline userguide.htm: {}", e))?;

    open::that_detached(&guide_file)
        .map_err(|e| format!("Failed to launch default browser: {}", e))?;
    Ok(guide_file)
}

/// Detect whether the OS currently prefers dark mode.
pub fn detect_os_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        return win32::is_windows_dark_mode();
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            return s.trim().eq_ignore_ascii_case("dark");
        }
        return true;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(gtk_theme) = std::env::var("GTK_THEME") {
            if gtk_theme.to_ascii_lowercase().contains("dark") {
                return true;
            }
        }
        true
    }
}

/// Request power-saving integrated GPU on hybrid Optimus/PowerXpress laptops (avoids loading ~200 MB discrete GPU OpenGL shader compilers for a 2D studio) and set Windows 11 AppUserModelID.
#[cfg(target_os = "windows")]
#[no_mangle]
pub static NvOptimusEnablement: u32 = 0;

#[cfg(target_os = "windows")]
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: i32 = 0;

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

/// Trim one-time GPU shader-compiler initialization pages from working set once first UI frame is rendered.
pub fn trim_startup_working_set() {
    #[cfg(target_os = "windows")]
    win32::trim_working_set();
}

/// Sync native OS window titlebar colors, dark/light caption text, and taskbar icon properties.
pub fn sync_native_window_chrome(
    frame: &eframe::Frame,
    caption_bg: u32,
    caption_fg: u32,
    border_rgb: u32,
    is_dark: bool,
    bind_taskbar_icon_once: &mut bool,
    app_id: &str,
) {
    let Ok(wh) = frame.window_handle() else {
        return;
    };
    match wh.as_raw() {
        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(h) => {
            let hwnd = h.hwnd.get() as usize;
            if !*bind_taskbar_icon_once {
                win32::bind_hwnd_icon_and_relaunch_props(hwnd, app_id);
                *bind_taskbar_icon_once = true;
            }
            win32::apply_dwm_caption_colors(hwnd, caption_bg, caption_fg, border_rgb, is_dark);
        }
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(h) => {
            *bind_taskbar_icon_once = true;
            let _ = (caption_fg, border_rgb, app_id);
            macos::apply_nswindow_chrome(h.ns_view.as_ptr() as usize, caption_bg, is_dark);
        }
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(h) => {
            *bind_taskbar_icon_once = true;
            let _ = (caption_bg, caption_fg, border_rgb, app_id);
            linux_x11::apply_x11_dark_variant(h.window as u64, is_dark);
        }
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xcb(h) => {
            *bind_taskbar_icon_once = true;
            let _ = (caption_bg, caption_fg, border_rgb, app_id);
            linux_x11::apply_x11_dark_variant(h.window.get() as u64, is_dark);
        }
        _ => {
            *bind_taskbar_icon_once = true;
            let _ = (caption_bg, caption_fg, border_rgb, is_dark, app_id);
        }
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;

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
        w_reserved1: u16,
        w_reserved2: u16,
        w_reserved3: u16,
        ptr: *const u16,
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
        lp_vtbl: *const IPropertyStoreVtbl,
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
            ppv: *mut *mut c_void,
        ) -> i32;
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

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetProcessWorkingSetSize(
            h_process: *mut c_void,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: usize,
            lp_sub_key: *const u16,
            lp_value: *const u16,
            dw_flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut c_void,
            pcb_data: *mut u32,
        ) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    #[inline]
    const fn rgb_to_colorref(rgb: u32) -> u32 {
        let r = (rgb >> 16) & 0xFF;
        let g = (rgb >> 8) & 0xFF;
        let b = rgb & 0xFF;
        (b << 16) | (g << 8) | r
    }

    pub fn is_windows_dark_mode() -> bool {
        const HKEY_CURRENT_USER: usize = 0x8000_0001;
        const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let val_name = to_wide("AppsUseLightTheme");
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                val_name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        if rc == 0 {
            data == 0
        } else {
            true
        }
    }

    pub fn set_process_app_id(app_id: &str) {
        let wide = to_wide(app_id);
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(wide.as_ptr());
        }
    }

    pub fn trim_working_set() {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    pub fn apply_dwm_caption_colors(
        hwnd_val: usize,
        caption_bg: u32,
        caption_fg: u32,
        border_rgb: u32,
        is_dark: bool,
    ) {
        let hwnd = hwnd_val as *mut c_void;
        let dark_bool: i32 = i32::from(is_dark);
        let border_ref = rgb_to_colorref(border_rgb);
        let caption_ref = rgb_to_colorref(caption_bg);
        let text_ref = rgb_to_colorref(caption_fg);
        let sz = std::mem::size_of::<u32>() as u32;

        unsafe {
            // DWMWA_USE_IMMERSIVE_DARK_MODE = 20 (fallback 19 on older Win10 builds)
            if DwmSetWindowAttribute(hwnd, 20, (&dark_bool as *const i32).cast(), sz) != 0 {
                let _ = DwmSetWindowAttribute(hwnd, 19, (&dark_bool as *const i32).cast(), sz);
            }
            // DWMWA_BORDER_COLOR = 34, DWMWA_CAPTION_COLOR = 35, DWMWA_TEXT_COLOR = 36
            let _ = DwmSetWindowAttribute(hwnd, 34, (&border_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 35, (&caption_ref as *const u32).cast(), sz);
            let _ = DwmSetWindowAttribute(hwnd, 36, (&text_ref as *const u32).cast(), sz);
        }
    }

    pub fn bind_hwnd_icon_and_relaunch_props(hwnd_val: usize, app_id: &str) {
        const IMAGE_ICON: u32 = 1;
        const LR_DEFAULTSIZE: u32 = 0x0000_0040;
        const LR_SHARED: u32 = 0x0000_8000;
        const WM_SETICON: u32 = 0x0080;
        const VT_LPWSTR: u16 = 31;

        let hwnd = hwnd_val as *mut c_void;
        unsafe {
            // 1. Bind embedded PE icon resource (ID 1 set by winresource) to both ICON_SMALL (0) and ICON_BIG (1)
            let hmod = GetModuleHandleW(std::ptr::null());
            let res_id_1 = 1usize as *const u16;
            let big = LoadImageW(hmod, res_id_1, IMAGE_ICON, 64, 64, LR_SHARED);
            let small = LoadImageW(hmod, res_id_1, IMAGE_ICON, 24, 24, LR_SHARED);
            let fallback = LoadImageW(hmod, res_id_1, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
            if !small.is_null() {
                let _ = SendMessageW(hwnd, WM_SETICON, 0, small as isize);
            } else if !fallback.is_null() {
                let _ = SendMessageW(hwnd, WM_SETICON, 0, fallback as isize);
            }
            if !big.is_null() {
                let _ = SendMessageW(hwnd, WM_SETICON, 1, big as isize);
            } else if !fallback.is_null() {
                let _ = SendMessageW(hwnd, WM_SETICON, 1, fallback as isize);
            }

            // 2. Bind IPropertyStore PKEY_AppUserModel_ID & PKEY_AppUserModel_RelaunchIconResource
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
            let mut store_ptr: *mut c_void = std::ptr::null_mut();
            if SHGetPropertyStoreForWindow(hwnd, &iid_prop_store, &mut store_ptr) == 0
                && !store_ptr.is_null()
            {
                let store = store_ptr as *mut IPropertyStore;
                let vtbl = &*(*store).lp_vtbl;

                let pkey_id = PropertyKey {
                    fmtid: fmt_app_user_model,
                    pid: 5,
                };
                let wide_id = to_wide(app_id);
                let pv_id = PropVariant {
                    vt: VT_LPWSTR,
                    w_reserved1: 0,
                    w_reserved2: 0,
                    w_reserved3: 0,
                    ptr: wide_id.as_ptr(),
                    pad: 0,
                };
                let _ = (vtbl.set_value)(store, &pkey_id, &pv_id);

                if let Ok(exe) = std::env::current_exe() {
                    let icon_res = format!("{},0", exe.display());
                    let wide_icon = to_wide(&icon_res);
                    let pkey_icon = PropertyKey {
                        fmtid: fmt_app_user_model,
                        pid: 3,
                    };
                    let pv_icon = PropVariant {
                        vt: VT_LPWSTR,
                        w_reserved1: 0,
                        w_reserved2: 0,
                        w_reserved3: 0,
                        ptr: wide_icon.as_ptr(),
                        pad: 0,
                    };
                    let _ = (vtbl.set_value)(store, &pkey_icon, &pv_icon);
                }

                let _ = (vtbl.commit)(store);
                let _ = (vtbl.release)(store);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{c_char, c_void};

    #[cfg(target_arch = "aarch64")]
    type ObjCBool = bool;
    #[cfg(not(target_arch = "aarch64"))]
    type ObjCBool = i8;

    #[inline]
    const fn objc_yes() -> ObjCBool {
        #[cfg(target_arch = "aarch64")]
        {
            true
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            1
        }
    }

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    pub fn apply_nswindow_chrome(ns_view_ptr: usize, caption_bg: u32, is_dark: bool) {
        if ns_view_ptr == 0 {
            return;
        }
        unsafe {
            let msg_ptr_0: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_ptr_1: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *const c_char,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_ptr_id: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_void_id: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_void_bool: unsafe extern "C" fn(*mut c_void, *mut c_void, ObjCBool) =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            let msg_color: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                f64,
                f64,
                f64,
                f64,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());

            let ns_view = ns_view_ptr as *mut c_void;
            let sel_window = sel_registerName(b"window\0".as_ptr().cast());
            let ns_window = msg_ptr_0(ns_view, sel_window);
            if ns_window.is_null() {
                return;
            }

            let cls_str = objc_getClass(b"NSString\0".as_ptr().cast());
            let cls_app = objc_getClass(b"NSAppearance\0".as_ptr().cast());
            let cls_col = objc_getClass(b"NSColor\0".as_ptr().cast());
            if cls_str.is_null() || cls_app.is_null() || cls_col.is_null() {
                return;
            }

            let appearance_cstr = if is_dark {
                b"NSAppearanceNameDarkAqua\0".as_ptr()
            } else {
                b"NSAppearanceNameAqua\0".as_ptr()
            };
            let sel_utf8 = sel_registerName(b"stringWithUTF8String:\0".as_ptr().cast());
            let ns_name = msg_ptr_1(cls_str, sel_utf8, appearance_cstr.cast());
            if !ns_name.is_null() {
                let sel_named = sel_registerName(b"appearanceNamed:\0".as_ptr().cast());
                let appearance = msg_ptr_id(cls_app, sel_named, ns_name);
                if !appearance.is_null() {
                    let sel_set_app = sel_registerName(b"setAppearance:\0".as_ptr().cast());
                    msg_void_id(ns_window, sel_set_app, appearance);
                }
            }

            let sel_trans = sel_registerName(b"setTitlebarAppearsTransparent:\0".as_ptr().cast());
            msg_void_bool(ns_window, sel_trans, objc_yes());

            let r = ((caption_bg >> 16) & 0xFF) as f64 / 255.0;
            let g = ((caption_bg >> 8) & 0xFF) as f64 / 255.0;
            let b = (caption_bg & 0xFF) as f64 / 255.0;
            let sel_srgb =
                sel_registerName(b"colorWithSRGBRed:green:blue:alpha:\0".as_ptr().cast());
            let color = msg_color(cls_col, sel_srgb, r, g, b, 1.0);
            if !color.is_null() {
                let sel_bg = sel_registerName(b"setBackgroundColor:\0".as_ptr().cast());
                msg_void_id(ns_window, sel_bg, color);
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_x11 {
    use std::ffi::{c_char, c_int, c_ulong, c_void};

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }

    pub fn apply_x11_dark_variant(xid: u64, is_dark: bool) {
        if xid == 0 {
            return;
        }
        unsafe {
            const RTLD_LAZY: c_int = 1;
            let lib = dlopen(b"libX11.so.6\0".as_ptr().cast(), RTLD_LAZY);
            if lib.is_null() {
                return;
            }

            let p_open = dlsym(lib, b"XOpenDisplay\0".as_ptr().cast());
            let p_close = dlsym(lib, b"XCloseDisplay\0".as_ptr().cast());
            let p_atom = dlsym(lib, b"XInternAtom\0".as_ptr().cast());
            let p_change = dlsym(lib, b"XChangeProperty\0".as_ptr().cast());
            let p_flush = dlsym(lib, b"XFlush\0".as_ptr().cast());

            if !p_open.is_null()
                && !p_close.is_null()
                && !p_atom.is_null()
                && !p_change.is_null()
                && !p_flush.is_null()
            {
                let x_open: unsafe extern "C" fn(*const c_char) -> *mut c_void =
                    std::mem::transmute(p_open);
                let x_close: unsafe extern "C" fn(*mut c_void) -> c_int =
                    std::mem::transmute(p_close);
                let x_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong =
                    std::mem::transmute(p_atom);
                let x_change: unsafe extern "C" fn(
                    *mut c_void,
                    c_ulong,
                    c_ulong,
                    c_ulong,
                    c_int,
                    c_int,
                    *const u8,
                    c_int,
                ) -> c_int = std::mem::transmute(p_change);
                let x_flush: unsafe extern "C" fn(*mut c_void) -> c_int =
                    std::mem::transmute(p_flush);

                let dpy = x_open(std::ptr::null());
                if !dpy.is_null() {
                    let prop = x_atom(dpy, b"_GTK_THEME_VARIANT\0".as_ptr().cast(), 0);
                    let utf8 = x_atom(dpy, b"UTF8_STRING\0".as_ptr().cast(), 0);
                    let val: &[u8] = if is_dark { b"dark" } else { b"light" };
                    let _ = x_change(
                        dpy,
                        xid as c_ulong,
                        prop,
                        utf8,
                        8,
                        0, // PropModeReplace
                        val.as_ptr(),
                        val.len() as c_int,
                    );
                    let _ = x_flush(dpy);
                    let _ = x_close(dpy);
                }
            }

            let _ = dlclose(lib);
        }
    }
}
