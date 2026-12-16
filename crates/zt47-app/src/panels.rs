use crate::themes::{blend, ThemePalette};
use eframe::egui::{self, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use zt47_asm::{
    disassemble_window, parse_hex_address, parse_hex_byte, AssembledProgram, SymbolKind,
};
use zt47_core::{
    format_disassembly, Cpu8085, ImmKind, StackFrameKind, WatchpointState, KEYPAD_MNEMONICS,
};

/// Pixel-aligned single-line input box with exact `width x height` sizing, dead-center vertical
/// text alignment, theme-accent focus border, and high-contrast selected-token rendering.
#[allow(clippy::too_many_arguments)]
pub fn styled_singleline_edit(
    ui: &mut Ui,
    id: egui::Id,
    text: &mut String,
    width: f32,
    height: f32,
    font_id: FontId,
    hint: &str,
    pad_x: i8,
    palette: &ThemePalette,
    select_all_on_focus: bool,
) -> egui::Response {
    let w = width.max(24.0);
    let h = height.max(18.0);
    let pad_f = (pad_x as f32).max(0.0);

    if select_all_on_focus {
        let char_len = text.chars().count();
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(char_len),
        )));
        st.store(ui.ctx(), id);
        ui.ctx().memory_mut(|m| m.request_focus(id));
        ui.ctx().request_repaint();
    }

    let enabled = ui.is_enabled();
    let has_focus = enabled && (select_all_on_focus || ui.ctx().memory(|m| m.has_focus(id)));
    let pre_sel_chars: Option<(usize, usize)> = if has_focus {
        egui::text_edit::TextEditState::load(ui.ctx(), id)
            .and_then(|st| st.cursor.char_range())
            .and_then(|cr| {
                let a = cr.primary.index.min(cr.secondary.index);
                let b = cr.primary.index.max(cr.secondary.index);
                (a < b).then_some((a, b))
            })
    } else {
        None
    };

    let char_to_byte = |s: &str, ci: usize| -> usize {
        s.char_indices()
            .nth(ci)
            .map(|(b, _)| b)
            .unwrap_or(s.len())
    };
    let pre_sel_bytes =
        pre_sel_chars.map(|(a, b)| (char_to_byte(text, a), char_to_byte(text, b)));
    let expected_len = text.len();
    let normal_fg = if enabled {
        palette.fg
    } else {
        blend(palette.editor_bg, palette.fg, 0.36)
    };
    let sel_fg = palette.selection_fg;
    let font_for_layout = font_id.clone();

    let mut layouter = |ui: &Ui, string: &str, _wrap_width: f32| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = f32::INFINITY;
        let mk_fmt = |color: egui::Color32| egui::text::TextFormat {
            font_id: font_for_layout.clone(),
            color,
            ..Default::default()
        };
        if string.len() == expected_len {
            if let Some((mut s0, mut s1)) = pre_sel_bytes {
                s0 = s0.min(string.len());
                s1 = s1.min(string.len());
                while s0 > 0 && !string.is_char_boundary(s0) {
                    s0 -= 1;
                }
                while s1 > 0 && !string.is_char_boundary(s1) {
                    s1 -= 1;
                }
                if s0 < s1 {
                    if s0 > 0 {
                        job.append(&string[..s0], 0.0, mk_fmt(normal_fg));
                    }
                    job.append(&string[s0..s1], 0.0, mk_fmt(sel_fg));
                    if s1 < string.len() {
                        job.append(&string[s1..], 0.0, mk_fmt(normal_fg));
                    }
                    return ui.fonts(|f| f.layout_job(job));
                }
            }
        }
        job.append(string, 0.0, mk_fmt(normal_fg));
        ui.fonts(|f| f.layout_job(job))
    };

    let prev_sel_stroke = ui.visuals().selection.stroke;
    ui.visuals_mut().selection.stroke = Stroke::new(1.4_f32, palette.accent);
    let hint_color = blend(palette.editor_bg, palette.fg, 0.44);
    let font_for_hint = font_id.clone();

    let mut te = egui::TextEdit::singleline(text)
        .id(id)
        .font(font_id)
        .margin(egui::Margin::symmetric(pad_x, 0))
        .desired_width((w - pad_f * 2.0).max(16.0))
        .min_size(Vec2::new(w, h))
        .vertical_align(egui::Align::Center)
        .horizontal_align(egui::Align::LEFT)
        .clip_text(true)
        .layouter(&mut layouter);
    if !hint.is_empty() {
        te = te.hint_text(RichText::new(hint).font(font_for_hint).color(hint_color));
    }

    let out = te.show(ui);
    ui.visuals_mut().selection.stroke = prev_sel_stroke;

    let post_sel_chars: Option<(usize, usize)> = if enabled && out.response.has_focus() {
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
    }

    out.response
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Memory,
    Trace,
    IoPorts,
    Disassembly,
    Variables,
    Stack,
    Keypad,
}

impl InspectorTab {
    pub const fn title(self) -> &'static str {
        match self {
            InspectorTab::Memory => "Memory",
            InspectorTab::Trace => "Trace",
            InspectorTab::IoPorts => "I/O",
            InspectorTab::Disassembly => "Disassembly",
            InspectorTab::Variables => "Data",
            InspectorTab::Stack => "Stack",
            InspectorTab::Keypad => "Keypad",
        }
    }

    pub const fn is_more_tab(self) -> bool {
        matches!(
            self,
            InspectorTab::Disassembly
                | InspectorTab::Variables
                | InspectorTab::Stack
                | InspectorTab::Keypad
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellEditColumn {
    Hex,
    Dec,
}

pub struct MemoryViewState {
    pub selected_addr: u16,
    pub goto_input: String,
    pub goto_error: Option<String>,
    pub scroll_to_row: Option<usize>,
    pub active_edit: Option<(u16, CellEditColumn)>,
    pub edit_buffer: String,
    pub request_edit_focus: bool,
}

impl Default for MemoryViewState {
    fn default() -> Self {
        Self {
            selected_addr: 0x0000,
            goto_input: String::new(),
            goto_error: None,
            scroll_to_row: None,
            active_edit: None,
            edit_buffer: String::new(),
            request_edit_focus: false,
        }
    }
}

impl MemoryViewState {
    pub fn focus_address(&mut self, addr: u16) {
        self.selected_addr = addr;
        self.goto_error = None;
        self.scroll_to_row = Some(addr as usize);
        self.active_edit = None;
    }
}

pub struct IoViewState {
    pub selected_port: u8,
    pub goto_input: String,
    pub goto_error: Option<String>,
    pub scroll_to_row: Option<usize>,
    pub active_edit: Option<(u8, CellEditColumn)>,
    pub edit_buffer: String,
    pub request_edit_focus: bool,
}

impl Default for IoViewState {
    fn default() -> Self {
        Self {
            selected_port: 0x00,
            goto_input: String::new(),
            goto_error: None,
            scroll_to_row: None,
            active_edit: None,
            edit_buffer: String::new(),
            request_edit_focus: false,
        }
    }
}

/// Lazy-initialized state for the 80-opcode Visual Keypad tab.
pub struct KeypadState {
    pub filter: String,
    pub selected_idx: usize,
    pub arg1: String,
    pub arg2: String,
    pub imm_text: String,
    pub label_prefix: String,
}

impl Default for KeypadState {
    fn default() -> Self {
        Self {
            filter: String::new(),
            selected_idx: 42, // MOV by default
            arg1: "A".to_string(),
            arg2: "B".to_string(),
            imm_text: String::new(),
            label_prefix: String::new(),
        }
    }
}

/// State for the C-version `> Utilities` expander (`Decimal - Hex Conversion`, `I/O Ports`, `Memory`).
pub struct QuickPokeState {
    pub dec_input: String,
    pub hex_input: String,
    pub io_spin_port: u8,
    pub io_val_input: String,
    pub mem_spin_addr: u16,
    pub mem_val_input: String,
}

impl Default for QuickPokeState {
    fn default() -> Self {
        Self {
            dec_input: String::new(),
            hex_input: String::new(),
            io_spin_port: 0,
            io_val_input: String::new(),
            mem_spin_addr: 0,
            mem_val_input: String::new(),
        }
    }
}

#[derive(Default)]
pub struct PanelActions {
    pub open_bulk_memory_modal: Option<u16>,
    pub open_watchpoints_modal: bool,
    pub jump_to_memory_addr: Option<u16>,
    pub jump_to_io_port: Option<u8>,
    pub insert_keypad_line: Option<String>,
}

/// Vertical two-line CPU box (`PC / 0000h`, `SP / FFFFh`, `A / 00`, `PSW / 0000h`) matching `make_cpu_box(..., FALSE)`.
#[allow(clippy::too_many_arguments)]
fn cpu_box_vertical(
    ui: &mut Ui,
    palette: &ThemePalette,
    title: &str,
    val_text: &str,
    value_accent: bool,
    changed: bool,
    pulse: bool,
    width: f32,
    tooltip: &str,
) {
    let bg = if pulse {
        palette.selection_bg
    } else if changed {
        palette.changed_bg
    } else {
        palette.card_bg
    };
    let fg = if pulse {
        palette.selection_fg
    } else if changed {
        palette.changed_fg
    } else if value_accent {
        palette.accent
    } else {
        palette.fg
    };
    let border = if pulse || changed {
        palette.accent
    } else {
        palette.border
    };

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(48.0), 46.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(6), bg);
        p.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(if pulse || changed { 1.3_f32 } else { 1.0_f32 }, border),
            egui::StrokeKind::Inside,
        );
        p.text(
            Pos2::new(rect.left() + 8.0, rect.top() + 6.0),
            egui::Align2::LEFT_TOP,
            title,
            FontId::new(11.0, FontFamily::Proportional),
            if pulse { fg } else { palette.accent },
        );
        p.text(
            Pos2::new(rect.left() + 8.0, rect.bottom() - 6.0),
            egui::Align2::LEFT_BOTTOM,
            val_text,
            FontId::new(14.0, FontFamily::Monospace),
            fg,
        );
    }
    resp.on_hover_text(tooltip);
}

/// Horizontal single-row CPU box (`B  00`, `C  00`, `INT  00`) matching `make_cpu_box(..., TRUE)`.
fn cpu_box_horizontal(
    ui: &mut Ui,
    palette: &ThemePalette,
    title: &str,
    val_text: &str,
    changed: bool,
    width: f32,
    tooltip: &str,
) {
    let bg = if changed {
        palette.changed_bg
    } else {
        palette.card_bg
    };
    let fg = if changed {
        palette.changed_fg
    } else {
        palette.fg
    };
    let border = if changed {
        palette.accent
    } else {
        palette.border
    };

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(36.0), 27.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(5), bg);
        p.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(if changed { 1.3_f32 } else { 1.0_f32 }, border),
            egui::StrokeKind::Inside,
        );
        p.text(
            Pos2::new(rect.left() + 7.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::new(11.0, FontFamily::Proportional),
            if changed { fg } else { palette.accent },
        );
        p.text(
            Pos2::new(rect.right() - 7.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            val_text,
            FontId::new(13.0, FontFamily::Monospace),
            fg,
        );
    }
    resp.on_hover_text(tooltip);
}

/// Render the exact C-version Left Sidebar (`Registers`, `Ready`, `PC | SP`, instruction banner,
/// `A | PSW`, `BC / DE / HL` pair cards, `INT`, `Flags` 3x2 grid, and `> Utilities` expander).
#[allow(clippy::too_many_arguments)]
pub fn show_cpu_inspector(
    ui: &mut Ui,
    cpu: &mut Cpu8085,
    has_assembled_program: bool,
    status_word: &str,
    palette: &ThemePalette,
    pc_pulse_active: bool,
    is_running: bool,
    is_paused: bool,
    quick_poke: &mut QuickPokeState,
    actions: &mut PanelActions,
) {
    let last = cpu.last_trace().copied();

    egui::ScrollArea::vertical()
        .id_salt("zt47_cpu_inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let full_w = ui.available_width().max(140.0);
            let gap = 5.0_f32;
            let half_w = ((full_w - gap) * 0.5).max(64.0);
            ui.spacing_mut().item_spacing = Vec2::new(gap, 5.0);

            // Heading: `Registers` (left) ... `Ready` / `Paused` / `Running` (right)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Registers")
                        .strong()
                        .size(12.5)
                        .color(palette.accent),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(status_word)
                            .strong()
                            .size(12.5)
                            .color(palette.accent),
                    );
                });
            });

            // 1. PC beside SP (2-line vertical cards)
            let pc_changed = last.is_some_and(|t| t.before_reg.pc != t.after_reg.pc);
            let sp_changed = last.is_some_and(|t| t.before_reg.sp != t.after_reg.sp);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                cpu_box_vertical(
                    ui,
                    palette,
                    "PC",
                    &format!("{:04X}h", cpu.reg.pc),
                    true,
                    pc_changed,
                    pc_pulse_active,
                    half_w,
                    "Program counter (16-bit)",
                );
                cpu_box_vertical(
                    ui,
                    palette,
                    "SP",
                    &format!("{:04X}h", cpu.reg.sp),
                    true,
                    sp_changed,
                    false,
                    half_w,
                    "Stack pointer (16-bit)",
                );
            });

            // 2. Live Instruction Banner with 3px left accent stripe (`.zt47-instr-box`)
            let banner_text = if is_paused || (has_assembled_program && last.is_none()) {
                let pc = cpu.reg.pc;
                let (mnem, _) = format_disassembly(
                    cpu.ram[pc as usize],
                    cpu.ram[pc.wrapping_add(1) as usize],
                    cpu.ram[pc.wrapping_add(2) as usize],
                );
                format!("Next  {}", mnem)
            } else if let Some(t) = &last {
                format!("Last  {:04X}h  {}", t.address, t.format_mnemonic())
            } else {
                "Awaiting assembly".to_string()
            };

            let (ib_rect, ib_resp) =
                ui.allocate_exact_size(Vec2::new(full_w, 29.0), egui::Sense::hover());
            if ui.is_rect_visible(ib_rect) {
                let p = ui.painter();
                p.rect_filled(ib_rect, CornerRadius::same(6), palette.card_bg);
                p.rect_stroke(
                    ib_rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, palette.border),
                    egui::StrokeKind::Inside,
                );
                let stripe = egui::Rect::from_min_size(
                    Pos2::new(ib_rect.left() + 1.0, ib_rect.top() + 3.0),
                    Vec2::new(3.0, ib_rect.height() - 6.0),
                );
                p.rect_filled(stripe, CornerRadius::same(2), palette.accent);
                p.text(
                    Pos2::new(ib_rect.left() + 10.0, ib_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &banner_text,
                    FontId::new(12.5, FontFamily::Monospace),
                    palette.fg,
                );
            }
            ib_resp.on_hover_text(format!("{}  ({} T-states)", banner_text, cpu.cycles));

            // 3. A beside PSW (2-line vertical cards, exact `00` and `0000h` format)
            let a_changed = last.is_some_and(|t| t.before_reg.a != t.after_reg.a);
            let psw_val = cpu.reg.psw(&cpu.flags);
            let psw_changed = last.is_some_and(|t| {
                t.before_reg.psw(&t.before_flags) != t.after_reg.psw(&t.after_flags)
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                cpu_box_vertical(
                    ui,
                    palette,
                    "A",
                    &format!("{:02X}", cpu.reg.a),
                    false,
                    a_changed,
                    false,
                    half_w,
                    &format!("Accumulator (8-bit) — Dec: {}, Bin: {:08b}", cpu.reg.a, cpu.reg.a),
                );
                cpu_box_vertical(
                    ui,
                    palette,
                    "PSW",
                    &format!("{:04X}h", psw_val),
                    false,
                    psw_changed,
                    false,
                    half_w,
                    "Program status word (Accumulator and Flags)",
                );
            });

            // 4. General-purpose 16-bit Register Pair Cards: BC, DE, HL
            for (pair_name, pair_tip, pair_val, hi_name, hi_v, hi_chg, lo_name, lo_v, lo_chg) in [
                (
                    "BC",
                    "BC register pair (16-bit)",
                    cpu.reg.bc(),
                    "B",
                    cpu.reg.b,
                    last.is_some_and(|t| t.before_reg.b != t.after_reg.b),
                    "C",
                    cpu.reg.c,
                    last.is_some_and(|t| t.before_reg.c != t.after_reg.c),
                ),
                (
                    "DE",
                    "DE register pair (16-bit)",
                    cpu.reg.de(),
                    "D",
                    cpu.reg.d,
                    last.is_some_and(|t| t.before_reg.d != t.after_reg.d),
                    "E",
                    cpu.reg.e,
                    last.is_some_and(|t| t.before_reg.e != t.after_reg.e),
                ),
                (
                    "HL",
                    "HL register pair (16-bit memory pointer M)",
                    cpu.reg.hl(),
                    "H",
                    cpu.reg.h,
                    last.is_some_and(|t| t.before_reg.h != t.after_reg.h),
                    "L",
                    cpu.reg.l,
                    last.is_some_and(|t| t.before_reg.l != t.after_reg.l),
                ),
            ] {
                let pair_chg = hi_chg || lo_chg;
                egui::Frame::NONE
                    .fill(palette.pair_card_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if pair_chg {
                            palette.accent
                        } else {
                            palette.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(6, 5))
                    .show(ui, |ui| {
                        let inner_w = (full_w - 14.0).max(110.0);
                        ui.set_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(pair_name)
                                    .strong()
                                    .size(11.0)
                                    .color(palette.accent),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{:04X}h", pair_val))
                                            .monospace()
                                            .strong()
                                            .size(11.5)
                                            .color(if pair_chg {
                                                palette.accent
                                            } else {
                                                palette.fg
                                            }),
                                    );
                                },
                            );
                        });
                        let cell_w = ((inner_w - gap) * 0.5).max(46.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            cpu_box_horizontal(
                                ui,
                                palette,
                                hi_name,
                                &format!("{:02X}", hi_v),
                                hi_chg,
                                cell_w,
                                &format!("{} — Dec: {}", pair_tip, hi_v),
                            );
                            cpu_box_horizontal(
                                ui,
                                palette,
                                lo_name,
                                &format!("{:02X}", lo_v),
                                lo_chg,
                                cell_w,
                                &format!("{} — Dec: {}", pair_tip, lo_v),
                            );
                        });
                    });
            }

            // 5. Full-Width INT Register Box (`INT    00`)
            let int_chg = last.is_some_and(|t| t.before_reg.int_reg != t.after_reg.int_reg);
            cpu_box_horizontal(
                ui,
                palette,
                "INT",
                &format!("{:02X}", cpu.reg.int_reg),
                int_chg,
                full_w,
                "Interrupt mask / latch register",
            );

            // 6. Flags Section (`Flags` + 3x2 grid: S, Z, AC / P, CY, IE)
            ui.add_space(2.0);
            ui.label(
                RichText::new("Flags")
                    .strong()
                    .size(12.5)
                    .color(palette.accent),
            );

            let flag_w = ((full_w - gap * 2.0) / 3.0).max(40.0);
            let flag_states = [
                (
                    "S",
                    cpu.flags.s,
                    last.is_some_and(|t| t.before_flags.s != t.after_flags.s),
                    "Sign flag (bit 7) — Click to toggle when idle/paused",
                ),
                (
                    "Z",
                    cpu.flags.z,
                    last.is_some_and(|t| t.before_flags.z != t.after_flags.z),
                    "Zero flag (bit 6) — Click to toggle when idle/paused",
                ),
                (
                    "AC",
                    cpu.flags.ac,
                    last.is_some_and(|t| t.before_flags.ac != t.after_flags.ac),
                    "Auxiliary carry flag (bit 4) — Click to toggle when idle/paused",
                ),
                (
                    "P",
                    cpu.flags.p,
                    last.is_some_and(|t| t.before_flags.p != t.after_flags.p),
                    "Parity flag (bit 2) — Click to toggle when idle/paused",
                ),
                (
                    "CY",
                    cpu.flags.cy,
                    last.is_some_and(|t| t.before_flags.cy != t.after_flags.cy),
                    "Carry flag (bit 0) — Click to toggle when idle/paused",
                ),
                (
                    "IE",
                    cpu.ie,
                    last.is_some_and(|t| t.before_ie != t.after_ie),
                    "Interrupt enable flip-flop — Click to toggle when idle/paused",
                ),
            ];

            for row_slice in flag_states.chunks_exact(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(fname, fval, fchg, tip) in row_slice {
                        let bg = if fchg {
                            palette.changed_bg
                        } else if fval {
                            palette.mem_used_bg
                        } else {
                            palette.card_bg
                        };
                        let border = if fchg || fval {
                            palette.accent
                        } else {
                            palette.border
                        };
                        let fg = if fchg {
                            palette.changed_fg
                        } else {
                            palette.fg
                        };

                        let sense = if is_running {
                            egui::Sense::hover()
                        } else {
                            egui::Sense::click()
                        };
                        let (frect, fresp) =
                            ui.allocate_exact_size(Vec2::new(flag_w, 27.0), sense);
                        if ui.is_rect_visible(frect) {
                            let p = ui.painter();
                            p.rect_filled(frect, CornerRadius::same(6), bg);
                            p.rect_stroke(
                                frect,
                                CornerRadius::same(6),
                                Stroke::new(if fchg { 1.3_f32 } else { 1.0_f32 }, border),
                                egui::StrokeKind::Inside,
                            );
                            p.text(
                                Pos2::new(frect.left() + 7.0, frect.center().y),
                                egui::Align2::LEFT_CENTER,
                                fname,
                                FontId::new(11.0, FontFamily::Proportional),
                                if fchg { fg } else { palette.accent },
                            );
                            p.text(
                                Pos2::new(frect.right() - 7.0, frect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                format!("{}", u8::from(fval)),
                                FontId::new(12.5, FontFamily::Monospace),
                                fg,
                            );
                        }
                        if fresp.on_hover_text(tip).clicked() && !is_running {
                            match fname {
                                "S" => cpu.flags.s = !cpu.flags.s,
                                "Z" => cpu.flags.z = !cpu.flags.z,
                                "AC" => cpu.flags.ac = !cpu.flags.ac,
                                "P" => cpu.flags.p = !cpu.flags.p,
                                "CY" => cpu.flags.cy = !cpu.flags.cy,
                                "IE" => cpu.ie = !cpu.ie,
                                _ => {}
                            }
                        }
                    }
                });
            }

            // 7. Collapsible `> Utilities` Expander (exact match to `src/interface.c` lines 514–679)
            ui.add_space(4.0);
            egui::CollapsingHeader::new(RichText::new("Utilities").size(12.5).color(palette.fg))
                .default_open(false)
                .show(ui, |ui| {
                    // A. Decimal - Hex Conversion
                    egui::Frame::NONE
                        .fill(palette.pair_card_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(6, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Decimal - Hex Conversion").strong().size(11.5));
                            let col_u = ((ui.available_width() - 6.0) * 0.5).max(52.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(col_u);
                                    ui.label(RichText::new("Decimal").size(11.0));
                                    let d_resp = styled_singleline_edit(
                                        ui,
                                        ui.make_persistent_id("zt47_util_dec_input"),
                                        &mut quick_poke.dec_input,
                                        col_u,
                                        24.0,
                                        FontId::new(12.0, FontFamily::Monospace),
                                        "0",
                                        6,
                                        palette,
                                        false,
                                    );
                                    if ui.button("To Hex").clicked()
                                        || (d_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                    {
                                        let src = if quick_poke.dec_input.trim().is_empty() {
                                            "0"
                                        } else {
                                            quick_poke.dec_input.trim()
                                        };
                                        if let Ok(v) = src.parse::<u32>() {
                                            quick_poke.hex_input = format!("{:X}", v);
                                        }
                                    }
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col_u);
                                    ui.label(RichText::new("Hex").size(11.0));
                                    let h_resp = styled_singleline_edit(
                                        ui,
                                        ui.make_persistent_id("zt47_util_hex_input"),
                                        &mut quick_poke.hex_input,
                                        col_u,
                                        24.0,
                                        FontId::new(12.0, FontFamily::Monospace),
                                        "00",
                                        6,
                                        palette,
                                        false,
                                    );
                                    if ui.button("To Dec").clicked()
                                        || (h_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                    {
                                        let raw = if quick_poke.hex_input.trim().is_empty() {
                                            "0"
                                        } else {
                                            quick_poke.hex_input.trim()
                                        };
                                        let cleaned = raw
                                            .trim_start_matches("0x")
                                            .trim_start_matches("0X")
                                            .trim_end_matches(['h', 'H']);
                                        if let Ok(v) = u32::from_str_radix(cleaned, 16) {
                                            quick_poke.dec_input = v.to_string();
                                        }
                                    }
                                });
                            });
                        });

                    // B. I/O Ports Spin + Update Port Value
                    egui::Frame::NONE
                        .fill(palette.pair_card_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(6, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new("I/O Ports").strong().size(11.5));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = 24.0;
                                let spin = ui.add(
                                    egui::DragValue::new(&mut quick_poke.io_spin_port)
                                        .range(0..=255)
                                        .speed(1.0),
                                );
                                if spin.changed() {
                                    quick_poke.io_val_input.clear();
                                }
                                let io_hint =
                                    format!("{:02X}", cpu.io[quick_poke.io_spin_port as usize]);
                                let io_w = ui.available_width().max(48.0);
                                styled_singleline_edit(
                                    ui,
                                    ui.make_persistent_id("zt47_util_io_val_input"),
                                    &mut quick_poke.io_val_input,
                                    io_w,
                                    24.0,
                                    FontId::new(12.0, FontFamily::Monospace),
                                    &io_hint,
                                    6,
                                    palette,
                                    false,
                                );
                            });
                            if ui
                                .add_enabled(
                                    !is_running,
                                    egui::Button::new("Update Port Value")
                                        .min_size(Vec2::new(ui.available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                let fallback =
                                    format!("{:02X}", cpu.io[quick_poke.io_spin_port as usize]);
                                let raw = if quick_poke.io_val_input.trim().is_empty() {
                                    fallback.as_str()
                                } else {
                                    quick_poke.io_val_input.trim()
                                };
                                let parsed = raw
                                    .parse::<u8>()
                                    .or_else(|_| parse_hex_byte(raw));
                                if let Ok(v) = parsed {
                                    cpu.io[quick_poke.io_spin_port as usize] = v;
                                    actions.jump_to_io_port = Some(quick_poke.io_spin_port);
                                }
                            }
                        });

                    // C. Memory Spin + Update Memory
                    egui::Frame::NONE
                        .fill(palette.pair_card_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(6, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Memory").strong().size(11.5));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = 24.0;
                                let spin = ui.add(
                                    egui::DragValue::new(&mut quick_poke.mem_spin_addr)
                                        .range(0..=65535)
                                        .speed(1.0),
                                );
                                if spin.changed() {
                                    quick_poke.mem_val_input.clear();
                                }
                                let mem_hint =
                                    format!("{:02X}", cpu.peek_mem(quick_poke.mem_spin_addr));
                                let mem_w = ui.available_width().max(48.0);
                                styled_singleline_edit(
                                    ui,
                                    ui.make_persistent_id("zt47_util_mem_val_input"),
                                    &mut quick_poke.mem_val_input,
                                    mem_w,
                                    24.0,
                                    FontId::new(12.0, FontFamily::Monospace),
                                    &mem_hint,
                                    6,
                                    palette,
                                    false,
                                );
                            });
                            if ui
                                .add_enabled(
                                    !is_running,
                                    egui::Button::new("Update Memory")
                                        .min_size(Vec2::new(ui.available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                let fallback =
                                    format!("{:02X}", cpu.peek_mem(quick_poke.mem_spin_addr));
                                let raw = if quick_poke.mem_val_input.trim().is_empty() {
                                    fallback.as_str()
                                } else {
                                    quick_poke.mem_val_input.trim()
                                };
                                let parsed = raw
                                    .parse::<u8>()
                                    .or_else(|_| parse_hex_byte(raw));
                                if let Ok(v) = parsed {
                                    cpu.poke_mem(quick_poke.mem_spin_addr, v);
                                    actions.jump_to_memory_addr = Some(quick_poke.mem_spin_addr);
                                }
                            }
                        });
                });
        });
}

/// Render the exact C-version Right Inspector Panel (`[ Memory ] [ Trace ] [ I/O ] [ More ]` + Bordered Tables).
#[allow(clippy::too_many_arguments)]
pub fn show_inspector_tabs(
    ui: &mut Ui,
    active_tab: &mut InspectorTab,
    cpu: &mut Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    is_running: bool,
    mem_state: &mut MemoryViewState,
    io_state: &mut IoViewState,
    keypad_state: &mut Option<KeypadState>,
    selected_trace_seq: &mut Option<u64>,
    actions: &mut PanelActions,
) {
    // Top `.zt47-nav` Bar: 3 equal expanding buttons (`Memory`, `Trace`, `I/O`) + `More` dropdown button!
    egui::Frame::NONE
        .fill(palette.panel_bg)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let total_w = ui.available_width().max(220.0);
            let more_w = if active_tab.is_more_tab() { 116.0 } else { 62.0 };
            let gap = 5.0_f32;
            let main_btn_w = ((total_w - more_w - gap * 3.0) / 3.0).max(50.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (tab, tip) in [
                    (
                        InspectorTab::Memory,
                        "Full 0000h–FFFFh memory grid and hex editor",
                    ),
                    (
                        InspectorTab::Trace,
                        "Recent executed instructions and bus writes",
                    ),
                    (InspectorTab::IoPorts, "I/O ports 00h–FFh"),
                ] {
                    let active = *active_tab == tab;
                    let btn = egui::Button::new(
                        RichText::new(tab.title())
                            .size(12.5)
                            .strong()
                            .color(if active {
                                palette.selection_fg
                            } else {
                                palette.fg
                            }),
                    )
                    .fill(if active {
                        palette.selection_bg
                    } else {
                        palette.panel_bg
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active {
                            palette.accent
                        } else {
                            palette.border
                        },
                    ))
                    .min_size(Vec2::new(main_btn_w, 28.0));

                    if ui.add(btn).on_hover_text(tip).clicked() {
                        *active_tab = tab;
                    }
                }

                // `More` Popup Menu Button (`Disassembly`, `Data`, `Stack`, `Keypad`)
                let more_active = active_tab.is_more_tab();
                let more_label = if more_active {
                    format!("{} \u{25be}", active_tab.title())
                } else {
                    "More".to_string()
                };
                let more_id = ui.make_persistent_id("zt47_inspector_more_popup");
                let more_btn = egui::Button::new(
                    RichText::new(more_label)
                        .size(12.5)
                        .strong()
                        .color(if more_active {
                            palette.selection_fg
                        } else {
                            palette.fg
                        }),
                )
                .fill(if more_active {
                    palette.selection_bg
                } else {
                    palette.panel_bg
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if more_active {
                        palette.accent
                    } else {
                        palette.border
                    },
                ))
                .min_size(Vec2::new(more_w, 28.0));

                let more_resp = ui
                    .add(more_btn)
                    .on_hover_text("Disassembly, Data, Stack, and Keypad");
                if more_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(more_id));
                }
                egui::popup_below_widget(
                    ui,
                    more_id,
                    &more_resp,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(140.0);
                        for sub in [
                            InspectorTab::Disassembly,
                            InspectorTab::Variables,
                            InspectorTab::Stack,
                            InspectorTab::Keypad,
                        ] {
                            let is_cur = *active_tab == sub;
                            if ui.selectable_label(is_cur, sub.title()).clicked() {
                                *active_tab = sub;
                            }
                        }
                    },
                );
            });
        });

    // 1px bottom separator line under `.zt47-nav`
    let sep_y = ui.cursor().top();
    let sep_rect = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [
            Pos2::new(sep_rect.left(), sep_y),
            Pos2::new(sep_rect.right(), sep_y),
        ],
        Stroke::new(1.0_f32, palette.border),
    );

    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(8, 8))
        .show(ui, |ui| match *active_tab {
            InspectorTab::Memory => {
                show_virtual_memory_tab(ui, cpu, palette, is_running, mem_state, actions);
            }
            InspectorTab::IoPorts => {
                show_virtual_io_tab(ui, cpu, palette, is_running, io_state);
            }
            InspectorTab::Variables => {
                show_variables_tab(ui, cpu, program, palette, actions);
            }
            InspectorTab::Stack => {
                show_stack_tab(ui, cpu, program, palette, actions);
            }
            InspectorTab::Keypad => {
                let kp = keypad_state.get_or_insert_with(KeypadState::default);
                show_keypad_tab(ui, kp, program, palette, is_running, actions);
            }
            InspectorTab::Trace => {
                show_trace_tab(ui, cpu, palette, selected_trace_seq, actions);
            }
            InspectorTab::Disassembly => {
                show_disassembly_tab(ui, cpu, program, palette, actions);
            }
        });
}

fn draw_table_header(ui: &mut Ui, palette: &ThemePalette, cols: &[(&str, f32)]) {
    let total_w: f32 = cols.iter().map(|(_, w)| *w).sum();
    let h = 25.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, h), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, 0.0, palette.panel_bg);
        let mut x = rect.left();
        for (i, &(title, w)) in cols.iter().enumerate() {
            p.text(
                Pos2::new(x + 7.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::new(12.0, FontFamily::Proportional),
                palette.fg,
            );
            x += w;
            if i + 1 < cols.len() {
                p.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0_f32, palette.border),
                );
            }
        }
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.bottom()),
                Pos2::new(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0_f32, palette.border),
        );
    }
}

fn show_virtual_memory_tab(
    ui: &mut Ui,
    cpu: &mut Cpu8085,
    palette: &ThemePalette,
    is_running: bool,
    state: &mut MemoryViewState,
    actions: &mut PanelActions,
) {
    // Exact C-version Memory tools bar: `Address  [ 0000h            ]  [ Go ]  [ Write Data... ]`
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().interact_size.y = 26.0;
        ui.label(RichText::new("Address").size(12.5));
        let mem_addr_hint = format!("{:04X}h", state.selected_addr);
        let input_w = (ui.available_width() - 148.0).max(54.0);
        let edit_resp = styled_singleline_edit(
            ui,
            ui.make_persistent_id("zt47_mem_goto_addr_input"),
            &mut state.goto_input,
            input_w,
            26.0,
            FontId::new(12.5, FontFamily::Monospace),
            &mem_addr_hint,
            7,
            palette,
            false,
        );
        if edit_resp.changed() {
            state.goto_error = None;
        }
        let trigger_go = ui
            .add_sized([40.0, 26.0], egui::Button::new("Go"))
            .clicked()
            || (edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if trigger_go {
            let q = if state.goto_input.trim().is_empty() {
                mem_addr_hint.as_str()
            } else {
                state.goto_input.trim()
            };
            match parse_hex_address(q) {
                Ok(addr) => state.focus_address(addr),
                Err(err) => state.goto_error = Some(err),
            }
        }
        if ui
            .add_enabled(
                !is_running,
                egui::Button::new("Write Data...").min_size(Vec2::new(92.0, 26.0)),
            )
            .on_hover_text("Write one or more bytes starting at the selected address.")
            .clicked()
        {
            actions.open_bulk_memory_modal = Some(state.selected_addr);
        }
    });

    if let Some(err) = &state.goto_error {
        ui.label(RichText::new(err).size(11.5).color(palette.error));
    }

    ui.add_space(5.0);

    // Keyboard boundary navigation (Up / Down / PageUp / PageDown / Home / End) when not inline-editing
    if state.active_edit.is_none() && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        let mut next_sel: Option<u16> = None;
        ui.input(|i| {
            if !i.modifiers.command && !i.modifiers.ctrl {
                if i.key_pressed(egui::Key::ArrowDown) {
                    next_sel = Some(state.selected_addr.saturating_add(1));
                } else if i.key_pressed(egui::Key::ArrowUp) {
                    next_sel = Some(state.selected_addr.saturating_sub(1));
                } else if i.key_pressed(egui::Key::PageDown) {
                    next_sel = Some(state.selected_addr.saturating_add(24));
                } else if i.key_pressed(egui::Key::PageUp) {
                    next_sel = Some(state.selected_addr.saturating_sub(24));
                } else if i.key_pressed(egui::Key::Home) {
                    next_sel = Some(0x0000);
                } else if i.key_pressed(egui::Key::End) {
                    next_sel = Some(0xFFFF);
                }
            }
        });
        if let Some(a) = next_sel {
            state.focus_address(a);
        }
    }

    // Bordered `.zt47-table-frame` 4-column O(1) Virtualized Table
    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let inner_w = ui.available_width().max(220.0);
            let c0_w = (inner_w * 0.28).floor();
            let c1_w = (inner_w * 0.22).floor();
            let c2_w = (inner_w * 0.26).floor();
            let c3_w = (inner_w - c0_w - c1_w - c2_w).max(40.0);

            draw_table_header(
                ui,
                palette,
                &[
                    ("Address (Hex)", c0_w),
                    ("Address", c1_w),
                    ("Data (Hex)", c2_w),
                    ("Data", c3_w),
                ],
            );

            let row_h = 21.0_f32;
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("zt47_virtual_ram_64k")
                .auto_shrink([false, false]);

            if let Some(target_row) = state.scroll_to_row.take() {
                let offset_y = ((target_row as f32) * row_h - row_h * 4.0).max(0.0);
                scroll = scroll.vertical_scroll_offset(offset_y);
            }

            scroll.show_rows(ui, row_h, 65_536, |ui, row_range| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let row_w = ui.available_width().max(200.0);
                let rc0 = (row_w * 0.28).floor();
                let rc1 = (row_w * 0.22).floor();
                let rc2 = (row_w * 0.26).floor();
                let rc3 = (row_w - rc0 - rc1 - rc2).max(36.0);

                for row_idx in row_range {
                    let addr = row_idx as u16;
                    let val = cpu.ram[row_idx];
                    let is_selected = addr == state.selected_addr;
                    let is_recent = cpu.is_recently_written(addr);
                    let is_watched = cpu.has_watchpoint(addr);

                    let row_bg = if is_selected {
                        palette.selection_bg
                    } else if is_recent {
                        palette.trace_bg
                    } else if val != 0 {
                        palette.mem_used_bg
                    } else {
                        palette.editor_bg
                    };

                    let row_fg = if is_selected {
                        palette.selection_fg
                    } else if is_recent {
                        palette.trace_fg
                    } else if val != 0 {
                        palette.mem_used_fg
                    } else {
                        palette.fg
                    };

                    let editing_hex = state.active_edit == Some((addr, CellEditColumn::Hex)) && !is_running;
                    let editing_dec = state.active_edit == Some((addr, CellEditColumn::Dec)) && !is_running;

                    if editing_hex || editing_dec {
                        let (r_rect, _) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::hover());
                        if ui.is_rect_visible(r_rect) {
                            let p = ui.painter();
                            p.rect_filled(r_rect, 0.0, row_bg);
                            let addr_str = if is_watched {
                                format!("\u{25c9} {:04X}", addr)
                            } else {
                                format!("{:04X}", addr)
                            };
                            p.text(
                                Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                addr_str,
                                FontId::new(12.0, FontFamily::Monospace),
                                if is_watched && !is_selected {
                                    palette.warning
                                } else {
                                    row_fg
                                },
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", addr),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            if editing_hex {
                                p.text(
                                    Pos2::new(
                                        r_rect.left() + rc0 + rc1 + rc2 + 7.0,
                                        r_rect.center().y,
                                    ),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}", val),
                                    FontId::new(12.0, FontFamily::Monospace),
                                    row_fg,
                                );
                            } else {
                                p.text(
                                    Pos2::new(r_rect.left() + rc0 + rc1 + 7.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{:02X}", val),
                                    FontId::new(12.0, FontFamily::Monospace),
                                    row_fg,
                                );
                            }
                        }

                        let (col_x, col_w) = if editing_hex {
                            (rc0 + rc1, rc2)
                        } else {
                            (rc0 + rc1 + rc2, rc3)
                        };
                        let box_w = (col_w - 6.0).max(28.0);
                        let box_h = (row_h - 2.0).max(18.0);
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(r_rect.left() + col_x + 2.0, r_rect.top() + 1.0),
                            Vec2::new(box_w, box_h),
                        );
                        let mut cell_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(cell_rect)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        cell_ui.set_clip_rect(cell_rect.expand(1.0));
                        let cell_id = ui.make_persistent_id((
                            "zt47_mem_cell_edit",
                            addr,
                            editing_hex,
                        ));
                        let just_focused = state.request_edit_focus;
                        let te = styled_singleline_edit(
                            &mut cell_ui,
                            cell_id,
                            &mut state.edit_buffer,
                            box_w,
                            box_h,
                            FontId::new(12.0, FontFamily::Monospace),
                            "",
                            5,
                            palette,
                            just_focused,
                        );
                        if just_focused {
                            state.request_edit_focus = false;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            state.active_edit = None;
                        } else if (!just_focused && te.lost_focus())
                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            if editing_hex {
                                if let Ok(b) = parse_hex_byte(&state.edit_buffer) {
                                    cpu.poke_mem(addr, b);
                                }
                            } else if let Ok(d) = state.edit_buffer.trim().parse::<u16>() {
                                if d <= 255 {
                                    cpu.poke_mem(addr, d as u8);
                                }
                            }
                            state.active_edit = None;
                        }
                    } else {
                        let (r_rect, r_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::click());
                        if ui.is_rect_visible(r_rect) {
                            let p = ui.painter();
                            p.rect_filled(r_rect, 0.0, row_bg);
                            let addr_str = if is_watched {
                                format!("\u{25c9} {:04X}", addr)
                            } else {
                                format!("{:04X}", addr)
                            };
                            p.text(
                                Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                addr_str,
                                FontId::new(12.0, FontFamily::Monospace),
                                if is_watched && !is_selected {
                                    palette.warning
                                } else {
                                    row_fg
                                },
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", addr),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + rc1 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:02X}", val),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(
                                    r_rect.left() + rc0 + rc1 + rc2 + 7.0,
                                    r_rect.center().y,
                                ),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", val),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                        }

                        if r_resp.clicked() {
                            state.selected_addr = addr;
                            state.active_edit = None;
                            if !is_running {
                                if let Some(pos) = r_resp.interact_pointer_pos() {
                                    let rel_x = pos.x - r_rect.left();
                                    if rel_x >= rc0 + rc1 && rel_x < rc0 + rc1 + rc2 {
                                        state.active_edit = Some((addr, CellEditColumn::Hex));
                                        state.edit_buffer = format!("{:02X}", val);
                                        state.request_edit_focus = true;
                                    } else if rel_x >= rc0 + rc1 + rc2 {
                                        state.active_edit = Some((addr, CellEditColumn::Dec));
                                        state.edit_buffer = format!("{}", val);
                                        state.request_edit_focus = true;
                                    }
                                }
                            }
                        }

                        r_resp.context_menu(|ui| {
                            let wp = cpu.watchpoint_state(addr);
                            let lbl = if wp == WatchpointState::Enabled {
                                format!("Remove Watchpoint at {:04X}h", addr)
                            } else {
                                format!("Watch Writes at {:04X}h", addr)
                            };
                            if ui.button(lbl).clicked() {
                                let next = if wp == WatchpointState::Enabled {
                                    WatchpointState::None
                                } else {
                                    WatchpointState::Enabled
                                };
                                cpu.set_watchpoint_state(addr, next);
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("Write Data Starting at {:04X}h...", addr))
                                .clicked()
                            {
                                state.selected_addr = addr;
                                actions.open_bulk_memory_modal = Some(addr);
                                ui.close_menu();
                            }
                        });
                    }
                }
            });
        });
}

fn show_virtual_io_tab(
    ui: &mut Ui,
    cpu: &mut Cpu8085,
    palette: &ThemePalette,
    is_running: bool,
    state: &mut IoViewState,
) {
    // Exact C-version I/O tools bar: `Port  [ 00h               ]  [ Go ]`
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().interact_size.y = 26.0;
        ui.label(RichText::new("Port").size(12.5));
        let io_port_hint = format!("{:02X}h", state.selected_port);
        let input_w = (ui.available_width() - 52.0).max(54.0);
        let edit_resp = styled_singleline_edit(
            ui,
            ui.make_persistent_id("zt47_io_goto_port_input"),
            &mut state.goto_input,
            input_w,
            26.0,
            FontId::new(12.5, FontFamily::Monospace),
            &io_port_hint,
            7,
            palette,
            false,
        );
        if edit_resp.changed() {
            state.goto_error = None;
        }
        if ui
            .add_sized([40.0, 26.0], egui::Button::new("Go"))
            .clicked()
            || (edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            let q = if state.goto_input.trim().is_empty() {
                io_port_hint.as_str()
            } else {
                state.goto_input.trim()
            };
            match parse_hex_byte(q) {
                Ok(port) => {
                    state.selected_port = port;
                    state.scroll_to_row = Some(port as usize);
                    state.goto_error = None;
                }
                Err(e) => state.goto_error = Some(e),
            }
        }
    });

    if let Some(err) = &state.goto_error {
        ui.label(RichText::new(err).size(11.5).color(palette.error));
    }

    ui.add_space(5.0);

    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let inner_w = ui.available_width().max(220.0);
            let c0_w = (inner_w * 0.28).floor();
            let c1_w = (inner_w * 0.22).floor();
            let c2_w = (inner_w * 0.26).floor();
            let c3_w = (inner_w - c0_w - c1_w - c2_w).max(40.0);

            draw_table_header(
                ui,
                palette,
                &[
                    ("Address (Hex)", c0_w),
                    ("Address", c1_w),
                    ("Data (Hex)", c2_w),
                    ("Data", c3_w),
                ],
            );

            let row_h = 21.0_f32;
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("zt47_virtual_io_256")
                .auto_shrink([false, false]);

            if let Some(target_row) = state.scroll_to_row.take() {
                let offset_y = ((target_row as f32) * row_h - row_h * 4.0).max(0.0);
                scroll = scroll.vertical_scroll_offset(offset_y);
            }

            scroll.show_rows(ui, row_h, 256, |ui, row_range| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let row_w = ui.available_width().max(200.0);
                let rc0 = (row_w * 0.28).floor();
                let rc1 = (row_w * 0.22).floor();
                let rc2 = (row_w * 0.26).floor();
                let rc3 = (row_w - rc0 - rc1 - rc2).max(36.0);

                for row_idx in row_range {
                    let port = row_idx as u8;
                    let val = cpu.io[row_idx];
                    let is_selected = port == state.selected_port;
                    let row_bg = if is_selected {
                        palette.selection_bg
                    } else if val != 0 {
                        palette.mem_used_bg
                    } else {
                        palette.editor_bg
                    };
                    let row_fg = if is_selected {
                        palette.selection_fg
                    } else if val != 0 {
                        palette.mem_used_fg
                    } else {
                        palette.fg
                    };

                    let editing_hex =
                        state.active_edit == Some((port, CellEditColumn::Hex)) && !is_running;
                    let editing_dec =
                        state.active_edit == Some((port, CellEditColumn::Dec)) && !is_running;

                    if editing_hex || editing_dec {
                        let (r_rect, _) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::hover());
                        if ui.is_rect_visible(r_rect) {
                            let p = ui.painter();
                            p.rect_filled(r_rect, 0.0, row_bg);
                            p.text(
                                Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:02X}", port),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", port),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            if editing_hex {
                                p.text(
                                    Pos2::new(
                                        r_rect.left() + rc0 + rc1 + rc2 + 7.0,
                                        r_rect.center().y,
                                    ),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}", val),
                                    FontId::new(12.0, FontFamily::Monospace),
                                    row_fg,
                                );
                            } else {
                                p.text(
                                    Pos2::new(r_rect.left() + rc0 + rc1 + 7.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{:02X}", val),
                                    FontId::new(12.0, FontFamily::Monospace),
                                    row_fg,
                                );
                            }
                        }

                        let (col_x, col_w) = if editing_hex {
                            (rc0 + rc1, rc2)
                        } else {
                            (rc0 + rc1 + rc2, rc3)
                        };
                        let box_w = (col_w - 6.0).max(28.0);
                        let box_h = (row_h - 2.0).max(18.0);
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(r_rect.left() + col_x + 2.0, r_rect.top() + 1.0),
                            Vec2::new(box_w, box_h),
                        );
                        let mut cell_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(cell_rect)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        cell_ui.set_clip_rect(cell_rect.expand(1.0));
                        let cell_id = ui.make_persistent_id((
                            "zt47_io_cell_edit",
                            port,
                            editing_hex,
                        ));
                        let just_focused = state.request_edit_focus;
                        let te = styled_singleline_edit(
                            &mut cell_ui,
                            cell_id,
                            &mut state.edit_buffer,
                            box_w,
                            box_h,
                            FontId::new(12.0, FontFamily::Monospace),
                            "",
                            5,
                            palette,
                            just_focused,
                        );
                        if just_focused {
                            state.request_edit_focus = false;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            state.active_edit = None;
                        } else if (!just_focused && te.lost_focus())
                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            if editing_hex {
                                if let Ok(b) = parse_hex_byte(&state.edit_buffer) {
                                    cpu.io[port as usize] = b;
                                }
                            } else if let Ok(d) = state.edit_buffer.trim().parse::<u16>() {
                                if d <= 255 {
                                    cpu.io[port as usize] = d as u8;
                                }
                            }
                            state.active_edit = None;
                        }
                    } else {
                        let (r_rect, r_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::click());
                        if ui.is_rect_visible(r_rect) {
                            let p = ui.painter();
                            p.rect_filled(r_rect, 0.0, row_bg);
                            p.text(
                                Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:02X}", port),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", port),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + rc0 + rc1 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:02X}", val),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                            p.text(
                                Pos2::new(
                                    r_rect.left() + rc0 + rc1 + rc2 + 7.0,
                                    r_rect.center().y,
                                ),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", val),
                                FontId::new(12.0, FontFamily::Monospace),
                                row_fg,
                            );
                        }
                        if r_resp.clicked() {
                            state.selected_port = port;
                            state.active_edit = None;
                            if !is_running {
                                if let Some(pos) = r_resp.interact_pointer_pos() {
                                    let rel_x = pos.x - r_rect.left();
                                    if rel_x >= rc0 + rc1 && rel_x < rc0 + rc1 + rc2 {
                                        state.active_edit = Some((port, CellEditColumn::Hex));
                                        state.edit_buffer = format!("{:02X}", val);
                                        state.request_edit_focus = true;
                                    } else if rel_x >= rc0 + rc1 + rc2 {
                                        state.active_edit = Some((port, CellEditColumn::Dec));
                                        state.edit_buffer = format!("{}", val);
                                        state.request_edit_focus = true;
                                    }
                                }
                            }
                        }
                    }
                }
            });
        });
}

fn show_variables_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let w = ui.available_width().max(220.0);
            let c0 = (w * 0.34).floor();
            let c1 = (w * 0.24).floor();
            let c2 = (w * 0.22).floor();
            let c3 = (w - c0 - c1 - c2).max(36.0);
            draw_table_header(
                ui,
                palette,
                &[("Variable / Symbol", c0), ("Address", c1), ("Hex", c2), ("Dec", c3)],
            );

            egui::ScrollArea::vertical()
                .id_salt("zt47_variables_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let Some(prog) = program else {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("  Assemble your program (F8) to inspect symbols.")
                                .color(palette.muted_fg),
                        );
                        return;
                    };
                    for sym in &prog.symbols {
                        let byte_val = cpu.peek_mem(sym.value);
                        let (hex_str, dec_str) = if sym.kind == SymbolKind::Variable {
                            (format!("{:02X}h", byte_val), format!("{}", byte_val))
                        } else {
                            (format!("{:04X}h", sym.value), format!("{}", sym.value))
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(w, 22.0), egui::Sense::click());
                        if ui.is_rect_visible(rect) {
                            let p = ui.painter();
                            if resp.hovered() {
                                p.rect_filled(rect, 0.0, palette.changed_bg);
                            }
                            p.text(
                                Pos2::new(rect.left() + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &sym.name,
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:04X}h", sym.value),
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.accent,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + c1 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                hex_str,
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + c1 + c2 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                dec_str,
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.muted_fg,
                            );
                        }
                        if resp.clicked() {
                            actions.jump_to_memory_addr = Some(sym.value);
                        }
                    }
                });
        });
}

fn show_stack_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let w = ui.available_width().max(220.0);
            let c0 = (w * 0.25).floor();
            let c1 = (w * 0.48).floor();
            let c2 = (w - c0 - c1).max(40.0);
            draw_table_header(
                ui,
                palette,
                &[("Stack Loc", c0), ("Proc / Reg", c1), ("Value", c2)],
            );

            egui::ScrollArea::vertical()
                .id_salt("zt47_stack_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (idx, frame) in cpu.stack_frames.iter().rev().enumerate() {
                        let word = cpu.peek_mem16(frame.sp);
                        let desc = match frame.kind {
                            StackFrameKind::CallReturn { target_addr } => {
                                if let Some(lbl) =
                                    program.and_then(|p| p.label_at_address(target_addr))
                                {
                                    format!("{} ({:04X}h)", lbl, target_addr)
                                } else {
                                    format!("Sub {:04X}h", target_addr)
                                }
                            }
                            StackFrameKind::PushBC => "BC Pair".to_string(),
                            StackFrameKind::PushDE => "DE Pair".to_string(),
                            StackFrameKind::PushHL => "HL Pair".to_string(),
                            StackFrameKind::PushPSW => "PSW (A+Flags)".to_string(),
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(w, 22.0), egui::Sense::click());
                        if ui.is_rect_visible(rect) {
                            let p = ui.painter();
                            if idx == 0 {
                                p.rect_filled(rect, 0.0, palette.trace_bg);
                            } else if resp.hovered() {
                                p.rect_filled(rect, 0.0, palette.changed_bg);
                            }
                            p.text(
                                Pos2::new(rect.left() + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:04X}h", frame.sp),
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.accent,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                desc,
                                FontId::new(12.0, FontFamily::Proportional),
                                palette.fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + c1 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:04X}h", word),
                                FontId::new(12.0, FontFamily::Monospace),
                                palette.fg,
                            );
                        }
                        if resp.clicked() {
                            actions.jump_to_memory_addr = Some(frame.sp);
                        }
                    }
                });
        });
}

fn show_keypad_tab(
    ui: &mut Ui,
    kp: &mut KeypadState,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    is_running: bool,
    actions: &mut PanelActions,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.label("Filter:");
        styled_singleline_edit(
            ui,
            ui.make_persistent_id("zt47_keypad_filter_input"),
            &mut kp.filter,
            150.0,
            24.0,
            FontId::new(12.5, FontFamily::Proportional),
            "MOV, LXI, JMP, DAA...",
            7,
            palette,
            false,
        );
        if !kp.filter.is_empty() && ui.small_button("Clear").clicked() {
            kp.filter.clear();
        }
    });

    // 4-Column Opcode Keypad Grid (matching `TABLE_COLS 4` in `src/gui-keypad.c`)
    let filter_up = kp.filter.trim().to_ascii_uppercase();
    let btn_w = ((ui.available_width() - 28.0) / 4.0).max(52.0);
    egui::ScrollArea::vertical()
        .id_salt("zt47_keypad_mnemonics")
        .max_height(220.0)
        .show(ui, |ui| {
            egui::Grid::new("zt47_keypad_grid")
                .num_columns(4)
                .spacing([5.0, 5.0])
                .show(ui, |ui| {
                    let mut col = 0;
                    for (idx, item) in KEYPAD_MNEMONICS.iter().enumerate() {
                        if !filter_up.is_empty()
                            && !item.mnemonic.contains(&filter_up)
                            && !item.desc.to_ascii_uppercase().contains(&filter_up)
                        {
                            continue;
                        }
                        let selected = kp.selected_idx == idx;
                        let btn = egui::Button::new(
                            RichText::new(item.mnemonic)
                                .monospace()
                                .strong()
                                .size(12.0)
                                .color(if selected {
                                    palette.selection_fg
                                } else {
                                    palette.fg
                                }),
                        )
                        .fill(if selected {
                            palette.selection_bg
                        } else {
                            palette.panel_bg
                        })
                        .min_size(Vec2::new(btn_w, 25.0));

                        if ui.add(btn).on_hover_text(item.desc).clicked() {
                            kp.selected_idx = idx;
                            if let Some(&first_a1) = item.arg1_choices.first() {
                                if !item.arg1_choices.contains(&kp.arg1.as_str()) {
                                    kp.arg1 = first_a1.to_string();
                                }
                            }
                            if let Some(&first_a2) = item.arg2_choices.first() {
                                if !item.arg2_choices.contains(&kp.arg2.as_str()) {
                                    kp.arg2 = first_a2.to_string();
                                }
                            }
                        }
                        col += 1;
                        if col % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

    ui.separator();

    let spec = &KEYPAD_MNEMONICS[kp.selected_idx.min(KEYPAD_MNEMONICS.len() - 1)];
    ui.label(
        RichText::new(format!("{} — {}", spec.mnemonic, spec.desc))
            .strong()
            .color(palette.accent),
    );

    if !spec.arg1_choices.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Reg 1:");
            for &choice in spec.arg1_choices {
                if ui.selectable_label(kp.arg1 == choice, choice).clicked() {
                    kp.arg1 = choice.to_string();
                }
            }
        });
    }

    if !spec.arg2_choices.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Reg 2:");
            for &choice in spec.arg2_choices {
                if ui.selectable_label(kp.arg2 == choice, choice).clicked() {
                    kp.arg2 = choice.to_string();
                }
            }
        });
    }

    if spec.imm != ImmKind::None {
        let imm_hint = if spec.imm == ImmKind::Imm16 {
            "0000h"
        } else {
            "00h"
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 24.0;
            ui.label("Operand:");
            styled_singleline_edit(
                ui,
                ui.make_persistent_id("zt47_keypad_operand_input"),
                &mut kp.imm_text,
                126.0,
                24.0,
                FontId::new(12.5, FontFamily::Monospace),
                imm_hint,
                7,
                palette,
                false,
            );
        });
        if let Some(prog) = program {
            if !prog.symbols.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for s in prog.symbols.iter().take(10) {
                        if ui.small_button(&s.name).clicked() {
                            kp.imm_text = s.name.clone();
                        }
                    }
                });
            }
        }
    }

    let mut built = String::new();
    let lbl = kp.label_prefix.trim().trim_end_matches(':');
    if !lbl.is_empty() {
        built.push_str(lbl);
        built.push_str(":\t");
    } else {
        built.push('\t');
    }
    built.push_str(&spec.mnemonic.to_ascii_lowercase());
    let mut args: Vec<String> = Vec::new();
    if !spec.arg1_choices.is_empty() {
        args.push(kp.arg1.to_ascii_lowercase());
    }
    if !spec.arg2_choices.is_empty() {
        args.push(kp.arg2.to_ascii_lowercase());
    }
    if spec.imm != ImmKind::None {
        let imm = kp.imm_text.trim();
        args.push(if imm.is_empty() {
            if spec.imm == ImmKind::Imm16 {
                "0000h".to_string()
            } else {
                "00h".to_string()
            }
        } else {
            imm.to_string()
        });
    }
    if !args.is_empty() {
        built.push(' ');
        built.push_str(&args.join(", "));
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(built.trim())
                .monospace()
                .strong()
                .size(13.0)
                .color(palette.accent),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(!is_running, egui::Button::new("Insert"))
                .clicked()
            {
                actions.insert_keypad_line = Some(built);
            }
        });
    });
}

fn show_trace_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    palette: &ThemePalette,
    selected_seq: &mut Option<u64>,
    actions: &mut PanelActions,
) {
    // Exact C-version Trace layout (`build_trace` in `src/gui-debugger.c`):
    // Top bordered 3-column table (`Address | Instruction | Changes`) + bottom status detail + write jump buttons
    let traces: Vec<_> = cpu.iter_traces().copied().collect();
    let latest_seq = cpu.latest_sequence();
    let current_sel = selected_seq
        .filter(|&s| cpu.trace_by_seq(s).is_some())
        .unwrap_or(latest_seq);
    if !traces.is_empty() {
        *selected_seq = Some(current_sel);
    }

    let table_h = (ui.available_height() - 62.0).max(120.0);
    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.set_height(table_h);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let w = ui.available_width().max(220.0);
            let c0 = 66.0_f32;
            let c1 = 112.0_f32;
            let c2 = (w - c0 - c1).max(60.0);
            draw_table_header(
                ui,
                palette,
                &[("Address", c0), ("Instruction", c1), ("Changes", c2)],
            );

            let row_h = 21.0_f32;
            egui::ScrollArea::vertical()
                .id_salt("zt47_trace_ring_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, row_h, traces.len(), |ui, range| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let rw = ui.available_width().max(200.0);
                    for rev_idx in range {
                        let entry = &traces[traces.len() - 1 - rev_idx];
                        let is_sel = entry.seq == current_sel;
                        let bg = if is_sel {
                            palette.selection_bg
                        } else {
                            palette.editor_bg
                        };
                        let fg = if is_sel {
                            palette.selection_fg
                        } else {
                            palette.fg
                        };
                        let (r_rect, r_resp) =
                            ui.allocate_exact_size(Vec2::new(rw, row_h), egui::Sense::click());
                        if ui.is_rect_visible(r_rect) {
                            let p = ui.painter();
                            p.rect_filled(r_rect, 0.0, bg);
                            p.text(
                                Pos2::new(r_rect.left() + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:04X}h", entry.address),
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + c0 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                entry.format_mnemonic(),
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                            p.text(
                                Pos2::new(r_rect.left() + c0 + c1 + 7.0, r_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                entry.format_changes(),
                                FontId::new(11.5, FontFamily::Proportional),
                                fg,
                            );
                        }
                        if r_resp.clicked() {
                            *selected_seq = Some(entry.seq);
                        }
                        if r_resp.double_clicked() {
                            if let Some(w) = entry.writes_slice().first() {
                                if w.is_port {
                                    actions.jump_to_io_port = Some(w.address as u8);
                                } else {
                                    actions.jump_to_memory_addr = Some(w.address);
                                }
                            } else {
                                actions.jump_to_memory_addr = Some(entry.address);
                            }
                        }
                    }
                });
        });

    ui.add_space(6.0);
    if let Some(sel_entry) = cpu.trace_by_seq(current_sel) {
        ui.label(
            RichText::new(sel_entry.format_changes())
                .strong()
                .size(12.0)
                .color(palette.accent),
        );
        ui.horizontal_wrapped(|ui| {
            for w in sel_entry.writes_slice() {
                let lbl = if w.is_port {
                    format!("Port {:02X}h", w.address)
                } else {
                    format!("Memory {:04X}h", w.address)
                };
                if ui.button(lbl).clicked() {
                    if w.is_port {
                        actions.jump_to_io_port = Some(w.address as u8);
                    } else {
                        actions.jump_to_memory_addr = Some(w.address);
                    }
                }
            }
        });
    } else {
        ui.label(
            RichText::new("Run or step to capture instructions.")
                .strong()
                .size(12.0)
                .color(palette.accent),
        );
    }
}

fn show_disassembly_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    // Exact C-version 4-column Disassembly table (`"" | Address | Bytes | Instruction`)
    let last_addr = cpu.last_trace().map(|t| t.address);
    let rows = disassemble_window(&cpu.ram, cpu.reg.pc, last_addr, program, 24);

    egui::Frame::NONE
        .fill(palette.editor_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let w = ui.available_width().max(220.0);
            let c0 = 36.0_f32;
            let c1 = 68.0_f32;
            let c2 = 82.0_f32;
            let c3 = (w - c0 - c1 - c2).max(60.0);
            draw_table_header(
                ui,
                palette,
                &[("", c0), ("Address", c1), ("Bytes", c2), ("Instruction", c3)],
            );

            egui::ScrollArea::vertical()
                .id_salt("zt47_disasm_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let rw = ui.available_width().max(200.0);
                    for r in &rows {
                        let is_pc = r.marker == "PC";
                        let bg = if is_pc {
                            palette.selection_bg
                        } else {
                            palette.editor_bg
                        };
                        let fg = if is_pc {
                            palette.selection_fg
                        } else {
                            palette.fg
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(rw, 21.0), egui::Sense::click());
                        if ui.is_rect_visible(rect) {
                            let p = ui.painter();
                            p.rect_filled(rect, 0.0, bg);
                            p.text(
                                Pos2::new(rect.left() + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                if is_pc { "PC" } else { "" },
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{:04X}h", r.address),
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + c1 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &r.bytes_hex,
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                            p.text(
                                Pos2::new(rect.left() + c0 + c1 + c2 + 7.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &r.mnemonic,
                                FontId::new(12.0, FontFamily::Monospace),
                                fg,
                            );
                        }
                        if resp.clicked() {
                            actions.jump_to_memory_addr = Some(r.address);
                        }
                    }
                });
        });
}
