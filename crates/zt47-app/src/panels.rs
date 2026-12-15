use crate::themes::ThemePalette;
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke, Ui};
use zt47_asm::{
    disassemble_window, parse_hex_address, parse_hex_byte, AssembledProgram, SymbolKind,
};
use zt47_core::{
    format_disassembly, Cpu8085, ImmKind, StackFrameKind, WatchpointState, KEYPAD_MNEMONICS,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Memory,
    IoPorts,
    Variables,
    Stack,
    Keypad,
    Trace,
    Disassembly,
}

impl InspectorTab {
    pub const ALL: [InspectorTab; 7] = [
        InspectorTab::Memory,
        InspectorTab::IoPorts,
        InspectorTab::Variables,
        InspectorTab::Stack,
        InspectorTab::Keypad,
        InspectorTab::Trace,
        InspectorTab::Disassembly,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            InspectorTab::Memory => "Memory",
            InspectorTab::IoPorts => "I/O Ports",
            InspectorTab::Variables => "Data / Vars",
            InspectorTab::Stack => "Stack",
            InspectorTab::Keypad => "Keypad",
            InspectorTab::Trace => "Trace",
            InspectorTab::Disassembly => "Disassembly",
        }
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
            goto_input: "0000h".to_string(),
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
        self.goto_input = format!("{:04X}h", addr);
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
            goto_input: "00h".to_string(),
            goto_error: None,
            scroll_to_row: None,
            active_edit: None,
            edit_buffer: String::new(),
            request_edit_focus: false,
        }
    }
}

/// Lazy-initialized state for the 80-opcode 2-Click Visual Keypad tab.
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
            imm_text: "00h".to_string(),
            label_prefix: String::new(),
        }
    }
}

pub struct QuickPokeState {
    pub mem_addr_hex: String,
    pub mem_val_hex: String,
    pub io_port_hex: String,
    pub io_val_hex: String,
}

impl Default for QuickPokeState {
    fn default() -> Self {
        Self {
            mem_addr_hex: "0050h".to_string(),
            mem_val_hex: "00h".to_string(),
            io_port_hex: "00h".to_string(),
            io_val_hex: "00h".to_string(),
        }
    }
}

pub struct PanelActions {
    pub open_bulk_memory_modal: Option<u16>,
    pub open_watchpoints_modal: bool,
    pub jump_to_memory_addr: Option<u16>,
    pub insert_keypad_line: Option<String>,
}

impl Default for PanelActions {
    fn default() -> Self {
        Self {
            open_bulk_memory_modal: None,
            open_watchpoints_modal: false,
            jump_to_memory_addr: None,
            insert_keypad_line: None,
        }
    }
}

fn reg_box(
    ui: &mut Ui,
    palette: &ThemePalette,
    name: &str,
    hex_val: &str,
    sub_val: Option<&str>,
    changed: bool,
    pulse: bool,
    width: f32,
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
    } else {
        palette.fg
    };
    let border = if pulse || changed {
        palette.accent
    } else {
        palette.border
    };

    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(if pulse || changed { 1.4_f32 } else { 1.0_f32 }, border))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.set_width((width - 16.0).max(40.0));
            ui.horizontal(|ui| {
                let title = if changed {
                    format!("{}*", name)
                } else {
                    name.to_string()
                };
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(11.5)
                        .color(if pulse { fg } else { palette.accent }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(sub) = sub_val {
                        ui.label(RichText::new(sub).size(10.5).color(palette.muted_fg));
                    }
                    ui.label(
                        RichText::new(hex_val)
                            .monospace()
                            .strong()
                            .size(13.0)
                            .color(fg),
                    );
                });
            });
        });
}

/// Render the always-visible CPU Register, Pair, Instruction, Flag, and Quick Peek/Poke cards.
pub fn show_cpu_inspector(
    ui: &mut Ui,
    cpu: &mut Cpu8085,
    palette: &ThemePalette,
    pc_pulse_active: bool,
    is_running: bool,
    quick_poke: &mut QuickPokeState,
    actions: &mut PanelActions,
) {
    let last = cpu.last_trace().copied();
    let avail_w = ui.available_width();
    let half_w = ((avail_w - 8.0) * 0.5).max(86.0);

    egui::ScrollArea::vertical()
        .id_salt("zt47_cpu_inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;

            // 1. Program Flow Card: PC beside SP + Live Next / Last Instruction readout
            let pc_changed = last.is_some_and(|t| t.before_reg.pc != t.after_reg.pc);
            let sp_changed = last.is_some_and(|t| t.before_reg.sp != t.after_reg.sp);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                reg_box(
                    ui,
                    palette,
                    "PC",
                    &format!("{:04X}h", cpu.reg.pc),
                    None,
                    pc_changed,
                    pc_pulse_active,
                    half_w,
                );
                reg_box(
                    ui,
                    palette,
                    "SP",
                    &format!("{:04X}h", cpu.reg.sp),
                    None,
                    sp_changed,
                    false,
                    half_w,
                );
            });

            // Live Next / Last Instruction Banner (decodes directly from RAM[PC] so live memory edits reflect immediately!)
            let pc = cpu.reg.pc;
            let (next_mnem, _) = format_disassembly(
                cpu.ram[pc as usize],
                cpu.ram[pc.wrapping_add(1) as usize],
                cpu.ram[pc.wrapping_add(2) as usize],
            );
            egui::Frame::NONE
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(egui::CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width((avail_w - 18.0).max(120.0));
                    ui.label(
                        RichText::new(format!("Next  {}", next_mnem))
                            .monospace()
                            .strong()
                            .size(12.5)
                            .color(palette.accent),
                    );
                    let last_line = if let Some(t) = &last {
                        format!("Last  {} @ {:04X}h", t.format_mnemonic(), t.address)
                    } else {
                        "Last  (none executed)".to_string()
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(last_line)
                                .monospace()
                                .size(11.0)
                                .color(palette.muted_fg),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} T", cpu.cycles))
                                    .monospace()
                                    .size(10.5)
                                    .color(palette.muted_fg),
                            );
                        });
                    });
                });

            // 2. Accumulator A beside PSW
            let a_changed = last.is_some_and(|t| t.before_reg.a != t.after_reg.a);
            let psw_val = cpu.reg.psw(&cpu.flags);
            let psw_changed = last.is_some_and(|t| {
                t.before_reg.psw(&t.before_flags) != t.after_reg.psw(&t.after_flags)
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                reg_box(
                    ui,
                    palette,
                    "A",
                    &format!("{:02X}h", cpu.reg.a),
                    Some(&format!("{}", cpu.reg.a)),
                    a_changed,
                    false,
                    half_w,
                );
                reg_box(
                    ui,
                    palette,
                    "PSW",
                    &format!("{:04X}h", psw_val),
                    None,
                    psw_changed,
                    false,
                    half_w,
                );
            });

            // 3. Stacked 16-Bit Register Pair Cards: BC, DE, HL
            for (pair_name, pair_val, hi_name, hi_v, hi_chg, lo_name, lo_v, lo_chg) in [
                (
                    "BC",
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
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if pair_chg {
                            palette.accent
                        } else {
                            palette.border
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(6, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if pair_chg {
                                    format!("Pair {}*", pair_name)
                                } else {
                                    format!("Pair {}", pair_name)
                                })
                                .strong()
                                .size(11.0)
                                .color(palette.muted_fg),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{:04X}h ({})", pair_val, pair_val))
                                            .monospace()
                                            .strong()
                                            .size(12.0)
                                            .color(palette.accent),
                                    );
                                },
                            );
                        });
                        let inner_half = ((ui.available_width() - 6.0) * 0.5).max(76.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            reg_box(
                                ui,
                                palette,
                                hi_name,
                                &format!("{:02X}h", hi_v),
                                Some(&format!("{}", hi_v)),
                                hi_chg,
                                false,
                                inner_half,
                            );
                            reg_box(
                                ui,
                                palette,
                                lo_name,
                                &format!("{:02X}h", lo_v),
                                Some(&format!("{}", lo_v)),
                                lo_chg,
                                false,
                                inner_half,
                            );
                        });
                    });
            }

            // 4. INT Register Row + M=[HL] indirect preview
            let int_chg = last.is_some_and(|t| t.before_reg.int_reg != t.after_reg.int_reg);
            let m_byte = cpu.peek_mem(cpu.reg.hl());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                reg_box(
                    ui,
                    palette,
                    "INT",
                    &format!("{:02X}h", cpu.reg.int_reg),
                    None,
                    int_chg,
                    false,
                    half_w,
                );
                reg_box(
                    ui,
                    palette,
                    "[HL]",
                    &format!("{:02X}h", m_byte),
                    Some(&format!("{}", m_byte)),
                    cpu.is_recently_written(cpu.reg.hl()),
                    false,
                    half_w,
                );
            });

            // 5. 3x2 Flags Grid (S, Z, AC, P, CY, IE) — clickable when paused/idle!
            ui.add_space(2.0);
            ui.label(
                RichText::new("Flags (click to toggle when paused)")
                    .strong()
                    .size(11.5)
                    .color(palette.muted_fg),
            );
            let flag_w = ((avail_w - 12.0) / 3.0).max(56.0);
            let flag_states = [
                (
                    "S",
                    cpu.flags.s,
                    last.is_some_and(|t| t.before_flags.s != t.after_flags.s),
                    "Sign Flag (bit 7)",
                ),
                (
                    "Z",
                    cpu.flags.z,
                    last.is_some_and(|t| t.before_flags.z != t.after_flags.z),
                    "Zero Flag (bit 6)",
                ),
                (
                    "AC",
                    cpu.flags.ac,
                    last.is_some_and(|t| t.before_flags.ac != t.after_flags.ac),
                    "Auxiliary Carry Flag (bit 4)",
                ),
                (
                    "P",
                    cpu.flags.p,
                    last.is_some_and(|t| t.before_flags.p != t.after_flags.p),
                    "Even Parity Flag (bit 2)",
                ),
                (
                    "CY",
                    cpu.flags.cy,
                    last.is_some_and(|t| t.before_flags.cy != t.after_flags.cy),
                    "Carry / Borrow Flag (bit 0)",
                ),
                (
                    "IE",
                    cpu.ie,
                    last.is_some_and(|t| t.before_ie != t.after_ie),
                    "Interrupt Enable Flip-Flop",
                ),
            ];

            for row_slice in flag_states.chunks_exact(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for &(fname, fval, fchg, tip) in row_slice {
                        let fill = if fchg {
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
                        let label_txt = format!(
                            "{}{}  {}",
                            fname,
                            if fchg { "*" } else { "" },
                            u8::from(fval)
                        );
                        let btn = egui::Button::new(
                            RichText::new(label_txt)
                                .monospace()
                                .strong()
                                .size(12.0)
                                .color(if fchg {
                                    palette.changed_fg
                                } else if fval {
                                    palette.accent
                                } else {
                                    palette.fg
                                }),
                        )
                        .fill(fill)
                        .stroke(Stroke::new(if fchg { 1.4_f32 } else { 1.0_f32 }, border))
                        .min_size(egui::Vec2::new(flag_w, 26.0));

                        let resp = ui.add_enabled(!is_running, btn).on_hover_text(tip);
                        if resp.clicked() {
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

            // 6. Quick Memory & I/O Peek / Poke Controls
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(7, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Quick Memory & I/O Poke")
                            .strong()
                            .size(11.0)
                            .color(palette.muted_fg),
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Mem").size(11.0));
                        let addr_resp = ui.add(
                            egui::TextEdit::singleline(&mut quick_poke.mem_addr_hex)
                                .desired_width(54.0)
                                .font(FontId::new(11.5, FontFamily::Monospace)),
                        );
                        let parsed_addr = parse_hex_address(&quick_poke.mem_addr_hex).ok();
                        if addr_resp.changed() {
                            if let Some(a) = parsed_addr {
                                quick_poke.mem_val_hex = format!("{:02X}h", cpu.peek_mem(a));
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut quick_poke.mem_val_hex)
                                .desired_width(40.0)
                                .font(FontId::new(11.5, FontFamily::Monospace)),
                        );
                        if ui
                            .add_enabled(!is_running && parsed_addr.is_some(), egui::Button::new("Set"))
                            .clicked()
                        {
                            if let (Some(a), Ok(v)) =
                                (parsed_addr, parse_hex_byte(&quick_poke.mem_val_hex))
                            {
                                cpu.poke_mem(a, v);
                                actions.jump_to_memory_addr = Some(a);
                            }
                        }
                        if ui
                            .add_enabled(parsed_addr.is_some(), egui::Button::new("View"))
                            .clicked()
                        {
                            actions.jump_to_memory_addr = parsed_addr;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Port").size(11.0));
                        let port_resp = ui.add(
                            egui::TextEdit::singleline(&mut quick_poke.io_port_hex)
                                .desired_width(54.0)
                                .font(FontId::new(11.5, FontFamily::Monospace)),
                        );
                        let parsed_port = parse_hex_byte(&quick_poke.io_port_hex).ok();
                        if port_resp.changed() {
                            if let Some(p) = parsed_port {
                                quick_poke.io_val_hex = format!("{:02X}h", cpu.io[p as usize]);
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut quick_poke.io_val_hex)
                                .desired_width(40.0)
                                .font(FontId::new(11.5, FontFamily::Monospace)),
                        );
                        if ui
                            .add_enabled(!is_running && parsed_port.is_some(), egui::Button::new("Set"))
                            .clicked()
                        {
                            if let (Some(p), Ok(v)) =
                                (parsed_port, parse_hex_byte(&quick_poke.io_val_hex))
                            {
                                cpu.io[p as usize] = v;
                            }
                        }
                    });
                });
        });
}

/// Render the 7-tab Right Inspector Panel (`Memory`, `I/O Ports`, `Data / Vars`, `Stack`, `Keypad`, `Trace`, `Disassembly`).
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
    // Tab Bar
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for tab in InspectorTab::ALL {
            let selected = *active_tab == tab;
            let text = RichText::new(tab.title()).size(12.0).strong();
            if ui.selectable_label(selected, text).clicked() {
                *active_tab = tab;
            }
        }
    });
    ui.separator();

    match *active_tab {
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
            // Lazy initialization on first open of the Keypad tab!
            let kp = keypad_state.get_or_insert_with(KeypadState::default);
            show_keypad_tab(ui, kp, program, palette, is_running, actions);
        }
        InspectorTab::Trace => {
            show_trace_tab(ui, cpu, palette, selected_trace_seq, actions);
        }
        InspectorTab::Disassembly => {
            show_disassembly_tab(ui, cpu, program, palette, actions);
        }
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
    // Top Go-To + Watchpoint + Bulk Write bar
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Addr:").size(12.0));
        let edit_resp = ui.add(
            egui::TextEdit::singleline(&mut state.goto_input)
                .desired_width(68.0)
                .hint_text("0000h")
                .font(FontId::new(12.5, FontFamily::Monospace)),
        );
        if edit_resp.changed() {
            state.goto_error = None;
        }
        let trigger_go = ui.button("Go").clicked()
            || (edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if trigger_go {
            match parse_hex_address(&state.goto_input) {
                Ok(addr) => state.focus_address(addr),
                Err(err) => state.goto_error = Some(err),
            }
        }
        if let Some(err) = &state.goto_error {
            ui.label(RichText::new("!").strong().color(palette.error))
                .on_hover_text(err);
        }

        let wp_state = cpu.watchpoint_state(state.selected_addr);
        let wp_label = match wp_state {
            WatchpointState::Enabled => "Unwatch",
            WatchpointState::Disabled => "Enable Watch",
            WatchpointState::None => "Watch Byte",
        };
        if ui
            .button(wp_label)
            .on_hover_text("Pause CPU whenever an instruction writes to the selected address")
            .clicked()
        {
            let next = match wp_state {
                WatchpointState::Enabled => WatchpointState::None,
                WatchpointState::Disabled | WatchpointState::None => WatchpointState::Enabled,
            };
            cpu.set_watchpoint_state(state.selected_addr, next);
        }

        if ui.button("Watchpoints...").clicked() {
            actions.open_watchpoints_modal = true;
        }

        if ui
            .add_enabled(!is_running, egui::Button::new("Write Data..."))
            .on_hover_text("Bulk write Hex, Decimal, or UTF-8 Text bytes to memory")
            .clicked()
        {
            actions.open_bulk_memory_modal = Some(state.selected_addr);
        }
    });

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

    // Selected Address Summary Bar
    let sel = state.selected_addr;
    let sel_byte = cpu.peek_mem(sel);
    let ascii_preview = if (0x20..=0x7E).contains(&sel_byte) {
        format!("  '{}'", sel_byte as char)
    } else {
        String::new()
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "Selected {:04X}h   {:02X}h ({}){}",
                sel, sel_byte, sel_byte, ascii_preview
            ))
            .monospace()
            .strong()
            .size(12.0)
            .color(palette.accent),
        );
        if cpu.has_watchpoint(sel) {
            ui.label(RichText::new("[WATCH]").monospace().size(11.0).color(palette.warning));
        }
        if cpu.is_recently_written(sel) {
            ui.label(RichText::new("[RECENT WRITE]").monospace().size(11.0).color(palette.accent));
        }
    });

    // 4-Column Header: Address (Hex) | Address | Data (Hex) | Data
    let col_w = ((ui.available_width() - 24.0) / 4.0).max(66.0);
    egui::Frame::NONE
        .fill(palette.gutter_bg)
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for title in ["Address (Hex)", "Address", "Data (Hex)", "Data"] {
                    ui.add_sized(
                        [col_w, 18.0],
                        egui::Label::new(
                            RichText::new(title).strong().size(11.5).color(palette.muted_fg),
                        ),
                    );
                }
            });
        });

    // O(1) Virtualized 65,536-row ScrollArea (only draws ~25 visible rows per frame!)
    let row_h = 21.0f32;
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("zt47_virtual_ram_64k")
        .auto_shrink([false, false]);

    if let Some(target_row) = state.scroll_to_row.take() {
        let offset_y = ((target_row as f32) * (row_h + ui.spacing().item_spacing.y) - row_h * 4.0)
            .max(0.0);
        scroll = scroll.vertical_scroll_offset(offset_y);
    }

    scroll.show_rows(ui, row_h, 65_536, |ui, row_range| {
        for row_idx in row_range {
            let addr = row_idx as u16;
            let val = cpu.ram[row_idx];
            let is_selected = addr == state.selected_addr;
            let is_pc = addr == cpu.reg.pc;
            let is_recent = cpu.is_recently_written(addr);
            let is_watched = cpu.has_watchpoint(addr);

            let row_bg = if is_selected {
                palette.selection_bg
            } else if is_recent || is_pc {
                palette.trace_bg
            } else if val != 0 {
                palette.mem_used_bg
            } else if row_idx % 2 == 1 {
                palette.card_bg
            } else {
                palette.editor_bg
            };

            let row_fg = if is_selected {
                palette.selection_fg
            } else if is_recent || is_pc {
                palette.trace_fg
            } else if val != 0 {
                palette.mem_used_fg
            } else {
                palette.fg
            };

            egui::Frame::NONE
                .fill(row_bg)
                .inner_margin(egui::Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.set_height(row_h - 2.0);
                    ui.horizontal(|ui| {
                        // Col 0: Address (Hex)
                        let addr_prefix = if is_watched { "\u{25c9} " } else { "" };
                        let c0 = ui.add_sized(
                            [col_w, row_h - 2.0],
                            egui::Button::new(
                                RichText::new(format!("{}{:04X}h", addr_prefix, addr))
                                    .monospace()
                                    .size(12.0)
                                    .color(if is_watched && !is_selected {
                                        palette.warning
                                    } else {
                                        row_fg
                                    }),
                            )
                            .frame(false),
                        );
                        if c0.clicked() {
                            state.selected_addr = addr;
                            state.goto_input = format!("{:04X}h", addr);
                            state.active_edit = None;
                        }

                        // Col 1: Address (Decimal)
                        let c1 = ui.add_sized(
                            [col_w, row_h - 2.0],
                            egui::Button::new(
                                RichText::new(format!("{}", addr))
                                    .monospace()
                                    .size(12.0)
                                    .color(row_fg),
                            )
                            .frame(false),
                        );
                        if c1.clicked() {
                            state.selected_addr = addr;
                            state.goto_input = format!("{:04X}h", addr);
                            state.active_edit = None;
                        }

                        // Col 2: Data (Hex) — click to inline edit!
                        if state.active_edit == Some((addr, CellEditColumn::Hex)) && !is_running {
                            let te = ui.add_sized(
                                [col_w - 6.0, row_h - 2.0],
                                egui::TextEdit::singleline(&mut state.edit_buffer)
                                    .font(FontId::new(12.0, FontFamily::Monospace)),
                            );
                            if state.request_edit_focus {
                                te.request_focus();
                                state.request_edit_focus = false;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                state.active_edit = None;
                            } else if te.lost_focus()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Ok(b) = parse_hex_byte(&state.edit_buffer) {
                                    cpu.poke_mem(addr, b);
                                }
                                state.active_edit = None;
                            }
                        } else {
                            let c2 = ui
                                .add_sized(
                                    [col_w, row_h - 2.0],
                                    egui::Button::new(
                                        RichText::new(format!("{:02X}h", val))
                                            .monospace()
                                            .strong()
                                            .size(12.0)
                                            .color(row_fg),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to edit hex byte");
                            if c2.clicked() {
                                state.selected_addr = addr;
                                state.goto_input = format!("{:04X}h", addr);
                                if !is_running {
                                    state.active_edit = Some((addr, CellEditColumn::Hex));
                                    state.edit_buffer = format!("{:02X}", val);
                                    state.request_edit_focus = true;
                                }
                            }
                        }

                        // Col 3: Data (Decimal) — click to inline edit!
                        if state.active_edit == Some((addr, CellEditColumn::Dec)) && !is_running {
                            let te = ui.add_sized(
                                [col_w - 6.0, row_h - 2.0],
                                egui::TextEdit::singleline(&mut state.edit_buffer)
                                    .font(FontId::new(12.0, FontFamily::Monospace)),
                            );
                            if state.request_edit_focus {
                                te.request_focus();
                                state.request_edit_focus = false;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                state.active_edit = None;
                            } else if te.lost_focus()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Ok(d) = state.edit_buffer.trim().parse::<u16>() {
                                    if d <= 255 {
                                        cpu.poke_mem(addr, d as u8);
                                    }
                                }
                                state.active_edit = None;
                            }
                        } else {
                            let c3 = ui
                                .add_sized(
                                    [col_w, row_h - 2.0],
                                    egui::Button::new(
                                        RichText::new(format!("{}", val))
                                            .monospace()
                                            .size(12.0)
                                            .color(row_fg),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to edit decimal byte (0..255)");
                            if c3.clicked() {
                                state.selected_addr = addr;
                                state.goto_input = format!("{:04X}h", addr);
                                if !is_running {
                                    state.active_edit = Some((addr, CellEditColumn::Dec));
                                    state.edit_buffer = format!("{}", val);
                                    state.request_edit_focus = true;
                                }
                            }
                        }
                    });
                });
        }
    });
}

fn show_virtual_io_tab(
    ui: &mut Ui,
    cpu: &mut Cpu8085,
    palette: &ThemePalette,
    is_running: bool,
    state: &mut IoViewState,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Go to Port (00h–FFh):").size(12.0));
        let edit_resp = ui.add(
            egui::TextEdit::singleline(&mut state.goto_input)
                .desired_width(58.0)
                .font(FontId::new(12.5, FontFamily::Monospace)),
        );
        if edit_resp.changed() {
            state.goto_error = None;
        }
        if ui.button("Go").clicked()
            || (edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            match parse_hex_byte(&state.goto_input) {
                Ok(port) => {
                    state.selected_port = port;
                    state.goto_input = format!("{:02X}h", port);
                    state.scroll_to_row = Some(port as usize);
                    state.goto_error = None;
                }
                Err(e) => state.goto_error = Some(e),
            }
        }
        if let Some(err) = &state.goto_error {
            ui.label(RichText::new("!").strong().color(palette.error))
                .on_hover_text(err);
        }
        let p = state.selected_port;
        let v = cpu.io[p as usize];
        ui.label(
            RichText::new(format!("Selected Port {:02X}h   {:02X}h ({})", p, v, v))
                .monospace()
                .strong()
                .size(12.0)
                .color(palette.accent),
        );
    });

    let col_w = ((ui.available_width() - 24.0) / 4.0).max(66.0);
    egui::Frame::NONE
        .fill(palette.gutter_bg)
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for title in ["Port (Hex)", "Port", "Data (Hex)", "Data"] {
                    ui.add_sized(
                        [col_w, 18.0],
                        egui::Label::new(
                            RichText::new(title).strong().size(11.5).color(palette.muted_fg),
                        ),
                    );
                }
            });
        });

    let row_h = 21.0f32;
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("zt47_virtual_io_256")
        .auto_shrink([false, false]);

    if let Some(target_row) = state.scroll_to_row.take() {
        let offset_y = ((target_row as f32) * (row_h + ui.spacing().item_spacing.y) - row_h * 4.0)
            .max(0.0);
        scroll = scroll.vertical_scroll_offset(offset_y);
    }

    scroll.show_rows(ui, row_h, 256, |ui, row_range| {
        for row_idx in row_range {
            let port = row_idx as u8;
            let val = cpu.io[row_idx];
            let is_selected = port == state.selected_port;
            let row_bg = if is_selected {
                palette.selection_bg
            } else if val != 0 {
                palette.mem_used_bg
            } else if row_idx % 2 == 1 {
                palette.card_bg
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

            egui::Frame::NONE
                .fill(row_bg)
                .inner_margin(egui::Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.set_height(row_h - 2.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [col_w, row_h - 2.0],
                                egui::Button::new(
                                    RichText::new(format!("{:02X}h", port))
                                        .monospace()
                                        .size(12.0)
                                        .color(row_fg),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            state.selected_port = port;
                            state.active_edit = None;
                        }
                        if ui
                            .add_sized(
                                [col_w, row_h - 2.0],
                                egui::Button::new(
                                    RichText::new(format!("{}", port))
                                        .monospace()
                                        .size(12.0)
                                        .color(row_fg),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            state.selected_port = port;
                            state.active_edit = None;
                        }

                        // Editable Hex Column
                        if state.active_edit == Some((port, CellEditColumn::Hex)) && !is_running {
                            let te = ui.add_sized(
                                [col_w - 6.0, row_h - 2.0],
                                egui::TextEdit::singleline(&mut state.edit_buffer)
                                    .font(FontId::new(12.0, FontFamily::Monospace)),
                            );
                            if state.request_edit_focus {
                                te.request_focus();
                                state.request_edit_focus = false;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                state.active_edit = None;
                            } else if te.lost_focus()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Ok(b) = parse_hex_byte(&state.edit_buffer) {
                                    cpu.io[port as usize] = b;
                                }
                                state.active_edit = None;
                            }
                        } else if ui
                            .add_sized(
                                [col_w, row_h - 2.0],
                                egui::Button::new(
                                    RichText::new(format!("{:02X}h", val))
                                        .monospace()
                                        .strong()
                                        .size(12.0)
                                        .color(row_fg),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            state.selected_port = port;
                            if !is_running {
                                state.active_edit = Some((port, CellEditColumn::Hex));
                                state.edit_buffer = format!("{:02X}", val);
                                state.request_edit_focus = true;
                            }
                        }

                        // Editable Decimal Column
                        if state.active_edit == Some((port, CellEditColumn::Dec)) && !is_running {
                            let te = ui.add_sized(
                                [col_w - 6.0, row_h - 2.0],
                                egui::TextEdit::singleline(&mut state.edit_buffer)
                                    .font(FontId::new(12.0, FontFamily::Monospace)),
                            );
                            if state.request_edit_focus {
                                te.request_focus();
                                state.request_edit_focus = false;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                state.active_edit = None;
                            } else if te.lost_focus()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Ok(d) = state.edit_buffer.trim().parse::<u16>() {
                                    if d <= 255 {
                                        cpu.io[port as usize] = d as u8;
                                    }
                                }
                                state.active_edit = None;
                            }
                        } else if ui
                            .add_sized(
                                [col_w, row_h - 2.0],
                                egui::Button::new(
                                    RichText::new(format!("{}", val))
                                        .monospace()
                                        .size(12.0)
                                        .color(row_fg),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            state.selected_port = port;
                            if !is_running {
                                state.active_edit = Some((port, CellEditColumn::Dec));
                                state.edit_buffer = format!("{}", val);
                                state.request_edit_focus = true;
                            }
                        }
                    });
                });
        }
    });
}

fn show_variables_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    let Some(prog) = program else {
        ui.label(
            RichText::new("Assemble your program (F8) to inspect Variables, Labels, and EQU Macros.")
                .color(palette.muted_fg),
        );
        return;
    };

    egui::ScrollArea::vertical()
        .id_salt("zt47_variables_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1. Variables (DB / DS)
            ui.label(
                RichText::new("Variables (DB / DS) — Click to view in Memory")
                    .strong()
                    .color(palette.accent),
            );
            let mut has_vars = false;
            for sym in prog.symbols.iter().filter(|s| s.kind == SymbolKind::Variable) {
                has_vars = true;
                let count = (sym.size as usize).clamp(1, 32);
                let mut hex_bytes = String::new();
                let mut dec_bytes = String::new();
                for idx in 0..count {
                    let b = cpu.peek_mem(sym.value.wrapping_add(idx as u16));
                    if idx > 0 {
                        hex_bytes.push(' ');
                        dec_bytes.push_str(", ");
                    }
                    hex_bytes.push_str(&format!("{:02X}h", b));
                    dec_bytes.push_str(&format!("{}", b));
                }
                if (sym.size as usize) > count {
                    hex_bytes.push_str(" ...");
                }

                egui::Frame::NONE
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .link(
                                    RichText::new(format!("{} @ {:04X}h", sym.name, sym.value))
                                        .monospace()
                                        .strong(),
                                )
                                .clicked()
                            {
                                actions.jump_to_memory_addr = Some(sym.value);
                            }
                            ui.label(
                                RichText::new(format!("({} byte{})", sym.size, if sym.size == 1 { "" } else { "s" }))
                                    .size(11.0)
                                    .color(palette.muted_fg),
                            );
                        });
                        ui.label(RichText::new(format!("Hex: {}", hex_bytes)).monospace().size(12.0));
                        ui.label(
                            RichText::new(format!("Dec: [{}]", dec_bytes))
                                .monospace()
                                .size(11.0)
                                .color(palette.muted_fg),
                        );
                    });
            }
            if !has_vars {
                ui.label(RichText::new("No DB/DS variables defined.").size(11.5).color(palette.muted_fg));
            }

            ui.add_space(8.0);
            ui.separator();

            // 2. Labels & EQU Constants
            ui.label(
                RichText::new("Labels & EQU Constants")
                    .strong()
                    .color(palette.accent),
            );
            for sym in prog.symbols.iter().filter(|s| s.kind != SymbolKind::Variable) {
                let kind_tag = match sym.kind {
                    SymbolKind::Label => "LABEL",
                    SymbolKind::Macro => "EQU  ",
                    SymbolKind::Variable => "VAR  ",
                };
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "[{}] {:<16} = {:04X}h ({})  [line {}]",
                            kind_tag, sym.name, sym.value, sym.value, sym.line
                        ))
                        .monospace()
                        .size(12.0),
                    );
                    if sym.kind == SymbolKind::Label && ui.small_button("Mem").clicked() {
                        actions.jump_to_memory_addr = Some(sym.value);
                    }
                });
            }
        });
}

fn show_stack_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Stack Pointer (SP): {:04X}h", cpu.reg.sp))
                .monospace()
                .strong()
                .color(palette.accent),
        );
        if ui.small_button("View SP in Memory").clicked() {
            actions.jump_to_memory_addr = Some(cpu.reg.sp);
        }
    });

    if let Some(warn) = &cpu.stack_warning {
        egui::Frame::NONE
            .fill(palette.changed_bg)
            .stroke(Stroke::new(1.0_f32, palette.warning))
            .corner_radius(egui::CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Stack Warning: {}", warn)).color(palette.warning));
            });
    }

    if cpu.stack_frames.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Stack is currently empty (no active PUSH or CALL frames).")
                .color(palette.muted_fg),
        );
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("zt47_stack_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (idx, frame) in cpu.stack_frames.iter().rev().enumerate() {
                let word = cpu.peek_mem16(frame.sp);
                let desc = match frame.kind {
                    StackFrameKind::CallReturn { target_addr } => {
                        if let Some(lbl) = program.and_then(|p| p.label_at_address(target_addr)) {
                            format!("CALL {} ({:04X}h) -> Ret {:04X}h", lbl, target_addr, word)
                        } else {
                            format!("CALL {:04X}h -> Ret {:04X}h", target_addr, word)
                        }
                    }
                    StackFrameKind::PushBC => "PUSH B (BC Pair)".to_string(),
                    StackFrameKind::PushDE => "PUSH D (DE Pair)".to_string(),
                    StackFrameKind::PushHL => "PUSH H (HL Pair)".to_string(),
                    StackFrameKind::PushPSW => "PUSH PSW (A + Flags)".to_string(),
                };
                let is_top = idx == 0;
                egui::Frame::NONE
                    .fill(if is_top {
                        palette.trace_bg
                    } else {
                        palette.card_bg
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_top {
                            palette.accent
                        } else {
                            palette.border
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .link(
                                    RichText::new(format!("[{:04X}h]", frame.sp))
                                        .monospace()
                                        .strong(),
                                )
                                .clicked()
                            {
                                actions.jump_to_memory_addr = Some(frame.sp);
                            }
                            ui.label(RichText::new(format!("{:04X}h", word)).monospace().strong());
                            ui.label(RichText::new(desc).size(12.0));
                        });
                    });
            }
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
    ui.label(
        RichText::new("2-Click Visual 8085 Instruction & Operand Builder")
            .strong()
            .color(palette.accent),
    );

    ui.horizontal(|ui| {
        ui.label("Filter:");
        ui.add(
            egui::TextEdit::singleline(&mut kp.filter)
                .desired_width(140.0)
                .hint_text("MOV, LXI, JMP, DAA..."),
        );
        if !kp.filter.is_empty() && ui.small_button("Clear").clicked() {
            kp.filter.clear();
        }
    });

    // Step 1: Select 8085 Mnemonic from grid
    let filter_up = kp.filter.trim().to_ascii_uppercase();
    egui::ScrollArea::vertical()
        .id_salt("zt47_keypad_mnemonics")
        .max_height(195.0)
        .show(ui, |ui| {
            egui::Grid::new("zt47_keypad_grid")
                .num_columns(6)
                .spacing([4.0, 4.0])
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
                            palette.card_bg
                        })
                        .min_size(egui::Vec2::new(54.0, 24.0));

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
                        if col % 6 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

    ui.separator();

    // Step 2: Configure Operands & Insert into Editor
    let spec = &KEYPAD_MNEMONICS[kp.selected_idx.min(KEYPAD_MNEMONICS.len() - 1)];
    ui.label(
        RichText::new(format!("{} — {}", spec.mnemonic, spec.desc))
            .strong()
            .color(palette.accent),
    );

    ui.horizontal(|ui| {
        ui.label("Optional Label:");
        ui.add(
            egui::TextEdit::singleline(&mut kp.label_prefix)
                .desired_width(90.0)
                .hint_text("loop"),
        );
    });

    if !spec.arg1_choices.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Operand 1:");
            for &choice in spec.arg1_choices {
                if ui.selectable_label(kp.arg1 == choice, choice).clicked() {
                    kp.arg1 = choice.to_string();
                }
            }
        });
    }

    if !spec.arg2_choices.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Operand 2:");
            for &choice in spec.arg2_choices {
                if ui.selectable_label(kp.arg2 == choice, choice).clicked() {
                    kp.arg2 = choice.to_string();
                }
            }
        });
    }

    if spec.imm != ImmKind::None {
        let imm_hint = match spec.imm {
            ImmKind::Imm8 => "8-bit Data / Symbol (e.g. 2Ah)",
            ImmKind::Port8 => "8-bit Port (e.g. 01h)",
            ImmKind::Imm16 => "16-bit Address / Label (e.g. start or 4200h)",
            ImmKind::None => "",
        };
        ui.horizontal(|ui| {
            ui.label("Immediate / Symbol:");
            ui.add(
                egui::TextEdit::singleline(&mut kp.imm_text)
                    .desired_width(130.0)
                    .hint_text(imm_hint)
                    .font(FontId::new(12.5, FontFamily::Monospace)),
            );
        });
        if let Some(prog) = program {
            if !prog.symbols.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Pick Symbol:").size(11.0).color(palette.muted_fg));
                    for s in prog.symbols.iter().take(12) {
                        if ui.small_button(&s.name).clicked() {
                            kp.imm_text = s.name.clone();
                        }
                    }
                });
            }
        }
    }

    // Build preview line
    let mut built = String::new();
    let lbl = kp.label_prefix.trim().trim_end_matches(':');
    if !lbl.is_empty() {
        built.push_str(lbl);
        built.push_str(":\t");
    } else {
        built.push('\t');
    }
    built.push_str(spec.mnemonic);
    let mut args: Vec<String> = Vec::new();
    if !spec.arg1_choices.is_empty() {
        args.push(kp.arg1.clone());
    }
    if !spec.arg2_choices.is_empty() {
        args.push(kp.arg2.clone());
    }
    if spec.imm != ImmKind::None {
        let imm = kp.imm_text.trim();
        args.push(if imm.is_empty() {
            "00h".to_string()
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
                .add_enabled(!is_running, egui::Button::new("Insert into Editor"))
                .clicked()
            {
                actions.insert_keypad_line = Some(built);
                kp.label_prefix.clear();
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
    let traces: Vec<_> = cpu.iter_traces().copied().collect();
    if traces.is_empty() {
        ui.label(
            RichText::new("No instructions traced yet. Step (F5) or Execute (Ctrl+X) to record up to 160 recent CPU steps.")
                .color(palette.muted_fg),
        );
        return;
    }

    let latest_seq = cpu.latest_sequence();
    let current_sel = selected_seq
        .filter(|&s| cpu.trace_by_seq(s).is_some())
        .unwrap_or(latest_seq);
    *selected_seq = Some(current_sel);

    // Selected Trace Diff Summary & 1-Click Jump to Memory Write
    if let Some(sel_entry) = cpu.trace_by_seq(current_sel) {
        egui::Frame::NONE
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0_f32, palette.accent))
            .corner_radius(egui::CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Step #{} @ {:04X}h: {}",
                            sel_entry.seq,
                            sel_entry.address,
                            sel_entry.format_mnemonic()
                        ))
                        .monospace()
                        .strong()
                        .color(palette.accent),
                    );
                    for w in sel_entry.writes_slice() {
                        if !w.is_port {
                            let btn_lbl = format!(
                                "Jump to {:04X}h ({:02X}h \u{2192} {:02X}h)",
                                w.address, w.before, w.after
                            );
                            if ui.small_button(btn_lbl).clicked() {
                                actions.jump_to_memory_addr = Some(w.address);
                            }
                        }
                    }
                });
                ui.label(
                    RichText::new(sel_entry.format_changes())
                        .monospace()
                        .size(11.5)
                        .color(palette.fg),
                );
            });
        ui.add_space(4.0);
    }

    let row_h = 21.0f32;
    egui::ScrollArea::vertical()
        .id_salt("zt47_trace_ring_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, traces.len(), |ui, range| {
            // Show newest first so latest steps are immediately visible at top
            for rev_idx in range {
                let entry = &traces[traces.len() - 1 - rev_idx];
                let is_sel = entry.seq == current_sel;
                let bg = if is_sel {
                    palette.selection_bg
                } else if rev_idx % 2 == 1 {
                    palette.card_bg
                } else {
                    palette.editor_bg
                };
                let fg = if is_sel {
                    palette.selection_fg
                } else {
                    palette.fg
                };

                let line_txt = format!(
                    "#{:<5} {:04X}h  {:<15}  {}",
                    entry.seq,
                    entry.address,
                    entry.format_mnemonic(),
                    entry.format_changes()
                );
                let resp = ui.add_sized(
                    [ui.available_width(), row_h],
                    egui::Button::new(RichText::new(line_txt).monospace().size(11.5).color(fg))
                        .fill(bg),
                );
                if resp.clicked() {
                    *selected_seq = Some(entry.seq);
                }
                if resp.double_clicked() {
                    if let Some(w) = entry.writes_slice().iter().find(|w| !w.is_port) {
                        actions.jump_to_memory_addr = Some(w.address);
                    } else {
                        actions.jump_to_memory_addr = Some(entry.address);
                    }
                }
            }
        });
}

fn show_disassembly_tab(
    ui: &mut Ui,
    cpu: &Cpu8085,
    program: Option<&AssembledProgram>,
    palette: &ThemePalette,
    actions: &mut PanelActions,
) {
    let last_addr = cpu.last_trace().map(|t| t.address);
    let rows = disassemble_window(&cpu.ram, cpu.reg.pc, last_addr, program, 24);

    ui.label(
        RichText::new("Live 24-Instruction Window around PC (click address to inspect in Memory)")
            .size(11.5)
            .color(palette.muted_fg),
    );

    egui::ScrollArea::vertical()
        .id_salt("zt47_disasm_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for r in &rows {
                let is_pc = r.marker == "PC";
                let is_last = r.marker == "LAST";
                let bg = if is_pc {
                    palette.trace_bg
                } else if is_last {
                    palette.card_bg
                } else {
                    Color32::TRANSPARENT
                };
                let fg = if is_pc {
                    palette.trace_fg
                } else {
                    palette.fg
                };

                egui::Frame::NONE
                    .fill(bg)
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let badge = match r.marker {
                                "PC" => "PC  \u{25b6}",
                                "LAST" => "LAST ",
                                _ => "     ",
                            };
                            ui.label(
                                RichText::new(badge)
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(if is_pc {
                                        palette.accent
                                    } else {
                                        palette.muted_fg
                                    }),
                            );
                            if ui
                                .link(
                                    RichText::new(format!("{:04X}h", r.address))
                                        .monospace()
                                        .size(12.0),
                                )
                                .clicked()
                            {
                                actions.jump_to_memory_addr = Some(r.address);
                            }
                            ui.label(
                                RichText::new(format!("{:<9}", r.bytes_hex))
                                    .monospace()
                                    .size(11.5)
                                    .color(palette.muted_fg),
                            );
                            if let Some(lbl) = &r.label {
                                ui.label(
                                    RichText::new(format!("{}:", lbl))
                                        .monospace()
                                        .size(11.5)
                                        .color(palette.syntax_label),
                                );
                            }
                            ui.label(
                                RichText::new(&r.mnemonic)
                                    .monospace()
                                    .strong()
                                    .size(12.0)
                                    .color(fg),
                            );
                        });
                    });
            }
        });
}
