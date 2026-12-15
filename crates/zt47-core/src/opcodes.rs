#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImmKind {
    None,
    Imm8,
    Imm16,
    Port8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpcodeSpec {
    pub code: u8,
    pub mnemonic: &'static str,
    pub arg1: Option<&'static str>,
    pub arg2: Option<&'static str>,
    pub imm: ImmKind,
    pub cycles: u8,
    pub desc: &'static str,
}

impl OpcodeSpec {
    #[inline]
    pub const fn byte_len(&self) -> u8 {
        match self.imm {
            ImmKind::None => 1,
            ImmKind::Imm8 | ImmKind::Port8 => 2,
            ImmKind::Imm16 => 3,
        }
    }

    #[inline]
    pub const fn is_call(&self) -> bool {
        matches!(
            self.code,
            0xCD | 0xC4
                | 0xCC
                | 0xD4
                | 0xDC
                | 0xE4
                | 0xEC
                | 0xF4
                | 0xFC
                | 0xC7
                | 0xCF
                | 0xD7
                | 0xDF
                | 0xE7
                | 0xEF
                | 0xF7
                | 0xFF
        )
    }

    #[inline]
    pub const fn is_ret(&self) -> bool {
        matches!(
            self.code,
            0xC9 | 0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8
        )
    }
}

const fn op(
    code: u8,
    mnemonic: &'static str,
    arg1: Option<&'static str>,
    arg2: Option<&'static str>,
    imm: ImmKind,
    cycles: u8,
    desc: &'static str,
) -> OpcodeSpec {
    OpcodeSpec {
        code,
        mnemonic,
        arg1,
        arg2,
        imm,
        cycles,
        desc,
    }
}

/// Complete 246-entry Intel 8085 documented instruction set.
pub static ALL_OPCODES: [OpcodeSpec; 246] = [
    // Control & Misc
    op(0x00, "NOP", None, None, ImmKind::None, 4, "No operation"),
    op(0x76, "HLT", None, None, ImmKind::None, 5, "Halt CPU and enter wait state"),
    op(0xF3, "DI", None, None, ImmKind::None, 4, "Disable interrupts"),
    op(0xFB, "EI", None, None, ImmKind::None, 4, "Enable interrupts"),
    op(0x20, "RIM", None, None, ImmKind::None, 4, "Read interrupt mask and serial input"),
    op(0x30, "SIM", None, None, ImmKind::None, 4, "Set interrupt mask and serial output"),
    // LXI
    op(0x01, "LXI", Some("B"), None, ImmKind::Imm16, 10, "Load register pair BC immediate"),
    op(0x11, "LXI", Some("D"), None, ImmKind::Imm16, 10, "Load register pair DE immediate"),
    op(0x21, "LXI", Some("H"), None, ImmKind::Imm16, 10, "Load register pair HL immediate"),
    op(0x31, "LXI", Some("SP"), None, ImmKind::Imm16, 10, "Load Stack Pointer immediate"),
    // STAX / LDAX / Direct Load-Store
    op(0x02, "STAX", Some("B"), None, ImmKind::None, 7, "Store A indirect via BC"),
    op(0x12, "STAX", Some("D"), None, ImmKind::None, 7, "Store A indirect via DE"),
    op(0x0A, "LDAX", Some("B"), None, ImmKind::None, 7, "Load A indirect via BC"),
    op(0x1A, "LDAX", Some("D"), None, ImmKind::None, 7, "Load A indirect via DE"),
    op(0x22, "SHLD", None, None, ImmKind::Imm16, 16, "Store HL direct to memory"),
    op(0x2A, "LHLD", None, None, ImmKind::Imm16, 16, "Load HL direct from memory"),
    op(0x32, "STA", None, None, ImmKind::Imm16, 13, "Store Accumulator direct"),
    op(0x3A, "LDA", None, None, ImmKind::Imm16, 13, "Load Accumulator direct"),
    op(0xEB, "XCHG", None, None, ImmKind::None, 4, "Exchange DE and HL pairs"),
    op(0xE3, "XTHL", None, None, ImmKind::None, 16, "Exchange HL with top of stack"),
    op(0xF9, "SPHL", None, None, ImmKind::None, 6, "Copy HL into Stack Pointer"),
    op(0xE9, "PCHL", None, None, ImmKind::None, 6, "Load Program Counter from HL"),
    // INX / DCX / DAD
    op(0x03, "INX", Some("B"), None, ImmKind::None, 6, "Increment register pair BC"),
    op(0x13, "INX", Some("D"), None, ImmKind::None, 6, "Increment register pair DE"),
    op(0x23, "INX", Some("H"), None, ImmKind::None, 6, "Increment register pair HL"),
    op(0x33, "INX", Some("SP"), None, ImmKind::None, 6, "Increment Stack Pointer"),
    op(0x0B, "DCX", Some("B"), None, ImmKind::None, 6, "Decrement register pair BC"),
    op(0x1B, "DCX", Some("D"), None, ImmKind::None, 6, "Decrement register pair DE"),
    op(0x2B, "DCX", Some("H"), None, ImmKind::None, 6, "Decrement register pair HL"),
    op(0x3B, "DCX", Some("SP"), None, ImmKind::None, 6, "Decrement Stack Pointer"),
    op(0x09, "DAD", Some("B"), None, ImmKind::None, 10, "Add BC to HL (16-bit)"),
    op(0x19, "DAD", Some("D"), None, ImmKind::None, 10, "Add DE to HL (16-bit)"),
    op(0x29, "DAD", Some("H"), None, ImmKind::None, 10, "Add HL to HL (16-bit)"),
    op(0x39, "DAD", Some("SP"), None, ImmKind::None, 10, "Add SP to HL (16-bit)"),
    // INR
    op(0x04, "INR", Some("B"), None, ImmKind::None, 4, "Increment B by 1"),
    op(0x0C, "INR", Some("C"), None, ImmKind::None, 4, "Increment C by 1"),
    op(0x14, "INR", Some("D"), None, ImmKind::None, 4, "Increment D by 1"),
    op(0x1C, "INR", Some("E"), None, ImmKind::None, 4, "Increment E by 1"),
    op(0x24, "INR", Some("H"), None, ImmKind::None, 4, "Increment H by 1"),
    op(0x2C, "INR", Some("L"), None, ImmKind::None, 4, "Increment L by 1"),
    op(0x34, "INR", Some("M"), None, ImmKind::None, 10, "Increment memory [HL] by 1"),
    op(0x3C, "INR", Some("A"), None, ImmKind::None, 4, "Increment A by 1"),
    // DCR
    op(0x05, "DCR", Some("B"), None, ImmKind::None, 4, "Decrement B by 1"),
    op(0x0D, "DCR", Some("C"), None, ImmKind::None, 4, "Decrement C by 1"),
    op(0x15, "DCR", Some("D"), None, ImmKind::None, 4, "Decrement D by 1"),
    op(0x1D, "DCR", Some("E"), None, ImmKind::None, 4, "Decrement E by 1"),
    op(0x25, "DCR", Some("H"), None, ImmKind::None, 4, "Decrement H by 1"),
    op(0x2D, "DCR", Some("L"), None, ImmKind::None, 4, "Decrement L by 1"),
    op(0x35, "DCR", Some("M"), None, ImmKind::None, 10, "Decrement memory [HL] by 1"),
    op(0x3D, "DCR", Some("A"), None, ImmKind::None, 4, "Decrement A by 1"),
    // MVI
    op(0x06, "MVI", Some("B"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to B"),
    op(0x0E, "MVI", Some("C"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to C"),
    op(0x16, "MVI", Some("D"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to D"),
    op(0x1E, "MVI", Some("E"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to E"),
    op(0x26, "MVI", Some("H"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to H"),
    op(0x2E, "MVI", Some("L"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to L"),
    op(0x36, "MVI", Some("M"), None, ImmKind::Imm8, 10, "Move immediate 8-bit to [HL]"),
    op(0x3E, "MVI", Some("A"), None, ImmKind::Imm8, 7, "Move immediate 8-bit to A"),
    // Rotate / Accumulator / Carry
    op(0x07, "RLC", None, None, ImmKind::None, 4, "Rotate Accumulator left"),
    op(0x0F, "RRC", None, None, ImmKind::None, 4, "Rotate Accumulator right"),
    op(0x17, "RAL", None, None, ImmKind::None, 4, "Rotate Accumulator left through Carry"),
    op(0x1F, "RAR", None, None, ImmKind::None, 4, "Rotate Accumulator right through Carry"),
    op(0x27, "DAA", None, None, ImmKind::None, 4, "Decimal adjust Accumulator (BCD)"),
    op(0x2F, "CMA", None, None, ImmKind::None, 4, "Complement Accumulator"),
    op(0x37, "STC", None, None, ImmKind::None, 4, "Set Carry flag"),
    op(0x3F, "CMC", None, None, ImmKind::None, 4, "Complement Carry flag"),
    // MOV B, r
    op(0x40, "MOV", Some("B"), Some("B"), ImmKind::None, 4, "Copy B to B"),
    op(0x41, "MOV", Some("B"), Some("C"), ImmKind::None, 4, "Copy C to B"),
    op(0x42, "MOV", Some("B"), Some("D"), ImmKind::None, 4, "Copy D to B"),
    op(0x43, "MOV", Some("B"), Some("E"), ImmKind::None, 4, "Copy E to B"),
    op(0x44, "MOV", Some("B"), Some("H"), ImmKind::None, 4, "Copy H to B"),
    op(0x45, "MOV", Some("B"), Some("L"), ImmKind::None, 4, "Copy L to B"),
    op(0x46, "MOV", Some("B"), Some("M"), ImmKind::None, 7, "Copy [HL] to B"),
    op(0x47, "MOV", Some("B"), Some("A"), ImmKind::None, 4, "Copy A to B"),
    // MOV C, r
    op(0x48, "MOV", Some("C"), Some("B"), ImmKind::None, 4, "Copy B to C"),
    op(0x49, "MOV", Some("C"), Some("C"), ImmKind::None, 4, "Copy C to C"),
    op(0x4A, "MOV", Some("C"), Some("D"), ImmKind::None, 4, "Copy D to C"),
    op(0x4B, "MOV", Some("C"), Some("E"), ImmKind::None, 4, "Copy E to C"),
    op(0x4C, "MOV", Some("C"), Some("H"), ImmKind::None, 4, "Copy H to C"),
    op(0x4D, "MOV", Some("C"), Some("L"), ImmKind::None, 4, "Copy L to C"),
    op(0x4E, "MOV", Some("C"), Some("M"), ImmKind::None, 7, "Copy [HL] to C"),
    op(0x4F, "MOV", Some("C"), Some("A"), ImmKind::None, 4, "Copy A to C"),
    // MOV D, r
    op(0x50, "MOV", Some("D"), Some("B"), ImmKind::None, 4, "Copy B to D"),
    op(0x51, "MOV", Some("D"), Some("C"), ImmKind::None, 4, "Copy C to D"),
    op(0x52, "MOV", Some("D"), Some("D"), ImmKind::None, 4, "Copy D to D"),
    op(0x53, "MOV", Some("D"), Some("E"), ImmKind::None, 4, "Copy E to D"),
    op(0x54, "MOV", Some("D"), Some("H"), ImmKind::None, 4, "Copy H to D"),
    op(0x55, "MOV", Some("D"), Some("L"), ImmKind::None, 4, "Copy L to D"),
    op(0x56, "MOV", Some("D"), Some("M"), ImmKind::None, 7, "Copy [HL] to D"),
    op(0x57, "MOV", Some("D"), Some("A"), ImmKind::None, 4, "Copy A to D"),
    // MOV E, r
    op(0x58, "MOV", Some("E"), Some("B"), ImmKind::None, 4, "Copy B to E"),
    op(0x59, "MOV", Some("E"), Some("C"), ImmKind::None, 4, "Copy C to E"),
    op(0x5A, "MOV", Some("E"), Some("D"), ImmKind::None, 4, "Copy D to E"),
    op(0x5B, "MOV", Some("E"), Some("E"), ImmKind::None, 4, "Copy E to E"),
    op(0x5C, "MOV", Some("E"), Some("H"), ImmKind::None, 4, "Copy H to E"),
    op(0x5D, "MOV", Some("E"), Some("L"), ImmKind::None, 4, "Copy L to E"),
    op(0x5E, "MOV", Some("E"), Some("M"), ImmKind::None, 7, "Copy [HL] to E"),
    op(0x5F, "MOV", Some("E"), Some("A"), ImmKind::None, 4, "Copy A to E"),
    // MOV H, r
    op(0x60, "MOV", Some("H"), Some("B"), ImmKind::None, 4, "Copy B to H"),
    op(0x61, "MOV", Some("H"), Some("C"), ImmKind::None, 4, "Copy C to H"),
    op(0x62, "MOV", Some("H"), Some("D"), ImmKind::None, 4, "Copy D to H"),
    op(0x63, "MOV", Some("H"), Some("E"), ImmKind::None, 4, "Copy E to H"),
    op(0x64, "MOV", Some("H"), Some("H"), ImmKind::None, 4, "Copy H to H"),
    op(0x65, "MOV", Some("H"), Some("L"), ImmKind::None, 4, "Copy L to H"),
    op(0x66, "MOV", Some("H"), Some("M"), ImmKind::None, 7, "Copy [HL] to H"),
    op(0x67, "MOV", Some("H"), Some("A"), ImmKind::None, 4, "Copy A to H"),
    // MOV L, r
    op(0x68, "MOV", Some("L"), Some("B"), ImmKind::None, 4, "Copy B to L"),
    op(0x69, "MOV", Some("L"), Some("C"), ImmKind::None, 4, "Copy C to L"),
    op(0x6A, "MOV", Some("L"), Some("D"), ImmKind::None, 4, "Copy D to L"),
    op(0x6B, "MOV", Some("L"), Some("E"), ImmKind::None, 4, "Copy E to L"),
    op(0x6C, "MOV", Some("L"), Some("H"), ImmKind::None, 4, "Copy H to L"),
    op(0x6D, "MOV", Some("L"), Some("L"), ImmKind::None, 4, "Copy L to L"),
    op(0x6E, "MOV", Some("L"), Some("M"), ImmKind::None, 7, "Copy [HL] to L"),
    op(0x6F, "MOV", Some("L"), Some("A"), ImmKind::None, 4, "Copy A to L"),
    // MOV M, r (0x76 is HLT)
    op(0x70, "MOV", Some("M"), Some("B"), ImmKind::None, 7, "Copy B to [HL]"),
    op(0x71, "MOV", Some("M"), Some("C"), ImmKind::None, 7, "Copy C to [HL]"),
    op(0x72, "MOV", Some("M"), Some("D"), ImmKind::None, 7, "Copy D to [HL]"),
    op(0x73, "MOV", Some("M"), Some("E"), ImmKind::None, 7, "Copy E to [HL]"),
    op(0x74, "MOV", Some("M"), Some("H"), ImmKind::None, 7, "Copy H to [HL]"),
    op(0x75, "MOV", Some("M"), Some("L"), ImmKind::None, 7, "Copy L to [HL]"),
    op(0x77, "MOV", Some("M"), Some("A"), ImmKind::None, 7, "Copy A to [HL]"),
    // MOV A, r
    op(0x78, "MOV", Some("A"), Some("B"), ImmKind::None, 4, "Copy B to A"),
    op(0x79, "MOV", Some("A"), Some("C"), ImmKind::None, 4, "Copy C to A"),
    op(0x7A, "MOV", Some("A"), Some("D"), ImmKind::None, 4, "Copy D to A"),
    op(0x7B, "MOV", Some("A"), Some("E"), ImmKind::None, 4, "Copy E to A"),
    op(0x7C, "MOV", Some("A"), Some("H"), ImmKind::None, 4, "Copy H to A"),
    op(0x7D, "MOV", Some("A"), Some("L"), ImmKind::None, 4, "Copy L to A"),
    op(0x7E, "MOV", Some("A"), Some("M"), ImmKind::None, 7, "Copy [HL] to A"),
    op(0x7F, "MOV", Some("A"), Some("A"), ImmKind::None, 4, "Copy A to A"),
    // ADD
    op(0x80, "ADD", Some("B"), None, ImmKind::None, 4, "Add B to Accumulator"),
    op(0x81, "ADD", Some("C"), None, ImmKind::None, 4, "Add C to Accumulator"),
    op(0x82, "ADD", Some("D"), None, ImmKind::None, 4, "Add D to Accumulator"),
    op(0x83, "ADD", Some("E"), None, ImmKind::None, 4, "Add E to Accumulator"),
    op(0x84, "ADD", Some("H"), None, ImmKind::None, 4, "Add H to Accumulator"),
    op(0x85, "ADD", Some("L"), None, ImmKind::None, 4, "Add L to Accumulator"),
    op(0x86, "ADD", Some("M"), None, ImmKind::None, 7, "Add [HL] to Accumulator"),
    op(0x87, "ADD", Some("A"), None, ImmKind::None, 4, "Add A to Accumulator"),
    // ADC
    op(0x88, "ADC", Some("B"), None, ImmKind::None, 4, "Add B + Carry to Accumulator"),
    op(0x89, "ADC", Some("C"), None, ImmKind::None, 4, "Add C + Carry to Accumulator"),
    op(0x8A, "ADC", Some("D"), None, ImmKind::None, 4, "Add D + Carry to Accumulator"),
    op(0x8B, "ADC", Some("E"), None, ImmKind::None, 4, "Add E + Carry to Accumulator"),
    op(0x8C, "ADC", Some("H"), None, ImmKind::None, 4, "Add H + Carry to Accumulator"),
    op(0x8D, "ADC", Some("L"), None, ImmKind::None, 4, "Add L + Carry to Accumulator"),
    op(0x8E, "ADC", Some("M"), None, ImmKind::None, 7, "Add [HL] + Carry to Accumulator"),
    op(0x8F, "ADC", Some("A"), None, ImmKind::None, 4, "Add A + Carry to Accumulator"),
    // SUB
    op(0x90, "SUB", Some("B"), None, ImmKind::None, 4, "Subtract B from Accumulator"),
    op(0x91, "SUB", Some("C"), None, ImmKind::None, 4, "Subtract C from Accumulator"),
    op(0x92, "SUB", Some("D"), None, ImmKind::None, 4, "Subtract D from Accumulator"),
    op(0x93, "SUB", Some("E"), None, ImmKind::None, 4, "Subtract E from Accumulator"),
    op(0x94, "SUB", Some("H"), None, ImmKind::None, 4, "Subtract H from Accumulator"),
    op(0x95, "SUB", Some("L"), None, ImmKind::None, 4, "Subtract L from Accumulator"),
    op(0x96, "SUB", Some("M"), None, ImmKind::None, 7, "Subtract [HL] from Accumulator"),
    op(0x97, "SUB", Some("A"), None, ImmKind::None, 4, "Subtract A from Accumulator"),
    // SBB
    op(0x98, "SBB", Some("B"), None, ImmKind::None, 4, "Subtract B + Borrow from Accumulator"),
    op(0x99, "SBB", Some("C"), None, ImmKind::None, 4, "Subtract C + Borrow from Accumulator"),
    op(0x9A, "SBB", Some("D"), None, ImmKind::None, 4, "Subtract D + Borrow from Accumulator"),
    op(0x9B, "SBB", Some("E"), None, ImmKind::None, 4, "Subtract E + Borrow from Accumulator"),
    op(0x9C, "SBB", Some("H"), None, ImmKind::None, 4, "Subtract H + Borrow from Accumulator"),
    op(0x9D, "SBB", Some("L"), None, ImmKind::None, 4, "Subtract L + Borrow from Accumulator"),
    op(0x9E, "SBB", Some("M"), None, ImmKind::None, 7, "Subtract [HL] + Borrow from Accumulator"),
    op(0x9F, "SBB", Some("A"), None, ImmKind::None, 4, "Subtract A + Borrow from Accumulator"),
    // ANA
    op(0xA0, "ANA", Some("B"), None, ImmKind::None, 4, "Logical AND B with Accumulator"),
    op(0xA1, "ANA", Some("C"), None, ImmKind::None, 4, "Logical AND C with Accumulator"),
    op(0xA2, "ANA", Some("D"), None, ImmKind::None, 4, "Logical AND D with Accumulator"),
    op(0xA3, "ANA", Some("E"), None, ImmKind::None, 4, "Logical AND E with Accumulator"),
    op(0xA4, "ANA", Some("H"), None, ImmKind::None, 4, "Logical AND H with Accumulator"),
    op(0xA5, "ANA", Some("L"), None, ImmKind::None, 4, "Logical AND L with Accumulator"),
    op(0xA6, "ANA", Some("M"), None, ImmKind::None, 7, "Logical AND [HL] with Accumulator"),
    op(0xA7, "ANA", Some("A"), None, ImmKind::None, 4, "Logical AND A with Accumulator"),
    // XRA
    op(0xA8, "XRA", Some("B"), None, ImmKind::None, 4, "Exclusive OR B with Accumulator"),
    op(0xA9, "XRA", Some("C"), None, ImmKind::None, 4, "Exclusive OR C with Accumulator"),
    op(0xAA, "XRA", Some("D"), None, ImmKind::None, 4, "Exclusive OR D with Accumulator"),
    op(0xAB, "XRA", Some("E"), None, ImmKind::None, 4, "Exclusive OR E with Accumulator"),
    op(0xAC, "XRA", Some("H"), None, ImmKind::None, 4, "Exclusive OR H with Accumulator"),
    op(0xAD, "XRA", Some("L"), None, ImmKind::None, 4, "Exclusive OR L with Accumulator"),
    op(0xAE, "XRA", Some("M"), None, ImmKind::None, 7, "Exclusive OR [HL] with Accumulator"),
    op(0xAF, "XRA", Some("A"), None, ImmKind::None, 4, "Exclusive OR A with Accumulator"),
    // ORA
    op(0xB0, "ORA", Some("B"), None, ImmKind::None, 4, "Logical OR B with Accumulator"),
    op(0xB1, "ORA", Some("C"), None, ImmKind::None, 4, "Logical OR C with Accumulator"),
    op(0xB2, "ORA", Some("D"), None, ImmKind::None, 4, "Logical OR D with Accumulator"),
    op(0xB3, "ORA", Some("E"), None, ImmKind::None, 4, "Logical OR E with Accumulator"),
    op(0xB4, "ORA", Some("H"), None, ImmKind::None, 4, "Logical OR H with Accumulator"),
    op(0xB5, "ORA", Some("L"), None, ImmKind::None, 4, "Logical OR L with Accumulator"),
    op(0xB6, "ORA", Some("M"), None, ImmKind::None, 7, "Logical OR [HL] with Accumulator"),
    op(0xB7, "ORA", Some("A"), None, ImmKind::None, 4, "Logical OR A with Accumulator"),
    // CMP
    op(0xB8, "CMP", Some("B"), None, ImmKind::None, 4, "Compare B with Accumulator"),
    op(0xB9, "CMP", Some("C"), None, ImmKind::None, 4, "Compare C with Accumulator"),
    op(0xBA, "CMP", Some("D"), None, ImmKind::None, 4, "Compare D with Accumulator"),
    op(0xBB, "CMP", Some("E"), None, ImmKind::None, 4, "Compare E with Accumulator"),
    op(0xBC, "CMP", Some("H"), None, ImmKind::None, 4, "Compare H with Accumulator"),
    op(0xBD, "CMP", Some("L"), None, ImmKind::None, 4, "Compare L with Accumulator"),
    op(0xBE, "CMP", Some("M"), None, ImmKind::None, 7, "Compare [HL] with Accumulator"),
    op(0xBF, "CMP", Some("A"), None, ImmKind::None, 4, "Compare A with Accumulator"),
    // Immediate ALU
    op(0xC6, "ADI", None, None, ImmKind::Imm8, 7, "Add immediate 8-bit to Accumulator"),
    op(0xCE, "ACI", None, None, ImmKind::Imm8, 7, "Add immediate 8-bit + Carry to Accumulator"),
    op(0xD6, "SUI", None, None, ImmKind::Imm8, 7, "Subtract immediate 8-bit from Accumulator"),
    op(0xDE, "SBI", None, None, ImmKind::Imm8, 7, "Subtract immediate 8-bit + Borrow from Accumulator"),
    op(0xE6, "ANI", None, None, ImmKind::Imm8, 7, "Logical AND immediate 8-bit with Accumulator"),
    op(0xEE, "XRI", None, None, ImmKind::Imm8, 7, "Exclusive OR immediate 8-bit with Accumulator"),
    op(0xF6, "ORI", None, None, ImmKind::Imm8, 7, "Logical OR immediate 8-bit with Accumulator"),
    op(0xFE, "CPI", None, None, ImmKind::Imm8, 7, "Compare immediate 8-bit with Accumulator"),
    // Jumps
    op(0xC3, "JMP", None, None, ImmKind::Imm16, 10, "Unconditional Jump"),
    op(0xC2, "JNZ", None, None, ImmKind::Imm16, 10, "Jump if Not Zero (Z = 0)"),
    op(0xCA, "JZ", None, None, ImmKind::Imm16, 10, "Jump if Zero (Z = 1)"),
    op(0xD2, "JNC", None, None, ImmKind::Imm16, 10, "Jump if No Carry (CY = 0)"),
    op(0xDA, "JC", None, None, ImmKind::Imm16, 10, "Jump if Carry (CY = 1)"),
    op(0xE2, "JPO", None, None, ImmKind::Imm16, 10, "Jump if Parity Odd (P = 0)"),
    op(0xEA, "JPE", None, None, ImmKind::Imm16, 10, "Jump if Parity Even (P = 1)"),
    op(0xF2, "JP", None, None, ImmKind::Imm16, 10, "Jump if Positive (S = 0)"),
    op(0xFA, "JM", None, None, ImmKind::Imm16, 10, "Jump if Minus (S = 1)"),
    // Calls
    op(0xCD, "CALL", None, None, ImmKind::Imm16, 18, "Unconditional Subroutine Call"),
    op(0xC4, "CNZ", None, None, ImmKind::Imm16, 18, "Call if Not Zero (Z = 0)"),
    op(0xCC, "CZ", None, None, ImmKind::Imm16, 18, "Call if Zero (Z = 1)"),
    op(0xD4, "CNC", None, None, ImmKind::Imm16, 18, "Call if No Carry (CY = 0)"),
    op(0xDC, "CC", None, None, ImmKind::Imm16, 18, "Call if Carry (CY = 1)"),
    op(0xE4, "CPO", None, None, ImmKind::Imm16, 18, "Call if Parity Odd (P = 0)"),
    op(0xEC, "CPE", None, None, ImmKind::Imm16, 18, "Call if Parity Even (P = 1)"),
    op(0xF4, "CP", None, None, ImmKind::Imm16, 18, "Call if Positive (S = 0)"),
    op(0xFC, "CM", None, None, ImmKind::Imm16, 18, "Call if Minus (S = 1)"),
    // Returns
    op(0xC9, "RET", None, None, ImmKind::None, 10, "Unconditional Return from Subroutine"),
    op(0xC0, "RNZ", None, None, ImmKind::None, 12, "Return if Not Zero (Z = 0)"),
    op(0xC8, "RZ", None, None, ImmKind::None, 12, "Return if Zero (Z = 1)"),
    op(0xD0, "RNC", None, None, ImmKind::None, 12, "Return if No Carry (CY = 0)"),
    op(0xD8, "RC", None, None, ImmKind::None, 12, "Return if Carry (CY = 1)"),
    op(0xE0, "RPO", None, None, ImmKind::None, 12, "Return if Parity Odd (P = 0)"),
    op(0xE8, "RPE", None, None, ImmKind::None, 12, "Return if Parity Even (P = 1)"),
    op(0xF0, "RP", None, None, ImmKind::None, 12, "Return if Positive (S = 0)"),
    op(0xF8, "RM", None, None, ImmKind::None, 12, "Return if Minus (S = 1)"),
    // PUSH / POP
    op(0xC5, "PUSH", Some("B"), None, ImmKind::None, 12, "Push BC onto stack"),
    op(0xD5, "PUSH", Some("D"), None, ImmKind::None, 12, "Push DE onto stack"),
    op(0xE5, "PUSH", Some("H"), None, ImmKind::None, 12, "Push HL onto stack"),
    op(0xF5, "PUSH", Some("PSW"), None, ImmKind::None, 12, "Push Accumulator & Flags onto stack"),
    op(0xC1, "POP", Some("B"), None, ImmKind::None, 10, "Pop BC from stack"),
    op(0xD1, "POP", Some("D"), None, ImmKind::None, 10, "Pop DE from stack"),
    op(0xE1, "POP", Some("H"), None, ImmKind::None, 10, "Pop HL from stack"),
    op(0xF1, "POP", Some("PSW"), None, ImmKind::None, 10, "Pop Accumulator & Flags from stack"),
    // I/O Ports
    op(0xDB, "IN", None, None, ImmKind::Port8, 10, "Read byte from I/O port into Accumulator"),
    op(0xD3, "OUT", None, None, ImmKind::Port8, 10, "Write Accumulator byte to I/O port"),
    // Restarts
    op(0xC7, "RST", Some("0"), None, ImmKind::None, 12, "Restart 0 (call 0000h)"),
    op(0xCF, "RST", Some("1"), None, ImmKind::None, 12, "Restart 1 (call 0008h)"),
    op(0xD7, "RST", Some("2"), None, ImmKind::None, 12, "Restart 2 (call 0010h)"),
    op(0xDF, "RST", Some("3"), None, ImmKind::None, 12, "Restart 3 (call 0018h)"),
    op(0xE7, "RST", Some("4"), None, ImmKind::None, 12, "Restart 4 (call 0020h)"),
    op(0xEF, "RST", Some("5"), None, ImmKind::None, 12, "Restart 5 (call 0028h)"),
    op(0xF7, "RST", Some("6"), None, ImmKind::None, 12, "Restart 6 (call 0030h)"),
    op(0xFF, "RST", Some("7"), None, ImmKind::None, 12, "Restart 7 (call 0038h)"),
];

const fn build_opcode_lut() -> [Option<OpcodeSpec>; 256] {
    let mut table: [Option<OpcodeSpec>; 256] = [None; 256];
    let mut i = 0;
    while i < ALL_OPCODES.len() {
        let item = ALL_OPCODES[i];
        table[item.code as usize] = Some(item);
        i += 1;
    }
    table
}

/// Compile-time O(1) 256-slot lookup table by opcode byte.
pub static OPCODE_LUT: [Option<OpcodeSpec>; 256] = build_opcode_lut();

#[inline]
pub fn opcode_spec(code: u8) -> Option<OpcodeSpec> {
    OPCODE_LUT[code as usize]
}

#[inline]
pub fn instruction_length(code: u8) -> u8 {
    match OPCODE_LUT[code as usize] {
        Some(spec) => spec.byte_len(),
        None => 1,
    }
}

/// Lookup opcode by mnemonic + optional register operands (case-insensitive).
pub fn lookup_opcode(mnemonic: &str, arg1: Option<&str>, arg2: Option<&str>) -> Option<OpcodeSpec> {
    for spec in &ALL_OPCODES {
        if !spec.mnemonic.eq_ignore_ascii_case(mnemonic) {
            continue;
        }
        match (spec.arg1, arg1) {
            (None, None) => {}
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => {}
            _ => continue,
        }
        match (spec.arg2, arg2) {
            (None, None) => {}
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => {}
            _ => continue,
        }
        return Some(*spec);
    }
    None
}

/// Check if a mnemonic exists at all in the 8085 instruction set and return its register arg count + imm kind.
pub fn lookup_mnemonic_shape(mnemonic: &str) -> Option<(usize, ImmKind)> {
    for spec in &ALL_OPCODES {
        if spec.mnemonic.eq_ignore_ascii_case(mnemonic) {
            let reg_args = usize::from(spec.arg1.is_some()) + usize::from(spec.arg2.is_some());
            return Some((reg_args, spec.imm));
        }
    }
    None
}

/// Distinct mnemonics (in alphabetical order) with valid arg1 / arg2 choices for the 2-Click Visual Keypad.
pub struct KeypadMnemonic {
    pub mnemonic: &'static str,
    pub desc: &'static str,
    pub arg1_choices: &'static [&'static str],
    pub arg2_choices: &'static [&'static str],
    pub imm: ImmKind,
}

const REG8_ALL: &[&str] = &["A", "B", "C", "D", "E", "H", "L", "M"];
const PAIR_BDHSP: &[&str] = &["B", "D", "H", "SP"];
const PAIR_BDHPSW: &[&str] = &["B", "D", "H", "PSW"];
const PAIR_BD: &[&str] = &["B", "D"];
const RST_VEC: &[&str] = &["0", "1", "2", "3", "4", "5", "6", "7"];
const NO_ARGS: &[&str] = &[];

pub static KEYPAD_MNEMONICS: &[KeypadMnemonic] = &[
    KeypadMnemonic { mnemonic: "ACI", desc: "Add immediate + Carry to A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "ADC", desc: "Add register + Carry to A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "ADD", desc: "Add register/memory to A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "ADI", desc: "Add immediate 8-bit to A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "ANA", desc: "Logical AND register with A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "ANI", desc: "Logical AND immediate with A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "CALL", desc: "Unconditional subroutine call", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CC", desc: "Call on Carry (CY=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CM", desc: "Call on Minus (S=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CMA", desc: "Complement Accumulator", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "CMC", desc: "Complement Carry flag", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "CMP", desc: "Compare register/memory with A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "CNC", desc: "Call on No Carry (CY=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CNZ", desc: "Call on Not Zero (Z=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CP", desc: "Call on Positive (S=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CPE", desc: "Call on Parity Even (P=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CPI", desc: "Compare immediate with A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "CPO", desc: "Call on Parity Odd (P=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "CZ", desc: "Call on Zero (Z=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "DAA", desc: "Decimal Adjust Accumulator", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "DAD", desc: "16-bit Add pair to HL", arg1_choices: PAIR_BDHSP, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "DCR", desc: "Decrement register/memory", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "DCX", desc: "Decrement 16-bit pair", arg1_choices: PAIR_BDHSP, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "DI", desc: "Disable interrupts", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "EI", desc: "Enable interrupts", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "HLT", desc: "Halt processor", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "IN", desc: "Read byte from I/O port", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Port8 },
    KeypadMnemonic { mnemonic: "INR", desc: "Increment register/memory", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "INX", desc: "Increment 16-bit pair", arg1_choices: PAIR_BDHSP, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "JC", desc: "Jump on Carry (CY=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JM", desc: "Jump on Minus (S=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JMP", desc: "Unconditional Jump", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JNC", desc: "Jump on No Carry (CY=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JNZ", desc: "Jump on Not Zero (Z=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JP", desc: "Jump on Positive (S=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JPE", desc: "Jump on Parity Even (P=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JPO", desc: "Jump on Parity Odd (P=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "JZ", desc: "Jump on Zero (Z=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "LDA", desc: "Load A direct from memory", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "LDAX", desc: "Load A indirect via BC/DE", arg1_choices: PAIR_BD, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "LHLD", desc: "Load HL direct from memory", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "LXI", desc: "Load 16-bit pair immediate", arg1_choices: PAIR_BDHSP, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "MOV", desc: "Copy source to destination", arg1_choices: REG8_ALL, arg2_choices: REG8_ALL, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "MVI", desc: "Move 8-bit immediate", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "NOP", desc: "No operation", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "ORA", desc: "Logical OR register with A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "ORI", desc: "Logical OR immediate with A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "OUT", desc: "Write A to I/O port", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Port8 },
    KeypadMnemonic { mnemonic: "PCHL", desc: "Jump to address in HL", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "POP", desc: "Pop pair from stack", arg1_choices: PAIR_BDHPSW, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "PUSH", desc: "Push pair onto stack", arg1_choices: PAIR_BDHPSW, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RAL", desc: "Rotate A left through Carry", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RAR", desc: "Rotate A right through Carry", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RC", desc: "Return on Carry (CY=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RET", desc: "Return from subroutine", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RIM", desc: "Read interrupt mask", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RLC", desc: "Rotate A left", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RM", desc: "Return on Minus (S=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RNC", desc: "Return on No Carry (CY=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RNZ", desc: "Return on Not Zero (Z=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RP", desc: "Return on Positive (S=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RPE", desc: "Return on Parity Even (P=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RPO", desc: "Return on Parity Odd (P=0)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RRC", desc: "Rotate A right", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RST", desc: "Restart interrupt vector 0..7", arg1_choices: RST_VEC, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "RZ", desc: "Return on Zero (Z=1)", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "SBB", desc: "Subtract register + Borrow", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "SBI", desc: "Subtract immediate + Borrow", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "SHLD", desc: "Store HL direct to memory", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "SIM", desc: "Set interrupt mask", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "SPHL", desc: "Copy HL into SP", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "STA", desc: "Store A direct to memory", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm16 },
    KeypadMnemonic { mnemonic: "STAX", desc: "Store A indirect via BC/DE", arg1_choices: PAIR_BD, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "STC", desc: "Set Carry flag", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "SUB", desc: "Subtract register/memory", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "SUI", desc: "Subtract immediate 8-bit", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "XCHG", desc: "Exchange DE and HL", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "XRA", desc: "Exclusive OR register with A", arg1_choices: REG8_ALL, arg2_choices: NO_ARGS, imm: ImmKind::None },
    KeypadMnemonic { mnemonic: "XRI", desc: "Exclusive OR immediate with A", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::Imm8 },
    KeypadMnemonic { mnemonic: "XTHL", desc: "Exchange HL with [SP]", arg1_choices: NO_ARGS, arg2_choices: NO_ARGS, imm: ImmKind::None },
];

/// Format a single instruction as standard 8085 disassembly text.
pub fn format_disassembly(code: u8, b1: u8, b2: u8) -> (String, u8) {
    let Some(spec) = opcode_spec(code) else {
        return (format!("DB {:02X}h ; invalid opcode", code), 1);
    };
    let len = spec.byte_len();
    let mut s = String::with_capacity(20);
    s.push_str(spec.mnemonic);
    if let Some(a1) = spec.arg1 {
        s.push(' ');
        s.push_str(a1);
    }
    if let Some(a2) = spec.arg2 {
        s.push_str(", ");
        s.push_str(a2);
    }
    match spec.imm {
        ImmKind::None => {}
        ImmKind::Imm8 | ImmKind::Port8 => {
            s.push_str(if spec.arg1.is_some() { ", " } else { " " });
            s.push_str(&format!("{:02X}h", b1));
        }
        ImmKind::Imm16 => {
            let addr = u16::from_le_bytes([b1, b2]);
            s.push_str(if spec.arg1.is_some() { ", " } else { " " });
            s.push_str(&format!("{:04X}h", addr));
        }
    }
    (s, len)
}
