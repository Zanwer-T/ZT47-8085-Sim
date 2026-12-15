#![forbid(unsafe_code)]

pub mod opcodes;

pub use opcodes::{
    format_disassembly, instruction_length, lookup_mnemonic_shape, lookup_opcode, opcode_spec,
    ImmKind, KeypadMnemonic, OpcodeSpec, ALL_OPCODES, KEYPAD_MNEMONICS, OPCODE_LUT,
};

pub const TRACE_CAPACITY: usize = 160;
pub const RECENT_WRITE_CAPACITY: usize = 24;
pub const RECENT_WRITE_STEPS: u64 = 12;
pub const MAX_STACK_FRAMES: usize = 32_768;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub s: bool,
    pub z: bool,
    pub ac: bool,
    pub p: bool,
    pub cy: bool,
}

impl Flags {
    #[inline]
    pub const fn to_psw_byte(&self) -> u8 {
        0x02 | ((self.s as u8) << 7)
            | ((self.z as u8) << 6)
            | ((self.ac as u8) << 4)
            | ((self.p as u8) << 2)
            | (self.cy as u8)
    }

    #[inline]
    pub const fn from_psw_byte(b: u8) -> Self {
        Self {
            s: (b & 0x80) != 0,
            z: (b & 0x40) != 0,
            ac: (b & 0x10) != 0,
            p: (b & 0x04) != 0,
            cy: (b & 0x01) != 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registers {
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
    /// Interrupt mask & serial latch (bits 0..2: M5.5/M6.5/M7.5, bit 6: SOE, bit 7: SOD).
    pub int_reg: u8,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            a: 0,
            b: 0,
            c: 0,
            d: 0,
            e: 0,
            h: 0,
            l: 0,
            sp: 0xFFFF,
            pc: 0x0000,
            int_reg: 0,
        }
    }
}

impl Registers {
    #[inline]
    pub const fn bc(&self) -> u16 {
        ((self.b as u16) << 8) | (self.c as u16)
    }

    #[inline]
    pub fn set_bc(&mut self, val: u16) {
        self.b = (val >> 8) as u8;
        self.c = val as u8;
    }

    #[inline]
    pub const fn de(&self) -> u16 {
        ((self.d as u16) << 8) | (self.e as u16)
    }

    #[inline]
    pub fn set_de(&mut self, val: u16) {
        self.d = (val >> 8) as u8;
        self.e = val as u8;
    }

    #[inline]
    pub const fn hl(&self) -> u16 {
        ((self.h as u16) << 8) | (self.l as u16)
    }

    #[inline]
    pub fn set_hl(&mut self, val: u16) {
        self.h = (val >> 8) as u8;
        self.l = val as u8;
    }

    #[inline]
    pub const fn psw(&self, flags: &Flags) -> u16 {
        ((self.a as u16) << 8) | (flags.to_psw_byte() as u16)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BusWrite {
    pub address: u16,
    pub before: u8,
    pub after: u8,
    pub is_port: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceEntry {
    pub seq: u64,
    pub address: u16,
    pub opcode: u8,
    pub length: u8,
    pub operand: u16,
    pub before_reg: Registers,
    pub before_flags: Flags,
    pub before_ie: bool,
    pub after_reg: Registers,
    pub after_flags: Flags,
    pub after_ie: bool,
    pub next_pc: u16,
    pub writes: [BusWrite; 4],
    pub write_count: u8,
}

impl Default for TraceEntry {
    fn default() -> Self {
        Self {
            seq: 0,
            address: 0,
            opcode: 0,
            length: 1,
            operand: 0,
            before_reg: Registers::default(),
            before_flags: Flags::default(),
            before_ie: false,
            after_reg: Registers::default(),
            after_flags: Flags::default(),
            after_ie: false,
            next_pc: 0,
            writes: [BusWrite::default(); 4],
            write_count: 0,
        }
    }
}

impl TraceEntry {
    pub fn writes_slice(&self) -> &[BusWrite] {
        &self.writes[..(self.write_count as usize)]
    }

    pub fn format_mnemonic(&self) -> String {
        let b1 = (self.operand & 0xFF) as u8;
        let b2 = (self.operand >> 8) as u8;
        format_disassembly(self.opcode, b1, b2).0
    }

    pub fn format_changes(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(6);
        let r0 = &self.before_reg;
        let r1 = &self.after_reg;
        if r0.a != r1.a {
            parts.push(format!("A {:02X} \u{2192} {:02X}", r0.a, r1.a));
        }
        if r0.b != r1.b {
            parts.push(format!("B {:02X} \u{2192} {:02X}", r0.b, r1.b));
        }
        if r0.c != r1.c {
            parts.push(format!("C {:02X} \u{2192} {:02X}", r0.c, r1.c));
        }
        if r0.d != r1.d {
            parts.push(format!("D {:02X} \u{2192} {:02X}", r0.d, r1.d));
        }
        if r0.e != r1.e {
            parts.push(format!("E {:02X} \u{2192} {:02X}", r0.e, r1.e));
        }
        if r0.h != r1.h {
            parts.push(format!("H {:02X} \u{2192} {:02X}", r0.h, r1.h));
        }
        if r0.l != r1.l {
            parts.push(format!("L {:02X} \u{2192} {:02X}", r0.l, r1.l));
        }
        if r0.sp != r1.sp {
            parts.push(format!("SP {:04X} \u{2192} {:04X}", r0.sp, r1.sp));
        }
        let psw0 = r0.psw(&self.before_flags);
        let psw1 = r1.psw(&self.after_flags);
        if psw0 != psw1 {
            parts.push(format!("PSW {:04X} \u{2192} {:04X}", psw0, psw1));
        }
        if r0.int_reg != r1.int_reg {
            parts.push(format!("INT {:02X} \u{2192} {:02X}", r0.int_reg, r1.int_reg));
        }
        let f0 = &self.before_flags;
        let f1 = &self.after_flags;
        for (name, b, a) in [
            ("S", f0.s, f1.s),
            ("Z", f0.z, f1.z),
            ("AC", f0.ac, f1.ac),
            ("P", f0.p, f1.p),
            ("CY", f0.cy, f1.cy),
            ("IE", self.before_ie, self.after_ie),
        ] {
            if b != a {
                parts.push(format!("{} {} \u{2192} {}", name, u8::from(b), u8::from(a)));
            }
        }
        let sequential_pc = self.address.wrapping_add(self.length as u16);
        if self.next_pc != sequential_pc {
            parts.push(format!("PC {:04X} \u{2192} {:04X}", self.address, self.next_pc));
        }
        for w in self.writes_slice() {
            if w.is_port {
                parts.push(format!("Port {:02X}h {:02X} \u{2192} {:02X}", w.address as u8, w.before, w.after));
            } else {
                parts.push(format!("Memory {:04X}h {:02X} \u{2192} {:02X}", w.address, w.before, w.after));
            }
        }
        if parts.is_empty() {
            "No register, flag, or bus changes".to_string()
        } else {
            parts.join("  \u{00b7}  ")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackFrameKind {
    CallReturn { target_addr: u16 },
    PushBC,
    PushDE,
    PushHL,
    PushPSW,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackFrame {
    pub sp: u16,
    pub kind: StackFrameKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceMode {
    Run,
    RunToAddress(u16),
    StepIn,
    StepOver { start_sp: u16, stepped_call: bool },
    StepOut { call_depth: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SliceResult {
    More,
    Halted,
    PausedBreakpoint(u16),
    PausedStep(u16),
    PausedCursor(u16),
    PausedWatchpoint {
        pc: u16,
        instr_addr: u16,
        mem_addr: u16,
        before: u8,
        after: u8,
    },
    UnmappedInstruction(u16),
    InvalidOpcode { pc: u16, opcode: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchpointState {
    None,
    Enabled,
    Disabled,
}

pub struct Cpu8085 {
    pub reg: Registers,
    pub flags: Flags,
    pub ie: bool,
    pub halted: bool,
    pub cycles: u64,
    pub ram: Box<[u8; 65_536]>,
    pub io: [u8; 256],

    // 8 KB memory watchpoint bitset (65,536 bits) for O(1) enabled watchpoint checks
    watchpoints: Box<[u64; 1024]>,
    active_watchpoint_count: usize,
    disabled_watchpoints: Vec<u16>,

    // 160-step ring buffer + 24-slot recent memory write tracker (zero per-step heap alloc!)
    trace: Box<[TraceEntry; TRACE_CAPACITY]>,
    latest_seq: u64,
    recent_writes: [(u64, u16); RECENT_WRITE_CAPACITY],
    recent_write_cursor: usize,

    // Dynamic stack frame tracker (starts tiny, grows only on PUSH/CALL)
    pub stack_frames: Vec<StackFrame>,
    pub stack_warning: Option<String>,
}

impl Default for Cpu8085 {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu8085 {
    pub fn new() -> Self {
        Self {
            reg: Registers::default(),
            flags: Flags::default(),
            ie: false,
            halted: false,
            cycles: 0,
            ram: vec![0u8; 65_536]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            io: [0u8; 256],
            watchpoints: vec![0u64; 1024]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            active_watchpoint_count: 0,
            disabled_watchpoints: Vec::new(),
            trace: vec![TraceEntry::default(); TRACE_CAPACITY]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!()),
            latest_seq: 0,
            recent_writes: [(0, 0); RECENT_WRITE_CAPACITY],
            recent_write_cursor: 0,
            stack_frames: Vec::with_capacity(32),
            stack_warning: None,
        }
    }

    pub fn reset_registers(&mut self) {
        self.reg = Registers::default();
        self.ie = false;
        self.halted = false;
        self.cycles = 0;
    }

    pub fn reset_flags(&mut self) {
        self.flags = Flags::default();
    }

    pub fn reset_io(&mut self) {
        self.io.fill(0);
    }

    pub fn reset_memory(&mut self) {
        self.ram.fill(0);
        self.recent_writes.fill((0, 0));
    }

    pub fn reset_all(&mut self) {
        self.reset_registers();
        self.reset_flags();
        self.reset_io();
        self.reset_memory();
        self.clear_trace();
        self.stack_frames.clear();
        self.stack_warning = None;
    }

    pub fn clear_trace(&mut self) {
        self.latest_seq = 0;
        self.recent_writes.fill((0, 0));
        self.recent_write_cursor = 0;
        self.stack_warning = None;
    }

    pub fn clear_stack_frames(&mut self) {
        self.stack_frames.clear();
        self.stack_warning = None;
    }

    #[inline]
    pub fn latest_sequence(&self) -> u64 {
        self.latest_seq
    }

    #[inline]
    pub fn last_trace(&self) -> Option<&TraceEntry> {
        self.trace_by_seq(self.latest_seq)
    }

    #[inline]
    pub fn trace_by_seq(&self, seq: u64) -> Option<&TraceEntry> {
        if seq == 0
            || seq > self.latest_seq
            || self.latest_seq - seq >= TRACE_CAPACITY as u64
        {
            return None;
        }
        let idx = ((seq - 1) as usize) % TRACE_CAPACITY;
        Some(&self.trace[idx])
    }

    pub fn iter_traces(&self) -> impl Iterator<Item = &TraceEntry> {
        let first = if self.latest_seq > TRACE_CAPACITY as u64 {
            self.latest_seq - (TRACE_CAPACITY as u64) + 1
        } else {
            1
        };
        (first..=self.latest_seq).filter_map(|s| self.trace_by_seq(s))
    }

    #[inline]
    pub fn is_recently_written(&self, addr: u16) -> bool {
        if self.latest_seq == 0 {
            return false;
        }
        for &(seq, a) in &self.recent_writes {
            if seq > 0 && a == addr && self.latest_seq.saturating_sub(seq) < RECENT_WRITE_STEPS {
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn has_watchpoint(&self, addr: u16) -> bool {
        if self.active_watchpoint_count == 0 {
            return false;
        }
        let word = (addr as usize) >> 6;
        let bit = (addr as usize) & 63;
        (self.watchpoints[word] & (1u64 << bit)) != 0
    }

    pub fn watchpoint_state(&self, addr: u16) -> WatchpointState {
        if self.has_watchpoint(addr) {
            WatchpointState::Enabled
        } else if self.disabled_watchpoints.contains(&addr) {
            WatchpointState::Disabled
        } else {
            WatchpointState::None
        }
    }

    pub fn set_watchpoint_state(&mut self, addr: u16, state: WatchpointState) {
        let word = (addr as usize) >> 6;
        let bit = (addr as usize) & 63;
        let mask = 1u64 << bit;
        let was_set = (self.watchpoints[word] & mask) != 0;
        match state {
            WatchpointState::Enabled => {
                self.disabled_watchpoints.retain(|&a| a != addr);
                if !was_set {
                    self.watchpoints[word] |= mask;
                    self.active_watchpoint_count += 1;
                }
            }
            WatchpointState::Disabled => {
                if was_set {
                    self.watchpoints[word] &= !mask;
                    self.active_watchpoint_count = self.active_watchpoint_count.saturating_sub(1);
                }
                if !self.disabled_watchpoints.contains(&addr) {
                    self.disabled_watchpoints.push(addr);
                    self.disabled_watchpoints.sort_unstable();
                }
            }
            WatchpointState::None => {
                if was_set {
                    self.watchpoints[word] &= !mask;
                    self.active_watchpoint_count = self.active_watchpoint_count.saturating_sub(1);
                }
                self.disabled_watchpoints.retain(|&a| a != addr);
            }
        }
    }

    pub fn set_watchpoint(&mut self, addr: u16, enabled: bool) {
        self.set_watchpoint_state(
            addr,
            if enabled {
                WatchpointState::Enabled
            } else {
                WatchpointState::None
            },
        );
    }

    pub fn toggle_watchpoint(&mut self, addr: u16) -> bool {
        let next = !self.has_watchpoint(addr);
        self.set_watchpoint(addr, next);
        next
    }

    pub fn clear_watchpoints(&mut self) {
        if self.active_watchpoint_count > 0 {
            self.watchpoints.fill(0);
            self.active_watchpoint_count = 0;
        }
        self.disabled_watchpoints.clear();
    }

    pub fn list_watchpoints(&self) -> Vec<u16> {
        if self.active_watchpoint_count == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.active_watchpoint_count);
        for (w_idx, &word) in self.watchpoints.iter().enumerate() {
            if word == 0 {
                continue;
            }
            let mut bits = word;
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                out.push(((w_idx << 6) | tz) as u16);
                bits &= bits - 1;
            }
        }
        out
    }

    pub fn list_watchpoint_states(&self) -> Vec<(u16, WatchpointState)> {
        let mut all: Vec<(u16, WatchpointState)> = self
            .list_watchpoints()
            .into_iter()
            .map(|a| (a, WatchpointState::Enabled))
            .collect();
        for &a in &self.disabled_watchpoints {
            all.push((a, WatchpointState::Disabled));
        }
        all.sort_unstable_by_key(|&(a, _)| a);
        all
    }

    /// Direct memory write from editor/assembler/user UI (does not emit CPU execution trace).
    #[inline]
    pub fn poke_mem(&mut self, addr: u16, val: u8) {
        self.ram[addr as usize] = val;
    }

    #[inline]
    pub fn peek_mem(&self, addr: u16) -> u8 {
        self.ram[addr as usize]
    }

    #[inline]
    pub fn peek_mem16(&self, addr: u16) -> u16 {
        let lo = self.ram[addr as usize];
        let hi = self.ram[addr.wrapping_add(1) as usize];
        u16::from_le_bytes([lo, hi])
    }

    pub fn load_block(&mut self, start_addr: u16, bytes: &[u8]) {
        for (offset, &b) in bytes.iter().enumerate() {
            let addr = start_addr.wrapping_add(offset as u16);
            self.ram[addr as usize] = b;
        }
    }

    #[inline]
    fn set_szp(&mut self, val: u8) {
        self.flags.z = val == 0;
        self.flags.s = (val & 0x80) != 0;
        self.flags.p = (val.count_ones() & 1) == 0;
    }

    #[inline]
    fn read_reg8(&self, code_bits: u8) -> u8 {
        match code_bits & 0x07 {
            0 => self.reg.b,
            1 => self.reg.c,
            2 => self.reg.d,
            3 => self.reg.e,
            4 => self.reg.h,
            5 => self.reg.l,
            6 => self.ram[self.reg.hl() as usize],
            _ => self.reg.a,
        }
    }

    #[inline]
    fn write_reg8(&mut self, code_bits: u8, val: u8, writes: &mut [BusWrite; 4], wc: &mut u8) {
        match code_bits & 0x07 {
            0 => self.reg.b = val,
            1 => self.reg.c = val,
            2 => self.reg.d = val,
            3 => self.reg.e = val,
            4 => self.reg.h = val,
            5 => self.reg.l = val,
            6 => self.bus_write_mem(self.reg.hl(), val, writes, wc),
            _ => self.reg.a = val,
        }
    }

    #[inline]
    fn bus_write_mem(&mut self, addr: u16, val: u8, writes: &mut [BusWrite; 4], wc: &mut u8) {
        let before = self.ram[addr as usize];
        self.ram[addr as usize] = val;
        if (*wc as usize) < writes.len() {
            writes[*wc as usize] = BusWrite {
                address: addr,
                before,
                after: val,
                is_port: false,
            };
            *wc += 1;
        }
    }

    #[inline]
    fn bus_write_port(&mut self, port: u8, val: u8, writes: &mut [BusWrite; 4], wc: &mut u8) {
        let before = self.io[port as usize];
        self.io[port as usize] = val;
        if (*wc as usize) < writes.len() {
            writes[*wc as usize] = BusWrite {
                address: port as u16,
                before,
                after: val,
                is_port: true,
            };
            *wc += 1;
        }
    }

    #[inline]
    fn push16(
        &mut self,
        val: u16,
        kind: StackFrameKind,
        writes: &mut [BusWrite; 4],
        wc: &mut u8,
    ) {
        let hi = (val >> 8) as u8;
        let lo = val as u8;
        self.reg.sp = self.reg.sp.wrapping_sub(1);
        self.bus_write_mem(self.reg.sp, hi, writes, wc);
        self.reg.sp = self.reg.sp.wrapping_sub(1);
        self.bus_write_mem(self.reg.sp, lo, writes, wc);

        if self.stack_frames.len() < MAX_STACK_FRAMES {
            self.stack_frames.push(StackFrame {
                sp: self.reg.sp,
                kind,
            });
        } else if self.stack_warning.is_none() {
            self.stack_warning = Some("Stack depth limit exceeded.".to_string());
        }
    }

    #[inline]
    fn pop16(&mut self) -> u16 {
        let lo = self.ram[self.reg.sp as usize];
        self.reg.sp = self.reg.sp.wrapping_add(1);
        let hi = self.ram[self.reg.sp as usize];
        self.reg.sp = self.reg.sp.wrapping_add(1);

        if self.stack_frames.pop().is_none() && self.stack_warning.is_none() {
            self.stack_warning = Some(
                "Number of executed POP/RET exceeded PUSH/CALL; check stack balance.".to_string(),
            );
        }
        u16::from_le_bytes([lo, hi])
    }

    #[inline]
    fn alu_add(&mut self, rhs: u8, carry_in: bool) {
        let c = u16::from(carry_in);
        let a = self.reg.a as u16;
        let b = rhs as u16;
        let sum = a + b + c;
        self.flags.cy = sum > 0xFF;
        self.flags.ac = ((self.reg.a & 0x0F) + (rhs & 0x0F) + (c as u8)) > 0x0F;
        let res = sum as u8;
        self.set_szp(res);
        self.reg.a = res;
    }

    #[inline]
    fn alu_sub(&mut self, rhs: u8, borrow_in: bool, store_result: bool) {
        let c = u16::from(borrow_in);
        let a = self.reg.a as u16;
        let b = (rhs as u16) + c;
        self.flags.cy = a < b;
        self.flags.ac = (self.reg.a & 0x0F) < ((rhs & 0x0F).wrapping_add(c as u8));
        let res = (a.wrapping_sub(b)) as u8;
        self.set_szp(res);
        if store_result {
            self.reg.a = res;
        }
    }

    #[inline]
    fn check_condition(&self, cond_code: u8) -> bool {
        match cond_code & 0x07 {
            0 => !self.flags.z,  // NZ
            1 => self.flags.z,   // Z
            2 => !self.flags.cy, // NC
            3 => self.flags.cy,  // C
            4 => !self.flags.p,  // PO
            5 => self.flags.p,   // PE
            6 => !self.flags.s,  // P
            _ => self.flags.s,   // M
        }
    }

    /// Execute a single instruction at `self.reg.pc`, recording into the bounded trace ring buffer.
    /// Returns `Ok(is_halt)` or `Err(invalid_opcode)` (leaving `PC` unchanged on invalid opcode).
    pub fn step_one(&mut self) -> Result<bool, u8> {
        let addr = self.reg.pc;
        let op = self.ram[addr as usize];
        let Some(spec) = opcode_spec(op) else {
            return Err(op);
        };

        let len = spec.byte_len();
        let b1 = self.ram[addr.wrapping_add(1) as usize];
        let b2 = self.ram[addr.wrapping_add(2) as usize];
        let operand = match len {
            3 => u16::from_le_bytes([b1, b2]),
            2 => b1 as u16,
            _ => 0,
        };

        let before_reg = self.reg;
        let before_flags = self.flags;
        let before_ie = self.ie;

        self.reg.pc = addr.wrapping_add(len as u16);
        let mut writes = [BusWrite::default(); 4];
        let mut wc: u8 = 0;
        let mut t_states = spec.cycles as u64;
        let mut is_halt = false;

        match op {
            0x00 => {} // NOP
            0x76 => {
                self.halted = true;
                is_halt = true;
            }
            0xF3 => self.ie = false, // DI
            0xFB => self.ie = true,  // EI
            0x20 => {
                // RIM: bits 0..2 masks, bit 3 IE, bits 4..6 pending (0), bit 7 SID (0)
                let masks = self.reg.int_reg & 0x07;
                self.reg.a = masks | ((self.ie as u8) << 3);
            }
            0x30 => {
                // SIM: bit 3 MSE sets masks 0..2; bit 6 SOE latches bit 7 SOD
                let a = self.reg.a;
                let mut ir = self.reg.int_reg;
                if (a & 0x08) != 0 {
                    ir = (ir & !0x07) | (a & 0x07);
                }
                if (a & 0x40) != 0 {
                    ir = (ir & !0xC0) | (a & 0xC0);
                }
                self.reg.int_reg = ir;
            }

            // LXI rp, d16
            0x01 => self.reg.set_bc(operand),
            0x11 => self.reg.set_de(operand),
            0x21 => self.reg.set_hl(operand),
            0x31 => self.reg.sp = operand,

            // STAX / LDAX
            0x02 => self.bus_write_mem(self.reg.bc(), self.reg.a, &mut writes, &mut wc),
            0x12 => self.bus_write_mem(self.reg.de(), self.reg.a, &mut writes, &mut wc),
            0x0A => self.reg.a = self.ram[self.reg.bc() as usize],
            0x1A => self.reg.a = self.ram[self.reg.de() as usize],

            // SHLD / LHLD / STA / LDA
            0x22 => {
                let l = self.reg.l;
                let h = self.reg.h;
                self.bus_write_mem(operand, l, &mut writes, &mut wc);
                self.bus_write_mem(operand.wrapping_add(1), h, &mut writes, &mut wc);
            }
            0x2A => {
                self.reg.l = self.ram[operand as usize];
                self.reg.h = self.ram[operand.wrapping_add(1) as usize];
            }
            0x32 => self.bus_write_mem(operand, self.reg.a, &mut writes, &mut wc),
            0x3A => self.reg.a = self.ram[operand as usize],

            // XCHG / XTHL / SPHL / PCHL
            0xEB => {
                let de = self.reg.de();
                let hl = self.reg.hl();
                self.reg.set_de(hl);
                self.reg.set_hl(de);
            }
            0xE3 => {
                let sp = self.reg.sp;
                let mem_l = self.ram[sp as usize];
                let mem_h = self.ram[sp.wrapping_add(1) as usize];
                let reg_l = self.reg.l;
                let reg_h = self.reg.h;
                self.bus_write_mem(sp, reg_l, &mut writes, &mut wc);
                self.bus_write_mem(sp.wrapping_add(1), reg_h, &mut writes, &mut wc);
                self.reg.l = mem_l;
                self.reg.h = mem_h;
            }
            0xF9 => self.reg.sp = self.reg.hl(),
            0xE9 => self.reg.pc = self.reg.hl(),

            // INX / DCX
            0x03 => self.reg.set_bc(self.reg.bc().wrapping_add(1)),
            0x13 => self.reg.set_de(self.reg.de().wrapping_add(1)),
            0x23 => self.reg.set_hl(self.reg.hl().wrapping_add(1)),
            0x33 => self.reg.sp = self.reg.sp.wrapping_add(1),
            0x0B => self.reg.set_bc(self.reg.bc().wrapping_sub(1)),
            0x1B => self.reg.set_de(self.reg.de().wrapping_sub(1)),
            0x2B => self.reg.set_hl(self.reg.hl().wrapping_sub(1)),
            0x3B => self.reg.sp = self.reg.sp.wrapping_sub(1),

            // DAD
            0x09 | 0x19 | 0x29 | 0x39 => {
                let rhs = match (op >> 4) & 0x03 {
                    0 => self.reg.bc(),
                    1 => self.reg.de(),
                    2 => self.reg.hl(),
                    _ => self.reg.sp,
                };
                let sum = (self.reg.hl() as u32) + (rhs as u32);
                self.flags.cy = sum > 0xFFFF;
                self.reg.set_hl(sum as u16);
            }

            // INR r
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let reg_idx = (op >> 3) & 0x07;
                let old = self.read_reg8(reg_idx);
                let res = old.wrapping_add(1);
                self.flags.ac = (old & 0x0F) == 0x0F;
                self.set_szp(res);
                self.write_reg8(reg_idx, res, &mut writes, &mut wc);
            }

            // DCR r
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let reg_idx = (op >> 3) & 0x07;
                let old = self.read_reg8(reg_idx);
                let res = old.wrapping_sub(1);
                self.flags.ac = (old & 0x0F) == 0x00;
                self.set_szp(res);
                self.write_reg8(reg_idx, res, &mut writes, &mut wc);
            }

            // MVI r, d8
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let reg_idx = (op >> 3) & 0x07;
                self.write_reg8(reg_idx, b1, &mut writes, &mut wc);
            }

            // Rotates & Accumulator specials
            0x07 => {
                // RLC
                let msb = (self.reg.a & 0x80) != 0;
                self.flags.cy = msb;
                self.reg.a = (self.reg.a << 1) | (msb as u8);
            }
            0x0F => {
                // RRC
                let lsb = (self.reg.a & 0x01) != 0;
                self.flags.cy = lsb;
                self.reg.a = (self.reg.a >> 1) | ((lsb as u8) << 7);
            }
            0x17 => {
                // RAL
                let old_cy = self.flags.cy;
                self.flags.cy = (self.reg.a & 0x80) != 0;
                self.reg.a = (self.reg.a << 1) | (old_cy as u8);
            }
            0x1F => {
                // RAR
                let old_cy = self.flags.cy;
                self.flags.cy = (self.reg.a & 0x01) != 0;
                self.reg.a = (self.reg.a >> 1) | ((old_cy as u8) << 7);
            }
            0x27 => {
                // DAA
                let mut corr: u8 = 0;
                let mut cy = self.flags.cy;
                if (self.reg.a & 0x0F) > 9 || self.flags.ac {
                    corr |= 0x06;
                }
                if self.reg.a > 0x99
                    || self.flags.cy
                    || (self.reg.a > 0x8F && (self.reg.a & 0x0F) > 9)
                {
                    corr |= 0x60;
                    cy = true;
                }
                let ac = ((self.reg.a & 0x0F) + (corr & 0x0F)) > 0x0F;
                let res = self.reg.a.wrapping_add(corr);
                self.reg.a = res;
                self.flags.cy = cy;
                self.flags.ac = ac;
                self.set_szp(res);
            }
            0x2F => self.reg.a = !self.reg.a,          // CMA
            0x37 => self.flags.cy = true,               // STC
            0x3F => self.flags.cy = !self.flags.cy,     // CMC

            // MOV dst, src (0x40..=0x7F except 0x76 HLT handled above)
            0x40..=0x7F => {
                let dst = (op >> 3) & 0x07;
                let src = op & 0x07;
                let val = self.read_reg8(src);
                self.write_reg8(dst, val, &mut writes, &mut wc);
            }

            // ADD / ADC
            0x80..=0x87 => {
                let rhs = self.read_reg8(op);
                self.alu_add(rhs, false);
            }
            0x88..=0x8F => {
                let rhs = self.read_reg8(op);
                self.alu_add(rhs, self.flags.cy);
            }

            // SUB / SBB
            0x90..=0x97 => {
                let rhs = self.read_reg8(op);
                self.alu_sub(rhs, false, true);
            }
            0x98..=0x9F => {
                let rhs = self.read_reg8(op);
                self.alu_sub(rhs, self.flags.cy, true);
            }

            // ANA
            0xA0..=0xA7 => {
                let rhs = self.read_reg8(op);
                let ac = ((self.reg.a | rhs) & 0x08) != 0;
                let res = self.reg.a & rhs;
                self.flags.cy = false;
                self.flags.ac = ac;
                self.set_szp(res);
                self.reg.a = res;
            }
            // XRA
            0xA8..=0xAF => {
                let rhs = self.read_reg8(op);
                let res = self.reg.a ^ rhs;
                self.flags.cy = false;
                self.flags.ac = false;
                self.set_szp(res);
                self.reg.a = res;
            }
            // ORA
            0xB0..=0xB7 => {
                let rhs = self.read_reg8(op);
                let res = self.reg.a | rhs;
                self.flags.cy = false;
                self.flags.ac = false;
                self.set_szp(res);
                self.reg.a = res;
            }
            // CMP
            0xB8..=0xBF => {
                let rhs = self.read_reg8(op);
                self.alu_sub(rhs, false, false);
            }

            // Immediate ALU
            0xC6 => self.alu_add(b1, false),
            0xCE => self.alu_add(b1, self.flags.cy),
            0xD6 => self.alu_sub(b1, false, true),
            0xDE => self.alu_sub(b1, self.flags.cy, true),
            0xE6 => {
                let ac = ((self.reg.a | b1) & 0x08) != 0;
                let res = self.reg.a & b1;
                self.flags.cy = false;
                self.flags.ac = ac;
                self.set_szp(res);
                self.reg.a = res;
            }
            0xEE => {
                let res = self.reg.a ^ b1;
                self.flags.cy = false;
                self.flags.ac = false;
                self.set_szp(res);
                self.reg.a = res;
            }
            0xF6 => {
                let res = self.reg.a | b1;
                self.flags.cy = false;
                self.flags.ac = false;
                self.set_szp(res);
                self.reg.a = res;
            }
            0xFE => self.alu_sub(b1, false, false),

            // Jumps
            0xC3 => self.reg.pc = operand,
            0xC2 | 0xCA | 0xD2 | 0xDA | 0xE2 | 0xEA | 0xF2 | 0xFA => {
                if self.check_condition((op >> 3) & 0x07) {
                    self.reg.pc = operand;
                } else {
                    t_states = 7;
                }
            }

            // Calls
            0xCD => {
                let ret_pc = self.reg.pc;
                self.push16(
                    ret_pc,
                    StackFrameKind::CallReturn {
                        target_addr: operand,
                    },
                    &mut writes,
                    &mut wc,
                );
                self.reg.pc = operand;
            }
            0xC4 | 0xCC | 0xD4 | 0xDC | 0xE4 | 0xEC | 0xF4 | 0xFC => {
                if self.check_condition((op >> 3) & 0x07) {
                    let ret_pc = self.reg.pc;
                    self.push16(
                        ret_pc,
                        StackFrameKind::CallReturn {
                            target_addr: operand,
                        },
                        &mut writes,
                        &mut wc,
                    );
                    self.reg.pc = operand;
                } else {
                    t_states = 9;
                }
            }

            // Returns
            0xC9 => {
                self.reg.pc = self.pop16();
            }
            0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8 => {
                if self.check_condition((op >> 3) & 0x07) {
                    self.reg.pc = self.pop16();
                } else {
                    t_states = 6;
                }
            }

            // PUSH / POP
            0xC5 => self.push16(self.reg.bc(), StackFrameKind::PushBC, &mut writes, &mut wc),
            0xD5 => self.push16(self.reg.de(), StackFrameKind::PushDE, &mut writes, &mut wc),
            0xE5 => self.push16(self.reg.hl(), StackFrameKind::PushHL, &mut writes, &mut wc),
            0xF5 => {
                let psw = self.reg.psw(&self.flags);
                self.push16(psw, StackFrameKind::PushPSW, &mut writes, &mut wc);
            }
            0xC1 => {
                let v = self.pop16();
                self.reg.set_bc(v);
            }
            0xD1 => {
                let v = self.pop16();
                self.reg.set_de(v);
            }
            0xE1 => {
                let v = self.pop16();
                self.reg.set_hl(v);
            }
            0xF1 => {
                let v = self.pop16();
                self.reg.a = (v >> 8) as u8;
                self.flags = Flags::from_psw_byte(v as u8);
            }

            // I/O
            0xDB => self.reg.a = self.io[b1 as usize],
            0xD3 => self.bus_write_port(b1, self.reg.a, &mut writes, &mut wc),

            // RST 0..7
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                let vec_addr = (((op >> 3) & 0x07) as u16) * 8;
                let ret_pc = self.reg.pc;
                self.push16(
                    ret_pc,
                    StackFrameKind::CallReturn {
                        target_addr: vec_addr,
                    },
                    &mut writes,
                    &mut wc,
                );
                self.reg.pc = vec_addr;
            }

            _ => {
                self.reg.pc = addr;
                return Err(op);
            }
        }

        self.cycles = self.cycles.wrapping_add(t_states);
        self.latest_seq += 1;
        let seq = self.latest_seq;

        for w in &writes[..(wc as usize)] {
            if !w.is_port {
                self.recent_writes[self.recent_write_cursor] = (seq, w.address);
                self.recent_write_cursor = (self.recent_write_cursor + 1) % RECENT_WRITE_CAPACITY;
            }
        }

        let slot = ((seq - 1) as usize) % TRACE_CAPACITY;
        self.trace[slot] = TraceEntry {
            seq,
            address: addr,
            opcode: op,
            length: len,
            operand,
            before_reg,
            before_flags,
            before_ie,
            after_reg: self.reg,
            after_flags: self.flags,
            after_ie: self.ie,
            next_pc: self.reg.pc,
            writes,
            write_count: wc,
        };

        Ok(is_halt)
    }

    /// Execute up to `max_instructions` under debugger control (`mode`, `is_mapped`, `is_breakpoint`).
    /// `first_step` indicates the very first instruction of a resume/step (bypasses breakpoint at current PC).
    pub fn execute_slice<FMap, FBp>(
        &mut self,
        max_instructions: usize,
        mode: &mut TraceMode,
        first_step: &mut bool,
        is_mapped: FMap,
        is_breakpoint: FBp,
    ) -> SliceResult
    where
        FMap: Fn(u16) -> bool,
        FBp: Fn(u16) -> bool,
    {
        self.halted = false;

        for _ in 0..max_instructions {
            let pc = self.reg.pc;

            if !*first_step {
                if let TraceMode::RunToAddress(target) = *mode {
                    if pc == target {
                        return SliceResult::PausedCursor(pc);
                    }
                }
                if !is_mapped(pc) {
                    return SliceResult::UnmappedInstruction(pc);
                }
                if is_breakpoint(pc) {
                    return SliceResult::PausedBreakpoint(pc);
                }
                match *mode {
                    TraceMode::StepIn => return SliceResult::PausedStep(pc),
                    TraceMode::StepOver {
                        start_sp,
                        stepped_call,
                    } => {
                        if !stepped_call || self.reg.sp == start_sp {
                            return SliceResult::PausedStep(pc);
                        }
                    }
                    TraceMode::StepOut { call_depth } => {
                        if call_depth < 0 {
                            return SliceResult::PausedStep(pc);
                        }
                    }
                    TraceMode::Run | TraceMode::RunToAddress(_) => {}
                }
            } else if !is_mapped(pc) {
                return SliceResult::UnmappedInstruction(pc);
            }

            let was_first = *first_step;
            *first_step = false;

            let old_sp = self.reg.sp;
            let op = self.ram[pc as usize];

            match self.step_one() {
                Err(bad_op) => {
                    return SliceResult::InvalidOpcode {
                        pc,
                        opcode: bad_op,
                    };
                }
                Ok(halted) => {
                    let new_sp = self.reg.sp;
                    let spec = opcode_spec(op);
                    let call_taken = spec.is_some_and(|s| s.is_call())
                        && new_sp == old_sp.wrapping_sub(2);
                    let ret_taken = spec.is_some_and(|s| s.is_ret())
                        && new_sp == old_sp.wrapping_add(2);

                    match mode {
                        TraceMode::StepOver { stepped_call, .. } if was_first => {
                            *stepped_call = call_taken;
                        }
                        TraceMode::StepOut { call_depth } => {
                            *call_depth += i32::from(call_taken) - i32::from(ret_taken);
                        }
                        _ => {}
                    }

                    // O(1) fast-path skip when zero watchpoints are active
                    if self.active_watchpoint_count != 0 {
                        if let Some(last) = self.last_trace() {
                            let instr_addr = last.address;
                            let mut hit_info = None;
                            for w in last.writes_slice() {
                                if !w.is_port && self.has_watchpoint(w.address) {
                                    hit_info = Some((w.address, w.before, w.after));
                                    break;
                                }
                            }
                            if let Some((mem_addr, before, after)) = hit_info {
                                return SliceResult::PausedWatchpoint {
                                    pc: self.reg.pc,
                                    instr_addr,
                                    mem_addr,
                                    before,
                                    after,
                                };
                            }
                        }
                    }

                    if halted {
                        return SliceResult::Halted;
                    }
                }
            }
        }

        SliceResult::More
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_all_246_documented_8085_opcodes_and_10_undocumented() {
        assert_eq!(ALL_OPCODES.len(), 246);
        let documented_count = OPCODE_LUT.iter().filter(|x| x.is_some()).count();
        assert_eq!(documented_count, 246);

        // Exactly 10 undocumented opcodes on Intel 8085:
        // 0x08, 0x10, 0x18, 0x28, 0x38, 0xCB, 0xD9, 0xDD, 0xED, 0xFD
        let undoc = [0x08u8, 0x10, 0x18, 0x28, 0x38, 0xCB, 0xD9, 0xDD, 0xED, 0xFD];
        for &u in &undoc {
            assert!(opcode_spec(u).is_none(), "Opcode {:02X}h should be undocumented", u);
        }

        // Execute every documented opcode (except HLT) in isolation to confirm 0 panics and Ok(false)
        for spec in &ALL_OPCODES {
            let mut cpu = Cpu8085::new();
            cpu.reg.pc = 0x1000;
            cpu.reg.sp = 0x8000;
            cpu.reg.set_hl(0x2000);
            cpu.reg.set_bc(0x2010);
            cpu.reg.set_de(0x2020);
            cpu.ram[0x1000] = spec.code;
            cpu.ram[0x1001] = 0x34;
            cpu.ram[0x1002] = 0x12;
            let res = cpu.step_one();
            if spec.code == 0x76 {
                assert_eq!(res, Ok(true));
                assert!(cpu.halted);
            } else {
                assert_eq!(res, Ok(false), "Failed executing {} ({:02X}h)", spec.mnemonic, spec.code);
            }
        }

        // Every undocumented opcode returns Err(code) cleanly without panicking or moving PC
        for &u in &undoc {
            let mut cpu = Cpu8085::new();
            cpu.reg.pc = 0x2500;
            cpu.ram[0x2500] = u;
            assert_eq!(cpu.step_one(), Err(u));
            assert_eq!(cpu.reg.pc, 0x2500);
        }
    }

    #[test]
    fn verify_alu_flags_daa_dad_inr_dcr_psw() {
        let mut cpu = Cpu8085::new();
        assert_eq!(cpu.reg.sp, 0xFFFF);
        assert_eq!(cpu.flags.to_psw_byte(), 0x02);

        // ADD 0x0F + 0x01 -> 0x10 (AC=1, CY=0, Z=0, S=0, P=0)
        cpu.load_block(0x0000, &[0x3E, 0x0F, 0xC6, 0x01, 0x76]);
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.a, 0x10);
        assert!(cpu.flags.ac);
        assert!(!cpu.flags.cy);
        assert!(!cpu.flags.z);
        assert!(!cpu.flags.s);
        assert!(!cpu.flags.p); // one bit set -> odd parity -> P=0

        // DAA BCD addition: 0x38 + 0x45 = 0x7D -> DAA -> 0x83 (CY=0), then + 0x29 = 0xAC -> DAA -> 0x12 (CY=1)
        cpu.reset_all();
        cpu.load_block(
            0x0000,
            &[
                0x3E, 0x38, // MVI A, 38h
                0xC6, 0x45, // ADI 45h
                0x27,       // DAA -> 83h
                0xC6, 0x29, // ADI 29h
                0x27,       // DAA -> 12h, CY=1
                0x76,
            ],
        );
        for _ in 0..3 {
            assert_eq!(cpu.step_one(), Ok(false));
        }
        assert_eq!(cpu.reg.a, 0x83);
        assert!(!cpu.flags.cy);
        for _ in 0..2 {
            assert_eq!(cpu.step_one(), Ok(false));
        }
        assert_eq!(cpu.reg.a, 0x12);
        assert!(cpu.flags.cy);

        // INR and DCR must NOT disturb Carry flag
        cpu.reset_all();
        cpu.flags.cy = true;
        cpu.reg.b = 0xFF;
        cpu.load_block(0x0000, &[0x04, 0x05]); // INR B, DCR B
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.b, 0x00);
        assert!(cpu.flags.z);
        assert!(cpu.flags.cy); // preserved!
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.b, 0xFF);
        assert!(cpu.flags.s);
        assert!(cpu.flags.p);
        assert!(cpu.flags.cy); // still preserved!

        // PUSH PSW / POP PSW preserves exact 8085 PSW layout (bit 1 always 1, bits 3 & 5 always 0)
        cpu.reset_all();
        cpu.reg.sp = 0x4000;
        cpu.reg.a = 0xA5;
        cpu.flags = Flags {
            s: true,
            z: false,
            ac: true,
            p: true,
            cy: true,
        };
        cpu.load_block(0x0000, &[0xF5, 0x3E, 0x00, 0xAF, 0xF1]); // PUSH PSW; MVI A,0; XRA A; POP PSW
        for _ in 0..3 {
            assert_eq!(cpu.step_one(), Ok(false));
        }
        assert_eq!(cpu.reg.a, 0x00);
        assert!(cpu.flags.z);
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.a, 0xA5);
        assert_eq!(cpu.flags.to_psw_byte(), 0b1001_0111);

        // DAD sets CY without touching Z/S/P/AC
        cpu.reset_all();
        cpu.flags.z = true;
        cpu.reg.set_hl(0x9000);
        cpu.reg.set_de(0x8000);
        cpu.load_block(0x0000, &[0x19]); // DAD D
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.hl(), 0x1000);
        assert!(cpu.flags.cy);
        assert!(cpu.flags.z);
    }

    #[test]
    fn verify_step_over_step_out_watchpoints_and_bounded_trace() {
        let mut cpu = Cpu8085::new();
        // 4200: LXI SP, 5000h (31 00 50)
        // 4203: CALL 420Bh    (CD 0B 42)
        // 4206: STA FFFFh     (32 FF FF)
        // 4209: HLT           (76)
        // 420A: NOP           (00)
        // 420B: MVI A, 2Ah    (3E 2A)
        // 420D: CALL 4211h    (CD 11 42)
        // 4210: RET           (C9)
        // 4211: INR A         (3C)
        // 4212: RET           (C9)
        cpu.load_block(
            0x4200,
            &[
                0x31, 0x00, 0x50, // 4200
                0xCD, 0x0B, 0x42, // 4203
                0x32, 0xFF, 0xFF, // 4206
                0x76,             // 4209
                0x00,             // 420A
                0x3E, 0x2A,       // 420B
                0xCD, 0x11, 0x42, // 420D
                0xC9,             // 4210
                0x3C,             // 4211
                0xC9,             // 4212
            ],
        );
        cpu.reg.pc = 0x4200;

        // StepIn over LXI SP, 5000h
        let mut mode = TraceMode::StepIn;
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(100, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::PausedStep(0x4203)
        );
        assert_eq!(cpu.reg.sp, 0x5000);

        // StepOver over CALL 420Bh -> must run subroutine + nested call and pause at 4206h!
        let mut mode = TraceMode::StepOver {
            start_sp: cpu.reg.sp,
            stepped_call: false,
        };
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(100, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::PausedStep(0x4206)
        );
        assert_eq!(cpu.reg.a, 0x2B);

        // Enable watchpoint at FFFFh (including same-value write check)
        cpu.poke_mem(0xFFFF, 0x2B);
        cpu.set_watchpoint_state(0xFFFF, WatchpointState::Enabled);
        let mut mode = TraceMode::Run;
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(100, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::PausedWatchpoint {
                pc: 0x4209,
                instr_addr: 0x4206,
                mem_addr: 0xFFFF,
                before: 0x2B,
                after: 0x2B,
            }
        );
        assert!(cpu.is_recently_written(0xFFFF));

        // StepOut test: enter CALL 420Bh, step into 420Bh, then StepOut back to 4206h
        cpu.reg.pc = 0x4203;
        let mut mode = TraceMode::StepIn;
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(10, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::PausedStep(0x420B)
        );
        let mut mode = TraceMode::StepOut { call_depth: 0 };
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(100, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::PausedStep(0x4206)
        );

        // Disabled watchpoint must NOT fire
        cpu.set_watchpoint_state(0xFFFF, WatchpointState::Disabled);
        let mut mode = TraceMode::Run;
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(100, &mut mode, &mut first, |a| (0x4200..=0x4212).contains(&a), |_| false),
            SliceResult::Halted
        );

        // Bounded trace ring buffer wraps cleanly at 160 entries
        cpu.reset_all();
        cpu.load_block(0x0000, &[0x3C, 0xC3, 0x00, 0x00]); // LOOP: INR A; JMP LOOP
        let mut mode = TraceMode::Run;
        let mut first = true;
        assert_eq!(
            cpu.execute_slice(500, &mut mode, &mut first, |a| a <= 3, |_| false),
            SliceResult::More
        );
        assert_eq!(cpu.latest_sequence(), 500);
        let traces: Vec<_> = cpu.iter_traces().collect();
        assert_eq!(traces.len(), TRACE_CAPACITY);
        assert_eq!(traces.first().map(|t| t.seq), Some(500 - TRACE_CAPACITY as u64 + 1));
        assert_eq!(traces.last().map(|t| t.seq), Some(500));
    }

    #[test]
    fn benchmark_cpu_throughput_mips_and_mhz() {
        let mut cpu = Cpu8085::new();
        // Tight 4-instruction ALU + branch loop (INR A [4T], ADD B [4T], DCR C [4T], JMP 0000h [10T] = 22 T-states / 4 instrs)
        cpu.reg.b = 3;
        cpu.load_block(0x0000, &[0x3C, 0x80, 0x0D, 0xC3, 0x00, 0x00]);
        let total_instrs: usize = if cfg!(debug_assertions) {
            100_000
        } else {
            4_000_000
        };

        let mut mode = TraceMode::Run;
        let mut first = true;
        let t0 = std::time::Instant::now();
        let res = cpu.execute_slice(total_instrs, &mut mode, &mut first, |a| a <= 5, |_| false);
        let elapsed = t0.elapsed().as_secs_f64().max(1e-6);
        assert_eq!(res, SliceResult::More);

        let mips = (total_instrs as f64 / elapsed) / 1_000_000.0;
        let mhz = (cpu.cycles as f64 / elapsed) / 1_000_000.0;
        println!(
            "ZT47_BENCHMARK_THROUGHPUT: {:.2} MIPS | {:.2} MHz simulated 8085 clock ({} instructions, {} T-states in {:.2} ms)",
            mips,
            mhz,
            total_instrs,
            cpu.cycles,
            elapsed * 1000.0
        );
    }
}
