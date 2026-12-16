use crate::themes::ThemePalette;
use crate::vim::{
    line_bounds, pos_to_line_col, VimHostCommand, VimState, VimStepOutcome, VimSubMode,
};
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    Color32, FontFamily, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};
use std::collections::{BTreeSet, HashMap};
use zt47_asm::{DiagLevel, Diagnostic};
use zt47_core::lookup_mnemonic_shape;

const DIRECTIVES: &[&str] = &["ORG", "EQU", "DB", "DS", "END"];
const REGISTERS: &[&str] = &["A", "B", "C", "D", "E", "H", "L", "M", "SP", "PSW"];

pub struct EditorOutput {
    pub text_changed: bool,
    pub toggled_breakpoint_line: Option<usize>,
    pub zoom_delta: f32,
    pub cursor_col: usize,
    pub cursor_char_idx: usize,
    pub vim_outcome: VimStepOutcome,
}

enum ExtractedVimEvent {
    Escape,
    Redo,
    Text(String),
    MotionKey(char, usize),
}

fn merge_vim_outcome(dst: &mut VimStepOutcome, step: VimStepOutcome) {
    dst.text_changed |= step.text_changed;
    dst.start_insert_coalesce |= step.start_insert_coalesce;
    dst.finish_insert_coalesce |= step.finish_insert_coalesce;
    if step.clipboard_yank.is_some() {
        dst.clipboard_yank = step.clipboard_yank;
    }
    if step.scroll_to_line.is_some() {
        dst.scroll_to_line = step.scroll_to_line;
    }
    if step.host_cmd.is_some() {
        dst.host_cmd = step.host_cmd;
    }
}

fn clamp_to_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[allow(clippy::too_many_arguments)]
fn append_span_with_selection(
    job: &mut LayoutJob,
    text: &str,
    start: usize,
    end: usize,
    normal_color: Color32,
    selected_fg: Color32,
    font_id: &FontId,
    sel_bytes: Option<(usize, usize)>,
) {
    if start >= end {
        return;
    }
    let mk_fmt = |color: Color32| TextFormat {
        font_id: font_id.clone(),
        color,
        ..Default::default()
    };
    if let Some((raw_s0, raw_s1)) = sel_bytes {
        let s0 = clamp_to_char_boundary(text, raw_s0);
        let s1 = clamp_to_char_boundary(text, raw_s1);
        if s0 < s1 && start < s1 && end > s0 {
            let ov_start = start.max(s0);
            let ov_end = end.min(s1);
            if start < ov_start {
                job.append(&text[start..ov_start], 0.0, mk_fmt(normal_color));
            }
            if ov_start < ov_end {
                job.append(&text[ov_start..ov_end], 0.0, mk_fmt(selected_fg));
            }
            if ov_end < end {
                job.append(&text[ov_end..end], 0.0, mk_fmt(normal_color));
            }
            return;
        }
    }
    job.append(&text[start..end], 0.0, mk_fmt(normal_color));
}

#[allow(dead_code)]
pub fn build_8085_layout_job(
    text: &str,
    font_size: f32,
    wrap_width: f32,
    palette: &ThemePalette,
) -> LayoutJob {
    build_8085_layout_job_selected(text, font_size, wrap_width, palette, None)
}

pub fn build_8085_layout_job_selected(
    text: &str,
    font_size: f32,
    wrap_width: f32,
    palette: &ThemePalette,
    selected_byte_range: Option<(usize, usize)>,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font_id = FontId::new(font_size, FontFamily::Monospace);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut at_line_start = true;
    let mut seen_mnemonic_on_line = false;

    while i < len {
        let b = bytes[i];

        // Newline
        if b == b'\n' {
            append_span_with_selection(
                &mut job,
                text,
                i,
                i + 1,
                palette.fg,
                palette.selection_fg,
                &font_id,
                selected_byte_range,
            );
            i += 1;
            at_line_start = true;
            seen_mnemonic_on_line = false;
            continue;
        }

        // Whitespace
        if b.is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i] != b'\n' && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            append_span_with_selection(
                &mut job,
                text,
                start,
                i,
                palette.fg,
                palette.selection_fg,
                &font_id,
                selected_byte_range,
            );
            continue;
        }

        // Comment (;... to end of line), with special highlight for `;@` auto-breakpoint marker!
        if b == b';' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            let slice = &text[start..i];
            let color = if slice.starts_with(";@") {
                palette.syntax_auto_bp
            } else {
                palette.syntax_comment
            };
            append_span_with_selection(
                &mut job,
                text,
                start,
                i,
                color,
                palette.selection_fg,
                &font_id,
                selected_byte_range,
            );
            continue;
        }

        // String or char literal
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < len && bytes[i] != b'\n' {
                if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] != b'\n' {
                    let step = text[i + 1..].chars().next().map_or(1, |c| c.len_utf8());
                    i += 1 + step;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            append_span_with_selection(
                &mut job,
                text,
                start,
                i,
                palette.syntax_number,
                palette.selection_fg,
                &font_id,
                selected_byte_range,
            );
            at_line_start = false;
            continue;
        }

        // Punctuation / operators
        if matches!(b, b',' | b'+' | b'-' | b':') {
            append_span_with_selection(
                &mut job,
                text,
                i,
                i + 1,
                palette.muted_fg,
                palette.selection_fg,
                &font_id,
                selected_byte_range,
            );
            i += 1;
            continue;
        }

        // Word / token (guarantee full UTF-8 codepoint boundary slice)
        let start = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b';' | b',' | b'+' | b'-' | b':' | b'"' | b'\'')
        {
            i += 1;
        }
        let word = &text[start..i];

        // Peek if immediately followed by `:` -> label definition!
        let is_label_def = at_line_start && i < len && bytes[i] == b':';
        let upper = word.to_ascii_uppercase();

        let color = if is_label_def {
            palette.syntax_label
        } else if DIRECTIVES.contains(&upper.as_str()) {
            seen_mnemonic_on_line = true;
            palette.syntax_directive
        } else if !seen_mnemonic_on_line && lookup_mnemonic_shape(&upper).is_some() {
            seen_mnemonic_on_line = true;
            palette.syntax_mnemonic
        } else if seen_mnemonic_on_line && REGISTERS.contains(&upper.as_str()) {
            palette.syntax_register
        } else if is_numeric_token(word) {
            palette.syntax_number
        } else if at_line_start {
            palette.syntax_label
        } else {
            palette.fg
        };

        append_span_with_selection(
            &mut job,
            text,
            start,
            i,
            color,
            palette.selection_fg,
            &font_id,
            selected_byte_range,
        );
        at_line_start = false;
    }

    job
}

fn is_numeric_token(w: &str) -> bool {
    if w.is_empty() {
        return false;
    }
    if w == "$" {
        return true;
    }
    let first = w.as_bytes()[0];
    if first.is_ascii_digit() {
        return true;
    }
    if w.len() >= 2 && (w.ends_with('h') || w.ends_with('H')) {
        return w[..w.len() - 1].chars().all(|c| c.is_ascii_hexdigit());
    }
    false
}

/// Convert a 0-based line number into its starting character index in `source`.
pub fn line_to_char_index(source: &str, target_line: usize) -> usize {
    if target_line == 0 {
        return 0;
    }
    let mut cur_line = 0usize;
    for (char_idx, ch) in source.chars().enumerate() {
        if ch == '\n' {
            cur_line += 1;
            if cur_line == target_line {
                return char_idx + 1;
            }
        }
    }
    source.chars().count()
}

/// Convert a character index into a UTF-8 byte offset.
pub fn char_index_to_byte_offset(source: &str, char_idx: usize) -> usize {
    source
        .char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(source.len())
}

pub fn store_editor_cursor(ctx: &egui::Context, editor_id: egui::Id, char_idx: usize) {
    let mut state = egui::text_edit::TextEditState::load(ctx, editor_id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(char_idx))));
    state.store(ctx, editor_id);
}

fn store_vim_cursor_state(
    ctx: &egui::Context,
    editor_id: egui::Id,
    source: &str,
    vim: &VimState,
) {
    let mut state = egui::text_edit::TextEditState::load(ctx, editor_id).unwrap_or_default();
    if let Some((sel_anchor, sel_head)) = vim.visual_char_selection(source) {
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(sel_anchor),
            CCursor::new(sel_head),
        )));
    } else {
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(vim.cursor))));
    }
    state.store(ctx, editor_id);
}

#[allow(clippy::too_many_arguments)]
pub fn show_assembly_editor(
    ui: &mut Ui,
    editor_id: egui::Id,
    source: &mut String,
    font_size: f32,
    read_only: bool,
    palette: &ThemePalette,
    breakpoints: &BTreeSet<usize>,
    active_pc_line: Option<usize>,
    diagnostics: &[Diagnostic],
    cursor_line_out: &mut usize,
    scroll_to_line: &mut Option<usize>,
    vim_enabled: bool,
    vim: &mut VimState,
) -> EditorOutput {
    let mut zoom_delta = 0.0f32;
    let mut toggled_breakpoint_line = None;
    let mut vim_outcome = VimStepOutcome::default();
    let mut text_changed = false;

    // Handle Ctrl+Scroll wheel zoom when pointer is inside the editor area
    let editor_rect_est = ui.available_rect_before_wrap();
    if ui.rect_contains_pointer(editor_rect_est) {
        let scroll_y = ui.input_mut(|i| {
            if i.modifiers.command || i.modifiers.ctrl {
                let dy = if i.smooth_scroll_delta.y.abs() > 0.0 {
                    i.smooth_scroll_delta.y
                } else {
                    i.raw_scroll_delta.y
                };
                if dy.abs() > 0.0 {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y = 0.0;
                    return dy;
                }
            }
            0.0
        });
        if scroll_y > 0.0 {
            zoom_delta = 1.0;
        } else if scroll_y < 0.0 {
            zoom_delta = -1.0;
        }
    }

    // Vim modal keyboard pre-processing (before `egui::TextEdit` sees raw events!)
    let editor_focused = ui.memory(|m| m.has_focus(editor_id));
    if vim_enabled && !read_only {
        if let Some(state) = egui::text_edit::TextEditState::load(ui.ctx(), editor_id) {
            if let Some(cr) = state.cursor.char_range() {
                if matches!(vim.mode, VimSubMode::Insert | VimSubMode::Replace) {
                    vim.cursor = cr.primary.index;
                }
            }
        }

        if editor_focused && !vim.mode.is_command_bar() {
            match vim.mode {
                VimSubMode::Insert => {
                    let exited = ui.input_mut(|i| {
                        let esc = i.consume_key(Modifiers::NONE, Key::Escape)
                            || i.consume_key(Modifiers::CTRL, Key::OpenBracket);
                        if esc {
                            i.events.retain(|ev| !matches!(ev, egui::Event::Text(_)));
                            true
                        } else {
                            for ev in &i.events {
                                match ev {
                                    egui::Event::Text(s) => vim.record_insert_text(s),
                                    egui::Event::Key {
                                        key: Key::Enter,
                                        pressed: true,
                                        modifiers,
                                        ..
                                    } if !modifiers.ctrl && !modifiers.alt => {
                                        vim.record_insert_text("\n");
                                    }
                                    egui::Event::Key {
                                        key: Key::Tab,
                                        pressed: true,
                                        modifiers,
                                        ..
                                    } if !modifiers.ctrl && !modifiers.alt => {
                                        vim.record_insert_text("\t");
                                    }
                                    egui::Event::Key {
                                        key: Key::Backspace,
                                        pressed: true,
                                        ..
                                    } => {
                                        vim.record_insert_backspace();
                                    }
                                    _ => {}
                                }
                            }
                            false
                        }
                    });
                    if exited {
                        let step = vim.exit_insert_to_normal(source);
                        merge_vim_outcome(&mut vim_outcome, step);
                        store_vim_cursor_state(ui.ctx(), editor_id, source, vim);
                    }
                }
                VimSubMode::Replace => {
                    let mut rep_chunks: Vec<String> = Vec::new();
                    let mut backspaces = 0usize;
                    let exited = ui.input_mut(|i| {
                        let esc = i.consume_key(Modifiers::NONE, Key::Escape)
                            || i.consume_key(Modifiers::CTRL, Key::OpenBracket);
                        if esc {
                            i.events.retain(|ev| !matches!(ev, egui::Event::Text(_)));
                            return true;
                        }
                        i.events.retain(|ev| match ev {
                            egui::Event::Text(s) => {
                                rep_chunks.push(s.clone());
                                false
                            }
                            egui::Event::Key {
                                key: Key::Backspace,
                                pressed: true,
                                modifiers,
                                ..
                            } if !modifiers.ctrl && !modifiers.alt => {
                                backspaces += 1;
                                false
                            }
                            _ => true,
                        });
                        false
                    });

                    if exited {
                        let step = vim.exit_insert_to_normal(source);
                        merge_vim_outcome(&mut vim_outcome, step);
                    } else {
                        for chunk in rep_chunks {
                            let step = vim.handle_replace_text(source, &chunk);
                            text_changed |= step.text_changed;
                            merge_vim_outcome(&mut vim_outcome, step);
                        }
                        if backspaces > 0 {
                            let chars: Vec<char> = source.chars().collect();
                            let bounds = line_bounds(&chars);
                            let (ln, col) =
                                pos_to_line_col(&bounds, vim.cursor.min(chars.len()));
                            vim.cursor = bounds[ln].0 + col.saturating_sub(backspaces);
                        }
                    }
                    store_vim_cursor_state(ui.ctx(), editor_id, source, vim);
                }
                VimSubMode::Normal | VimSubMode::Visual | VimSubMode::VisualLine => {
                    let mut extracted: Vec<ExtractedVimEvent> = Vec::new();
                    ui.input_mut(|i| {
                        if i.consume_key(Modifiers::NONE, Key::Escape)
                            || i.consume_key(Modifiers::CTRL, Key::OpenBracket)
                        {
                            extracted.push(ExtractedVimEvent::Escape);
                        }
                        if i.consume_key(Modifiers::CTRL, Key::Y)
                            || i.consume_key(Modifiers::COMMAND, Key::Y)
                        {
                            extracted.push(ExtractedVimEvent::Redo);
                        }

                        i.events.retain(|ev| match ev {
                            egui::Event::Text(s) => {
                                extracted.push(ExtractedVimEvent::Text(s.clone()));
                                false
                            }
                            egui::Event::Cut => false,
                            egui::Event::Paste(_) => false,
                            egui::Event::Copy => {
                                if matches!(
                                    vim.mode,
                                    VimSubMode::Visual | VimSubMode::VisualLine
                                ) {
                                    extracted.push(ExtractedVimEvent::MotionKey('y', 1));
                                }
                                false
                            }
                            egui::Event::Key {
                                key,
                                pressed,
                                modifiers,
                                ..
                            } if !modifiers.ctrl && !modifiers.command && !modifiers.alt => {
                                let mapped = match key {
                                    Key::ArrowLeft | Key::Backspace => Some(('h', 1)),
                                    Key::ArrowDown => Some(('j', 1)),
                                    Key::ArrowUp => Some(('k', 1)),
                                    Key::ArrowRight => Some(('l', 1)),
                                    Key::Home => Some(('0', 1)),
                                    Key::End => Some(('$', 1)),
                                    Key::Delete => Some(('x', 1)),
                                    Key::Enter => Some(('+', 1)),
                                    Key::PageUp => Some(('k', 16)),
                                    Key::PageDown => Some(('j', 16)),
                                    Key::Tab => Some(('\0', 0)),
                                    _ => None,
                                };
                                if let Some((mch, reps)) = mapped {
                                    if *pressed && reps > 0 && mch != '\0' {
                                        extracted.push(ExtractedVimEvent::MotionKey(mch, reps));
                                    }
                                    false
                                } else {
                                    true
                                }
                            }
                            _ => true,
                        });
                    });

                    for item in extracted {
                        match item {
                            ExtractedVimEvent::Escape => {
                                let step = vim.handle_escape(source);
                                merge_vim_outcome(&mut vim_outcome, step);
                            }
                            ExtractedVimEvent::Redo => {
                                vim_outcome.host_cmd = Some(VimHostCommand::Redo);
                            }
                            ExtractedVimEvent::Text(s) => {
                                for ch in s.chars() {
                                    let step = vim.handle_normal_or_visual_key(source, ch);
                                    text_changed |= step.text_changed;
                                    merge_vim_outcome(&mut vim_outcome, step);
                                    if matches!(
                                        vim.mode,
                                        VimSubMode::Insert
                                            | VimSubMode::Replace
                                            | VimSubMode::Command
                                            | VimSubMode::SearchForward
                                            | VimSubMode::SearchBackward
                                    ) {
                                        break;
                                    }
                                }
                            }
                            ExtractedVimEvent::MotionKey(mch, reps) => {
                                for _ in 0..reps {
                                    let step = vim.handle_normal_or_visual_key(source, mch);
                                    text_changed |= step.text_changed;
                                    merge_vim_outcome(&mut vim_outcome, step);
                                }
                            }
                        }
                    }

                    if let Some(target_ln) = vim_outcome.scroll_to_line {
                        *scroll_to_line = Some(target_ln);
                    }
                    store_vim_cursor_state(ui.ctx(), editor_id, source, vim);
                }
                VimSubMode::Command | VimSubMode::SearchForward | VimSubMode::SearchBackward => {}
            }
        } else if !vim.mode.is_command_bar() {
            // Keep Visual selection / Normal cursor synced even when unfocused
            store_vim_cursor_state(ui.ctx(), editor_id, source, vim);
        }
    }

    // Map 1-based line -> diagnostic for inline gutter markers & tooltips
    let mut line_diags: HashMap<usize, &Diagnostic> = HashMap::new();
    for d in diagnostics {
        if d.line > 0 && d.level != DiagLevel::Info {
            line_diags
                .entry(d.line)
                .and_modify(|prev| {
                    if d.level == DiagLevel::Error {
                        *prev = d;
                    }
                })
                .or_insert(d);
        }
    }

    let font_id = FontId::new(font_size, FontFamily::Monospace);
    let row_height = ui.fonts(|f| {
        let g = f.layout_no_wrap("M\nM".to_owned(), font_id.clone(), Color32::WHITE);
        if g.rows.len() >= 2 {
            (g.rows[1].rect.min.y - g.rows[0].rect.min.y).max(1.0)
        } else {
            f.row_height(&font_id)
        }
    });
    let glyph_width = ui
        .fonts(|f| f.glyph_width(&font_id, 'M'))
        .max(font_size * 0.56);
    let total_lines = source.split('\n').count().max(1);
    let gutter_digits = total_lines.to_string().len().max(2);
    let has_markers =
        !breakpoints.is_empty() || active_pc_line.is_some() || !line_diags.is_empty();
    let marker_lane = if has_markers {
        (font_size * 0.92).clamp(13.0, 17.0)
    } else {
        4.0
    };
    let gutter_width = (marker_lane + (gutter_digits as f32 * glyph_width) + 9.0).ceil();
    let text_margin_y = 6.0f32;

    let mut cursor_col = 0usize;
    let mut cursor_char_idx = vim.cursor;

    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(egui::CornerRadius::same(4))
        .show(ui, |ui| {
            let max_h = (ui.available_height() - 2.0).max(60.0);
            let max_w = (ui.available_width() - 2.0).max(120.0);
            let mut scroll = egui::ScrollArea::both()
                .id_salt("zt47_asm_editor_scroll")
                .max_height(max_h)
                .max_width(max_w)
                .auto_shrink([false, false]);

            if let Some(target_line) = scroll_to_line.take() {
                let target_y = (target_line as f32 * row_height - row_height * 4.0).max(0.0);
                scroll = scroll.vertical_scroll_offset(target_y);
            }

            scroll.show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal_top(|ui| {
                    // 1. Allocate Synchronized Left Gutter (painted after TextEdit so every row locks 1:1 to `out.galley.rows`)
                    let content_h =
                        (total_lines as f32 * row_height + text_margin_y * 2.0 + 28.0)
                            .max(ui.available_height());
                    let (gutter_rect, gutter_resp) = ui.allocate_exact_size(
                        Vec2::new(gutter_width, content_h),
                        Sense::click(),
                    );

                    // 2. Main Assembly Code Surface with high-contrast selected-token rendering & active PC trace bar
                    let editor_w = ui.available_width().max(520.0);
                    let pal_copy = *palette;

                    // Pre-fetch current selection char range ONLY when editor is interactive & focused
                    // (egui::TextEdit only paints `selection.bg_fill` while focused & interactive!)
                    let editor_has_focus = !read_only && ui.ctx().memory(|m| m.has_focus(editor_id));
                    let pre_sel_chars: Option<(usize, usize)> = if editor_has_focus {
                        egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                            .and_then(|st| st.cursor.char_range())
                            .and_then(|cr| {
                                let a = cr.primary.index.min(cr.secondary.index);
                                let b = cr.primary.index.max(cr.secondary.index);
                                (a < b).then_some((a, b))
                            })
                    } else {
                        None
                    };
                    let pre_sel_bytes = pre_sel_chars.map(|(a, b)| {
                        (
                            char_index_to_byte_offset(source, a),
                            char_index_to_byte_offset(source, b),
                        )
                    });

                    let source_byte_len = source.len();
                    let mut layouter = |ui: &Ui, string: &str, _wrap_width: f32| {
                        let sel_b = if string.len() == source_byte_len {
                            pre_sel_bytes
                        } else {
                            None
                        };
                        let job = build_8085_layout_job_selected(
                            string,
                            font_size,
                            f32::INFINITY,
                            &pal_copy,
                            sel_b,
                        );
                        ui.fonts(|f| f.layout_job(job))
                    };

                    // Pre-paint the active PC execution trace highlight bar across the full editor line!
                    let top_left = ui.cursor().min;
                    if let Some(pc_ln) = active_pc_line {
                        if pc_ln < total_lines {
                            let y = top_left.y + text_margin_y + (pc_ln as f32) * row_height;
                            let trace_rect = Rect::from_min_size(
                                Pos2::new(top_left.x, y),
                                Vec2::new(editor_w.max(1600.0), row_height),
                            );
                            ui.painter().rect_filled(trace_rect, 2.0, palette.trace_bg);
                        }
                    }

                    let te = egui::TextEdit::multiline(source)
                        .id(editor_id)
                        .code_editor()
                        .frame(false)
                        .margin(egui::Margin::symmetric(6, text_margin_y as i8))
                        .desired_width(f32::INFINITY)
                        .desired_rows(total_lines.max(26))
                        .lock_focus(true)
                        .interactive(!read_only)
                        .layouter(&mut layouter);

                    let out = te.show(ui);
                    if out.response.changed() {
                        text_changed = true;
                    }

                    // Paint Left Gutter locked 1:1 to `out.galley.rows` (zero cumulative row drift!)
                    if ui.is_rect_visible(gutter_rect) {
                        let painter = ui.painter();
                        painter.rect_filled(gutter_rect, 0.0, palette.gutter_bg);
                        painter.line_segment(
                            [
                                Pos2::new(gutter_rect.right() - 1.0, gutter_rect.top()),
                                Pos2::new(gutter_rect.right() - 1.0, gutter_rect.bottom()),
                            ],
                            Stroke::new(1.0_f32, palette.border),
                        );

                        let clip = painter.clip_rect();
                        for ln in 0..total_lines {
                            let (y_top, rh) = if let Some(grow) = out.galley.rows.get(ln) {
                                (
                                    out.galley_pos.y + grow.rect.min.y,
                                    grow.rect.height().max(row_height),
                                )
                            } else {
                                (
                                    out.galley_pos.y + (ln as f32) * row_height,
                                    row_height,
                                )
                            };
                            if y_top + rh < clip.top() {
                                continue;
                            }
                            if y_top > clip.bottom() {
                                break;
                            }
                            let row_rect = Rect::from_min_size(
                                Pos2::new(gutter_rect.left(), y_top),
                                Vec2::new(gutter_width - 2.0, rh),
                            );

                            let is_pc = active_pc_line == Some(ln);
                            let has_bp = breakpoints.contains(&ln);
                            let diag = line_diags.get(&(ln + 1)).copied();

                            if is_pc {
                                painter.rect_filled(row_rect, 0.0, palette.trace_bg);
                            }

                            let marker_cx = gutter_rect.left() + (marker_lane * 0.55).max(7.5);
                            let marker_center = Pos2::new(marker_cx, row_rect.center().y);
                            if has_bp {
                                let rad = (font_size * 0.28).clamp(3.6, 5.4);
                                painter.circle_filled(
                                    marker_center,
                                    rad,
                                    Color32::from_rgb(0xef, 0x44, 0x44),
                                );
                                painter.circle_stroke(
                                    marker_center,
                                    rad,
                                    Stroke::new(1.0_f32, Color32::WHITE),
                                );
                                if is_pc {
                                    painter.text(
                                        Pos2::new(marker_cx + 0.5, row_rect.center().y),
                                        egui::Align2::CENTER_CENTER,
                                        "\u{25b6}",
                                        FontId::new(font_size * 0.52, FontFamily::Proportional),
                                        Color32::WHITE,
                                    );
                                }
                            } else if is_pc {
                                painter.text(
                                    marker_center,
                                    egui::Align2::CENTER_CENTER,
                                    "\u{25b6}",
                                    FontId::new(font_size * 0.74, FontFamily::Proportional),
                                    palette.accent,
                                );
                            } else if let Some(d) = diag {
                                let (sym, col) = if d.level == DiagLevel::Error {
                                    ("!", palette.error)
                                } else {
                                    ("!", palette.warning)
                                };
                                painter.circle_filled(
                                    marker_center,
                                    (font_size * 0.28).clamp(3.5, 5.4),
                                    col,
                                );
                                painter.text(
                                    marker_center,
                                    egui::Align2::CENTER_CENTER,
                                    sym,
                                    FontId::new(font_size * 0.70, FontFamily::Monospace),
                                    Color32::BLACK,
                                );
                            }

                            let ln_color = if is_pc {
                                palette.trace_fg
                            } else if ln == *cursor_line_out {
                                palette.accent
                            } else {
                                palette.gutter_fg
                            };
                            painter.text(
                                Pos2::new(gutter_rect.right() - 6.0, y_top),
                                egui::Align2::RIGHT_TOP,
                                format!("{}", ln + 1),
                                font_id.clone(),
                                ln_color,
                            );
                        }
                    }

                    // Click in gutter toggles breakpoint on that exact line
                    if gutter_resp.clicked() {
                        if let Some(pos) = gutter_resp.interact_pointer_pos() {
                            let rel_y = (pos.y - out.galley_pos.y).max(0.0);
                            let clicked_line = out
                                .galley
                                .rows
                                .iter()
                                .position(|r| rel_y < r.rect.max.y)
                                .unwrap_or_else(|| total_lines.saturating_sub(1));
                            toggled_breakpoint_line = Some(clicked_line);
                        }
                    }

                    // Hover tooltip in gutter when hovering a line with a diagnostic
                    if let Some(hover_pos) = ui.ctx().pointer_hover_pos() {
                        if gutter_rect.contains(hover_pos) {
                            let rel_y = (hover_pos.y - out.galley_pos.y).max(0.0);
                            let hovered_line = out
                                .galley
                                .rows
                                .iter()
                                .position(|r| rel_y < r.rect.max.y)
                                .unwrap_or_else(|| total_lines.saturating_sub(1));
                            if let Some(d) = line_diags.get(&(hovered_line + 1)) {
                                gutter_resp.on_hover_text(format!(
                                    "Line {}: {}\n(Click gutter to toggle breakpoint)",
                                    d.line, d.message
                                ));
                            } else {
                                gutter_resp.on_hover_text(format!(
                                    "Line {} — Click to toggle breakpoint",
                                    hovered_line + 1
                                ));
                            }
                        }
                    }

                    // Zero-lag live selection sync: if the user dragged/changed selection on THIS frame,
                    // repaint the selected line spans immediately with `palette.selection_bg` + `palette.selection_fg`!
                    let post_has_focus = !read_only && out.response.has_focus();
                    let post_sel_chars: Option<(usize, usize)> = if post_has_focus {
                        out.cursor_range.and_then(|cr| {
                            let a = cr.primary.ccursor.index.min(cr.secondary.ccursor.index);
                            let b = cr.primary.ccursor.index.max(cr.secondary.ccursor.index);
                            (a < b).then_some((a, b))
                        })
                    } else {
                        None
                    };
                    if post_sel_chars != pre_sel_chars {
                        ui.ctx().request_repaint();
                        if let Some((sel_c0, sel_c1)) = post_sel_chars {
                            let post_sel_bytes = Some((
                                char_index_to_byte_offset(source, sel_c0),
                                char_index_to_byte_offset(source, sel_c1),
                            ));
                            let fresh_galley = ui.fonts(|f| {
                                f.layout_job(build_8085_layout_job_selected(
                                    source,
                                    font_size,
                                    f32::INFINITY,
                                    &pal_copy,
                                    post_sel_bytes,
                                ))
                            });
                            let chars_now: Vec<char> = source.chars().collect();
                            let lbounds = line_bounds(&chars_now);
                            let (ln_start, _) =
                                pos_to_line_col(&lbounds, sel_c0.min(chars_now.len()));
                            let (ln_end, _) =
                                pos_to_line_col(&lbounds, sel_c1.min(chars_now.len()));
                            let clipped = ui.painter().with_clip_rect(out.text_clip_rect);
                            for ln_idx in ln_start..=ln_end.min(lbounds.len().saturating_sub(1)) {
                                let row_c0 = lbounds[ln_idx].0.max(sel_c0);
                                let row_c1 = lbounds[ln_idx].1.min(sel_c1);
                                let p0 = fresh_galley
                                    .pos_from_cursor(&fresh_galley.from_ccursor(CCursor::new(row_c0)));
                                let p1 = fresh_galley
                                    .pos_from_cursor(&fresh_galley.from_ccursor(CCursor::new(row_c1)));
                                let extra_nl = if ln_idx < ln_end && sel_c1 > lbounds[ln_idx].1 {
                                    glyph_width * 0.5
                                } else {
                                    0.0
                                };
                                let span_rect = Rect::from_min_max(
                                    out.galley_pos + p0.min.to_vec2(),
                                    Pos2::new(
                                        out.galley_pos.x + p1.max.x + extra_nl,
                                        out.galley_pos.y + p0.max.y.max(p1.max.y),
                                    ),
                                );
                                if span_rect.width() > 0.5 {
                                    clipped.rect_filled(span_rect, 0.0, palette.selection_bg);
                                    clipped
                                        .with_clip_rect(span_rect.intersect(out.text_clip_rect))
                                        .galley(out.galley_pos, fresh_galley.clone(), palette.fg);
                                }
                            }
                        }
                    }

                    // Sync mouse click / drag selection with Vim state seamlessly (`set mouse=a`)
                    let pointer_used = out.response.clicked()
                        || out.response.dragged()
                        || out.response.drag_stopped();
                    if vim_enabled && !read_only && pointer_used {
                        if let Some(cr) = out.cursor_range {
                            let prim = cr.primary.ccursor.index;
                            let sec = cr.secondary.ccursor.index;
                            if matches!(vim.mode, VimSubMode::Insert | VimSubMode::Replace) {
                                vim.cursor = prim;
                            } else if prim != sec {
                                vim.mode = VimSubMode::Visual;
                                vim.visual_anchor = sec;
                                vim.cursor = if prim > sec {
                                    prim.saturating_sub(1)
                                } else {
                                    prim
                                };
                            } else {
                                vim.cursor = prim;
                                vim.reset_to_normal(source);
                                store_vim_cursor_state(ui.ctx(), editor_id, source, vim);
                            }
                        }
                    }

                    // Determine active cursor line, column, and char index
                    let active_idx = if vim_enabled && !matches!(vim.mode, VimSubMode::Insert) {
                        vim.cursor
                    } else if let Some(cr) = out.cursor_range {
                        let idx = cr.primary.ccursor.index;
                        vim.cursor = idx;
                        idx
                    } else {
                        vim.cursor
                    };

                    let chars: Vec<char> = source.chars().collect();
                    let bounds = line_bounds(&chars);
                    let (ln, col) = pos_to_line_col(&bounds, active_idx.min(chars.len()));
                    *cursor_line_out = ln;
                    cursor_col = col;
                    cursor_char_idx = active_idx.min(chars.len());

                    // Paint Vim Modal Block / Underline Cursor over the active glyph cell!
                    if vim_enabled && !read_only && vim.mode != VimSubMode::Insert {
                        let g_cursor = out
                            .galley
                            .from_ccursor(CCursor::new(cursor_char_idx));
                        let local_rect = out.galley.pos_from_cursor(&g_cursor);
                        let cell_min = out.galley_pos + local_rect.min.to_vec2();
                        let cell_rect = Rect::from_min_size(
                            cell_min,
                            Vec2::new(glyph_width, local_rect.height().max(row_height)),
                        );

                        let painter = ui.painter();
                        if vim.mode == VimSubMode::Replace {
                            let bar = Rect::from_min_max(
                                Pos2::new(cell_rect.left(), cell_rect.bottom() - 2.5),
                                cell_rect.max,
                            );
                            painter.rect_filled(bar, 1.0, palette.warning);
                        } else {
                            let has_focus = out.response.has_focus();
                            if has_focus {
                                let fill = Color32::from_rgba_unmultiplied(
                                    palette.accent.r(),
                                    palette.accent.g(),
                                    palette.accent.b(),
                                    96,
                                );
                                painter.rect_filled(cell_rect, 1.5, fill);
                                painter.rect_stroke(
                                    cell_rect,
                                    1.5,
                                    Stroke::new(1.3_f32, palette.accent),
                                    egui::StrokeKind::Inside,
                                );
                            } else {
                                painter.rect_stroke(
                                    cell_rect,
                                    1.5,
                                    Stroke::new(1.1_f32, palette.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                    }
                });
            });
        });

    EditorOutput {
        text_changed,
        toggled_breakpoint_line,
        zoom_delta,
        cursor_col,
        cursor_char_idx,
        vim_outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::ThemeId;

    #[test]
    fn verify_selected_tokens_use_high_contrast_selection_fg() {
        let code = ";<Program title>\n\njmp start\n\n;data\n\nstart: nop\nhlt\n";
        let sel_start = code.find("jmp").unwrap();
        let sel_end = code.find("hlt").unwrap() + 3;

        for theme in ThemeId::ALL {
            let pal = theme.palette(false);
            let job = build_8085_layout_job_selected(
                code,
                14.0,
                f32::INFINITY,
                &pal,
                Some((sel_start, sel_end)),
            );

            // Every section inside [sel_start..sel_end] MUST use `pal.selection_fg`!
            for sec in &job.sections {
                if sec.byte_range.start >= sel_start && sec.byte_range.end <= sel_end {
                    assert_eq!(
                        sec.format.color, pal.selection_fg,
                        "Theme {:?}: selected token {:?} did not use selection_fg!",
                        theme,
                        &code[sec.byte_range.clone()]
                    );
                } else if sec.byte_range.end <= sel_start && code[sec.byte_range.clone()].starts_with(';') {
                    assert_eq!(sec.format.color, pal.syntax_comment);
                }
            }
        }
    }
}
