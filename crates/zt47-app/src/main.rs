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
use crate::vim::{VimHostCommand, VimState, VimStepOutcome, VimSubMode};
use crate::panels::{
    show_cpu_inspector, show_inspector_tabs, InspectorTab, IoViewState, KeypadState,
    MemoryViewState, PanelActions, QuickPokeState,
};
use crate::platform::{
    decode_logo_rgba, detect_os_dark_mode, init_process_app_id, load_window_icon,
    open_offline_user_guide, sync_native_window_chrome, trim_startup_working_set,
    APP_USER_MODEL_ID,
};
use crate::themes::{apply_palette_to_egui, ThemeId, ThemePalette};
use eframe::egui::{self, FontFamily, FontId, Key, Modifiers, RichText, Stroke};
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
    addr_input: String,
    format: BulkMemoryFormat,
    data_input: String,
}

impl Default for BulkWriteModal {
    fn default() -> Self {
        Self {
            open: false,
            addr_input: "0000h".to_string(),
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
            new_addr_input: "FFFFh".to_string(),
            error: None,
        }
    }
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
    show_about_modal: bool,
    pending_discard: Option<PendingDiscardAction>,
    allow_immediate_close: bool,
    process_start: Instant,
    bench_report_path: Option<PathBuf>,
}

impl Zt47StudioApp {
    fn new(cc: &eframe::CreationContext<'_>, startup_file: Option<PathBuf>) -> Self {
        cc.egui_ctx
            .options_mut(|opt| opt.zoom_with_keyboard = false);

        let prefs = AppPreferences::load();
        let os_prefers_dark = detect_os_dark_mode();
        let palette = prefs.theme.palette(os_prefers_dark);
        apply_palette_to_egui(&cc.egui_ctx, &palette);

        let logo_texture = decode_logo_rgba().map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx
                .load_texture("zt47_chip_logo", img, egui::TextureOptions::LINEAR)
        });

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
            cursor_line: 10,
            cursor_col: 0,
            cursor_char_idx: 0,
            scroll_editor_to_line: None,
            breakpoints: BTreeSet::new(),
            vim: VimState::new(),
            vim_insert_coalescing: false,
            pending_editor_cursor_sync: None,
            focus_editor_next_frame: false,
            focus_vim_cmd_next_frame: false,
            show_find_bar: false,
            find_query: String::new(),
            goto_line_input: String::new(),
            cpu: Cpu8085::new(),
            program: None,
            diagnostics: vec![Diagnostic {
                line: 0,
                level: DiagLevel::Info,
                message: "Ready — Pure-Rust Intel 8085 Studio (F8 Assemble, Ctrl+X Execute, Ctrl+D Debug, F1 User Guide)."
                    .to_string(),
            }],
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
            show_about_modal: false,
            pending_discard: None,
            allow_immediate_close: false,
            process_start: Instant::now(),
            bench_report_path: None,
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

    fn parse_load_addr_i32(&self) -> i32 {
        match parse_hex_address(&self.prefs.load_address_hex) {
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
            self.vim.status_msg = "Vim Mode ON (Esc=Normal, i=Insert, v=Visual, :novim or Alt+V=Off)".to_string();
            self.pending_editor_cursor_sync = Some(self.vim.cursor);
            self.diagnostics = vec![Diagnostic {
                line: 0,
                level: DiagLevel::Info,
                message: "Vim Mode enabled (NORMAL) — Click the VIM button, press Alt+V, or run :novim anytime to turn it off.".to_string(),
            }];
        } else {
            self.vim.mode = VimSubMode::Normal;
            self.vim.cmd_input.clear();
            self.vim.status_msg.clear();
            self.pending_editor_cursor_sync = Some(self.cursor_char_idx);
            self.diagnostics = vec![Diagnostic {
                line: 0,
                level: DiagLevel::Info,
                message: "Vim Mode disabled — Standard modeless editor active (click Vim: OFF or press Alt+V to re-enable).".to_string(),
            }];
        }
    }

    fn apply_vim_step_outcome(&mut self, ctx: &egui::Context, outcome: VimStepOutcome, before_edit: String, before_cursor: usize) {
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
                            self.vim.status_msg = format!("\"{}\" written", disp);
                        }
                        Err(e) => {
                            self.vim.status_msg = format!("Save error: {}", e);
                        }
                    }
                }
                VimHostCommand::Save(None) => {
                    if self.save_file(false) {
                        self.vim.status_msg = "Written".to_string();
                    }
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
                    self.vim.status_msg = "Cleared all breakpoints".to_string();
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
    // File & Example Workflow (Atomic Safe Save + Dirty Confirmation)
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
                self.cursor_line = 10;
                self.cursor_char_idx = line_to_char_index(&self.source, 10);
                self.vim.cursor = self.cursor_char_idx;
                self.vim.reset_to_normal(&self.source);
                self.vim_insert_coalescing = false;
                self.pending_editor_cursor_sync = Some(self.vim.cursor);
                self.scroll_editor_to_line = Some(0);
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Info,
                    message: "Created new 8085 assembly template.".to_string(),
                }];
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
                    self.current_file = None; // Editable copy: first Save prompts for destination!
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
                    let bp_note = if self.breakpoints.is_empty() {
                        String::new()
                    } else {
                        format!(" ({} automatic ;@ breakpoint(s) set)", self.breakpoints.len())
                    };
                    self.diagnostics = vec![Diagnostic {
                        line: 0,
                        level: DiagLevel::Info,
                        message: format!(
                            "Loaded example '{}' as editable copy{}.",
                            ex.title, bp_note
                        ),
                    }];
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
                let display = path.to_string_lossy().to_string();
                self.prefs.push_recent_file(&display);
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Info,
                    message: format!("Opened '{}'.", display),
                }];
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

        // Non-destructive validation on save (never disturbs paused CPU state!)
        let mut diags = validate(&self.source, self.parse_load_addr_i32());
        if diags.is_empty() {
            diags.push(Diagnostic {
                line: 0,
                level: DiagLevel::Info,
                message: format!("Saved '{}' (syntax valid).", display),
            });
        } else {
            diags.insert(
                0,
                Diagnostic {
                    line: 0,
                    level: DiagLevel::Warning,
                    message: format!(
                        "Saved '{}' ({} assembly issue(s) found).",
                        display,
                        diags.len()
                    ),
                },
            );
        }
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
            // Continue from current paused PC
            self.trace_mode = TraceMode::Run;
            self.first_step_after_resume = true;
            self.sim_state = SimState::Running;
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
            // If a user placed a breakpoint right on the entry line, pause immediately before entry!
            if self.breakpoints.contains(&entry_line) {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                self.diagnostics = vec![Diagnostic {
                    line: entry_line + 1,
                    level: DiagLevel::Info,
                    message: format!(
                        "Paused at entry breakpoint {:04X}h (line {}).",
                        entry_addr,
                        entry_line + 1
                    ),
                }];
                return;
            }
        }
        self.trace_mode = TraceMode::Run;
        self.first_step_after_resume = true;
        self.sim_state = SimState::Running;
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
        self.diagnostics = vec![Diagnostic {
            line: self.cursor_line + 1,
            level: DiagLevel::Info,
            message: format!(
                "Debug session started — paused before entry instruction at {:04X}h.",
                self.cpu.reg.pc
            ),
        }];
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
                // Non-destructive: preserve paused CPU state when cursor is on comment/DB/DS!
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

        // From Idle: non-destructively assemble_to_cursor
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
            self.diagnostics = vec![Diagnostic {
                line: self.cursor_line + 1,
                level: DiagLevel::Info,
                message: format!("Execution paused at {:04X}h.", self.cpu.reg.pc),
            }];
        }
    }

    fn stop_debug(&mut self) {
        if self.sim_state != SimState::Idle {
            self.sim_state = SimState::Idle;
            self.diagnostics = vec![Diagnostic {
                line: 0,
                level: DiagLevel::Info,
                message: "Stopped execution / debug session.".to_string(),
            }];
        }
    }

    fn reset_all(&mut self) {
        self.sim_state = SimState::Idle;
        self.cpu.reset_all();
        self.program = None;
        self.selected_trace_seq = None;
        self.pulse_pc();
        self.diagnostics = vec![Diagnostic {
            line: 0,
            level: DiagLevel::Info,
            message: "Reset all CPU registers (SP=FFFFh, PC=0000h), flags, I/O ports, and 64 KB RAM."
                .to_string(),
        }];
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

        // Precompute active breakpoint PC addresses for O(1) lookup inside the hot slice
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
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Info,
                    message: format!(
                        "Program halted cleanly (HLT) after {} instructions ({} T-states).",
                        self.cpu.latest_sequence(),
                        self.cpu.cycles
                    ),
                }];
            }
            SliceResult::PausedBreakpoint(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.diagnostics = vec![Diagnostic {
                    line: ln,
                    level: DiagLevel::Info,
                    message: format!("Breakpoint hit at {:04X}h (line {}).", pc, ln),
                }];
            }
            SliceResult::PausedStep(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.diagnostics = vec![Diagnostic {
                    line: ln,
                    level: DiagLevel::Info,
                    message: format!("Paused at {:04X}h (line {}).", pc, ln),
                }];
            }
            SliceResult::PausedCursor(pc) => {
                self.sim_state = SimState::Paused;
                self.sync_editor_to_pc();
                self.pulse_pc();
                let ln = self.cursor_line + 1;
                self.diagnostics = vec![Diagnostic {
                    line: ln,
                    level: DiagLevel::Info,
                    message: format!("Reached cursor target at {:04X}h (line {}).", pc, ln),
                }];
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
                self.diagnostics = vec![Diagnostic {
                    line: instr_line,
                    level: DiagLevel::Warning,
                    message: format!(
                        "Memory watchpoint at {:04X}h hit by instruction at {:04X}h ({:02X}h \u{2192} {:02X}h); next PC {:04X}h.",
                        mem_addr, instr_addr, before, after, pc
                    ),
                }];
            }
            SliceResult::UnmappedInstruction(pc) => {
                self.sim_state = SimState::Paused;
                self.pulse_pc();
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Error,
                    message: format!(
                        "Execution stopped: PC reached unmapped address {:04X}h (missing HLT or invalid branch target).",
                        pc
                    ),
                }];
            }
            SliceResult::InvalidOpcode { pc, opcode } => {
                self.sim_state = SimState::Paused;
                self.pulse_pc();
                self.diagnostics = vec![Diagnostic {
                    line: 0,
                    level: DiagLevel::Error,
                    message: format!(
                        "Execution stopped: undocumented/invalid 8085 opcode {:02X}h at {:04X}h.",
                        opcode, pc
                    ),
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
    // Top Menu Bar, Toolbar & Modals
    // ========================================================================

    fn render_menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let is_running = self.sim_state == SimState::Running;
        let is_paused = self.sim_state == SimState::Paused;
        let is_idle = self.sim_state == SimState::Idle;

        egui::menu::bar(ui, |ui| {
            // 1. File
            ui.menu_button("File", |ui| {
                if ui
                    .add(egui::Button::new("New").shortcut_text(self.prefs.shortcut_label(Action::NewFile)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::NewFile);
                }
                if ui
                    .add(egui::Button::new("Open...").shortcut_text(self.prefs.shortcut_label(Action::OpenFile)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::OpenFile);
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
                ui.separator();
                if ui
                    .add(egui::Button::new("Save").shortcut_text(self.prefs.shortcut_label(Action::SaveFile)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::SaveFile);
                }
                if ui
                    .add(egui::Button::new("Save As...").shortcut_text(self.prefs.shortcut_label(Action::SaveFileAs)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::SaveFileAs);
                }
                if ui.button("Export Assembler Listing...").clicked() {
                    ui.close_menu();
                    self.export_listing_to_file();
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

            // 2. Edit
            ui.menu_button("Edit", |ui| {
                if ui
                    .add_enabled(!is_running && !self.undo_stack.is_empty(), egui::Button::new("Undo").shortcut_text("Ctrl+Z"))
                    .clicked()
                {
                    ui.close_menu();
                    self.do_undo();
                }
                if ui
                    .add_enabled(!is_running && !self.redo_stack.is_empty(), egui::Button::new("Redo").shortcut_text("Ctrl+Y"))
                    .clicked()
                {
                    ui.close_menu();
                    self.do_redo();
                }
                ui.separator();
                if ui.button("Copy All Source").clicked() {
                    ui.close_menu();
                    ctx.copy_text(self.source.clone());
                }
                if ui
                    .add(egui::Button::new("Find / Go to Line...").shortcut_text(self.prefs.shortcut_label(Action::FindGoto)))
                    .clicked()
                {
                    ui.close_menu();
                    self.show_find_bar = true;
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Increase Font Size").shortcut_text(self.prefs.shortcut_label(Action::ZoomIn)))
                    .clicked()
                {
                    self.adjust_font_size(1.0);
                }
                if ui
                    .add(egui::Button::new("Decrease Font Size").shortcut_text(self.prefs.shortcut_label(Action::ZoomOut)))
                    .clicked()
                {
                    self.adjust_font_size(-1.0);
                }
                if ui
                    .add(egui::Button::new("Reset Font Size (14.5 pt)").shortcut_text("Ctrl+0"))
                    .clicked()
                {
                    ui.close_menu();
                    self.prefs.font_size = 14.5;
                    self.prefs.save();
                }
                ui.separator();
                let mut vim_checked = self.prefs.vim_mode;
                let vim_shortcut = self.prefs.shortcut_label(Action::ToggleVimMode);
                if ui
                    .add(
                        egui::Button::new(if vim_checked {
                            "\u{2713} Vim Mode (ON)"
                        } else {
                            "   Vim Mode (OFF)"
                        })
                        .shortcut_text(vim_shortcut),
                    )
                    .clicked()
                {
                    vim_checked = !vim_checked;
                    ui.close_menu();
                    self.set_vim_mode(vim_checked);
                }
                if ui.button("Keybindings...").clicked() {
                    ui.close_menu();
                    self.show_keybinds_modal = true;
                }
            });

            // 3. View (with exact 17-theme submenu & Vim toggle!)
            ui.menu_button("View", |ui| {
                if ui
                    .checkbox(&mut self.prefs.show_side_inspector, "Show CPU Inspector Sidebar")
                    .changed()
                {
                    self.prefs.save();
                }
                let mut view_vim = self.prefs.vim_mode;
                if ui
                    .checkbox(
                        &mut view_vim,
                        format!("Vim Modal Editing ({})", self.prefs.shortcut_label(Action::ToggleVimMode)),
                    )
                    .changed()
                {
                    self.set_vim_mode(view_vim);
                }
                ui.separator();
                ui.menu_button("Theme", |ui| {
                    for theme_id in ThemeId::ALL {
                        let active = self.prefs.theme == theme_id;
                        if ui.radio(active, theme_id.display_name()).clicked() {
                            self.prefs.theme = theme_id;
                            self.prefs.save();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("Theme Gallery...").clicked() {
                        self.show_theme_gallery = true;
                        ui.close_menu();
                    }
                });
            });

            // 4. Assembler
            ui.menu_button("Assembler", |ui| {
                if ui
                    .add_enabled(!is_running, egui::Button::new("Assemble").shortcut_text(self.prefs.shortcut_label(Action::Assemble)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Assemble);
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Execute").shortcut_text(self.prefs.shortcut_label(Action::Execute)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Execute);
                }
                if ui
                    .add(egui::Button::new("Show Assembler Listing...").shortcut_text(self.prefs.shortcut_label(Action::ShowListing)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::ShowListing);
                }
            });

            // 5. Debug
            ui.menu_button("Debug", |ui| {
                if ui
                    .add_enabled(is_idle, egui::Button::new("Start Debug").shortcut_text(self.prefs.shortcut_label(Action::StartDebug)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StartDebug);
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Step In").shortcut_text(self.prefs.shortcut_label(Action::StepIn)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepIn);
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Step Over").shortcut_text(self.prefs.shortcut_label(Action::StepOver)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepOver);
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Step Out").shortcut_text(self.prefs.shortcut_label(Action::StepOut)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StepOut);
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Run to Cursor").shortcut_text(self.prefs.shortcut_label(Action::RunToCursor)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::RunToCursor);
                }
                ui.separator();
                if ui
                    .add_enabled(is_paused, egui::Button::new("Continue").shortcut_text(self.prefs.shortcut_label(Action::Continue)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::Continue);
                }
                if ui
                    .add_enabled(is_running, egui::Button::new("Pause"))
                    .clicked()
                {
                    ui.close_menu();
                    self.pause_execution();
                }
                if ui
                    .add_enabled(!is_idle, egui::Button::new("Stop Debug").shortcut_text(self.prefs.shortcut_label(Action::StopDebug)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::StopDebug);
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Toggle Breakpoint").shortcut_text(self.prefs.shortcut_label(Action::ToggleBreakpoint)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::ToggleBreakpoint);
                }
                if ui.button("Clear All Breakpoints").clicked() {
                    ui.close_menu();
                    self.breakpoints.clear();
                }
                if ui
                    .add(egui::Button::new("Memory Watchpoints...").shortcut_text(self.prefs.shortcut_label(Action::Watchpoints)))
                    .clicked()
                {
                    ui.close_menu();
                    self.watchpoints_modal.open = true;
                }
            });

            // 6. Reset
            ui.menu_button("Reset", |ui| {
                if ui
                    .add_enabled(!is_running, egui::Button::new("Reset Registers"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_registers();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Reset Flags"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_flags();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Reset I/O Ports"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_io();
                }
                if ui
                    .add_enabled(!is_running, egui::Button::new("Reset 64 KB Memory"))
                    .clicked()
                {
                    ui.close_menu();
                    self.cpu.reset_memory();
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Reset All").shortcut_text(self.prefs.shortcut_label(Action::ResetAll)))
                    .clicked()
                {
                    ui.close_menu();
                    self.dispatch_action(Action::ResetAll);
                }
            });

            // 7. Help
            ui.menu_button("Help", |ui| {
                if ui
                    .add(egui::Button::new("Interactive HTML User Guide & Options Tour").shortcut_text("F1"))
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
                if ui.button("About ZT47-8085-Sim").clicked() {
                    ui.close_menu();
                    self.show_about_modal = true;
                }
            });

            // Right-side live status badge in menu bar
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let palette = self.current_palette();
                let (state_text, state_col) = match self.sim_state {
                    SimState::Idle => ("IDLE", palette.muted_fg),
                    SimState::Paused => ("DEBUG PAUSED", palette.warning),
                    SimState::Running => ("RUNNING", palette.accent),
                };
                ui.label(
                    RichText::new(format!(
                        "[{}]  Theme: {}",
                        state_text,
                        self.prefs.theme.display_name()
                    ))
                    .monospace()
                    .strong()
                    .size(11.5)
                    .color(state_col),
                );
            });
        });
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let is_running = self.sim_state == SimState::Running;
        let is_paused = self.sim_state == SimState::Paused;
        let is_idle = self.sim_state == SimState::Idle;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            if ui.button("New").on_hover_text("New File (Ctrl+N)").clicked() {
                self.dispatch_action(Action::NewFile);
            }
            if ui.button("Open").on_hover_text("Open File (Ctrl+O)").clicked() {
                self.dispatch_action(Action::OpenFile);
            }
            if ui.button("Save").on_hover_text("Save File (Ctrl+S)").clicked() {
                self.dispatch_action(Action::SaveFile);
            }

            ui.separator();

            if ui
                .add_enabled(!is_running, egui::Button::new("Assemble"))
                .on_hover_text("Assemble Program (F8)")
                .clicked()
            {
                self.dispatch_action(Action::Assemble);
            }

            let exec_btn = egui::Button::new(
                RichText::new(if is_paused { "Continue" } else { "Execute" })
                    .strong()
                    .color(palette.selection_fg),
            )
            .fill(palette.selection_bg)
            .stroke(Stroke::new(1.0_f32, palette.accent));
            if ui
                .add_enabled(!is_running, exec_btn)
                .on_hover_text("Assemble & Execute / Continue (Ctrl+X or F9)")
                .clicked()
            {
                self.dispatch_action(Action::Execute);
            }

            if ui
                .add_enabled(is_idle, egui::Button::new("Debug"))
                .on_hover_text("Start Live Debug paused at entry (Ctrl+D)")
                .clicked()
            {
                self.dispatch_action(Action::StartDebug);
            }

            ui.separator();

            if ui
                .add_enabled(!is_running, egui::Button::new("Step In"))
                .on_hover_text("Step In (F5)")
                .clicked()
            {
                self.dispatch_action(Action::StepIn);
            }
            if ui
                .add_enabled(!is_running, egui::Button::new("Step Over"))
                .on_hover_text("Step Over subroutine calls (F6)")
                .clicked()
            {
                self.dispatch_action(Action::StepOver);
            }
            if ui
                .add_enabled(!is_running, egui::Button::new("Step Out"))
                .on_hover_text("Step Out of current subroutine (F7)")
                .clicked()
            {
                self.dispatch_action(Action::StepOut);
            }
            if ui
                .add_enabled(!is_running, egui::Button::new("To Cursor"))
                .on_hover_text("Run to active editor line (F4)")
                .clicked()
            {
                self.dispatch_action(Action::RunToCursor);
            }

            if is_running && ui.button("Pause").clicked() {
                self.pause_execution();
            }
            if ui
                .add_enabled(!is_idle, egui::Button::new("Stop"))
                .on_hover_text("Stop Debug / Execution (Shift+F5)")
                .clicked()
            {
                self.dispatch_action(Action::StopDebug);
            }

            ui.separator();

            if ui
                .button("Breakpoint")
                .on_hover_text("Toggle Breakpoint on current line (Ctrl+B)")
                .clicked()
            {
                self.dispatch_action(Action::ToggleBreakpoint);
            }
            if ui
                .button("Reset All")
                .on_hover_text("Reset All CPU State (Ctrl+R)")
                .clicked()
            {
                self.dispatch_action(Action::ResetAll);
            }

            ui.separator();

            ui.label(RichText::new("Load me at:").size(12.0));
            let load_valid = parse_hex_address(&self.prefs.load_address_hex).is_ok();
            let resp = ui.add_enabled(
                !is_running,
                egui::TextEdit::singleline(&mut self.prefs.load_address_hex)
                    .desired_width(64.0)
                    .font(FontId::new(12.5, FontFamily::Monospace)),
            );
            if resp.changed() && load_valid {
                self.prefs.save();
            }
            if !load_valid {
                ui.label(RichText::new("!").strong().color(palette.error))
                    .on_hover_text("Load address must be 0000h–FFFFh");
            }

            ui.separator();

            // 1-Click Vim Mode Toggle Pill right on the main toolbar!
            let vim_shortcut = self.prefs.shortcut_label(Action::ToggleVimMode);
            if self.prefs.vim_mode {
                let (fill_col, border_col, txt_col) = match self.vim.mode {
                    VimSubMode::Normal => (palette.selection_bg, palette.accent, palette.selection_fg),
                    VimSubMode::Insert => (palette.accent, palette.accent, egui::Color32::BLACK),
                    VimSubMode::Visual | VimSubMode::VisualLine => {
                        (palette.trace_bg, palette.accent, palette.fg)
                    }
                    VimSubMode::Replace => (palette.card_bg, palette.warning, palette.warning),
                    VimSubMode::Command
                    | VimSubMode::SearchForward
                    | VimSubMode::SearchBackward => (palette.card_bg, palette.accent, palette.accent),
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
                        "Vim Mode is ON ({})\nClick here, press {}, or type :novim to turn Vim Mode OFF.\n\nQuick Keys:\n• Normal: hjkl, w/b/e, 0/^/$, gg/G, f/t, %, *, /search, n/N\n• Edit: i/a/o/O, dd, ciw, yy/p, >>/<<, gcc (; comment), gUU, ~, .\n• Undo/Redo: u / U (or Ctrl+Y)\n• Ex (:): :w, :q, :42, :%s/old/new/g, :asm, :run, :dbg, :bp, :novim",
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
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0_f32, palette.border));
                if ui
                    .add(off_btn)
                    .on_hover_text(format!(
                        "Click or press {} to turn Vim Mode ON\n(Normal, Insert, Visual, V-Line, /Search, gcc 8085 comments & :run/:asm/:dbg commands)",
                        vim_shortcut
                    ))
                    .clicked()
                {
                    self.set_vim_mode(true);
                }
            }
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
                    self.diagnostics = vec![Diagnostic {
                        line: 0,
                        level: DiagLevel::Info,
                        message: format!("Saved assembler listing to '{}'.", dest.display()),
                    }];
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
                        ui.label("Start Address (Hex):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bulk_modal.addr_input)
                                .desired_width(90.0)
                                .font(FontId::new(13.0, FontFamily::Monospace)),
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
                            .hint_text(hint)
                            .font(FontId::new(13.0, FontFamily::Monospace)),
                    );

                    let validation = parse_hex_address(&self.bulk_modal.addr_input).and_then(|sa| {
                        parse_bulk_memory_data(sa, self.bulk_modal.format, &self.bulk_modal.data_input)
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
                            self.diagnostics = vec![Diagnostic {
                                line: 0,
                                level: DiagLevel::Info,
                                message: format!(
                                    "Wrote {} byte(s) starting at {:04X}h.",
                                    bytes.len(),
                                    sa
                                ),
                            }];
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
            egui::Window::new("Assembler Machine-Code Listing")
                .open(&mut open)
                .resizable(true)
                .default_size([680.0, 460.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Copy to Clipboard").clicked() {
                            ctx.copy_text(self.listing_text.clone());
                        }
                        if ui.button("Save Listing to File...").clicked() {
                            do_export = true;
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
            egui::Window::new("Memory Write Watchpoints")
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
                        ui.label("Address:");
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.watchpoints_modal.new_addr_input)
                                .desired_width(84.0)
                                .font(FontId::new(12.5, FontFamily::Monospace)),
                        );
                        if resp.changed() {
                            self.watchpoints_modal.error = None;
                        }
                        if ui.button("Add Watchpoint").clicked() {
                            match parse_hex_address(&self.watchpoints_modal.new_addr_input) {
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
                        ui.label(RichText::new("No watchpoints configured.").color(palette.muted_fg));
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
            // Capture pressed key if user is remapping an action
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
                            RichText::new("Click any shortcut button to press a new key combination.")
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

        // 5. Theme Gallery Dialog
        if self.show_theme_gallery {
            let mut open = true;
            egui::Window::new("Theme Gallery (17 Studio Themes)")
                .open(&mut open)
                .resizable(true)
                .default_size([420.0, 420.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Filter:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.theme_filter)
                                .desired_width(180.0)
                                .hint_text("ZT47, High Contrast, Dark..."),
                        );
                        if ui.button("Use ZT47").clicked() {
                            self.prefs.theme = ThemeId::ZT47;
                            self.prefs.save();
                        }
                    });
                    ui.separator();
                    let filt = self.theme_filter.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for tid in ThemeId::ALL {
                            if !filt.is_empty()
                                && !tid.display_name().to_ascii_lowercase().contains(&filt)
                            {
                                continue;
                            }
                            let pal = tid.palette(self.os_prefers_dark);
                            let active = self.prefs.theme == tid;
                            egui::Frame::NONE
                                .fill(pal.card_bg)
                                .stroke(Stroke::new(
                                    if active { 1.6_f32 } else { 1.0_f32 },
                                    if active { pal.accent } else { pal.border },
                                ))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (sw_rect, _) = ui.allocate_exact_size(
                                            egui::Vec2::new(18.0, 18.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(sw_rect, 4.0, pal.editor_bg);
                                        ui.painter().circle_filled(sw_rect.center(), 5.0, pal.accent);

                                        let lbl = RichText::new(tid.display_name())
                                            .strong()
                                            .color(pal.fg);
                                        if ui.selectable_label(active, lbl).clicked() {
                                            self.prefs.theme = tid;
                                            self.prefs.save();
                                        }
                                        if active {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new("ACTIVE")
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(pal.accent),
                                                    );
                                                },
                                            );
                                        }
                                    });
                                });
                        }
                    });
                });
            if !open {
                self.show_theme_gallery = false;
            }
        }

        // 6. About Dialog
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
                                    .fit_to_exact_size(egui::Vec2::new(92.0, 92.0)),
                            );
                        }
                        ui.add_space(6.0);
                        ui.heading(RichText::new("ZT47-8085-Sim").strong().color(palette.accent));
                        ui.label(
                            RichText::new("v1.5.0 — 100% Pure-Rust Intel 8085 Microprocessor Studio")
                                .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Hardware-accurate 246-opcode Intel 8085 CPU & Bus Simulator, Two-Pass Macro Assembler, O(1) Virtual 64 KB Memory & 256-Port I/O Debugger, 160-Step Ring Trace, and 17 Native Studio Themes — Zero GTK/C runtime dependencies.",
                            )
                            .size(12.0)
                            .color(palette.muted_fg),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Copyright (C) 2003–2026 Zanwer-T & GNUSim8085 Contributors\nLicensed under GNU GPL v2.0 or later",
                            )
                            .size(11.0)
                            .color(palette.muted_fg),
                        );
                        ui.add_space(6.0);
                        if ui.button("Open Interactive HTML User Guide (F1)").clicked() {
                            let _ = open_offline_user_guide();
                        }
                    });
                });
            if !open {
                self.show_about_modal = false;
            }
        }

        // 7. Unsaved Changes Confirmation Dialog
        if let Some(pending) = self.pending_discard.clone() {
            egui::Window::new("Save your changes?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Unsaved assembly changes will be lost if you discard them.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            if self.save_file(false) {
                                self.pending_discard = None;
                                self.execute_pending_action(pending.clone());
                            }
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
        Err(_) => {
            // On Windows, `rename` can fail if target exists or is locked; attempt direct write if writable, else clean up tmp
            match std::fs::write(dest, content) {
                Ok(()) => {
                    let _ = std::fs::remove_file(&tmp_path);
                    Ok(())
                }
                Err(err) => {
                    let _ = std::fs::remove_file(&tmp_path);
                    Err(err.to_string())
                }
            }
        }
    }
}

impl eframe::App for Zt47StudioApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Intercept window close if editor has unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_immediate_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_discard = Some(PendingDiscardAction::QuitApp);
        }
        if self.allow_immediate_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Sync egui palette & native OS DWM/Cocoa/X11 titlebar whenever theme changes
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

        // Update Window Title dynamically with active filename & dirty asterisk
        let doc_label = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .or_else(|| self.example_title.clone())
            .unwrap_or_else(|| "Untitled.asm".to_string());
        let title = format!(
            "ZT47-8085-Sim — {}{}",
            doc_label,
            if self.dirty { " *" } else { "" }
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        // Handle global keyboard shortcuts (unless remapping a keybind in the Keybindings modal)
        if self.capturing_keybind_for.is_none() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num0)) {
                self.prefs.font_size = 14.5;
                self.prefs.save();
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
                self.request_discard_or_run(PendingDiscardAction::QuitApp);
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
                self.show_find_bar = true;
            } else if let Some(act) = self.prefs.poll_triggered_action(ctx) {
                self.dispatch_action(act);
            }
        }

        // Advance time-budgeted non-blocking 8085 simulation slice if Running
        if self.sim_state == SimState::Running {
            self.run_time_budgeted_slice(Duration::from_millis(6));
            ctx.request_repaint();
        }

        // Check PC highlight pulse timer (requests smooth end-of-pulse repaint without idle spin)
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

        // 1. Top Menu Bar & Toolbar
        egui::TopBottomPanel::top("zt47_top_chrome")
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                self.render_menu_bar(ui, ctx);
                ui.add_space(3.0);
                self.render_toolbar(ui, &palette);
            });

        // 2. Bottom Clickable Diagnostics Panel
        egui::TopBottomPanel::bottom("zt47_bottom_diagnostics")
            .resizable(true)
            .default_height(88.0)
            .min_height(60.0)
            .max_height(220.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Diagnostics ({}) — Click row to jump to line",
                            self.diagnostics.len()
                        ))
                        .strong()
                        .size(11.5)
                        .color(palette.muted_fg),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let vim_label = if self.prefs.vim_mode {
                            format!("VIM: {}", self.vim.mode.badge_label())
                        } else {
                            "Vim: OFF".to_string()
                        };
                        let vim_col = if self.prefs.vim_mode {
                            palette.accent
                        } else {
                            palette.muted_fg
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(vim_label)
                                        .monospace()
                                        .strong()
                                        .size(11.0)
                                        .color(vim_col),
                                )
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if self.prefs.vim_mode {
                                        palette.accent
                                    } else {
                                        palette.border
                                    },
                                )),
                            )
                            .on_hover_text(format!(
                                "Click or press {} to toggle Vim Mode ON / OFF",
                                self.prefs.shortcut_label(Action::ToggleVimMode)
                            ))
                            .clicked()
                        {
                            self.set_vim_mode(!self.prefs.vim_mode);
                        }

                        ui.label(
                            RichText::new(format!(
                                "Ln {}, Col {}  |  Font {:.1} pt  |  BP: {}  ",
                                self.cursor_line + 1,
                                self.cursor_col + 1,
                                self.prefs.font_size,
                                self.breakpoints.len()
                            ))
                            .monospace()
                            .size(11.0)
                            .color(palette.muted_fg),
                        );

                        if self.prefs.vim_mode {
                            let pending = self.vim.pending_display();
                            if !pending.is_empty() {
                                ui.label(
                                    RichText::new(format!("[{}]  ", pending))
                                        .monospace()
                                        .strong()
                                        .size(11.5)
                                        .color(palette.warning),
                                );
                            } else if !self.vim.status_msg.is_empty() {
                                ui.label(
                                    RichText::new(format!("{}  ", self.vim.status_msg))
                                        .monospace()
                                        .size(11.0)
                                        .color(palette.accent),
                                );
                            }
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .id_salt("zt47_diag_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut jump_line = None;
                        for d in &self.diagnostics {
                            let (tag, col) = match d.level {
                                DiagLevel::Error => ("ERROR", palette.error),
                                DiagLevel::Warning => ("WARN ", palette.warning),
                                DiagLevel::Info => ("INFO ", palette.accent),
                            };
                            let line_str = if d.line > 0 {
                                format!("L{:<4}", d.line)
                            } else {
                                "     ".to_string()
                            };
                            let row_txt = format!("[{}] {}  {}", tag, line_str, d.message);
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(row_txt).monospace().size(12.0).color(col),
                                )
                                .frame(false),
                            );
                            if resp.clicked() && d.line > 0 {
                                jump_line = Some(d.line - 1);
                            }
                        }
                        if let Some(target_ln) = jump_line {
                            self.cursor_line = target_ln;
                            self.scroll_editor_to_line = Some(target_ln);
                        }
                    });
            });

        // 3. Left CPU Register & Flag Inspector Sidebar
        let mut panel_actions = PanelActions::default();
        if self.prefs.show_side_inspector {
            egui::SidePanel::left("zt47_left_cpu_sidebar")
                .resizable(true)
                .default_width(232.0)
                .width_range(205.0..=340.0)
                .frame(
                    egui::Frame::NONE
                        .fill(palette.panel_bg)
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .stroke(Stroke::new(1.0_f32, palette.border)),
                )
                .show(ctx, |ui| {
                    show_cpu_inspector(
                        ui,
                        &mut self.cpu,
                        &palette,
                        pc_pulse_active,
                        self.sim_state == SimState::Running,
                        &mut self.quick_poke,
                        &mut panel_actions,
                    );
                });
        }

        // 4. Right 7-Tab Virtualized Memory / I/O / Vars / Stack / Keypad / Trace / Disassembly Inspector
        egui::SidePanel::right("zt47_right_tabs_panel")
            .resizable(true)
            .default_width(430.0)
            .width_range(330.0..=760.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                show_inspector_tabs(
                    ui,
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
            });

        // Apply cross-panel actions emitted by CPU Inspector or Tabs
        if let Some(addr) = panel_actions.open_bulk_memory_modal {
            self.bulk_modal.addr_input = format!("{:04X}h", addr);
            self.bulk_modal.open = true;
        }
        if panel_actions.open_watchpoints_modal {
            self.watchpoints_modal.open = true;
        }
        if let Some(addr) = panel_actions.jump_to_memory_addr {
            self.active_tab = InspectorTab::Memory;
            self.mem_view.focus_address(addr);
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

        // 5. Center 8085 Source Editor Panel
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(6, 6)),
            )
            .show(ctx, |ui| {
                // Optional Find / Go-to-Line bar
                if self.show_find_bar {
                    egui::Frame::NONE
                        .fill(palette.card_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(egui::CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Find:");
                                let f_resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.find_query)
                                        .desired_width(150.0),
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
                                            self.scroll_editor_to_line = Some(idx);
                                            break;
                                        }
                                    }
                                }
                                ui.separator();
                                ui.label("Go to Line:");
                                let g_resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.goto_line_input)
                                        .desired_width(60.0),
                                );
                                if ui.button("Jump").clicked()
                                    || (g_resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter)))
                                {
                                    if let Ok(ln1) = self.goto_line_input.trim().parse::<usize>() {
                                        let total = self.source.split('\n').count().max(1);
                                        let target = ln1.saturating_sub(1).min(total - 1);
                                        self.cursor_line = target;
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
                    ui.add_space(4.0);
                }

                let editor_id = egui::Id::new("zt47_main_asm_editor");
                if let Some(sync_idx) = self.pending_editor_cursor_sync.take() {
                    store_editor_cursor(ctx, editor_id, sync_idx);
                }
                if self.focus_editor_next_frame {
                    self.focus_editor_next_frame = false;
                    ctx.memory_mut(|m| m.request_focus(editor_id));
                }

                // Inline Vim Command (`:`) & Search (`/`, `?`) Bar anchored cleanly below the editor
                if self.prefs.vim_mode && self.vim.mode.is_command_bar() {
                    let before_cmd = self.source.clone();
                    let before_cur = self.cursor_char_idx;
                    egui::TopBottomPanel::bottom("zt47_vim_inline_cmd_bar")
                        .frame(
                            egui::Frame::NONE
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(1.2_f32, palette.accent))
                                .corner_radius(egui::CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(8, 4)),
                        )
                        .show_inside(ui, |ui| {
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
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(prefix)
                                        .monospace()
                                        .strong()
                                        .size(13.5)
                                        .color(palette.accent),
                                );
                                let cmd_id = egui::Id::new("zt47_vim_cmd_line_input");
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.vim.cmd_input)
                                        .id(cmd_id)
                                        .frame(false)
                                        .desired_width(ui.available_width() - 62.0)
                                        .font(FontId::new(13.0, FontFamily::Monospace))
                                        .hint_text(hint),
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
                        });
                    ui.add_space(3.0);
                }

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
                    ui,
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
                    self.apply_vim_step_outcome(ctx, vim_out, before_edit, before_cursor);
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
            });

        // 6. Floating Modals
        self.render_modals(ctx, &palette);

        // After the initial OpenGL shader compile frames complete, release one-time driver compiler pages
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
    let mut startup_file: Option<PathBuf> = None;
    let mut idx = 0;
    while idx < raw_args.len() {
        if raw_args[idx] == "--bench-report" && idx + 1 < raw_args.len() {
            bench_report = Some(PathBuf::from(&raw_args[idx + 1]));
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
        .with_inner_size([1280.0, 780.0])
        .with_min_inner_size([960.0, 580.0]);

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
            Ok(Box::new(app))
        }),
    )
}
