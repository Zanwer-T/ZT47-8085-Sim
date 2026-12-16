#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod keybinds;
mod panels;
mod platform;
mod themes;
mod vim;

use crate::editor::{
    char_index_to_byte_offset, line_to_char_index, show_assembly_editor, store_editor_cursor,
};
use crate::keybinds::{Action, AppPreferences, KeyChord};
use crate::panels::{
    show_cpu_inspector, show_inspector_tabs, styled_singleline_edit, CellEditColumn, InspectorTab,
    IoViewState, KeypadState, MemoryViewState, PanelActions, QuickPokeState,
};
use crate::platform::{
    decode_logo_rgba, detect_os_dark_mode, init_process_app_id, load_window_icon,
    open_offline_user_guide, sync_native_window_chrome, trim_startup_working_set,
    APP_USER_MODEL_ID,
};
use crate::themes::{apply_palette_to_egui, blend, ThemeId, ThemePalette};
use crate::vim::{VimHostCommand, VimState, VimStepOutcome, VimSubMode};
use eframe::egui::{self, CornerRadius, FontFamily, FontId, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct CountingAlloc;
static LIVE_RUST_HEAP_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            LIVE_RUST_HEAP_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        ptr
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_RUST_HEAP_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

use zt47_asm::{
    assemble, assemble_to_cursor, extract_auto_breakpoints, parse_bulk_memory_data,
    parse_hex_address, validate, AssembledProgram, BulkMemoryFormat, DiagLevel, Diagnostic,
    BUNDLED_EXAMPLES, DEFAULT_TEMPLATE_ASM,
};
use zt47_core::{Cpu8085, SliceResult, TraceMode, WatchpointState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SimState {
    Idle,
    Paused,
    Running,
}

#[derive(Clone, Debug)]
enum PendingDiscardAction {
    NewFile,
    OpenDialog,
    OpenPath(PathBuf),
    LoadExample(usize),
    QuitApp,
}

struct BulkWriteModal {
    open: bool,
    default_addr: u16,
    addr_input: String,
    format: BulkMemoryFormat,
    data_input: String,
}

impl Default for BulkWriteModal {
    fn default() -> Self {
        Self {
            open: false,
            default_addr: 0x0000,
            addr_input: String::new(),
            format: BulkMemoryFormat::Hex,
            data_input: String::new(),
        }
    }
}

struct WatchpointsModal {
    open: bool,
    new_addr_input: String,
    error: Option<String>,
}

impl Default for WatchpointsModal {
    fn default() -> Self {
        Self {
            open: false,
            new_addr_input: String::new(),
            error: None,
        }
    }
}

struct ShowcaseExporter {
    out_dir: PathBuf,
    saved_prefs: AppPreferences,
    stage: usize,
    total_stages: usize,
    align_only: bool,
    settle_frames: u8,
    waiting_capture: bool,
}

fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

struct Zt47StudioApp {
    prefs: AppPreferences,
    os_prefers_dark: bool,
    last_synced_theme: Option<(ThemeId, bool)>,
    taskbar_icon_bound: bool,
    trimmed_startup_ws: u8,
    logo_texture: Option<egui::TextureHandle>,

    // Document & Editor State
    source: String,
    current_file: Option<PathBuf>,
    example_title: Option<String>,
    dirty: bool,
    undo_stack: Vec<(String, usize)>,
    redo_stack: Vec<(String, usize)>,
    cursor_line: usize,
    cursor_col: usize,
    cursor_char_idx: usize,
    scroll_editor_to_line: Option<usize>,
    breakpoints: BTreeSet<usize>,
    vim: VimState,
    vim_insert_coalescing: bool,
    pending_editor_cursor_sync: Option<usize>,
    focus_editor_next_frame: bool,
    focus_vim_cmd_next_frame: bool,
    statusbar_text: String,

    // Find / Go to Line bar
    show_find_bar: bool,
    find_query: String,
    goto_line_input: String,

    // Simulator & Assembler State
    cpu: Cpu8085,
    program: Option<AssembledProgram>,
    diagnostics: Vec<Diagnostic>,
    sim_state: SimState,
    trace_mode: TraceMode,
    first_step_after_resume: bool,
    pc_pulse_until: Option<Instant>,

    // Panels & Virtual Views
    active_tab: InspectorTab,
    mem_view: MemoryViewState,
    io_view: IoViewState,
    keypad_state: Option<KeypadState>,
    quick_poke: QuickPokeState,
    selected_trace_seq: Option<u64>,

    // Modals
    bulk_modal: BulkWriteModal,
    watchpoints_modal: WatchpointsModal,
    show_listing_modal: bool,
    listing_text: String,
    show_keybinds_modal: bool,
    capturing_keybind_for: Option<Action>,
    show_theme_gallery: bool,
    theme_filter: String,
    show_examples_modal: bool,
    show_welcome_modal: bool,
    show_about_modal: bool,
    pending_discard: Option<PendingDiscardAction>,
    allow_immediate_close: bool,
    process_start: Instant,
    bench_report_path: Option<PathBuf>,
    showcase_exporter: Option<ShowcaseExporter>,
}

fn install_native_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let prop_candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in prop_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut data = egui::FontData::from_owned(bytes);
            if path.ends_with("segoeui.ttf") {
                data.tweak.baseline_offset_factor = -0.025;
            }
            fonts
                .font_data
                .insert("zt47_sys_prop".to_owned(), std::sync::Arc::new(data));
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                fam.insert(0, "zt47_sys_prop".to_owned());
            }
            break;
        }
    }

    let mono_candidates = [
        "C:\\Windows\\Fonts\\consola.ttf",
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut data = egui::FontData::from_owned(bytes);
            if path.ends_with("consola.ttf") {
                // Consolas hhea puts its +0.171 em lineGap below descent; optically center digits in row_height
                data.tweak.baseline_offset_factor = 0.085;
            }
            fonts
                .font_data
                .insert("zt47_sys_mono".to_owned(), std::sync::Arc::new(data));
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.insert(0, "zt47_sys_mono".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

impl Zt47StudioApp {
    fn new(cc: &eframe::CreationContext<'_>, startup_file: Option<PathBuf>) -> Self {
        cc.egui_ctx
            .options_mut(|opt| opt.zoom_with_keyboard = false);
        install_native_system_fonts(&cc.egui_ctx);

        let prefs = AppPreferences::load();
        let os_prefers_dark = detect_os_dark_mode();
        let palette = prefs.theme.palette(os_prefers_dark);
        apply_palette_to_egui(&cc.egui_ctx, &palette);

        let logo_texture = decode_logo_rgba().map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("zt47_chip_logo", img, egui::TextureOptions::LINEAR)
        });

        let init_char = line_to_char_index(DEFAULT_TEMPLATE_ASM, 12);
        let mut vim = VimState::new();
        vim.cursor = init_char;

        let mut app = Self {
            prefs,
            os_prefers_dark,
            last_synced_theme: None,
            taskbar_icon_bound: false,
            trimmed_startup_ws: 0,
            logo_texture,
            source: DEFAULT_TEMPLATE_ASM.to_string(),
            current_file: None,
            example_title: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            cursor_line: 12,
            cursor_col: 0,
            cursor_char_idx: init_char,
            scroll_editor_to_line: None,
            breakpoints: BTreeSet::new(),
            vim,
            vim_insert_coalescing: false,
            pending_editor_cursor_sync: Some(init_char),
            focus_editor_next_frame: false,
            focus_vim_cmd_next_frame: false,
            statusbar_text: "Welcome to ZT47-8085-Sim".to_string(),
            show_find_bar: false,
            find_query: String::new(),
            goto_line_input: String::new(),
            cpu: Cpu8085::new(),
            program: None,
            diagnostics: Vec::new(),
            sim_state: SimState::Idle,
            trace_mode: TraceMode::Run,
            first_step_after_resume: true,
            pc_pulse_until: None,
            active_tab: InspectorTab::Memory,
            mem_view: MemoryViewState::default(),
            io_view: IoViewState::default(),
            keypad_state: None,
            quick_poke: QuickPokeState::default(),
            selected_trace_seq: None,
            bulk_modal: BulkWriteModal::default(),
            watchpoints_modal: WatchpointsModal::default(),
            show_listing_modal: false,
            listing_text: String::new(),
            show_keybinds_modal: false,
            capturing_keybind_for: None,
            show_theme_gallery: false,
            theme_filter: String::new(),
            show_examples_modal: false,
            show_welcome_modal: false,
            show_about_modal: false,
            pending_discard: None,
            allow_immediate_close: false,
            process_start: Instant::now(),
            bench_report_path: None,
            showcase_exporter: None,
        };

        if let Some(path) = startup_file {
            if path.is_file() {
                app.open_path_now(&path);
            }
        }
        app
    }

    fn current_palette(&self) -> ThemePalette {
        self.prefs.theme.palette(self.os_prefers_dark)
    }

    fn init_showcase_export(&mut self, out_dir: PathBuf) {
        let _ = std::fs::create_dir_all(&out_dir);
        let saved_prefs = self.prefs.clone();
        self.execute_pending_action(PendingDiscardAction::LoadExample(0));
        self.prefs.load_address_hex.clear();
        self.prefs.show_side_inspector = true;
        self.prefs.font_size = 14.5;
        self.prefs.left_sidebar_width = 212.0;
        self.prefs.right_inspector_width = 440.0;
        self.prefs.diagnostics_height = 120.0;
        self.breakpoints.clear();
        self.breakpoints.insert(18);
        self.breakpoints.insert(25);
        self.start_debug();
        for _ in 0..6 {
            self.step_in();
        }
        self.mem_view.focus_address(0x4200);
        self.showcase_exporter = Some(ShowcaseExporter {
            out_dir,
            saved_prefs,
            stage: 0,
            total_stages: 4,
            align_only: false,
            settle_frames: 0,
            waiting_capture: false,
        });
        self.apply_showcase_stage(0);
    }

    fn init_align_check_export(&mut self, out_dir: PathBuf) {
        let _ = std::fs::create_dir_all(&out_dir);
        let saved_prefs = self.prefs.clone();
        self.execute_pending_action(PendingDiscardAction::LoadExample(0));
        self.prefs.load_address_hex.clear();
        self.prefs.theme = ThemeId::Dracula;
        self.prefs.vim_mode = false;
        self.prefs.show_side_inspector = true;
        self.prefs.font_size = 14.5;
        self.prefs.left_sidebar_width = 212.0;
        self.prefs.right_inspector_width = 440.0;
        self.prefs.diagnostics_height = 120.0;
        self.sim_state = SimState::Idle;
        self.active_tab = InspectorTab::Memory;
        self.mem_view.focus_address(0x2050);
        self.mem_view.goto_input.clear();
        self.mem_view.selected_addr = 0x2050;
        self.mem_view.active_edit = Some((0x2050, CellEditColumn::Hex));
        self.mem_view.edit_buffer = "00".to_string();
        self.mem_view.request_edit_focus = true;
        self.last_synced_theme = None;
        self.showcase_exporter = Some(ShowcaseExporter {
            out_dir,
            saved_prefs,
            stage: 0,
            total_stages: 1,
            align_only: true,
            settle_frames: 0,
            waiting_capture: false,
        });
    }

    fn apply_showcase_stage(&mut self, stage: usize) {
        self.last_synced_theme = None;
        self.pc_pulse_until = None;
        match stage {
            0 => {
                self.prefs.theme = ThemeId::ZT47;
                self.prefs.vim_mode = true;
                self.sim_state = SimState::Idle;
                let pos = line_to_char_index(&self.source, 22) + 1;
                self.cursor_line = 22;
                self.cursor_char_idx = pos;
                self.vim.cursor = pos;
                self.vim.reset_to_normal(&self.source);
                self.pending_editor_cursor_sync = Some(pos);
                self.active_tab = InspectorTab::Memory;
                self.mem_view.focus_address(0x4200);
                self.scroll_editor_to_line = Some(8);
                self.focus_editor_next_frame = true;
                self.statusbar_text =
                    "Stepped addwithcarry.asm to 420Ah (A = 6Ah, B = 46h) — VIM: NORMAL"
                        .to_string();
            }
            1 => {
                self.prefs.theme = ThemeId::Dark;
                self.prefs.vim_mode = true;
                self.sim_state = SimState::Paused;
                self.active_tab = InspectorTab::Trace;
                self.scroll_editor_to_line = Some(8);
                self.statusbar_text =
                    "Paused at 420Ah (line 23) — Live 8085 instruction trace".to_string();
            }
            2 => {
                self.prefs.theme = ThemeId::Light;
                self.prefs.vim_mode = true;
                self.sim_state = SimState::Idle;
                let anchor = line_to_char_index(&self.source, 14);
                let head = line_to_char_index(&self.source, 18) + 1;
                self.vim.mode = VimSubMode::VisualLine;
                self.vim.visual_anchor = anchor;
                self.vim.cursor = head;
                self.cursor_line = 18;
                self.cursor_char_idx = head;
                self.active_tab = InspectorTab::Memory;
                self.mem_view.focus_address(0x4200);
                self.scroll_editor_to_line = Some(8);
                self.focus_editor_next_frame = true;
                self.statusbar_text =
                    "Selected 5 lines (VIM: VISUAL LINE) — High-contrast emerald selection"
                        .to_string();
            }
            _ => {
                self.prefs.theme = ThemeId::HighContrast;
                self.prefs.vim_mode = true;
                self.sim_state = SimState::Paused;
                let pos = line_to_char_index(&self.source, 22) + 1;
                self.cursor_line = 22;
                self.cursor_char_idx = pos;
                self.vim.cursor = pos;
                self.vim.reset_to_normal(&self.source);
                self.pending_editor_cursor_sync = Some(pos);
                self.active_tab = InspectorTab::Memory;
                self.mem_view.focus_address(0x4200);
                self.scroll_editor_to_line = Some(8);
                self.statusbar_text =
                    "High Contrast (#000000 OLED Black) — Paused at 420Ah (line 23)"
                        .to_string();
            }
        }
    }

    fn parse_load_addr_i32(&self) -> i32 {
        let txt = self.prefs.load_address_hex.trim();
        let effective = if txt.is_empty() { "4200h" } else { txt };
        match parse_hex_address(effective) {
            Ok(a) => a as i32,
            Err(_) => -1,
        }
    }

    fn record_undo_snapshot(&mut self, prev: String, prev_cursor: usize) {
        if self.undo_stack.last().map(|(s, _)| s) != Some(&prev) {
            self.undo_stack.push((prev, prev_cursor));
            if self.undo_stack.len() > 120 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
    }

    fn do_undo(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        self.vim_insert_coalescing = false;
        if let Some((prev, prev_cursor)) = self.undo_stack.pop() {
            let cur_cursor = self.cursor_char_idx;
            let cur = std::mem::replace(&mut self.source, prev);
            self.redo_stack.push((cur, cur_cursor));
            self.dirty = true;
            self.cursor_char_idx = prev_cursor.min(self.source.chars().count());
            self.vim.cursor = self.cursor_char_idx;
            if self.prefs.vim_mode {
                self.vim.reset_to_normal(&self.source);
            }
            self.pending_editor_cursor_sync = Some(self.vim.cursor);
        }
    }

    fn do_redo(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        self.vim_insert_coalescing = false;
        if let Some((next, next_cursor)) = self.redo_stack.pop() {
            let cur_cursor = self.cursor_char_idx;
            let cur = std::mem::replace(&mut self.source, next);
            self.undo_stack.push((cur, cur_cursor));
            self.dirty = true;
            self.cursor_char_idx = next_cursor.min(self.source.chars().count());
            self.vim.cursor = self.cursor_char_idx;
            if self.prefs.vim_mode {
                self.vim.reset_to_normal(&self.source);
            }
            self.pending_editor_cursor_sync = Some(self.vim.cursor);
        }
    }

    fn set_vim_mode(&mut self, enable: bool) {
        if self.prefs.vim_mode == enable {
            return;
        }
        self.prefs.vim_mode = enable;
        self.prefs.save();
        self.vim_insert_coalescing = false;
        self.focus_vim_cmd_next_frame = false;
        self.focus_editor_next_frame = true;

        if enable {
            self.vim.cursor = self.cursor_char_idx;
            self.vim.reset_to_normal(&self.source);
            self.vim.status_msg.clear();
            self.pending_editor_cursor_sync = Some(self.vim.cursor);
            self.statusbar_text =
                "Vim Mode ON (NORMAL) — Click VIM button, press Alt+V, or type :novim to turn off"
                    .to_string();
        } else {
            self.vim.mode = VimSubMode::Normal;
            self.vim.cmd_input.clear();
            self.vim.status_msg.clear();
            self.pending_editor_cursor_sync = Some(self.cursor_char_idx);
            self.statusbar_text = "Vim Mode OFF — Standard editor active (Alt+V to enable)".to_string();
        }
    }

    fn apply_vim_step_outcome(
        &mut self,
        ctx: &egui::Context,
        outcome: VimStepOutcome,
        before_edit: String,
        before_cursor: usize,
    ) {
        if outcome.start_insert_coalesce {
            if !self.vim_insert_coalescing {
                self.record_undo_snapshot(before_edit.clone(), before_cursor);
                self.vim_insert_coalescing = true;
            }
            self.dirty |= outcome.text_changed;
        } else if outcome.text_changed {
            if !self.vim_insert_coalescing {
                self.record_undo_snapshot(before_edit, before_cursor);
            }
            self.dirty = true;
        }

        if outcome.finish_insert_coalesce {
            self.vim_insert_coalescing = false;
        }

        if let Some(yanked) = outcome.clipboard_yank {
            ctx.copy_text(yanked);
        }

        if let Some(target_ln) = outcome.scroll_to_line {
            self.cursor_line = target_ln;
            self.scroll_editor_to_line = Some(target_ln);
        }

        if self.vim.mode.is_command_bar() {
            self.focus_vim_cmd_next_frame = true;
        }

        if !self.vim.status_msg.is_empty() {
            self.statusbar_text = self.vim.status_msg.clone();
        }

        if let Some(cmd) = outcome.host_cmd {
            match cmd {
                VimHostCommand::Undo => self.do_undo(),
                VimHostCommand::Redo => self.do_redo(),
                VimHostCommand::Save(Some(explicit_path)) => {
                    let dest = PathBuf::from(explicit_path);
                    match write_atomic_file(&dest, self.source.as_bytes()) {
                        Ok(()) => {
                            self.current_file = Some(dest.clone());
                            self.example_title = None;
                            self.dirty = false;
                            let disp = dest.to_string_lossy().to_string();
                            self.prefs.push_recent_file(&disp);
                            self.statusbar_text = format!("Saved '{}'", disp);
                        }
                        Err(e) => {
                            self.statusbar_text = format!("Save error: {}", e);
                        }
                    }
                }
                VimHostCommand::Save(None) => {
                    self.save_file(false);
                }
                VimHostCommand::Quit { force, save_first } => {
                    if save_first {
                        if self.save_file(false) {
                            self.allow_immediate_close = true;
                        }
                    } else if force {
                        self.dirty = false;
                        self.allow_immediate_close = true;
                    } else {
                        self.request_discard_or_run(PendingDiscardAction::QuitApp);
                    }
                }
                VimHostCommand::NewFile => {
                    self.request_discard_or_run(PendingDiscardAction::NewFile);
                }
                VimHostCommand::OpenDialog => {
                    self.request_discard_or_run(PendingDiscardAction::OpenDialog);
                }
                VimHostCommand::Assemble => {
                    self.assemble_only();
                }
                VimHostCommand::Execute => {
                    self.start_execute();
                }
                VimHostCommand::StartDebug => {
                    self.start_debug();
                }
                VimHostCommand::StopDebug => {
                    self.stop_debug();
                }
                VimHostCommand::ToggleBreakpoint => {
                    self.toggle_breakpoint_at(self.cursor_line);
                }
                VimHostCommand::ClearBreakpoints => {
                    self.breakpoints.clear();
                    self.statusbar_text = "Cleared all breakpoints".to_string();
                }
                VimHostCommand::ShowListing => {
                    self.show_assembler_listing();
                }
                VimHostCommand::ResetAll => {
                    self.reset_all();
                }
                VimHostCommand::OpenHelp => {
                    self.dispatch_action(Action::UserGuide);
                }
                VimHostCommand::DisableVimMode => {
                    self.set_vim_mode(false);
                }
            }
        }
    }

    fn pulse_pc(&mut self) {
        self.pc_pulse_until = Some(Instant::now() + Duration::from_millis(210));
    }

    fn sync_editor_to_pc(&mut self) {
        if let Some(prog) = &self.program {
            if let Some(ln) = prog.source_line_for_addr(self.cpu.reg.pc) {
                self.cursor_line = ln;
                self.scroll_editor_to_line = Some(ln);
            }
        }
        self.selected_trace_seq = if self.cpu.latest_sequence() > 0 {
            Some(self.cpu.latest_sequence())
        } else {
            None
        };
    }

    // ========================================================================
    // File & Example Workflow
    // ========================================================================

    fn request_discard_or_run(&mut self, action: PendingDiscardAction) {
        if self.dirty {
            self.pending_discard = Some(action);
        } else {
            self.execute_pending_action(action);
        }
    }

    fn execute_pending_action(&mut self, action: PendingDiscardAction) {
        match action {
            PendingDiscardAction::NewFile => {
                self.stop_debug();
                self.source = DEFAULT_TEMPLATE_ASM.to_string();
                self.current_file = None;
                self.example_title = None;
                self.dirty = false;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.breakpoints.clear();
                self.diagnostics.clear();
                self.cursor_line = 12;
                self.cursor_char_idx = line_to_char_index(&self.source, 12);
                self.vim.cursor = self.cursor_char_idx;
                self.vim.reset_to_normal(&self.source);
                self.vim_insert_coalescing = false;
                self.pending_editor_cursor_sync = Some(self.vim.cursor);
                self.scroll_editor_to_line = Some(0);
                self.statusbar_text = "New source file created".to_string();
            }
            PendingDiscardAction::OpenDialog => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Open 8085 Assembly File")
                    .add_filter("8085 Assembly (*.asm)", &["asm", "s", "inc"])
                    .add_filter("All Files", &["*"])
                    .pick_file()
                {
                    self.open_path_now(&path);
                }
            }
            PendingDiscardAction::OpenPath(path) => {
                self.open_path_now(&path);
            }
            PendingDiscardAction::LoadExample(idx) => {
                if let Some(ex) = BUNDLED_EXAMPLES.get(idx) {
                    self.stop_debug();
                    self.source = ex.source.replace("\r\n", "\n");
                    self.current_file = None;
                    self.example_title = Some(ex.filename.to_string());
                    self.dirty = false;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.breakpoints = extract_auto_breakpoints(&self.source).into_iter().collect();
                    self.cursor_line = 0;
                    self.cursor_char_idx = 0;
                    self.vim.cursor = 0;
                    self.vim.reset_to_normal(&self.source);
                    self.vim_insert_coalescing = false;
                    self.pending_editor_cursor_sync = Some(0);
                    self.scroll_editor_to_line = Some(0);
                    self.diagnostics.clear();
                    self.statusbar_text = format!("Opened example '{}'", ex.filename);
                }
            }
            PendingDiscardAction::QuitApp => {
                self.allow_immediate_close = true;
            }
        }
    }

    fn open_path_now(&mut self, path: &Path) {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                self.stop_debug();
                self.source = content.replace("\r\n", "\n");
                self.current_file = Some(path.to_path_buf());
                self.example_title = None;
                self.dirty = false;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.breakpoints = extract_auto_breakpoints(&self.source).into_iter().collect();
                self.cursor_line = 0;
                self.cursor_char_idx = 0;
                self.vim.cursor = 0;
                self.vim.reset_to_normal(&self.source);
                self.vim_insert_coalescing = false;
                self.pending_editor_cursor_sync = Some(0);
                self.scroll_editor_to_line = Some(0);
                self.diagnostics.clear();
                let display = path.to_string_lossy().to_string();
                self.prefs.push_recent_file(&display);
                self.statusbar_text = format!("Opened '{}'", display);
            }
            Err(err) => {
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Error,
                    message: format!("Could not open '{}': {}", path.display(), err),
                }];
            }
        }
    }

    fn save_file(&mut self, force_save_as: bool) -> bool {
        let target_path = if !force_save_as {
            if let Some(existing) = &self.current_file {
                Some(existing.clone())
            } else {
                self.pick_save_destination()
            }
        } else {
            self.pick_save_destination()
        };

        let Some(dest) = target_path else {
            return false;
        };

        if let Err(err) = write_atomic_file(&dest, self.source.as_bytes()) {
            self.diagnostics = vec![Diagnostic {
                line: 0,
                level: DiagLevel::Error,
                message: format!("Could not save '{}': {}", dest.display(), err),
            }];
            return false;
        }

        self.current_file = Some(dest.clone());
        self.example_title = None;
        self.dirty = false;
        let display = dest.to_string_lossy().to_string();
        self.prefs.push_recent_file(&display);

        let diags = validate(&self.source, self.parse_load_addr_i32());
        self.statusbar_text = if diags.is_empty() {
            format!("Saved '{}'", display)
        } else {
            format!("Saved '{}' ({} diagnostic(s))", display, diags.len())
        };
        self.diagnostics = diags;
        true
    }

    fn pick_save_destination(&self) -> Option<PathBuf> {
        let default_name = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .or_else(|| self.example_title.clone())
            .unwrap_or_else(|| "program.asm".to_string());

        rfd::FileDialog::new()
            .set_title("Save 8085 Assembly File")
            .set_file_name(&default_name)
            .add_filter("8085 Assembly (*.asm)", &["asm"])
            .add_filter("All Files", &["*"])
            .save_file()
    }

    // ========================================================================
    // Assembler & Debugger Actions
    // ========================================================================

    fn assemble_only(&mut self) -> bool {
        if self.sim_state == SimState::Running {
            return false;
        }
        let load_addr = self.parse_load_addr_i32();
        match assemble(&self.source, load_addr) {
            Ok(prog) => {
                self.prefs.save();
                self.diagnostics = prog.diagnostics.clone();
                prog.load_into_cpu(&mut self.cpu);
                self.cpu.reg.pc = prog.entry_addr;
                self.cpu.halted = false;
                self.cpu.clear_trace();
                self.cpu.clear_stack_frames();
                self.sim_state = SimState::Idle;
                self.statusbar_text =
                    format!("Program assembled successfully at {:04X}h", prog.entry_addr);
                self.program = Some(prog);
                self.pulse_pc();
                true
            }
            Err(errs) => {
                if let Some(first) = errs.first() {
                    if first.line > 0 {
                        self.cursor_line = first.line - 1;
                        self.scroll_editor_to_line = Some(first.line - 1);
                    }
                }
                self.statusbar_text = format!("Assembly failed ({} error(s))", errs.len());
                self.diagnostics = errs;
                false
            }
        }
    }

    fn start_execute(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        if self.sim_state == SimState::Paused {
            self.trace_mode = TraceMode::Run;
            self.first_step_after_resume = true;
            self.sim_state = SimState::Running;
            self.statusbar_text = "Continuing execution...".to_string();
            return;
        }
        if !self.assemble_only() {
            return;
        }
        let entry_bp = self.program.as_ref().and_then(|prog| {
            prog.source_line_for_addr(prog.entry_addr)
                .map(|ln| (prog.entry_addr, ln))
        });
        if let Some((entry_addr, entry_line)) = entry_bp {
            if self.breakpoints.contains(&entry_line) {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                self.statusbar_text =
                    format!("Breakpoint hit at {:04X}h (line {})", entry_addr, entry_line + 1);
                return;
            }
        }
        self.trace_mode = TraceMode::Run;
        self.first_step_after_resume = true;
        self.sim_state = SimState::Running;
        self.statusbar_text = "Running...".to_string();
    }

    fn start_debug(&mut self) {
        if self.sim_state != SimState::Idle {
            return;
        }
        if !self.assemble_only() {
            return;
        }
        self.sim_state = SimState::Paused;
        self.sync_editor_to_pc();
        self.pulse_pc();
        self.statusbar_text =
            format!("Debugging paused at {:04X}h (line {})", self.cpu.reg.pc, self.cursor_line + 1);
    }

    fn step_in(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        if self.sim_state == SimState::Idle {
            self.start_debug();
            return;
        }
        self.trace_mode = TraceMode::StepIn;
        self.first_step_after_resume = true;
        self.run_time_budgeted_slice(Duration::from_millis(8));
    }

    fn step_over(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        if self.sim_state == SimState::Idle {
            self.start_debug();
            return;
        }
        self.trace_mode = TraceMode::StepOver {
            start_sp: self.cpu.reg.sp,
            stepped_call: false,
        };
        self.first_step_after_resume = true;
        self.sim_state = SimState::Running;
        self.run_time_budgeted_slice(Duration::from_millis(6));
    }

    fn step_out(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        if self.sim_state == SimState::Idle {
            self.start_debug();
            return;
        }
        self.trace_mode = TraceMode::StepOut { call_depth: 0 };
        self.first_step_after_resume = true;
        self.sim_state = SimState::Running;
        self.run_time_budgeted_slice(Duration::from_millis(6));
    }

    fn run_to_cursor(&mut self) {
        if self.sim_state == SimState::Running {
            return;
        }
        let target_line = self.cursor_line;

        if self.sim_state == SimState::Paused {
            let Some(prog) = &self.program else {
                return;
            };
            let Some(target_pc) = prog.addr_for_executable_line(target_line) else {
                self.diagnostics = vec![Diagnostic {
                    line: target_line + 1,
                    level: DiagLevel::Error,
                    message: "This line has no executable instruction.".to_string(),
                }];
                return;
            };
            if self.cpu.reg.pc == target_pc {
                return;
            }
            self.trace_mode = TraceMode::RunToAddress(target_pc);
            self.first_step_after_resume = true;
            self.sim_state = SimState::Running;
            return;
        }

        let load_addr = self.parse_load_addr_i32();
        match assemble_to_cursor(&self.source, load_addr, target_line) {
            Ok((prog, target_pc)) => {
                self.prefs.save();
                prog.load_into_cpu(&mut self.cpu);
                self.cpu.reg.pc = prog.entry_addr;
                self.cpu.halted = false;
                self.cpu.clear_trace();
                self.cpu.clear_stack_frames();
                self.program = Some(prog);
                if self.cpu.reg.pc == target_pc {
                    self.sim_state = SimState::Paused;
                    self.sync_editor_to_pc();
                    self.pulse_pc();
                } else {
                    self.trace_mode = TraceMode::RunToAddress(target_pc);
                    self.first_step_after_resume = true;
                    self.sim_state = SimState::Running;
                }
            }
            Err(errs) => {
                self.diagnostics = errs;
            }
        }
    }

    fn pause_execution(&mut self) {
        if self.sim_state == SimState::Running {
            self.sim_state = SimState::Paused;
            self.sync_editor_to_pc();
            self.pulse_pc();
            self.statusbar_text = format!("Paused at {:04X}h", self.cpu.reg.pc);
        }
    }

    fn stop_debug(&mut self) {
        if self.sim_state != SimState::Idle {
            self.sim_state = SimState::Idle;
            self.statusbar_text = "Execution stopped".to_string();
        }
    }

    fn reset_all(&mut self) {
        self.sim_state = SimState::Idle;
        self.cpu.reset_all();
        self.program = None;
        self.selected_trace_seq = None;
        self.diagnostics.clear();
        self.pulse_pc();
        self.statusbar_text = "Reset all registers, flags, I/O ports, and memory".to_string();
    }

    fn show_assembler_listing(&mut self) {
        let load_addr = self.parse_load_addr_i32();
        match assemble(&self.source, load_addr) {
            Ok(prog) => {
                self.listing_text = prog.format_listing();
                self.show_listing_modal = true;
            }
            Err(errs) => {
                self.diagnostics = errs;
            }
        }
    }

    fn toggle_breakpoint_at(&mut self, line_0based: usize) {
        if !self.breakpoints.remove(&line_0based) {
            self.breakpoints.insert(line_0based);
        }
    }

    fn adjust_font_size(&mut self, delta: f32) {
        let next = (self.prefs.font_size + delta).clamp(9.0, 38.0);
        if (next - self.prefs.font_size).abs() > 0.01 {
            self.prefs.font_size = next;
            self.prefs.save();
        }
    }

    fn run_time_budgeted_slice(&mut self, budget: Duration) {
        let Some(prog) = &self.program else {
            self.sim_state = SimState::Idle;
            return;
        };

        let mut bp_mask = [false; 65_536];
        for &ln in &self.breakpoints {
            if let Some(addr) = prog.addr_for_executable_line(ln) {
                bp_mask[addr as usize] = true;
            }
        }

        let start = Instant::now();
        let mut outcome = SliceResult::More;
        while start.elapsed() < budget {
            let batch = match self.trace_mode {
                TraceMode::StepIn => 1,
                _ => 4_096,
            };
            outcome = self.cpu.execute_slice(
                batch,
                &mut self.trace_mode,
                &mut self.first_step_after_resume,
                |pc| prog.addr_to_line[pc as usize] >= 0,
                |pc| bp_mask[pc as usize],
            );
            if outcome != SliceResult::More {
                break;
            }
        }

        match outcome {
            SliceResult::More => {
                self.sim_state = SimState::Running;
            }
            SliceResult::Halted => {
                self.sim_state = SimState::Idle;
                self.selected_trace_seq = Some(self.cpu.latest_sequence());
                self.pulse_pc();
                self.statusbar_text = format!(
                    "Halted cleanly (HLT) after {} instructions ({} T-states)",
                    self.cpu.latest_sequence(),
                    self.cpu.cycles
                );
            }
            SliceResult::PausedBreakpoint(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.statusbar_text = format!("Breakpoint hit at {:04X}h (line {})", pc, ln);
            }
            SliceResult::PausedStep(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.statusbar_text = format!("Paused at {:04X}h (line {})", pc, ln);
            }
            SliceResult::PausedCursor(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.statusbar_text = format!("Reached cursor at {:04X}h (line {})", pc, ln);
            }
            SliceResult::PausedWatchpoint {
                pc,
                instr_addr,
                mem_addr,
                before,
                after,
            } => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let instr_line = self
                    .program
                    .as_ref()
                    .and_then(|p| p.source_line_for_addr(instr_addr))
                    .map(|l| l + 1)
                    .unwrap_or(0);
                let msg = format!(
                    "Watchpoint at {:04X}h hit by {:04X}h ({:02X}h \u{2192} {:02X}h); next PC {:04X}h",
                    mem_addr, instr_addr, before, after, pc
                );
                self.statusbar_text = msg.clone();
                self.diagnostics = vec![Diagnostic {
                    line: instr_line,
                    level: DiagLevel::Warning,
                    message: msg,
                }];
            }
            SliceResult::UnmappedInstruction(pc) => {
                self.sim_state = SimState::Paused;
                self.pulse_pc();
                let msg = format!(
                    "Execution stopped: PC reached unmapped address {:04X}h (missing HLT or invalid branch target).",
                    pc
                );
                self.statusbar_text = msg.clone();
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Error,
                    message: msg,
                }];
            }
            SliceResult::InvalidOpcode { pc, opcode } => {
                self.sim_state = SimState::Paused;
                self.pulse_pc();
                let msg = format!(
                    "Execution stopped: undocumented/invalid 8085 opcode {:02X}h at {:04X}h.",
                    opcode, pc
                );
                self.statusbar_text = msg.clone();
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Error,
                    message: msg,
                }];
            }
        }
    }

    fn dispatch_action(&mut self, action: Action) {
        match action {
            Action::NewFile => self.request_discard_or_run(PendingDiscardAction::NewFile),
            Action::OpenFile => self.request_discard_or_run(PendingDiscardAction::OpenDialog),
            Action::SaveFile => {
                self.save_file(false);
            }
            Action::SaveFileAs => {
                self.save_file(true);
            }
            Action::Assemble => {
                self.assemble_only();
            }
            Action::Execute => {
                self.start_execute();
            }
            Action::StartDebug => {
                self.start_debug();
            }
            Action::StepIn => {
                self.step_in();
            }
            Action::StepOver => {
                self.step_over();
            }
            Action::StepOut => {
                self.step_out();
            }
            Action::RunToCursor => {
                self.run_to_cursor();
            }
            Action::Continue => {
                self.start_execute();
            }
            Action::StopDebug => {
                self.stop_debug();
            }
            Action::ToggleBreakpoint => {
                self.toggle_breakpoint_at(self.cursor_line);
            }
            Action::Watchpoints => {
                self.watchpoints_modal.open = true;
            }
            Action::ShowListing => {
                self.show_assembler_listing();
            }
            Action::ResetAll => {
                self.reset_all();
            }
            Action::FindGoto => {
                self.show_find_bar = !self.show_find_bar;
            }
            Action::ZoomIn => {
                self.adjust_font_size(1.0);
            }
            Action::ZoomOut => {
                self.adjust_font_size(-1.0);
            }
            Action::ToggleVimMode => {
                self.set_vim_mode(!self.prefs.vim_mode);
            }
            Action::UserGuide => {
                if let Err(err) = open_offline_user_guide() {
                    self.diagnostics = vec![Diagnostic {
                        line: 0,
                        level: DiagLevel::Error,
                        message: err,
                    }];
                }
            }
        }
    }

    // ========================================================================
    // Exact C-Version Menu Bar (`File | Reset | Assembler | Debug | View | Help`)
    // ========================================================================

    fn render_menu_bar(&mut self, ui: &mut egui::Ui) {
        let is_running = self.sim_state == SimState::Running;
        let is_paused = self.sim_state == SimState::Paused;
        let is_idle = self.sim_state == SimState::Idle;

        egui::menu::bar(ui, |ui| {
            // 1. File
            ui.menu_button("File", |ui| {
                if ui
                    .add(
                        egui::Button::new("New")
                            .shortcut_text(self.prefs.shortcut_label(Action::NewFile)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::NewFile);
                }
                if ui
                    .add(
                        egui::Button::new("Open...")
                            .shortcut_text(self.prefs.shortcut_label(Action::OpenFile)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::OpenFile);
                }
                if ui.button("Open example...").clicked() {
                    ui.close_menu();
                    self.show_examples_modal = true;
                }
                ui.menu_button("Open Recent", |ui| {
                    if self.prefs.recent_files.is_empty() {
                        ui.label("No recent files");
                    } else {
                        let recents = self.prefs.recent_files.clone();
                        for r in recents {
                            if ui.button(&r).clicked() {
                                ui.close_menu();
                                self.request_discard_or_run(PendingDiscardAction::OpenPath(
                                    PathBuf::from(r),
                                ));
                            }
                        }
                    }
                });
                if ui
                    .add(
                        egui::Button::new("Save")
                            .shortcut_text(self.prefs.shortcut_label(Action::SaveFile)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::SaveFile);
                }
                if ui
                    .add(
                        egui::Button::new("Save As...")
                            .shortcut_text(self.prefs.shortcut_label(Action::SaveFileAs)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::SaveFileAs);
                }
                if ui
                    .add(egui::Button::new("Print / Export Listing...").shortcut_text("Ctrl+P"))
                    .clicked()
                {
                    ui.close_menu();
                    self.export_listing_to_file();
                }
                ui.separator();
                if ui
                    .add(
                        egui::Button::new("Find / Go to Line...")
                            .shortcut_text(self.prefs.shortcut_label(Action::FindGoto)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.show_find_bar = true;
                }
                let vim_sc = self.prefs.shortcut_label(Action::ToggleVimMode);
                if ui
                    .add(
                        egui::Button::new(if self.prefs.vim_mode {
                            "\u{2713} Vim Mode (ON)"
                        } else {
                            "   Vim Mode (OFF)"
                        })
                        .shortcut_text(vim_sc),
                    )
                    .clicked()
                {
                    let next = !self.prefs.vim_mode;
                    ui.close_menu();
                    self.set_vim_mode(next);
                }
                if ui.button("All Themes in Settings...").clicked() {
                    ui.close_menu();
                    self.show_theme_gallery = true;
                }
                if ui.button("Keybindings...").clicked() {
                    ui.close_menu();
                    self.show_keybinds_modal = true;
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Quit").shortcut_text("Ctrl+Q"))
                    .clicked()
                {
                    ui.close_menu();
                    self.request_discard_or_run(PendingDiscardAction::QuitApp);
                }
            });

            // 2. Reset
            ui.menu_button("Reset", |ui| {
                if ui
                    .add_enabled(!is_running, egui::Button::new("Registers"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_registers();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Flags"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_flags();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("IO Ports"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_io();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Memory"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_memory();
                }
                ui.separator();
                if ui
                    .add(
                        egui::Button::new("Reset All")
                            .shortcut_text(self.prefs.shortcut_label(Action::ResetAll)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::ResetAll);
                }
            });

            // 3. Assembler
            ui.menu_button("Assembler", |ui| {
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Assemble")
                            .shortcut_text(self.prefs.shortcut_label(Action::Assemble)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Assemble);
                }
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Execute")
                            .shortcut_text(self.prefs.shortcut_label(Action::Execute)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Execute);
                }
                ui.separator();
                if ui
                    .add(
                        egui::Button::new("Show listing")
                            .shortcut_text(self.prefs.shortcut_label(Action::ShowListing)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::ShowListing);
                }
            });

            // 4. Debug
            ui.menu_button("Debug", |ui| {
                if ui
                    .add_enabled(
                        is_idle,
                        egui::Button::new("Start Debugging")
                            .shortcut_text(self.prefs.shortcut_label(Action::StartDebug)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StartDebug);
                }
                ui.separator();
                if ui
                    .add_enabled(is_running, egui::Button::new("Pause"))
                    .clicked()
                {
                    ui.close_menu();
                    self.pause_execution();
                }
                if ui
                    .add_enabled(
                        is_paused,
                        egui::Button::new("Continue")
                            .shortcut_text(self.prefs.shortcut_label(Action::Continue)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Continue);
                }
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Run to Cursor")
                            .shortcut_text(self.prefs.shortcut_label(Action::RunToCursor)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::RunToCursor);
                }
                if ui
                    .add(
                        egui::Button::new("Memory Watchpoints...")
                            .shortcut_text(self.prefs.shortcut_label(Action::Watchpoints)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.watchpoints_modal.open = true;
                }
                ui.separator();
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Step in")
                            .shortcut_text(self.prefs.shortcut_label(Action::StepIn)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepIn);
                }
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Step over")
                            .shortcut_text(self.prefs.shortcut_label(Action::StepOver)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepOver);
                }
                if ui
                    .add_enabled(
                        !is_running,
                        egui::Button::new("Step out")
                            .shortcut_text(self.prefs.shortcut_label(Action::StepOut)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepOut);
                }
                ui.separator();
                ui.menu_button("Breakpoints", |ui| {
                    if ui
                        .add(
                            egui::Button::new("Toggle breakpoint")
                                .shortcut_text(self.prefs.shortcut_label(Action::ToggleBreakpoint)),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.dispatch_action(Action::ToggleBreakpoint);
                    }
                    ui.separator();
                    if ui
                        .add(
                            egui::Button::new("Clear all breakpoints")
                                .shortcut_text("Ctrl+Shift+B"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.breakpoints.clear();
                    }
                });
                ui.separator();
                if ui
                    .add_enabled(
                        !is_idle,
                        egui::Button::new("Stop execution")
                            .shortcut_text(self.prefs.shortcut_label(Action::StopDebug)),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StopDebug);
                }
            });

            // 5. View
            ui.menu_button("View", |ui| {
                if ui
                    .checkbox(&mut self.prefs.show_side_inspector, "Show/Hide side pane")
                    .changed()
                {
                    self.prefs.save();
                }
                let mut vim_chk = self.prefs.vim_mode;
                if ui
                    .checkbox(
                        &mut vim_chk,
                        format!(
                            "Vim Mode ({})",
                            self.prefs.shortcut_label(Action::ToggleVimMode)
                        ),
                    )
                    .changed()
                {
                    self.set_vim_mode(vim_chk);
                }
                ui.separator();
                if ui
                    .add(
                        egui::Button::new("Undo")
                            .shortcut_text("Ctrl+Z"),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.do_undo();
                }
                if ui
                    .add(
                        egui::Button::new("Redo")
                            .shortcut_text("Ctrl+Y"),
                    )
                    .clicked()
                {
                    ui.close_menu();
                    self.do_redo();
                }
                ui.separator();
                if ui
                    .add(
                        egui::Button::new("Zoom In")
                            .shortcut_text(self.prefs.shortcut_label(Action::ZoomIn)),
                    )
                    .clicked()
                {
                    self.adjust_font_size(1.0);
                }
                if ui
                    .add(
                        egui::Button::new("Zoom Out")
                            .shortcut_text(self.prefs.shortcut_label(Action::ZoomOut)),
                    )
                    .clicked()
                {
                    self.adjust_font_size(-1.0);
                }
                if ui
                    .add(egui::Button::new("Reset Zoom").shortcut_text("Ctrl+0"))
                    .clicked()
                {
                    ui.close_menu();
                    self.prefs.font_size = 14.5;
                    self.prefs.save();
                }
                ui.separator();
                if ui.button("Keybindings...").clicked() {
                    ui.close_menu();
                    self.show_keybinds_modal = true;
                }
                if ui.button("All Themes in Settings...").clicked() {
                    ui.close_menu();
                    self.show_theme_gallery = true;
                }
                ui.separator();
                ui.menu_button("Theme", |ui| {
                    for tid in ThemeId::CORE_5 {
                        if ui
                            .radio(self.prefs.theme == tid, tid.display_name())
                            .clicked()
                        {
                            self.prefs.theme = tid;
                            self.prefs.save();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    for tid in ThemeId::TOP_10_FAMOUS {
                        if ui
                            .radio(self.prefs.theme == tid, tid.display_name())
                            .clicked()
                        {
                            self.prefs.theme = tid;
                            self.prefs.save();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("All Themes in Settings...").clicked() {
                        self.show_theme_gallery = true;
                        ui.close_menu();
                    }
                });
            });

            // 6. Help
            ui.menu_button("Help", |ui| {
                if ui.button("Welcome").clicked() {
                    ui.close_menu();
                    self.show_welcome_modal = true;
                }
                if ui
                    .add(egui::Button::new("Contents").shortcut_text("F1"))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::UserGuide);
                }
                if ui
                    .add(egui::Button::new("Assembler Tutorial").shortcut_text("Ctrl+Shift+T"))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::UserGuide);
                }
                ui.menu_button("Examples", |ui| {
                    for (idx, ex) in BUNDLED_EXAMPLES.iter().enumerate() {
                        if ui
                            .button(format!("{} ({})", ex.title, ex.filename))
                            .clicked()
                        {
                            ui.close_menu();
                            self.request_discard_or_run(PendingDiscardAction::LoadExample(idx));
                        }
                    }
                });
                ui.separator();
                if ui.button("About").clicked() {
                    ui.close_menu();
                    self.show_about_modal = true;
                }
            });
        });
    }

    // ========================================================================
    // Exact C-Version Command Bar (`Open | Save | Examples || Assemble | Run | Debug | Pause | Continue | Step | To Cursor | Stop | Watchpoints | Keybinds`)
    // ========================================================================

    fn render_command_bar(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let is_running = self.sim_state == SimState::Running;
        let is_paused = self.sim_state == SimState::Paused;
        let is_idle = self.sim_state == SimState::Idle;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            if ui
                .button("Open")
                .on_hover_text(format!(
                    "Open a file ({})",
                    self.prefs.shortcut_label(Action::OpenFile)
                ))
                .clicked()
            {
                self.dispatch_action(Action::OpenFile);
            }
            if ui
                .button("Save")
                .on_hover_text(format!(
                    "Save file ({})",
                    self.prefs.shortcut_label(Action::SaveFile)
                ))
                .clicked()
            {
                self.dispatch_action(Action::SaveFile);
            }
            if ui
                .button("Examples")
                .on_hover_text("Open an editable copy of a bundled example program")
                .clicked()
            {
                self.show_examples_modal = true;
            }

            ui.separator();

            if ui
                .add_enabled(!is_running, egui::Button::new("Assemble"))
                .on_hover_text(format!(
                    "Assemble program into memory ({})",
                    self.prefs.shortcut_label(Action::Assemble)
                ))
                .clicked()
            {
                self.dispatch_action(Action::Assemble);
            }

            let run_btn = egui::Button::new(
                RichText::new("Run")
                    .strong()
                    .color(palette.selection_fg),
            )
            .fill(palette.selection_bg)
            .stroke(Stroke::new(1.0_f32, palette.accent));
            if ui
                .add_enabled(!is_running, run_btn)
                .on_hover_text(format!(
                    "Assemble and run program ({})",
                    self.prefs.shortcut_label(Action::Execute)
                ))
                .clicked()
            {
                self.dispatch_action(Action::Execute);
            }

            if ui
                .add_enabled(is_idle, egui::Button::new("Debug"))
                .on_hover_text(format!(
                    "Assemble and start debugging paused at the first instruction ({})",
                    self.prefs.shortcut_label(Action::StartDebug)
                ))
                .clicked()
            {
                self.dispatch_action(Action::StartDebug);
            }

            if ui
                .add_enabled(is_running, egui::Button::new("Pause"))
                .on_hover_text("Pause running execution")
                .clicked()
            {
                self.pause_execution();
            }

            if ui
                .add_enabled(is_paused, egui::Button::new("Continue"))
                .on_hover_text(format!(
                    "Continue paused execution ({})",
                    self.prefs.shortcut_label(Action::Continue)
                ))
                .clicked()
            {
                self.dispatch_action(Action::Continue);
            }

            if ui
                .add_enabled(!is_running, egui::Button::new("Step"))
                .on_hover_text(format!(
                    "Step one instruction ({} Step In, {} Step Over, {} Step Out)",
                    self.prefs.shortcut_label(Action::StepIn),
                    self.prefs.shortcut_label(Action::StepOver),
                    self.prefs.shortcut_label(Action::StepOut)
                ))
                .clicked()
            {
                self.dispatch_action(Action::StepIn);
            }

            if ui
                .add_enabled(!is_running, egui::Button::new("To Cursor"))
                .on_hover_text(format!(
                    "Stop execution before the cursor instruction ({})",
                    self.prefs.shortcut_label(Action::RunToCursor)
                ))
                .clicked()
            {
                self.dispatch_action(Action::RunToCursor);
            }

            if ui
                .add_enabled(!is_idle, egui::Button::new("Stop"))
                .on_hover_text(format!(
                    "Stop debugging ({})",
                    self.prefs.shortcut_label(Action::StopDebug)
                ))
                .clicked()
            {
                self.dispatch_action(Action::StopDebug);
            }

            if ui
                .button("Watchpoints")
                .on_hover_text(format!(
                    "Manage memory write watchpoints ({})",
                    self.prefs.shortcut_label(Action::Watchpoints)
                ))
                .clicked()
            {
                self.watchpoints_modal.open = true;
            }

            if ui
                .button("Keybinds")
                .on_hover_text("View and customize keyboard shortcuts")
                .clicked()
            {
                self.show_keybinds_modal = true;
            }

            // Right-aligned 1-Click Vim Mode Toggle Pill
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let vim_shortcut = self.prefs.shortcut_label(Action::ToggleVimMode);
                if self.prefs.vim_mode {
                    let (fill_col, border_col, txt_col) = match self.vim.mode {
                        VimSubMode::Normal => {
                            (palette.selection_bg, palette.accent, palette.selection_fg)
                        }
                        VimSubMode::Insert => (palette.accent, palette.accent, egui::Color32::BLACK),
                        VimSubMode::Visual | VimSubMode::VisualLine => {
                            (palette.trace_bg, palette.accent, palette.fg)
                        }
                        VimSubMode::Replace => (palette.card_bg, palette.warning, palette.warning),
                        VimSubMode::Command
                        | VimSubMode::SearchForward
                        | VimSubMode::SearchBackward => {
                            (palette.card_bg, palette.accent, palette.accent)
                        }
                    };
                    let pill = egui::Button::new(
                        RichText::new(format!("VIM: {}", self.vim.mode.badge_label()))
                            .monospace()
                            .strong()
                            .size(12.0)
                            .color(txt_col),
                    )
                    .fill(fill_col)
                    .stroke(Stroke::new(1.2_f32, border_col));
                    if ui
                        .add(pill)
                        .on_hover_text(format!(
                            "Vim Mode ON ({}) — Click, press {}, or run :novim to turn OFF",
                            self.vim.mode.badge_label(),
                            vim_shortcut
                        ))
                        .clicked()
                    {
                        self.set_vim_mode(false);
                    }
                } else {
                    let off_btn = egui::Button::new(
                        RichText::new("Vim: OFF")
                            .monospace()
                            .size(12.0)
                            .color(palette.muted_fg),
                    )
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border));
                    if ui
                        .add(off_btn)
                        .on_hover_text(format!(
                            "Click or press {} to turn Vim Mode ON",
                            vim_shortcut
                        ))
                        .clicked()
                    {
                        self.set_vim_mode(true);
                    }
                }
            });
        });
    }

    fn export_listing_to_file(&mut self) {
        let load_addr = self.parse_load_addr_i32();
        let prog = match assemble(&self.source, load_addr) {
            Ok(p) => p,
            Err(errs) => {
                self.diagnostics = errs;
                return;
            }
        };
        let listing = prog.format_listing();
        if let Some(dest) = rfd::FileDialog::new()
            .set_title("Save Assembler Machine-Code Listing")
            .set_file_name("program.lst")
            .add_filter("Assembler Listing (*.lst, *.txt)", &["lst", "txt"])
            .save_file()
        {
            match write_atomic_file(&dest, listing.as_bytes()) {
                Ok(()) => {
                    self.statusbar_text = format!("Saved assembler listing to '{}'", dest.display());
                }
                Err(e) => {
                    self.diagnostics = vec![Diagnostic {
                        line: 0,
                        level: DiagLevel::Error,
                        message: format!("Failed to save listing: {}", e),
                    }];
                }
            }
        }
    }

    fn render_diagnostics_pane(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(
            RichText::new("Diagnostics")
                .strong()
                .size(12.5)
                .color(palette.accent),
        );

        let frame_h = (ui.available_height() - 2.0).max(46.0);
        egui::Frame::NONE
            .fill(palette.editor_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(4))
            .show(ui, |ui| {
                ui.set_height(frame_h);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let w = ui.available_width().max(180.0);
                let c0 = 64.0_f32;
                let c1 = 48.0_f32;
                let c2 = (w - c0 - c1).max(80.0);

                // 3-Column Header (`Level | Line | Assembler Message`) matching `live_workbench.png`
                let hh = 24.0_f32;
                let (h_rect, _) = ui.allocate_exact_size(Vec2::new(w, hh), Sense::hover());
                if ui.is_rect_visible(h_rect) {
                    let p = ui.painter();
                    p.rect_filled(h_rect, 0.0, palette.panel_bg);
                    let mut x = h_rect.left();
                    for (i, &(title, cw)) in [
                        ("Level", c0),
                        ("Line", c1),
                        ("Assembler Message", c2),
                    ]
                    .iter()
                    .enumerate()
                    {
                        p.text(
                            Pos2::new(x + 7.0, h_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            title,
                            FontId::new(12.0, FontFamily::Proportional),
                            palette.fg,
                        );
                        x += cw;
                        if i < 2 {
                            p.line_segment(
                                [Pos2::new(x, h_rect.top()), Pos2::new(x, h_rect.bottom())],
                                Stroke::new(1.0_f32, palette.border),
                            );
                        }
                    }
                    p.line_segment(
                        [
                            Pos2::new(h_rect.left(), h_rect.bottom()),
                            Pos2::new(h_rect.right(), h_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, palette.border),
                    );
                }

                let scroll_h = (frame_h - hh - 2.0).max(20.0);
                egui::ScrollArea::vertical()
                    .id_salt("zt47_diag_table_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let rw = ui.available_width().max(160.0);
                        let mut jump_line = None;
                        for d in &self.diagnostics {
                            let (lvl_txt, col) = match d.level {
                                DiagLevel::Error => ("Error", palette.error),
                                DiagLevel::Warning => ("Warning", palette.warning),
                                DiagLevel::Info => ("Info", palette.accent),
                            };
                            let ln_txt = if d.line > 0 {
                                d.line.to_string()
                            } else {
                                String::new()
                            };
                            let (r_rect, r_resp) =
                                ui.allocate_exact_size(Vec2::new(rw, 21.0), Sense::click());
                            if ui.is_rect_visible(r_rect) {
                                let p = ui.painter();
                                if r_resp.hovered() {
                                    p.rect_filled(r_rect, 0.0, palette.changed_bg);
                                }
                                p.text(
                                    Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    lvl_txt,
                                    FontId::new(12.0, FontFamily::Proportional),
                                    col,
                                );
                                p.text(
                                    Pos2::new(r_rect.left() + c0 + 7.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    ln_txt,
                                    FontId::new(12.0, FontFamily::Monospace),
                                    palette.fg,
                                );
                                p.text(
                                    Pos2::new(r_rect.left() + c0 + c1 + 7.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &d.message,
                                    FontId::new(12.0, FontFamily::Proportional),
                                    palette.fg,
                                );
                            }
                            if r_resp.clicked() && d.line > 0 {
                                jump_line = Some(d.line - 1);
                            }
                        }
                        if let Some(target_ln) = jump_line {
                            self.cursor_line = target_ln;
                            let target_char = line_to_char_index(&self.source, target_ln);
                            self.cursor_char_idx = target_char;
                            self.vim.cursor = target_char;
                            self.pending_editor_cursor_sync = Some(target_char);
                            self.scroll_editor_to_line = Some(target_ln);
                            self.focus_editor_next_frame = true;
                        }
                    });
            });
    }

    fn render_modals(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        // 1. Write Data to Memory Modal
        if self.bulk_modal.open {
            let mut keep_open = true;
            let mut commit_now = false;
            egui::Window::new("Write Data to Memory")
                .open(&mut keep_open)
                .collapsible(false)
                .resizable(true)
                .default_width(430.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = 25.0;
                        ui.label("Start Address (Hex):");
                        let bulk_addr_hint = format!("{:04X}h", self.bulk_modal.default_addr);
                        styled_singleline_edit(
                            ui,
                            ui.make_persistent_id("zt47_bulk_start_addr_input"),
                            &mut self.bulk_modal.addr_input,
                            96.0,
                            25.0,
                            FontId::new(13.0, FontFamily::Monospace),
                            &bulk_addr_hint,
                            7,
                            palette,
                            false,
                        );
                        ui.separator();
                        ui.label("Format:");
                        ui.selectable_value(
                            &mut self.bulk_modal.format,
                            BulkMemoryFormat::Hex,
                            "Hex",
                        );
                        ui.selectable_value(
                            &mut self.bulk_modal.format,
                            BulkMemoryFormat::Decimal,
                            "Decimal",
                        );
                        ui.selectable_value(
                            &mut self.bulk_modal.format,
                            BulkMemoryFormat::Text,
                            "UTF-8 Text",
                        );
                    });

                    let hint = match self.bulk_modal.format {
                        BulkMemoryFormat::Hex => "2A FF 00 1B  (spaces or commas)",
                        BulkMemoryFormat::Decimal => "42, 255, 0, 27",
                        BulkMemoryFormat::Text => "Hello 8085!",
                    };
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut self.bulk_modal.data_input)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY)
                            .hint_text(
                                RichText::new(hint)
                                    .font(FontId::new(13.0, FontFamily::Monospace))
                                    .color(blend(palette.editor_bg, palette.fg, 0.44)),
                            )
                            .font(FontId::new(13.0, FontFamily::Monospace)),
                    );

                    let bulk_addr_str = if self.bulk_modal.addr_input.trim().is_empty() {
                        format!("{:04X}h", self.bulk_modal.default_addr)
                    } else {
                        self.bulk_modal.addr_input.trim().to_string()
                    };
                    let validation = parse_hex_address(&bulk_addr_str).and_then(|sa| {
                        parse_bulk_memory_data(
                            sa,
                            self.bulk_modal.format,
                            &self.bulk_modal.data_input,
                        )
                        .map(|bytes| (sa, bytes))
                    });

                    ui.add_space(4.0);
                    match &validation {
                        Ok((sa, bytes)) => {
                            let end_addr = sa.saturating_add((bytes.len() - 1) as u16);
                            ui.label(
                                RichText::new(format!(
                                    "Ready: {} byte{} \u{2192} {:04X}h..{:04X}h (Ctrl+Enter to write)",
                                    bytes.len(),
                                    if bytes.len() == 1 { "" } else { "s" },
                                    sa,
                                    end_addr
                                ))
                                .monospace()
                                .color(palette.accent),
                            );
                        }
                        Err(err) => {
                            ui.label(RichText::new(err).size(12.0).color(palette.error));
                        }
                    }

                    if ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter))
                        && validation.is_ok()
                    {
                        commit_now = true;
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(validation.is_ok(), egui::Button::new("Write to Memory"))
                            .clicked()
                        {
                            commit_now = true;
                        }
                        if ui.button("Cancel").clicked() {
                            self.bulk_modal.open = false;
                        }
                    });

                    if commit_now {
                        if let Ok((sa, bytes)) = validation {
                            self.cpu.load_block(sa, &bytes);
                            self.mem_view.focus_address(sa);
                            self.active_tab = InspectorTab::Memory;
                            self.statusbar_text =
                                format!("Wrote {} byte(s) starting at {:04X}h", bytes.len(), sa);
                            self.bulk_modal.open = false;
                        }
                    }
                });
            if !keep_open {
                self.bulk_modal.open = false;
            }
        }

        // 2. Assembler Machine-Code Listing Modal (Ctrl+L)
        if self.show_listing_modal {
            let mut open = true;
            let mut do_export = false;
            egui::Window::new("Assembler Listing")
                .open(&mut open)
                .resizable(true)
                .default_size([640.0, 440.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Save to file").clicked() {
                            do_export = true;
                        }
                        if ui.button("Copy to Clipboard").clicked() {
                            ctx.copy_text(self.listing_text.clone());
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut ro_view = self.listing_text.as_str();
                            ui.add(
                                egui::TextEdit::multiline(&mut ro_view)
                                    .font(FontId::new(12.5, FontFamily::Monospace))
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
            if !open {
                self.show_listing_modal = false;
            }
            if do_export {
                self.export_listing_to_file();
            }
        }

        // 3. Memory Watchpoints Modal (Ctrl+Shift+W)
        if self.watchpoints_modal.open {
            let mut open = true;
            egui::Window::new("Memory Watchpoints")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(390.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Pause CPU execution immediately whenever an instruction writes to a watched RAM address.")
                            .size(12.0)
                            .color(palette.muted_fg),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = 25.0;
                        ui.label("Address:");
                        let resp = styled_singleline_edit(
                            ui,
                            ui.make_persistent_id("zt47_watchpoint_addr_input"),
                            &mut self.watchpoints_modal.new_addr_input,
                            90.0,
                            25.0,
                            FontId::new(12.5, FontFamily::Monospace),
                            "FFFFh",
                            7,
                            palette,
                            false,
                        );
                        if resp.changed() {
                            self.watchpoints_modal.error = None;
                        }
                        if ui.button("Add Watchpoint").clicked() {
                            let wp_raw = if self.watchpoints_modal.new_addr_input.trim().is_empty()
                            {
                                "FFFFh"
                            } else {
                                self.watchpoints_modal.new_addr_input.trim()
                            };
                            match parse_hex_address(wp_raw) {
                                Ok(addr) => {
                                    self.cpu.set_watchpoint_state(addr, WatchpointState::Enabled);
                                    self.watchpoints_modal.error = None;
                                }
                                Err(e) => self.watchpoints_modal.error = Some(e),
                            }
                        }
                        if ui.button("Clear All").clicked() {
                            self.cpu.clear_watchpoints();
                        }
                    });
                    if let Some(err) = &self.watchpoints_modal.error {
                        ui.label(RichText::new(err).color(palette.error));
                    }
                    ui.separator();

                    let items = self.cpu.list_watchpoint_states();
                    if items.is_empty() {
                        ui.label(
                            RichText::new("No watchpoints configured.").color(palette.muted_fg),
                        );
                    } else {
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            for (addr, st) in items {
                                let mut enabled = st == WatchpointState::Enabled;
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut enabled, "").changed() {
                                        self.cpu.set_watchpoint_state(
                                            addr,
                                            if enabled {
                                                WatchpointState::Enabled
                                            } else {
                                                WatchpointState::Disabled
                                            },
                                        );
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{:04X}h ({})  = {:02X}h",
                                            addr,
                                            addr,
                                            self.cpu.peek_mem(addr)
                                        ))
                                        .monospace(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Remove").clicked() {
                                                self.cpu
                                                    .set_watchpoint_state(addr, WatchpointState::None);
                                            }
                                            if ui.small_button("View").clicked() {
                                                self.active_tab = InspectorTab::Memory;
                                                self.mem_view.focus_address(addr);
                                            }
                                        },
                                    );
                                });
                            }
                        });
                    }
                });
            if !open {
                self.watchpoints_modal.open = false;
            }
        }

        // 4. Keybindings Remap Dialog
        if self.show_keybinds_modal {
            let mut open = true;
            if let Some(target_act) = self.capturing_keybind_for {
                ctx.input(|i| {
                    if i.key_pressed(Key::Escape) {
                        self.capturing_keybind_for = None;
                    } else {
                        for ev in &i.events {
                            if let egui::Event::Key {
                                key,
                                pressed: true,
                                modifiers,
                                ..
                            } = ev
                            {
                                let chord = KeyChord {
                                    key: *key,
                                    ctrl: modifiers.command || modifiers.ctrl,
                                    shift: modifiers.shift,
                                    alt: modifiers.alt,
                                };
                                self.prefs.set_keybind(target_act, chord);
                                self.capturing_keybind_for = None;
                                break;
                            }
                        }
                    }
                });
            }

            egui::Window::new("Keybindings")
                .open(&mut open)
                .resizable(true)
                .default_size([460.0, 420.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(
                                "Click any shortcut button to press a new key combination.",
                            )
                            .size(12.0)
                            .color(palette.muted_fg),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Reset Defaults").clicked() {
                                self.prefs.reset_keybinds();
                                self.capturing_keybind_for = None;
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("zt47_keybinds_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([20.0, 6.0])
                            .show(ui, |ui| {
                                for act in Action::ALL {
                                    ui.label(act.label());
                                    let is_cap = self.capturing_keybind_for == Some(act);
                                    let btn_txt = if is_cap {
                                        "Press key... (Esc cancels)".to_string()
                                    } else {
                                        self.prefs.shortcut_label(act)
                                    };
                                    if ui
                                        .button(RichText::new(btn_txt).monospace().strong())
                                        .clicked()
                                    {
                                        self.capturing_keybind_for = Some(act);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
            if !open {
                self.show_keybinds_modal = false;
                self.capturing_keybind_for = None;
            }
        }

        // 5. Exact C-Version 25-Theme Settings Dialog (`Swatch | Theme | Category | Status`)
        if self.show_theme_gallery {
            let mut open = true;
            let mut close_now = false;
            egui::Window::new("Theme Settings — ZT47-8085-Sim")
                .open(&mut open)
                .resizable(true)
                .default_size([560.0, 480.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(
                            "All 25 built-in themes (Core, Top 10 Famous, and Studio). Click any theme to preview and apply immediately.",
                        )
                        .size(12.0)
                        .color(palette.muted_fg),
                    );
                    let filter_w = ui.available_width().max(160.0);
                    styled_singleline_edit(
                        ui,
                        ui.make_persistent_id("zt47_theme_filter_input"),
                        &mut self.theme_filter,
                        filter_w,
                        26.0,
                        FontId::new(12.5, FontFamily::Proportional),
                        "Filter 25 themes by name or category...",
                        8,
                        palette,
                        false,
                    );

                    let filt = self.theme_filter.trim().to_ascii_lowercase();
                    let list_h = (ui.available_height() - 42.0).max(160.0);
                    egui::Frame::NONE
                        .fill(palette.editor_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(4))
                        .show(ui, |ui| {
                            ui.set_height(list_h);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let tw = ui.available_width().max(320.0);
                            let c0 = 64.0_f32;
                            let c1 = (tw - 64.0 - 130.0 - 80.0).max(110.0);
                            let c2 = 130.0_f32;
                            let c3 = 80.0_f32;

                            // Table header
                            let (hr, _) = ui.allocate_exact_size(Vec2::new(tw, 25.0), Sense::hover());
                            if ui.is_rect_visible(hr) {
                                let p = ui.painter();
                                p.rect_filled(hr, 0.0, palette.panel_bg);
                                let mut x = hr.left();
                                for (idx, &(t, w)) in [
                                    ("Swatch", c0),
                                    ("Theme", c1),
                                    ("Category", c2),
                                    ("Status", c3),
                                ]
                                .iter()
                                .enumerate()
                                {
                                    p.text(
                                        Pos2::new(x + 8.0, hr.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        t,
                                        FontId::new(12.0, FontFamily::Proportional),
                                        palette.fg,
                                    );
                                    x += w;
                                    if idx < 3 {
                                        p.line_segment(
                                            [Pos2::new(x, hr.top()), Pos2::new(x, hr.bottom())],
                                            Stroke::new(1.0_f32, palette.border),
                                        );
                                    }
                                }
                                p.line_segment(
                                    [
                                        Pos2::new(hr.left(), hr.bottom()),
                                        Pos2::new(hr.right(), hr.bottom()),
                                    ],
                                    Stroke::new(1.0_f32, palette.border),
                                );
                            }

                            egui::ScrollArea::vertical()
                                .max_height(list_h - 27.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    let rw = ui.available_width().max(300.0);
                                    for tid in ThemeId::ALL {
                                        if !filt.is_empty()
                                            && !tid
                                                .display_name()
                                                .to_ascii_lowercase()
                                                .contains(&filt)
                                            && !tid.category().to_ascii_lowercase().contains(&filt)
                                        {
                                            continue;
                                        }
                                        let tpal = tid.palette(self.os_prefers_dark);
                                        let active = self.prefs.theme == tid;
                                        let (rr, resp) = ui.allocate_exact_size(
                                            Vec2::new(rw, 26.0),
                                            Sense::click(),
                                        );
                                        if ui.is_rect_visible(rr) {
                                            let p = ui.painter();
                                            let bg = if active {
                                                palette.selection_bg
                                            } else if resp.hovered() {
                                                palette.changed_bg
                                            } else {
                                                palette.editor_bg
                                            };
                                            let fg = if active {
                                                palette.selection_fg
                                            } else {
                                                palette.fg
                                            };
                                            p.rect_filled(rr, 0.0, bg);

                                            // Swatch pill
                                            let sw = Rect::from_center_size(
                                                Pos2::new(rr.left() + 26.0, rr.center().y),
                                                Vec2::new(34.0, 16.0),
                                            );
                                            p.rect_filled(sw, CornerRadius::same(4), tpal.panel_bg);
                                            p.rect_stroke(
                                                sw,
                                                CornerRadius::same(4),
                                                Stroke::new(1.0_f32, tpal.border),
                                                egui::StrokeKind::Inside,
                                            );
                                            p.circle_filled(sw.center(), 4.5, tpal.accent);

                                            p.text(
                                                Pos2::new(rr.left() + c0 + 8.0, rr.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                tid.display_name(),
                                                FontId::new(12.5, FontFamily::Proportional),
                                                fg,
                                            );
                                            p.text(
                                                Pos2::new(
                                                    rr.left() + c0 + c1 + 8.0,
                                                    rr.center().y,
                                                ),
                                                egui::Align2::LEFT_CENTER,
                                                tid.category(),
                                                FontId::new(12.0, FontFamily::Proportional),
                                                if active { fg } else { palette.muted_fg },
                                            );
                                            if active {
                                                p.text(
                                                    Pos2::new(
                                                        rr.left() + c0 + c1 + c2 + 8.0,
                                                        rr.center().y,
                                                    ),
                                                    egui::Align2::LEFT_CENTER,
                                                    "Active",
                                                    FontId::new(12.0, FontFamily::Proportional),
                                                    fg,
                                                );
                                            }
                                        }
                                        if resp.clicked() {
                                            self.prefs.theme = tid;
                                            self.prefs.save();
                                        }
                                    }
                                });
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Restore ZT47 Default").clicked() {
                            self.prefs.theme = ThemeId::ZT47;
                            self.prefs.save();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            if !open || close_now {
                self.show_theme_gallery = false;
            }
        }

        // 6. Bundled Examples Picker Dialog (Toolbar `Examples` / `File -> Open example...`)
        if self.show_examples_modal {
            let mut open = true;
            let mut picked_idx = None;
            egui::Window::new("Open Bundled 8085 Example Program")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(450.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Select an example program to open as a safe editable copy:")
                            .size(12.0)
                            .color(palette.muted_fg),
                    );
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for (idx, ex) in BUNDLED_EXAMPLES.iter().enumerate() {
                            let btn = egui::Button::new(
                                RichText::new(format!("{}   ({})", ex.title, ex.filename))
                                    .size(12.5),
                            )
                            .min_size(Vec2::new(ui.available_width(), 28.0));
                            if ui.add(btn).clicked() {
                                picked_idx = Some(idx);
                            }
                        }
                    });
                });
            if let Some(idx) = picked_idx {
                self.show_examples_modal = false;
                self.request_discard_or_run(PendingDiscardAction::LoadExample(idx));
            } else if !open {
                self.show_examples_modal = false;
            }
        }

        // 7. On-Demand `Help -> Welcome` Dialog (matching `create_window_start` in `src/interface.c`)
        if self.show_welcome_modal {
            let mut open = true;
            let mut close_now = false;
            egui::Window::new("Welcome to ZT47-8085-Sim")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label(RichText::new("What do you want to do now?").strong());
                    ui.separator();
                    ui.label("1. How to use this simulator?");
                    if ui.button("Tutorial & User Guide (F1)").clicked() {
                        close_now = true;
                        self.dispatch_action(Action::UserGuide);
                    }
                    ui.add_space(6.0);
                    ui.label("2. Open an existing assembly program.");
                    ui.horizontal(|ui| {
                        if ui.button("Open program...").clicked() {
                            close_now = true;
                            self.dispatch_action(Action::OpenFile);
                        }
                        if ui.button("Open example...").clicked() {
                            close_now = true;
                            self.show_examples_modal = true;
                        }
                    });
                    ui.separator();
                    if ui.button("Close").clicked() {
                        close_now = true;
                    }
                });
            if !open || close_now {
                self.show_welcome_modal = false;
            }
        }

        // 8. About Dialog
        if self.show_about_modal {
            let mut open = true;
            egui::Window::new("About ZT47-8085-Sim")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(390.0)
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        if let Some(tex) = &self.logo_texture {
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(egui::Vec2::new(96.0, 96.0)),
                            );
                        }
                        ui.add_space(6.0);
                        ui.heading(RichText::new("ZT47-8085-Sim").strong().color(palette.accent));
                        ui.label(RichText::new("v1.5.0").strong());
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Intel 8085 simulator and debugger, based on GNUSim8085.\n100% Pure-Rust Native Edition — 25 Built-In Themes, Resizable Workbench & 1-Click Vim Mode.",
                            )
                            .size(12.0)
                            .color(palette.muted_fg),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Copyright (C) 2003 Sridhar Ratnakumar & ZT47 Contributors\nLicensed under GNU GPL v2.0 or later",
                            )
                            .size(11.0)
                            .color(palette.muted_fg),
                        );
                    });
                });
            if !open {
                self.show_about_modal = false;
            }
        }

        // 9. Unsaved Changes Confirmation Dialog
        if let Some(pending) = self.pending_discard.clone() {
            egui::Window::new("Save your changes?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Unsaved assembly changes will be lost if you discard them.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() && self.save_file(false) {
                            self.pending_discard = None;
                            self.execute_pending_action(pending.clone());
                        }
                        if ui
                            .button(RichText::new("Discard").color(palette.error))
                            .clicked()
                        {
                            self.dirty = false;
                            self.pending_discard = None;
                            self.execute_pending_action(pending);
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_discard = None;
                        }
                    });
                });
        }
    }
}

/// Paint and interact with a `7px` GtkPaned-style vertical or horizontal resize splitter.
fn interact_paned_splitter(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    vertical_bar: bool,
    palette: &ThemePalette,
) -> (f32, bool) {
    let id = ui.make_persistent_id(id_salt);
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let active = resp.hovered() || resp.dragged();

    if active {
        ui.ctx().set_cursor_icon(if vertical_bar {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if active {
            blend(palette.panel_bg, palette.accent, 0.18)
        } else {
            palette.panel_bg
        };
        let line_col = if active {
            palette.accent
        } else {
            palette.border
        };
        p.rect_filled(rect, 0.0, bg);
        if vertical_bar {
            let cx = rect.center().x;
            p.line_segment(
                [Pos2::new(cx, rect.top()), Pos2::new(cx, rect.bottom())],
                Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, line_col),
            );
        } else {
            let cy = rect.center().y;
            p.line_segment(
                [Pos2::new(rect.left(), cy), Pos2::new(rect.right(), cy)],
                Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, line_col),
            );
        }
    }

    let delta = if resp.dragged() {
        if vertical_bar {
            resp.drag_delta().x
        } else {
            resp.drag_delta().y
        }
    } else {
        0.0
    };
    (delta, resp.drag_stopped())
}

fn write_atomic_file(dest: &Path, content: &[u8]) -> Result<(), String> {
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let file_name = dest
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "program.asm".to_string());
    let tmp_path = parent.join(format!(".{}.zt47tmp", file_name));

    std::fs::write(&tmp_path, content).map_err(|e| e.to_string())?;
    match std::fs::rename(&tmp_path, dest) {
        Ok(()) => Ok(()),
        Err(_) => match std::fs::write(dest, content) {
            Ok(()) => {
                let _ = std::fs::remove_file(&tmp_path);
                Ok(())
            }
            Err(err) => {
                let _ = std::fs::remove_file(&tmp_path);
                Err(err.to_string())
            }
        },
    }
}

impl eframe::App for Zt47StudioApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_immediate_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_discard = Some(PendingDiscardAction::QuitApp);
        }
        if self.allow_immediate_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let palette = self.current_palette();
        if self.last_synced_theme != Some((self.prefs.theme, self.os_prefers_dark))
            || !self.taskbar_icon_bound
        {
            apply_palette_to_egui(ctx, &palette);
            sync_native_window_chrome(
                frame,
                palette.caption_bg,
                palette.caption_fg,
                palette.caption_border,
                palette.is_dark,
                &mut self.taskbar_icon_bound,
                APP_USER_MODEL_ID,
            );
            self.last_synced_theme = Some((self.prefs.theme, self.os_prefers_dark));
        }

        // Window title matching C version (`ZT47-8085-Sim` when clean untitled, or `ZT47-8085-Sim — file.asm`)
        let title = if let Some(p) = &self.current_file {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "program.asm".to_string());
            format!(
                "ZT47-8085-Sim — {}{}",
                name,
                if self.dirty { " *" } else { "" }
            )
        } else if let Some(ex) = &self.example_title {
            format!(
                "ZT47-8085-Sim — {}{}",
                ex,
                if self.dirty { " *" } else { "" }
            )
        } else if self.dirty {
            "ZT47-8085-Sim *".to_string()
        } else {
            "ZT47-8085-Sim".to_string()
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        // Global keyboard shortcuts
        if self.capturing_keybind_for.is_none() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num0)) {
                self.prefs.font_size = 14.5;
                self.prefs.save();
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
                self.request_discard_or_run(PendingDiscardAction::QuitApp);
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)) {
                self.export_listing_to_file();
            } else if ctx.input_mut(|i| {
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::B)
            }) {
                self.breakpoints.clear();
            } else if ctx.input_mut(|i| {
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T)
            }) {
                self.dispatch_action(Action::UserGuide);
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
                self.show_find_bar = true;
            } else if let Some(act) = self.prefs.poll_triggered_action(ctx) {
                self.dispatch_action(act);
            }
        }

        if self.sim_state == SimState::Running {
            self.run_time_budgeted_slice(Duration::from_millis(6));
            ctx.request_repaint();
        }

        let pc_pulse_active = if let Some(until) = self.pc_pulse_until {
            let now = Instant::now();
            if now < until {
                ctx.request_repaint_after(until - now);
                true
            } else {
                self.pc_pulse_until = None;
                false
            }
        } else {
            false
        };

        // 1. Top Menu Bar (exact borderless GTK menubar row)
        egui::TopBottomPanel::top("zt47_menubar_panel")
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(6, 3)),
            )
            .show(ctx, |ui| {
                self.render_menu_bar(ui);
            });

        // 2. Top Command Bar (`.zt47-command-bar` with top & bottom 1px borders)
        egui::TopBottomPanel::top("zt47_command_bar_panel")
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                self.render_command_bar(ui, &palette);
            });

        // 3. Bottom Status Bar (`.zt47-statusbar`)
        egui::TopBottomPanel::bottom("zt47_bottom_statusbar")
            .exact_height(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.statusbar_text)
                            .size(11.5)
                            .color(palette.muted_fg),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let vim_lbl = if self.prefs.vim_mode {
                            format!("VIM: {}", self.vim.mode.badge_label())
                        } else {
                            "Vim: OFF".to_string()
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(vim_lbl)
                                        .monospace()
                                        .size(11.0)
                                        .color(if self.prefs.vim_mode {
                                            palette.accent
                                        } else {
                                            palette.muted_fg
                                        }),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Click or press Alt+V to toggle Vim Mode")
                            .clicked()
                        {
                            self.set_vim_mode(!self.prefs.vim_mode);
                        }
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "Ln {}, Col {}",
                                self.cursor_line + 1,
                                self.cursor_col + 1
                            ))
                            .monospace()
                            .size(11.0)
                            .color(palette.muted_fg),
                        );
                        if self.prefs.vim_mode {
                            let pend = self.vim.pending_display();
                            if !pend.is_empty() {
                                ui.separator();
                                ui.label(
                                    RichText::new(pend)
                                        .monospace()
                                        .strong()
                                        .size(11.0)
                                        .color(palette.warning),
                                );
                            }
                        }
                    });
                });
            });

        // 4. Main Workbench (`outer_split`, `workspace_pane`, and `center_split` — ALL 3 freely resizable!)
        let mut panel_actions = PanelActions::default();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(palette.panel_bg))
            .show(ctx, |ui| {
                let wb_rect = ui.available_rect_before_wrap();
                let split_thick = 7.0_f32;
                let total_w = wb_rect.width().max(480.0);
                let total_h = wb_rect.height().max(260.0);

                // Compute horizontal column rects: [Left Sidebar] |split1| [Center Box] |split2| [Right Inspector]
                let (left_rect_opt, split1_opt, rem_left_x, rem_w) = if self.prefs.show_side_inspector {
                    let max_left = (total_w - 420.0).max(160.0);
                    self.prefs.left_sidebar_width =
                        self.prefs.left_sidebar_width.clamp(155.0, max_left);
                    let lw = self.prefs.left_sidebar_width;
                    let l_rect = Rect::from_min_size(wb_rect.min, Vec2::new(lw, total_h));
                    let s1_rect = Rect::from_min_size(
                        Pos2::new(wb_rect.left() + lw, wb_rect.top()),
                        Vec2::new(split_thick, total_h),
                    );
                    let rx = wb_rect.left() + lw + split_thick;
                    let rw = (wb_rect.right() - rx).max(320.0);
                    (Some(l_rect), Some(s1_rect), rx, rw)
                } else {
                    (None, None, wb_rect.left(), total_w)
                };

                let max_right = (rem_w - 220.0 - split_thick).max(200.0);
                self.prefs.right_inspector_width =
                    self.prefs.right_inspector_width.clamp(200.0, max_right);
                let right_w = self.prefs.right_inspector_width;
                let center_w = (rem_w - right_w - split_thick).max(180.0);

                let center_rect = Rect::from_min_size(
                    Pos2::new(rem_left_x, wb_rect.top()),
                    Vec2::new(center_w, total_h),
                );
                let split2_rect = Rect::from_min_size(
                    Pos2::new(center_rect.right(), wb_rect.top()),
                    Vec2::new(split_thick, total_h),
                );
                let right_rect = Rect::from_min_size(
                    Pos2::new(split2_rect.right(), wb_rect.top()),
                    Vec2::new(right_w, total_h),
                );

                // --- A. Render Left Registers / Flags / Utilities Sidebar ---
                if let Some(l_rect) = left_rect_opt {
                    let inner_l = l_rect.shrink2(Vec2::new(8.0, 6.0));
                    let mut left_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner_l)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    left_ui.set_clip_rect(l_rect);
                    let status_word = match self.sim_state {
                        SimState::Idle => {
                            if self.cpu.halted {
                                "Halted"
                            } else {
                                "Ready"
                            }
                        }
                        SimState::Paused => "Paused",
                        SimState::Running => "Running",
                    };
                    show_cpu_inspector(
                        &mut left_ui,
                        &mut self.cpu,
                        self.program.is_some(),
                        status_word,
                        &palette,
                        pc_pulse_active,
                        self.sim_state == SimState::Running,
                        self.sim_state == SimState::Paused,
                        &mut self.quick_poke,
                        &mut panel_actions,
                    );
                }

                // --- B. Interact with Splitter 1 (`outer_split`) ---
                if let Some(s1_rect) = split1_opt {
                    let (dx, stopped) = interact_paned_splitter(
                        ui,
                        s1_rect,
                        "zt47_outer_split_drag",
                        true,
                        &palette,
                    );
                    if dx.abs() > 0.0 {
                        self.prefs.left_sidebar_width =
                            (self.prefs.left_sidebar_width + dx).clamp(155.0, (total_w - 420.0).max(160.0));
                    }
                    if stopped {
                        self.prefs.save();
                    }
                }

                // --- C. Render Center Box (`Load address` + `center_split` [Editor / Diagnostics]) ---
                {
                    let inner_c = center_rect.shrink2(Vec2::new(8.0, 6.0));
                    let mut center_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner_c)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    center_ui.set_clip_rect(center_rect);

                    // 1. Top `Load address  [ 4200h ]` bar (exact match to `live_workbench.png`)
                    center_ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.spacing_mut().interact_size.y = 25.0;
                        ui.label(RichText::new("Load address").size(12.5));
                        let load_valid = self.prefs.load_address_hex.trim().is_empty()
                            || parse_hex_address(&self.prefs.load_address_hex).is_ok();
                        let resp = ui
                            .add_enabled_ui(self.sim_state != SimState::Running, |ui| {
                                styled_singleline_edit(
                                    ui,
                                    ui.make_persistent_id("zt47_load_addr_input"),
                                    &mut self.prefs.load_address_hex,
                                    88.0,
                                    25.0,
                                    FontId::new(12.5, FontFamily::Monospace),
                                    "4200h",
                                    7,
                                    &palette,
                                    false,
                                )
                            })
                            .inner;
                        if resp.changed() && load_valid {
                            self.prefs.save();
                        }
                        if !load_valid {
                            ui.label(RichText::new("!").strong().color(palette.error))
                                .on_hover_text("Load address must be 0000h–FFFFh");
                        }
                    });
                    center_ui.add_space(4.0);

                    // Optional Find / Go-to-Line bar
                    if self.show_find_bar {
                        egui::Frame::NONE
                            .fill(palette.card_bg)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(&mut center_ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().interact_size.y = 24.0;
                                    ui.label("Find:");
                                    let f_resp = styled_singleline_edit(
                                        ui,
                                        ui.make_persistent_id("zt47_find_query_input"),
                                        &mut self.find_query,
                                        146.0,
                                        24.0,
                                        FontId::new(12.5, FontFamily::Proportional),
                                        "Search...",
                                        6,
                                        &palette,
                                        false,
                                    );
                                    if (ui.button("Next").clicked()
                                        || (f_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter))))
                                        && !self.find_query.is_empty()
                                    {
                                        let needle = self.find_query.to_ascii_lowercase();
                                        let lines: Vec<&str> = self.source.split('\n').collect();
                                        let n = lines.len();
                                        for offset in 1..=n {
                                            let idx = (self.cursor_line + offset) % n;
                                            if lines[idx].to_ascii_lowercase().contains(&needle) {
                                                self.cursor_line = idx;
                                                let ch_idx =
                                                    line_to_char_index(&self.source, idx);
                                                self.cursor_char_idx = ch_idx;
                                                self.vim.cursor = ch_idx;
                                                self.pending_editor_cursor_sync = Some(ch_idx);
                                                self.scroll_editor_to_line = Some(idx);
                                                break;
                                            }
                                        }
                                    }
                                    ui.separator();
                                    ui.label("Line:");
                                    let g_resp = styled_singleline_edit(
                                        ui,
                                        ui.make_persistent_id("zt47_goto_line_input"),
                                        &mut self.goto_line_input,
                                        58.0,
                                        24.0,
                                        FontId::new(12.5, FontFamily::Monospace),
                                        "1",
                                        6,
                                        &palette,
                                        false,
                                    );
                                    if ui.button("Jump").clicked()
                                        || (g_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter)))
                                    {
                                        if let Ok(ln1) =
                                            self.goto_line_input.trim().parse::<usize>()
                                        {
                                            let total =
                                                self.source.split('\n').count().max(1);
                                            let target = ln1.saturating_sub(1).min(total - 1);
                                            self.cursor_line = target;
                                            let ch_idx =
                                                line_to_char_index(&self.source, target);
                                            self.cursor_char_idx = ch_idx;
                                            self.vim.cursor = ch_idx;
                                            self.pending_editor_cursor_sync = Some(ch_idx);
                                            self.scroll_editor_to_line = Some(target);
                                        }
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Close").clicked() {
                                                self.show_find_bar = false;
                                            }
                                        },
                                    );
                                });
                            });
                        center_ui.add_space(4.0);
                    }

                    // 2. Vertical Split (`center_split`): Top Editor | Horizontal Drag Handle | Bottom Diagnostics
                    let rem_center = center_ui.available_rect_before_wrap();
                    let vim_cmd_h = if self.prefs.vim_mode && self.vim.mode.is_command_bar() {
                        32.0_f32
                    } else {
                        0.0_f32
                    };
                    let max_diag = (rem_center.height() - 120.0 - split_thick - vim_cmd_h).max(66.0);
                    self.prefs.diagnostics_height =
                        self.prefs.diagnostics_height.clamp(66.0, max_diag);
                    let diag_h = self.prefs.diagnostics_height;
                    let editor_h =
                        (rem_center.height() - diag_h - split_thick - vim_cmd_h).max(90.0);

                    let editor_rect = Rect::from_min_size(
                        rem_center.min,
                        Vec2::new(rem_center.width(), editor_h),
                    );
                    let vim_bar_rect = Rect::from_min_size(
                        Pos2::new(rem_center.left(), editor_rect.bottom()),
                        Vec2::new(rem_center.width(), vim_cmd_h),
                    );
                    let split3_rect = Rect::from_min_size(
                        Pos2::new(rem_center.left(), vim_bar_rect.bottom()),
                        Vec2::new(rem_center.width(), split_thick),
                    );
                    let diag_rect = Rect::from_min_size(
                        Pos2::new(rem_center.left(), split3_rect.bottom()),
                        Vec2::new(rem_center.width(), diag_h),
                    );

                    let editor_id = egui::Id::new("zt47_main_asm_editor");
                    if let Some(sync_idx) = self.pending_editor_cursor_sync.take() {
                        store_editor_cursor(ctx, editor_id, sync_idx);
                    }
                    if self.focus_editor_next_frame {
                        self.focus_editor_next_frame = false;
                        ctx.memory_mut(|m| m.request_focus(editor_id));
                    }

                    // Render Source Editor inside `editor_rect`
                    {
                        let mut ed_ui = center_ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(editor_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        ed_ui.set_clip_rect(editor_rect);

                        let active_pc_line = if self.sim_state != SimState::Idle {
                            self.program
                                .as_ref()
                                .and_then(|p| p.source_line_for_addr(self.cpu.reg.pc))
                        } else {
                            None
                        };

                        let before_edit = self.source.clone();
                        let before_cursor = self.cursor_char_idx;
                        let ed_out = show_assembly_editor(
                            &mut ed_ui,
                            editor_id,
                            &mut self.source,
                            self.prefs.font_size,
                            self.sim_state != SimState::Idle,
                            &palette,
                            &self.breakpoints,
                            active_pc_line,
                            &self.diagnostics,
                            &mut self.cursor_line,
                            &mut self.scroll_editor_to_line,
                            self.prefs.vim_mode,
                            &mut self.vim,
                        );

                        self.cursor_col = ed_out.cursor_col;
                        self.cursor_char_idx = ed_out.cursor_char_idx;

                        if self.prefs.vim_mode {
                            let mut vim_out = ed_out.vim_outcome;
                            vim_out.text_changed |= ed_out.text_changed;
                            self.apply_vim_step_outcome(
                                ctx,
                                vim_out,
                                before_edit,
                                before_cursor,
                            );
                        } else if ed_out.text_changed {
                            self.record_undo_snapshot(before_edit, before_cursor);
                            self.dirty = true;
                        }
                        if let Some(bp_ln) = ed_out.toggled_breakpoint_line {
                            self.toggle_breakpoint_at(bp_ln);
                        }
                        if ed_out.zoom_delta.abs() > 0.0 {
                            self.adjust_font_size(ed_out.zoom_delta);
                        }
                    }

                    // Optional Inline Vim `:` / `/` / `?` Command Bar
                    if vim_cmd_h > 0.0 {
                        let before_cmd = self.source.clone();
                        let before_cur = self.cursor_char_idx;
                        let mut v_ui = center_ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(vim_bar_rect.shrink2(Vec2::new(0.0, 2.0)))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        egui::Frame::NONE
                            .fill(palette.card_bg)
                            .stroke(Stroke::new(1.1_f32, palette.accent))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(&mut v_ui, |ui| {
                                let prefix = match self.vim.mode {
                                    VimSubMode::Command => ":",
                                    VimSubMode::SearchForward => "/",
                                    VimSubMode::SearchBackward => "?",
                                    _ => ":",
                                };
                                let hint = if self.vim.mode == VimSubMode::Command {
                                    "w, q, wq, 42, %s/old/new/g, asm, run, dbg, bp, list, reset, novim"
                                } else {
                                    "Search pattern (Enter = jump, Esc = cancel)"
                                };
                                ui.label(
                                    RichText::new(prefix)
                                        .monospace()
                                        .strong()
                                        .size(13.0)
                                        .color(palette.accent),
                                );
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.vim.cmd_input)
                                        .id(egui::Id::new("zt47_vim_cmd_line_input"))
                                        .frame(false)
                                        .margin(egui::Margin::symmetric(4, 0))
                                        .vertical_align(egui::Align::Center)
                                        .desired_width((ui.available_width() - 50.0).max(80.0))
                                        .font(FontId::new(12.5, FontFamily::Monospace))
                                        .hint_text(
                                            RichText::new(hint)
                                                .font(FontId::new(12.5, FontFamily::Monospace))
                                                .color(blend(palette.editor_bg, palette.fg, 0.44)),
                                        ),
                                );
                                if self.focus_vim_cmd_next_frame {
                                    self.focus_vim_cmd_next_frame = false;
                                    resp.request_focus();
                                }
                                let cancel_clicked = ui.small_button("Esc").clicked();
                                let esc_pressed = ui.input_mut(|i| {
                                    i.consume_key(Modifiers::NONE, Key::Escape)
                                        || i.consume_key(Modifiers::CTRL, Key::OpenBracket)
                                });
                                let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));

                                if cancel_clicked || esc_pressed {
                                    let _ = self.vim.handle_escape(&self.source);
                                    self.focus_editor_next_frame = true;
                                } else if enter_pressed {
                                    let cmd_out = self.vim.submit_command_bar(&mut self.source);
                                    self.apply_vim_step_outcome(
                                        ctx,
                                        cmd_out,
                                        before_cmd,
                                        before_cur,
                                    );
                                    self.pending_editor_cursor_sync = Some(self.vim.cursor);
                                    self.focus_editor_next_frame = true;
                                }
                            });
                    }

                    // Interact with Horizontal Splitter 3 (`center_split`)
                    let (dy, stopped3) = interact_paned_splitter(
                        &mut center_ui,
                        split3_rect,
                        "zt47_center_split_drag",
                        false,
                        &palette,
                    );
                    if dy.abs() > 0.0 {
                        self.prefs.diagnostics_height =
                            (self.prefs.diagnostics_height - dy).clamp(66.0, max_diag);
                    }
                    if stopped3 {
                        self.prefs.save();
                    }

                    // Render Diagnostics Table inside `diag_rect`
                    {
                        let mut diag_ui = center_ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(diag_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        diag_ui.set_clip_rect(diag_rect);
                        self.render_diagnostics_pane(&mut diag_ui, &palette);
                    }
                }

                // --- D. Interact with Splitter 2 (`workspace_pane`) ---
                {
                    let (dx2, stopped2) = interact_paned_splitter(
                        ui,
                        split2_rect,
                        "zt47_workspace_split_drag",
                        true,
                        &palette,
                    );
                    if dx2.abs() > 0.0 {
                        self.prefs.right_inspector_width =
                            (self.prefs.right_inspector_width - dx2).clamp(200.0, max_right);
                    }
                    if stopped2 {
                        self.prefs.save();
                    }
                }

                // --- E. Render Right Inspector (`Memory | Trace | I/O | More` + Table) ---
                {
                    let mut right_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(right_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    right_ui.set_clip_rect(right_rect);
                    show_inspector_tabs(
                        &mut right_ui,
                        &mut self.active_tab,
                        &mut self.cpu,
                        self.program.as_ref(),
                        &palette,
                        self.sim_state == SimState::Running,
                        &mut self.mem_view,
                        &mut self.io_view,
                        &mut self.keypad_state,
                        &mut self.selected_trace_seq,
                        &mut panel_actions,
                    );
                }

                // Ensure parent UI advances past `wb_rect`
                ui.allocate_rect(wb_rect, Sense::hover());
            });

        // Apply cross-panel actions
        if let Some(addr) = panel_actions.open_bulk_memory_modal {
            self.bulk_modal.default_addr = addr;
            self.bulk_modal.addr_input.clear();
            self.bulk_modal.open = true;
        }
        if panel_actions.open_watchpoints_modal {
            self.watchpoints_modal.open = true;
        }
        if let Some(addr) = panel_actions.jump_to_memory_addr {
            self.active_tab = InspectorTab::Memory;
            self.mem_view.focus_address(addr);
        }
        if let Some(port) = panel_actions.jump_to_io_port {
            self.active_tab = InspectorTab::IoPorts;
            self.io_view.selected_port = port;
            self.io_view.scroll_to_row = Some(port as usize);
        }
        if let Some(ins_line) = panel_actions.insert_keypad_line {
            if self.sim_state != SimState::Running {
                let prev = self.source.clone();
                let target_char = line_to_char_index(&self.source, self.cursor_line + 1);
                let byte_off = char_index_to_byte_offset(&self.source, target_char);
                let mut insertion = ins_line;
                if byte_off == self.source.len() && !self.source.ends_with('\n') {
                    insertion = format!("\n{}", insertion);
                } else {
                    insertion.push('\n');
                }
                self.source.insert_str(byte_off, &insertion);
                self.record_undo_snapshot(prev, self.cursor_char_idx);
                self.dirty = true;
                self.cursor_line += 1;
            }
        }

        // Floating Modals
        self.render_modals(ctx, &palette);

        // Automated pure-framebuffer showcase PNG exporter (`--export-showcases <dir>`)
        if self.showcase_exporter.is_some() {
            let mut captured_img: Option<std::sync::Arc<egui::ColorImage>> = None;
            ctx.input(|i| {
                for ev in &i.events {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        captured_img = Some(image.clone());
                    }
                }
            });

            let mut next_stage_to_apply: Option<usize> = None;
            let mut finish_export = false;

            if let Some(exp) = &mut self.showcase_exporter {
                if let Some(img) = captured_img {
                    let filename = if exp.align_only {
                        "align_dracula.png"
                    } else {
                        match exp.stage {
                            0 => "showcase_zt47.png",
                            1 => "showcase_dark.png",
                            2 => "showcase_light.png",
                            _ => "showcase_contrast.png",
                        }
                    };
                    let dest = exp.out_dir.join(filename);
                    let _ = write_rgba_png(
                        &dest,
                        img.width() as u32,
                        img.height() as u32,
                        img.as_raw(),
                    );
                    exp.stage += 1;
                    exp.settle_frames = 0;
                    exp.waiting_capture = false;
                    if exp.stage < exp.total_stages {
                        next_stage_to_apply = Some(exp.stage);
                    } else {
                        exp.saved_prefs.save();
                        finish_export = true;
                    }
                } else if !exp.waiting_capture {
                    exp.settle_frames = exp.settle_frames.saturating_add(1);
                    if exp.settle_frames >= 4 {
                        exp.waiting_capture = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                            egui::UserData::default(),
                        ));
                    }
                }
            }

            if let Some(st) = next_stage_to_apply {
                self.apply_showcase_stage(st);
                ctx.request_repaint();
            } else if finish_export {
                self.showcase_exporter = None;
                self.dirty = false;
                self.allow_immediate_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }

        if self.trimmed_startup_ws < 3 {
            self.trimmed_startup_ws += 1;
            if self.trimmed_startup_ws == 3 {
                trim_startup_working_set();
                if let Some(report_path) = self.bench_report_path.take() {
                    let first_paint_ms = self.process_start.elapsed().as_secs_f64() * 1000.0;
                    let heap_mb =
                        LIVE_RUST_HEAP_BYTES.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0);
                    let _ = std::fs::write(
                        report_path,
                        format!(
                            "first_window_ready_ms={:.2}\nrust_private_heap_mb={:.2}\n",
                            first_paint_ms, heap_mb
                        ),
                    );
                }
            } else {
                ctx.request_repaint();
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let process_t0 = Instant::now();
    init_process_app_id(APP_USER_MODEL_ID);

    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut bench_report: Option<PathBuf> = None;
    let mut export_showcases: Option<PathBuf> = None;
    let mut export_align_check: Option<PathBuf> = None;
    let mut startup_file: Option<PathBuf> = None;
    let mut idx = 0;
    while idx < raw_args.len() {
        if raw_args[idx] == "--bench-report" && idx + 1 < raw_args.len() {
            bench_report = Some(PathBuf::from(&raw_args[idx + 1]));
            idx += 2;
            continue;
        }
        if raw_args[idx] == "--export-showcases" && idx + 1 < raw_args.len() {
            export_showcases = Some(PathBuf::from(&raw_args[idx + 1]));
            idx += 2;
            continue;
        }
        if raw_args[idx] == "--export-align-check" && idx + 1 < raw_args.len() {
            export_align_check = Some(PathBuf::from(&raw_args[idx + 1]));
            idx += 2;
            continue;
        }
        if !raw_args[idx].starts_with('-') && startup_file.is_none() {
            startup_file = Some(PathBuf::from(&raw_args[idx]));
        }
        idx += 1;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZT47-8085-Sim")
        .with_app_id("zt47-8085-sim")
        .with_inner_size([1280.0, 740.0])
        .with_min_inner_size([820.0, 520.0]);
    if export_showcases.is_some() || export_align_check.is_some() {
        viewport = viewport.with_active(false);
    }

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ZT47-8085-Sim",
        options,
        Box::new(move |cc| {
            let mut app = Zt47StudioApp::new(cc, startup_file);
            app.process_start = process_t0;
            app.bench_report_path = bench_report;
            if let Some(out_dir) = export_showcases {
                app.init_showcase_export(out_dir);
            } else if let Some(out_dir) = export_align_check {
                app.init_align_check_export(out_dir);
            }
            Ok(Box::new(app))
        }),
    )
}
