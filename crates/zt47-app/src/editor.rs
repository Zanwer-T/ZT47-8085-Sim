use crate::themes::ThemePalette;
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2,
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
}

pub fn build_8085_layout_job(
    text: &str,
    font_size: f32,
    wrap_width: f32,
    palette: &ThemePalette,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font_id = FontId::new(font_size, FontFamily::Monospace);

    let fmt = |color: Color32| TextFormat {
        font_id: font_id.clone(),
        color,
        ..Default::default()
    };

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut at_line_start = true;
    let mut seen_mnemonic_on_line = false;

    while i < len {
        let b = bytes[i];

        // Newline
        if b == b'\n' {
            job.append("\n", 0.0, fmt(palette.fg));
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
            job.append(&text[start..i], 0.0, fmt(palette.fg));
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
            job.append(slice, 0.0, fmt(color));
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
            job.append(&text[start..i], 0.0, fmt(palette.syntax_number));
            at_line_start = false;
            continue;
        }

        // Punctuation / operators
        if matches!(b, b',' | b'+' | b'-' | b':') {
            job.append(&text[i..i + 1], 0.0, fmt(palette.muted_fg));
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

        job.append(word, 0.0, fmt(color));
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

/// Convert a character index in `source` into its 0-based line number.
pub fn char_index_to_line(source: &str, char_idx: usize) -> usize {
    let mut line = 0usize;
    for (idx, ch) in source.chars().enumerate() {
        if idx >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
        }
    }
    line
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

///Convert a character index into a UTF-8 byte offset.
pub fn char_index_to_byte_offset(source: &str, char_idx: usize) -> usize {
    source
        .char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(source.len())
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
) -> EditorOutput {
    let mut zoom_delta = 0.0f32;
    let mut toggled_breakpoint_line = None;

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
    let row_height = ui.fonts(|f| f.row_height(&font_id));
    let total_lines = source.split('\n').count().max(1);
    let gutter_digits = total_lines.to_string().len().max(3);
    let gutter_width = (gutter_digits as f32 * font_size * 0.62) + 34.0;
    let text_margin_y = 6.0f32;

    let mut text_changed = false;

    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(egui::CornerRadius::same(6))
        .show(ui, |ui| {
            let mut scroll = egui::ScrollArea::both()
                .id_salt("zt47_asm_editor_scroll")
                .auto_shrink([false, false]);

            if let Some(target_line) = scroll_to_line.take() {
                let target_y = (target_line as f32 * row_height - row_height * 4.0).max(0.0);
                scroll = scroll.vertical_scroll_offset(target_y);
            }

            scroll.show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal_top(|ui| {
                    // 1. Synchronized Left Gutter (Line numbers + Clickable Breakpoints + Active PC Arrow + Diagnostics)
                    let content_h =
                        (total_lines as f32 * row_height + text_margin_y * 2.0 + 28.0)
                            .max(ui.available_height());
                    let (gutter_rect, gutter_resp) = ui.allocate_exact_size(
                        Vec2::new(gutter_width, content_h),
                        Sense::click(),
                    );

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
                        let first_vis = (((clip.top() - gutter_rect.top() - text_margin_y)
                            / row_height)
                            .floor()
                            .max(0.0)) as usize;
                        let last_vis = (((clip.bottom() - gutter_rect.top() - text_margin_y)
                            / row_height)
                            .ceil()
                            .max(0.0) as usize)
                            .min(total_lines);

                        for ln in first_vis..last_vis {
                            let y_top = gutter_rect.top() + text_margin_y + (ln as f32) * row_height;
                            let row_rect = Rect::from_min_size(
                                Pos2::new(gutter_rect.left(), y_top),
                                Vec2::new(gutter_width - 2.0, row_height),
                            );

                            let is_pc = active_pc_line == Some(ln);
                            let has_bp = breakpoints.contains(&ln);
                            let diag = line_diags.get(&(ln + 1)).copied();

                            if is_pc {
                                painter.rect_filled(row_rect, 0.0, palette.trace_bg);
                            }

                            // Breakpoint dot (left slot)
                            let dot_center = Pos2::new(gutter_rect.left() + 11.0, row_rect.center().y);
                            if has_bp {
                                painter.circle_filled(
                                    dot_center,
                                    (font_size * 0.30).clamp(3.5, 6.5),
                                    Color32::from_rgb(0xef, 0x44, 0x44),
                                );
                                painter.circle_stroke(
                                    dot_center,
                                    (font_size * 0.30).clamp(3.5, 6.5),
                                    Stroke::new(1.0_f32, Color32::WHITE),
                                );
                            }

                            // Active PC execution indicator or Error/Warning marker (second slot)
                            if is_pc {
                                painter.text(
                                    Pos2::new(gutter_rect.left() + 22.0, row_rect.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    "\u{25b6}",
                                    FontId::new(font_size * 0.78, FontFamily::Proportional),
                                    palette.accent,
                                );
                            } else if let Some(d) = diag {
                                let (sym, col) = if d.level == DiagLevel::Error {
                                    ("!", palette.error)
                                } else {
                                    ("!", palette.warning)
                                };
                                painter.circle_filled(
                                    Pos2::new(gutter_rect.left() + 22.0, row_rect.center().y),
                                    (font_size * 0.28).clamp(3.5, 6.0),
                                    col,
                                );
                                painter.text(
                                    Pos2::new(gutter_rect.left() + 22.0, row_rect.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    sym,
                                    FontId::new(font_size * 0.72, FontFamily::Monospace),
                                    Color32::BLACK,
                                );
                            }

                            // Right-aligned 1-based line number
                            let ln_color = if is_pc {
                                palette.trace_fg
                            } else if ln == *cursor_line_out {
                                palette.accent
                            } else {
                                palette.gutter_fg
                            };
                            painter.text(
                                Pos2::new(gutter_rect.right() - 7.0, y_top),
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
                            let rel_y = (pos.y - gutter_rect.top() - text_margin_y).max(0.0);
                            let clicked_line = ((rel_y / row_height).floor() as usize)
                                .min(total_lines.saturating_sub(1));
                            toggled_breakpoint_line = Some(clicked_line);
                        }
                    }

                    // Hover tooltip in gutter when hovering a line with a diagnostic
                    if let Some(hover_pos) = ui.ctx().pointer_hover_pos() {
                        if gutter_rect.contains(hover_pos) {
                            let rel_y = (hover_pos.y - gutter_rect.top() - text_margin_y).max(0.0);
                            let hovered_line = ((rel_y / row_height).floor() as usize)
                                .min(total_lines.saturating_sub(1));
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

                    // 2. Main Assembly Code Surface with full-line active PC execution trace highlight
                    let editor_w = ui.available_width().max(520.0);
                    let pal_copy = *palette;
                    let mut layouter = |ui: &Ui, string: &str, _wrap_width: f32| {
                        let job = build_8085_layout_job(string, font_size, f32::INFINITY, &pal_copy);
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
                        .margin(egui::Margin::symmetric(8, text_margin_y as i8))
                        .desired_width(f32::INFINITY)
                        .desired_rows(total_lines.max(26))
                        .lock_focus(true)
                        .interactive(!read_only)
                        .layouter(&mut layouter);

                    let out = te.show(ui);
                    if out.response.changed() {
                        text_changed = true;
                    }
                    if let Some(cursor_range) = out.cursor_range {
                        let idx = cursor_range.primary.ccursor.index;
                        *cursor_line_out = char_index_to_line(source, idx);
                    }
                });
            });
        });

    EditorOutput {
        text_changed,
        toggled_breakpoint_line,
        zoom_delta,
    }
}
