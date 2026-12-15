#![forbid(unsafe_code)]

use std::collections::HashMap;
use zt47_core::{
    format_disassembly, instruction_length, lookup_mnemonic_shape, lookup_opcode, Cpu8085, ImmKind,
};

pub const MAX_SOURCE_LINES: usize = 65_536;
pub const MAX_IDENTIFIER_LEN: usize = 64;
pub const MAX_OPERAND_LEN: usize = 512;
pub const MAX_DS_BYTES: i64 = 500;

pub const DEFAULT_TEMPLATE_ASM: &str =
    "\n;<Program title>\n\njmp start\n\n;data\n\n\n;code\n\nstart: nop\n\n\nhlt";

pub struct BundledExample {
    pub title: &'static str,
    pub filename: &'static str,
    pub source: &'static str,
}

pub static BUNDLED_EXAMPLES: &[BundledExample] = &[
    BundledExample {
        title: "Add With Carry (ADC / SBB / SBI)",
        filename: "addwithcarry.asm",
        source: include_str!("../../../doc/examples/addwithcarry.asm"),
    },
    BundledExample {
        title: "BCD to Binary Converter",
        filename: "bcd2bin.asm",
        source: include_str!("../../../doc/examples/bcd2bin.asm"),
    },
    BundledExample {
        title: "Binary Search in Memory Array",
        filename: "binarysearch.asm",
        source: include_str!("../../../doc/examples/binarysearch.asm"),
    },
    BundledExample {
        title: "Debugger Walkthrough (Step & Auto-Breakpoints)",
        filename: "debugexample.asm",
        source: include_str!("../../../doc/examples/debugexample.asm"),
    },
    BundledExample {
        title: "8-Bit Integer Division (Stack Parameters)",
        filename: "division.asm",
        source: include_str!("../../../doc/examples/division.asm"),
    },
    BundledExample {
        title: "N-Queens Recursive Backtracking Solver",
        filename: "nqueens.asm",
        source: include_str!("../../../doc/examples/nqueens.asm"),
    },
    BundledExample {
        title: "Bubble Sort in Memory",
        filename: "sorting.asm",
        source: include_str!("../../../doc/examples/sorting.asm"),
    },
    BundledExample {
        title: "16-Bit Sum of Numbers Array",
        filename: "sumofnumbers.asm",
        source: include_str!("../../../doc/examples/sumofnumbers.asm"),
    },
    BundledExample {
        title: "Swap Hex Nibbles",
        filename: "swaphex.asm",
        source: include_str!("../../../doc/examples/swaphex.asm"),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagLevel {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// 1-based source line number (`0` for global status/errors).
    pub line: usize,
    pub level: DiagLevel,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolKind {
    Label,
    Variable,
    Macro,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub value: u16,
    pub size: u16,
    /// 1-based source line number where defined.
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorySegment {
    pub start_addr: u16,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListingRow {
    /// 1-based source line number.
    pub line_no: usize,
    pub address: Option<u16>,
    pub bytes: Vec<u8>,
    pub source: String,
}

pub struct AssembledProgram {
    pub entry_addr: u16,
    pub segments: Vec<MemorySegment>,
    pub total_bytes: usize,
    /// Maps each 16-bit address (`0000h..=FFFFh`) to its 0-based executable source line, or `-1`.
    pub addr_to_line: Box<[i32; 65_536]>,
    /// Maps each 0-based source line to its executable opcode address (only set for CPU instructions).
    pub line_to_addr: Vec<Option<u16>>,
    pub symbols: Vec<Symbol>,
    pub listing: Vec<ListingRow>,
    /// 0-based line indices preceded by a `;@` auto-breakpoint marker comment.
    pub auto_breakpoints: Vec<usize>,
    pub diagnostics: Vec<Diagnostic>,
}

impl AssembledProgram {
    #[inline]
    pub fn is_executable_addr(&self, addr: u16) -> bool {
        self.addr_to_line[addr as usize] >= 0
    }

    #[inline]
    pub fn source_line_for_addr(&self, addr: u16) -> Option<usize> {
        let line = self.addr_to_line[addr as usize];
        if line >= 0 {
            Some(line as usize)
        } else {
            None
        }
    }

    #[inline]
    pub fn addr_for_executable_line(&self, line_0based: usize) -> Option<u16> {
        self.line_to_addr.get(line_0based).copied().flatten()
    }

    pub fn label_at_address(&self, addr: u16) -> Option<&str> {
        self.symbols
            .iter()
            .find(|s| s.kind == SymbolKind::Label && s.value == addr)
            .map(|s| s.name.as_str())
    }

    /// Copy all assembled code and data segments into `cpu.ram` without triggering watchpoints or trace.
    pub fn load_into_cpu(&self, cpu: &mut Cpu8085) {
        for seg in &self.segments {
            cpu.load_block(seg.start_addr, &seg.bytes);
        }
    }

    /// Format a clean, printable/exportable Assembler Machine-Code Listing.
    pub fn format_listing(&self) -> String {
        let mut out = String::with_capacity(self.listing.len() * 64 + 256);
        out.push_str("; ZT47-8085-Sim — Assembler Machine-Code Listing\n");
        out.push_str("; Line  Address  Hex Code      Source\n");
        out.push_str("; ----  -------  ------------  ----------------------------------------\n");
        for row in &self.listing {
            let addr_col = match row.address {
                Some(a) if !row.bytes.is_empty() => format!("{:04X}h  ", a),
                Some(a) => format!("{:04X}h  ", a),
                None => "       ".to_string(),
            };
            let mut hex_col = String::new();
            for (idx, &b) in row.bytes.iter().take(4).enumerate() {
                if idx > 0 {
                    hex_col.push(' ');
                }
                hex_col.push_str(&format!("{:02X}", b));
            }
            if row.bytes.len() > 4 {
                hex_col.push('+');
            }
            out.push_str(&format!(
                "{:>5}   {}  {:<12}  {}\n",
                row.line_no, addr_col, hex_col, row.source
            ));
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisasmRow {
    pub marker: &'static str,
    pub address: u16,
    pub bytes_hex: String,
    pub mnemonic: String,
    pub label: Option<String>,
}

/// Disassemble `row_count` sequential instructions around `pc` (typically 24 rows).
/// If `last_exec_addr` immediately precedes `pc`, begins at `last_exec_addr` so `"LAST"` and `"PC"` both appear.
pub fn disassemble_window(
    ram: &[u8; 65_536],
    pc: u16,
    last_exec_addr: Option<u16>,
    program: Option<&AssembledProgram>,
    row_count: usize,
) -> Vec<DisasmRow> {
    let mut start = pc;
    if let Some(prev) = last_exec_addr {
        if prev != pc {
            let len = instruction_length(ram[prev as usize]) as u16;
            if prev.wrapping_add(len) == pc {
                start = prev;
            }
        }
    }

    let mut rows = Vec::with_capacity(row_count);
    let mut cursor = start;
    for _ in 0..row_count {
        let code = ram[cursor as usize];
        let b1 = ram[cursor.wrapping_add(1) as usize];
        let b2 = ram[cursor.wrapping_add(2) as usize];
        let (mnemonic, len) = format_disassembly(code, b1, b2);
        let bytes_hex = match len {
            1 => format!("{:02X}", code),
            2 => format!("{:02X} {:02X}", code, b1),
            _ => format!("{:02X} {:02X} {:02X}", code, b1, b2),
        };
        let marker = if cursor == pc {
            "PC"
        } else if Some(cursor) == last_exec_addr {
            "LAST"
        } else {
            ""
        };
        let label = program
            .and_then(|p| p.label_at_address(cursor))
            .map(|s| s.to_string());
        rows.push(DisasmRow {
            marker,
            address: cursor,
            bytes_hex,
            mnemonic,
            label,
        });
        cursor = cursor.wrapping_add(len as u16);
    }
    rows
}

/// Scan source text for `;@` auto-breakpoint marker comments (returns 0-based target line indices).
pub fn extract_auto_breakpoints(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut out = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim_start();
        if trimmed.starts_with(";@") && i + 1 < lines.len() {
            out.push(i + 1);
        }
    }
    out
}

/// Parse a user-entered 16-bit hex address (accepts `4200`, `4200h`, `4200H`, `0x4200`).
pub fn parse_hex_address(input: &str) -> Result<u16, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Address cannot be empty (expected 0000h–FFFFh).".to_string());
    }
    let clean = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or_else(|| {
            s.strip_suffix('h')
                .or_else(|| s.strip_suffix('H'))
                .unwrap_or(s)
        })
        .trim();
    if clean.is_empty() || clean.len() > 5 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("Invalid hex address '{}' (expected 0000h–FFFFh).", s));
    }
    let val = u32::from_str_radix(clean, 16)
        .map_err(|_| format!("Invalid hex address '{}' (expected 0000h–FFFFh).", s))?;
    if val > 0xFFFF {
        return Err(format!("Address {:X}h exceeds 8085 64 KB range (0000h–FFFFh).", val));
    }
    Ok(val as u16)
}

/// Parse a user-entered 8-bit hex value (`00`..`FF`, optional `0x` or `h`).
pub fn parse_hex_byte(input: &str) -> Result<u8, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Byte value cannot be empty.".to_string());
    }
    let clean = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or_else(|| {
            s.strip_suffix('h')
                .or_else(|| s.strip_suffix('H'))
                .unwrap_or(s)
        })
        .trim();
    if clean.is_empty() || clean.len() > 3 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("Invalid hex byte '{}' (expected 00h–FFh).", s));
    }
    let val = u16::from_str_radix(clean, 16)
        .map_err(|_| format!("Invalid hex byte '{}' (expected 00h–FFh).", s))?;
    if val > 0xFF {
        return Err(format!("Byte {:X}h exceeds 00h–FFh.", val));
    }
    Ok(val as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkMemoryFormat {
    Hex,
    Decimal,
    Text,
}

/// Validate and parse bulk data for the "Write Data to Memory" modal without touching CPU RAM on error.
pub fn parse_bulk_memory_data(
    start_addr: u16,
    format: BulkMemoryFormat,
    data: &str,
) -> Result<Vec<u8>, String> {
    let bytes: Vec<u8> = match format {
        BulkMemoryFormat::Text => {
            if data.is_empty() {
                return Err("Enter at least 1 character of UTF-8 text.".to_string());
            }
            data.as_bytes().to_vec()
        }
        BulkMemoryFormat::Hex => {
            let mut items = Vec::new();
            for tok in data.split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';') {
                if tok.is_empty() {
                    continue;
                }
                let b = parse_hex_byte(tok)?;
                items.push(b);
            }
            if items.is_empty() {
                return Err("Enter one or more hex bytes (e.g. 2A FF 00).".to_string());
            }
            items
        }
        BulkMemoryFormat::Decimal => {
            let mut items = Vec::new();
            for tok in data.split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';') {
                if tok.is_empty() {
                    continue;
                }
                let v: i32 = tok
                    .parse()
                    .map_err(|_| format!("Invalid decimal byte '{}' (expected 0..255).", tok))?;
                if !(0..=255).contains(&v) {
                    return Err(format!("Decimal value {} is out of byte range (0..255).", v));
                }
                items.push(v as u8);
            }
            if items.is_empty() {
                return Err("Enter one or more decimal bytes (e.g. 42, 255, 0).".to_string());
            }
            items
        }
    };

    let end_exclusive = (start_addr as usize) + bytes.len();
    if end_exclusive > 65_536 {
        let max_fit = 65_536usize.saturating_sub(start_addr as usize);
        return Err(format!(
            "{} bytes starting at {:04X}h exceeds FFFFh (at most {} byte{} fit).",
            bytes.len(),
            start_addr,
            max_fit,
            if max_fit == 1 { "" } else { "s" }
        ));
    }
    Ok(bytes)
}

// ============================================================================
// Internal Two-Pass Macro Assembler Implementation
// ============================================================================

#[derive(Clone, Debug)]
enum StmtKind {
    LabelOnly,
    Org(String),
    Equ(String),
    Db(String),
    Ds(String),
    End,
    Instruction {
        code: u8,
        imm: ImmKind,
        operand: Option<String>,
    },
}

#[derive(Clone, Debug)]
struct ParsedStmt {
    line_0based: usize,
    label: Option<String>,
    kind: StmtKind,
    resolved_addr: u16,
    resolved_size: u16,
}

fn is_valid_ident(s: &str) -> bool {
    if s.is_empty() || s.len() >= MAX_IDENTIFIER_LEN {
        return false;
    }
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_' || first == '.') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '$')
}

/// Strip `;` comment outside single/double quotes.
fn strip_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && (in_single || in_double) && i + 1 < bytes.len() {
            let step = line[i + 1..].chars().next().map_or(1, |c| c.len_utf8());
            i += 1 + step;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if b == b';' && !in_single && !in_double {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Split comma-separated items while respecting single/double quotes.
/// Preserves empty items so `db 1,,2` is caught as a syntax error!
fn split_comma_respecting_quotes(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_single = false;
    let mut in_double = false;
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && (in_single || in_double) && i + 1 < bytes.len() {
            let step = s[i + 1..].chars().next().map_or(1, |c| c.len_utf8());
            i += 1 + step;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if b == b',' && !in_single && !in_double {
            parts.push(s[start..i].trim());
            start = i + 1;
        }
        i += 1;
    }
    parts.push(s[start..].trim());
    parts
}

fn parse_single_number_or_char(tok: &str) -> Option<i64> {
    let t = tok.trim();
    if t.is_empty() {
        return None;
    }

    // Character literal: 'A' or '\n'
    if t.len() >= 3 && t.starts_with('\'') && t.ends_with('\'') {
        let inner = &t[1..t.len() - 1];
        let ch = if let Some(esc) = inner.strip_prefix('\\') {
            match esc {
                "n" => '\n',
                "r" => '\r',
                "t" => '\t',
                "0" => '\0',
                "\\" => '\\',
                "'" => '\'',
                "\"" => '"',
                _ => return None,
            }
        } else {
            let mut chars = inner.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            c
        };
        return Some(ch as i64);
    }

    // 0x / 0X hex prefix
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        return i64::from_str_radix(hex, 16).ok();
    }

    let last = t.as_bytes()[t.len() - 1].to_ascii_lowercase();
    let body = &t[..t.len() - 1];

    match last {
        b'h' if !body.is_empty() && body.chars().all(|c| c.is_ascii_hexdigit()) => {
            // Note: callers check symbol table BEFORE calling this for non-digit-leading tokens
            // so a label named `ach` or `fah` wins if defined as a symbol, otherwise `FFh` parses as 0xFF!
            i64::from_str_radix(body, 16).ok()
        }
        b'b' if !body.is_empty() && body.chars().all(|c| c == '0' || c == '1') => {
            i64::from_str_radix(body, 2).ok()
        }
        b'o' | b'q' if !body.is_empty() && body.chars().all(|c| ('0'..='7').contains(&c)) => {
            i64::from_str_radix(body, 8).ok()
        }
        b'd' if !body.is_empty() && body.chars().all(|c| c.is_ascii_digit()) => {
            body.parse::<i64>().ok()
        }
        _ => {
            if t.chars().all(|c| c.is_ascii_digit()) {
                t.parse::<i64>().ok()
            } else {
                None
            }
        }
    }
}

/// Evaluate an arithmetic expression (`term (+|- term)*`, supporting unary `+`/`-`, symbols, `$` current PC, numbers, and `'c'`).
fn eval_expr(expr: &str, sym_map: &HashMap<String, i64>, current_pc: u16) -> Result<i64, String> {
    let s = expr.trim();
    if s.is_empty() {
        return Err("Missing expression".to_string());
    }

    // Tokenize into signed terms separated by top-level `+` or `-` (ignoring `+`/`-` inside `'+'` char literals)
    let mut total: i64 = 0;
    let mut sign: i64 = 1;
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut expect_term = true;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        if expect_term {
            while i < bytes.len()
                && (bytes[i] == b'+' || bytes[i] == b'-' || bytes[i].is_ascii_whitespace())
            {
                if bytes[i] == b'-' {
                    sign = -sign;
                }
                i += 1;
            }
            if i >= bytes.len() {
                return Err(format!("Incomplete expression '{}'", expr));
            }
        }

        // Read one term (either `'...'` char literal or up to next `+`, `-`, or whitespace)
        let term_start = i;
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\'' {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            while i < bytes.len()
                && bytes[i] != b'+'
                && bytes[i] != b'-'
                && !bytes[i].is_ascii_whitespace()
            {
                i += 1;
            }
        }

        let term = s[term_start..i].trim();
        if term.is_empty() {
            return Err(format!("Invalid expression '{}'", expr));
        }

        let val = if term == "$" {
            current_pc as i64
        } else if term.as_bytes()[0].is_ascii_digit() || term.starts_with('\'') {
            parse_single_number_or_char(term)
                .ok_or_else(|| format!("Invalid numeric literal '{}'", term))?
        } else {
            let key = term.to_ascii_lowercase();
            if let Some(&sym_val) = sym_map.get(&key) {
                sym_val
            } else if let Some(hex_val) = parse_single_number_or_char(term) {
                hex_val
            } else {
                return Err(format!("Undefined symbol or invalid value '{}'", term));
            }
        };

        total = total
            .checked_add(sign.saturating_mul(val))
            .ok_or_else(|| format!("Arithmetic overflow in '{}'", expr))?;
        sign = 1;

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() {
            if bytes[i] == b'+' {
                sign = 1;
                i += 1;
                expect_term = true;
            } else if bytes[i] == b'-' {
                sign = -1;
                i += 1;
                expect_term = true;
            } else {
                return Err(format!("Unexpected token in expression '{}'", expr));
            }
        } else {
            expect_term = false;
        }
    }

    if expect_term {
        return Err(format!("Trailing operator in expression '{}'", expr));
    }

    Ok(total)
}

fn expand_db_items(
    raw: &str,
    sym_map: Option<&HashMap<String, i64>>,
    current_pc: u16,
) -> Result<Vec<u8>, String> {
    let parts = split_comma_respecting_quotes(raw);
    if parts.is_empty() {
        return Err("DB requires a comma-separated list of byte values".to_string());
    }
    let mut out = Vec::with_capacity(parts.len());
    for item in parts {
        if item.is_empty() {
            return Err("DB requires a comma-separated list of byte values".to_string());
        }
        if item.len() >= 2 && item.starts_with('"') && item.ends_with('"') {
            let inner = &item[1..item.len() - 1];
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    let Some(esc) = chars.next() else {
                        return Err("Unterminated escape in DB string".to_string());
                    };
                    let b = match esc {
                        'n' => b'\n',
                        'r' => b'\r',
                        't' => b'\t',
                        '0' => 0,
                        '\\' => b'\\',
                        '"' => b'"',
                        '\'' => b'\'',
                        other => other as u8,
                    };
                    out.push(b);
                } else {
                    let mut buf = [0u8; 4];
                    let enc = c.encode_utf8(&mut buf);
                    out.extend_from_slice(enc.as_bytes());
                }
            }
        } else if let Some(map) = sym_map {
            let val = eval_expr(item, map, current_pc)?;
            if !(-128..=255).contains(&val) {
                return Err(format!(
                    "DB byte value {} out of range (-128..255)",
                    val
                ));
            }
            out.push((val as i16 as u16 & 0xFF) as u8);
        } else {
            // Pass 1 size calculation: non-string item always emits 1 byte
            out.push(0);
        }
    }
    Ok(out)
}

fn split_first_token(s: &str) -> (&str, &str) {
    let trimmed = s.trim();
    if let Some(idx) = trimmed.find(|c: char| c.is_ascii_whitespace()) {
        (&trimmed[..idx], trimmed[idx..].trim())
    } else {
        (trimmed, "")
    }
}

fn parse_line(code_no_comment: &str, line_0based: usize) -> Result<Option<ParsedStmt>, Diagnostic> {
    let trimmed = code_no_comment.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let line_1based = line_0based + 1;
    let mut label: Option<String> = None;
    let mut rest = trimmed;

    // 1) Check for `label:` prefix (even without space after `:`, e.g., `start:nop`)
    if let Some(colon_pos) = rest.find(':') {
        // Ensure colon isn't inside quotes
        let prefix = &rest[..colon_pos];
        if !prefix.contains('\'') && !prefix.contains('"') && !prefix.contains(char::is_whitespace)
        {
            if !is_valid_ident(prefix) {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Invalid or too long label".to_string(),
                });
            }
            label = Some(prefix.to_string());
            rest = rest[colon_pos + 1..].trim();
            if rest.is_empty() {
                return Ok(Some(ParsedStmt {
                    line_0based,
                    label,
                    kind: StmtKind::LabelOnly,
                    resolved_addr: 0,
                    resolved_size: 0,
                }));
            }
        }
    }

    let (first_tok, after_first) = split_first_token(rest);

    // 2) Support `NAME EQU value` without colon as well as `NAME: EQU value`
    if label.is_none() && !after_first.is_empty() {
        let (second_tok, after_second) = split_first_token(after_first);
        if second_tok.eq_ignore_ascii_case("equ") {
            if !is_valid_ident(first_tok) {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Invalid or too long EQU symbol name".to_string(),
                });
            }
            if after_second.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "EQU requires a constant value expression".to_string(),
                });
            }
            if after_second.len() >= MAX_OPERAND_LEN {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Operand is too long".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label: Some(first_tok.to_string()),
                kind: StmtKind::Equ(after_second.to_string()),
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
    }

    let op_upper = first_tok.to_ascii_uppercase();
    let operand_str = after_first.trim();
    if operand_str.len() >= MAX_OPERAND_LEN {
        return Err(Diagnostic {
            line: line_1based,
            level: DiagLevel::Error,
            message: "Operand is too long".to_string(),
        });
    }

    // 3) Directives: ORG, EQU, DB, DS, END
    match op_upper.as_str() {
        "ORG" => {
            if operand_str.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "ORG requires an address operand (0000h–FFFFh)".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label,
                kind: StmtKind::Org(operand_str.to_string()),
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
        "EQU" => {
            if label.is_none() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "EQU requires a symbol label (e.g. COUNT: EQU 10)".to_string(),
                });
            }
            if operand_str.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Missing operand for EQU".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label,
                kind: StmtKind::Equ(operand_str.to_string()),
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
        "DB" => {
            if operand_str.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "DB requires a comma-separated list of byte values".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label,
                kind: StmtKind::Db(operand_str.to_string()),
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
        "DS" => {
            if operand_str.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "DS requires a byte count operand (0..500)".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label,
                kind: StmtKind::Ds(operand_str.to_string()),
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
        "END" => {
            if !operand_str.is_empty() {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Extra characters after END directive".to_string(),
                });
            }
            return Ok(Some(ParsedStmt {
                line_0based,
                label,
                kind: StmtKind::End,
                resolved_addr: 0,
                resolved_size: 0,
            }));
        }
        _ => {}
    }

    // 4) CPU Instructions (all 246 documented Intel 8085 opcodes)
    let Some((reg_args, imm_kind)) = lookup_mnemonic_shape(&op_upper) else {
        return Err(Diagnostic {
            line: line_1based,
            level: DiagLevel::Error,
            message: format!("Invalid instruction or directive '{}'", first_tok),
        });
    };

    let total_expected_args = reg_args + usize::from(imm_kind != ImmKind::None);
    let parts: Vec<&str> = if operand_str.is_empty() {
        Vec::new()
    } else {
        split_comma_respecting_quotes(operand_str)
    };

    if total_expected_args == 0 {
        if !parts.is_empty() {
            return Err(Diagnostic {
                line: line_1based,
                level: DiagLevel::Error,
                message: format!("Instruction '{}' takes no operands", op_upper),
            });
        }
        let Some(spec) = lookup_opcode(&op_upper, None, None) else {
            return Err(Diagnostic {
                line: line_1based,
                level: DiagLevel::Error,
                message: format!("Invalid instruction '{}'", op_upper),
            });
        };
        return Ok(Some(ParsedStmt {
            line_0based,
            label,
            kind: StmtKind::Instruction {
                code: spec.code,
                imm: spec.imm,
                operand: None,
            },
            resolved_addr: 0,
            resolved_size: spec.byte_len() as u16,
        }));
    }

    if parts.len() != total_expected_args || parts.iter().any(|p| p.is_empty()) {
        return Err(Diagnostic {
            line: line_1based,
            level: DiagLevel::Error,
            message: if parts.len() < total_expected_args || parts.iter().any(|p| p.is_empty()) {
                format!("Missing operand for '{}'", op_upper)
            } else {
                format!("Extra operands in '{}' instruction", op_upper)
            },
        });
    }

    // Check against unexpected whitespace in register arguments
    let (arg1, arg2, imm_expr) = match (reg_args, imm_kind != ImmKind::None) {
        (1, false) => {
            if parts[0].contains(char::is_whitespace) {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Extra characters in line".to_string(),
                });
            }
            (Some(parts[0]), None, None)
        }
        (2, false) => {
            if parts[0].contains(char::is_whitespace) || parts[1].contains(char::is_whitespace) {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Extra characters in line".to_string(),
                });
            }
            (Some(parts[0]), Some(parts[1]), None)
        }
        (0, true) => (None, None, Some(parts[0].to_string())),
        (1, true) => {
            if parts[0].contains(char::is_whitespace) {
                return Err(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: "Missing or invalid register operand".to_string(),
                });
            }
            (Some(parts[0]), None, Some(parts[1].to_string()))
        }
        _ => unreachable!(),
    };

    let Some(spec) = lookup_opcode(&op_upper, arg1, arg2) else {
        return Err(Diagnostic {
            line: line_1based,
            level: DiagLevel::Error,
            message: format!("Invalid register operand for '{}'", op_upper),
        });
    };

    Ok(Some(ParsedStmt {
        line_0based,
        label,
        kind: StmtKind::Instruction {
            code: spec.code,
            imm: spec.imm,
            operand: imm_expr,
        },
        resolved_addr: 0,
        resolved_size: spec.byte_len() as u16,
    }))
}

/// Assemble 8085 source text in two passes without side effects on any live `Cpu8085`.
/// `load_address` is validated against `0x0000..=0xFFFF` (passed as `i32` so out-of-range inputs report clean diagnostics).
pub fn assemble(source: &str, load_address: i32) -> Result<AssembledProgram, Vec<Diagnostic>> {
    if !(0..=0xFFFF).contains(&load_address) {
        return Err(vec![Diagnostic {
            line: 0,
            level: DiagLevel::Error,
            message: "Load address must be between 0000H and FFFFH".to_string(),
        }]);
    }

    let raw_lines: Vec<&str> = source.split('\n').collect();
    if raw_lines.len() > MAX_SOURCE_LINES {
        return Err(vec![Diagnostic {
            line: MAX_SOURCE_LINES + 1,
            level: DiagLevel::Error,
            message: format!(
                "Source has too many lines (maximum {} lines)",
                MAX_SOURCE_LINES
            ),
        }]);
    }

    let auto_breakpoints = extract_auto_breakpoints(source);
    let mut errors: Vec<Diagnostic> = Vec::new();
    let mut stmts: Vec<ParsedStmt> = Vec::new();

    for (idx, &raw_line) in raw_lines.iter().enumerate() {
        let clean = raw_line.trim_end_matches('\r');
        let no_comment = strip_comment(clean);
        match parse_line(no_comment, idx) {
            Ok(Some(stmt)) => {
                let is_end = matches!(stmt.kind, StmtKind::End);
                stmts.push(stmt);
                if is_end {
                    break;
                }
            }
            Ok(None) => {}
            Err(diag) => errors.push(diag),
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    // Pass 1: Assign addresses and build symbol table
    let mut entry_addr = load_address as u16;
    let mut emitted_any = false;
    let mut cursor: i64 = load_address as i64;
    let mut sym_map: HashMap<String, i64> = HashMap::new();
    let mut symbols: Vec<Symbol> = Vec::new();

    for stmt in &mut stmts {
        let line_1based = stmt.line_0based + 1;

        match &stmt.kind {
            StmtKind::Org(expr) => {
                match eval_expr(expr, &sym_map, (cursor.clamp(0, 0xFFFF)) as u16) {
                    Ok(val) if (0..=0xFFFF).contains(&val) => {
                        if let Some(lbl) = &stmt.label {
                            let key = lbl.to_ascii_lowercase();
                            if sym_map.contains_key(&key) {
                                errors.push(Diagnostic {
                                    line: line_1based,
                                    level: DiagLevel::Error,
                                    message: format!("Redefinition of symbol '{}'", lbl),
                                });
                            } else {
                                sym_map.insert(key, val);
                                symbols.push(Symbol {
                                    name: lbl.clone(),
                                    kind: SymbolKind::Label,
                                    value: val as u16,
                                    size: 0,
                                    line: line_1based,
                                });
                            }
                        }
                        cursor = val;
                        stmt.resolved_addr = val as u16;
                        if !emitted_any {
                            entry_addr = val as u16;
                        }
                    }
                    Ok(val) => errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: format!("ORG address {} out of 0000h–FFFFh range", val),
                    }),
                    Err(msg) => errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: msg,
                    }),
                }
            }
            StmtKind::Equ(expr) => {
                let Some(lbl) = &stmt.label else {
                    continue;
                };
                let key = lbl.to_ascii_lowercase();
                if sym_map.contains_key(&key) {
                    errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: format!("Redefinition of symbol '{}'", lbl),
                    });
                    continue;
                }
                match eval_expr(expr, &sym_map, (cursor.clamp(0, 0xFFFF)) as u16) {
                    Ok(val) if (-32768..=65535).contains(&val) => {
                        let uval = (val as i32 & 0xFFFF) as u16;
                        sym_map.insert(key, val);
                        symbols.push(Symbol {
                            name: lbl.clone(),
                            kind: SymbolKind::Macro,
                            value: uval,
                            size: 0,
                            line: line_1based,
                        });
                    }
                    Ok(val) => errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: format!("EQU constant {} exceeds 16-bit range", val),
                    }),
                    Err(msg) => errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: format!("Invalid EQU value: {}", msg),
                    }),
                }
            }
            StmtKind::LabelOnly | StmtKind::End => {
                if cursor > 0xFFFF {
                    if stmt.label.is_some() {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: "Label address exceeds FFFFh memory boundary".to_string(),
                        });
                    }
                    continue;
                }
                stmt.resolved_addr = cursor as u16;
                if let Some(lbl) = &stmt.label {
                    let key = lbl.to_ascii_lowercase();
                    if sym_map.contains_key(&key) {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: format!("Redefinition of symbol '{}'", lbl),
                        });
                    } else {
                        sym_map.insert(key, cursor);
                        symbols.push(Symbol {
                            name: lbl.clone(),
                            kind: SymbolKind::Label,
                            value: cursor as u16,
                            size: 0,
                            line: line_1based,
                        });
                    }
                }
            }
            StmtKind::Db(raw) => {
                let size = match expand_db_items(raw, None, (cursor.clamp(0, 0xFFFF)) as u16) {
                    Ok(dummy) => dummy.len() as i64,
                    Err(msg) => {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: msg,
                        });
                        continue;
                    }
                };
                if cursor > 0xFFFF || cursor + size > 65_536 {
                    errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: "Program exceeds 8085 memory at this address".to_string(),
                    });
                    continue;
                }
                stmt.resolved_addr = cursor as u16;
                stmt.resolved_size = size as u16;
                if let Some(lbl) = &stmt.label {
                    let key = lbl.to_ascii_lowercase();
                    if sym_map.contains_key(&key) {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: format!("Redefinition of symbol '{}'", lbl),
                        });
                    } else {
                        sym_map.insert(key, cursor);
                        symbols.push(Symbol {
                            name: lbl.clone(),
                            kind: SymbolKind::Variable,
                            value: cursor as u16,
                            size: size as u16,
                            line: line_1based,
                        });
                    }
                }
                cursor += size;
                emitted_any = true;
            }
            StmtKind::Ds(expr) => {
                let count = match eval_expr(expr, &sym_map, (cursor.clamp(0, 0xFFFF)) as u16) {
                    Ok(v) => v,
                    Err(msg) => {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: format!("Invalid DS size: {}", msg),
                        });
                        continue;
                    }
                };
                if !(0..=MAX_DS_BYTES).contains(&count) {
                    errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: format!("DS requires a size from 0 to {} bytes", MAX_DS_BYTES),
                    });
                    continue;
                }
                if cursor > 0xFFFF || cursor + count > 65_536 {
                    errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: "Program exceeds 8085 memory at this address".to_string(),
                    });
                    continue;
                }
                stmt.resolved_addr = cursor as u16;
                stmt.resolved_size = count as u16;
                if let Some(lbl) = &stmt.label {
                    let key = lbl.to_ascii_lowercase();
                    if sym_map.contains_key(&key) {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: format!("Redefinition of symbol '{}'", lbl),
                        });
                    } else {
                        sym_map.insert(key, cursor);
                        symbols.push(Symbol {
                            name: lbl.clone(),
                            kind: SymbolKind::Variable,
                            value: cursor as u16,
                            size: count as u16,
                            line: line_1based,
                        });
                    }
                }
                cursor += count;
                emitted_any = true;
            }
            StmtKind::Instruction { .. } => {
                let size = stmt.resolved_size as i64;
                if cursor > 0xFFFF || cursor + size > 65_536 {
                    errors.push(Diagnostic {
                        line: line_1based,
                        level: DiagLevel::Error,
                        message: "Program exceeds 8085 memory at this address".to_string(),
                    });
                    continue;
                }
                stmt.resolved_addr = cursor as u16;
                if let Some(lbl) = &stmt.label {
                    let key = lbl.to_ascii_lowercase();
                    if sym_map.contains_key(&key) {
                        errors.push(Diagnostic {
                            line: line_1based,
                            level: DiagLevel::Error,
                            message: format!("Redefinition of symbol '{}'", lbl),
                        });
                    } else {
                        sym_map.insert(key, cursor);
                        symbols.push(Symbol {
                            name: lbl.clone(),
                            kind: SymbolKind::Label,
                            value: cursor as u16,
                            size: stmt.resolved_size,
                            line: line_1based,
                        });
                    }
                }
                cursor += size;
                emitted_any = true;
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    // Pass 2: Emit machine code bytes, linker maps, and machine-code listing
    let mut segments: Vec<MemorySegment> = Vec::new();
    let mut total_bytes: usize = 0;
    let mut addr_to_line: Box<[i32; 65_536]> = vec![-1i32; 65_536]
        .into_boxed_slice()
        .try_into()
        .unwrap_or_else(|_| unreachable!());
    let mut line_to_addr: Vec<Option<u16>> = vec![None; raw_lines.len()];
    let mut listing_by_line: Vec<(Option<u16>, Vec<u8>)> = vec![(None, Vec::new()); raw_lines.len()];

    let push_bytes = |segments: &mut Vec<MemorySegment>, addr: u16, data: &[u8]| {
        if data.is_empty() {
            return;
        }
        if let Some(last) = segments.last_mut() {
            let expected_next = (last.start_addr as usize) + last.bytes.len();
            if expected_next == addr as usize {
                last.bytes.extend_from_slice(data);
                return;
            }
        }
        segments.push(MemorySegment {
            start_addr: addr,
            bytes: data.to_vec(),
        });
    };

    for stmt in &stmts {
        let line_1based = stmt.line_0based + 1;
        let addr = stmt.resolved_addr;

        match &stmt.kind {
            StmtKind::Org(_) => {
                listing_by_line[stmt.line_0based].0 = Some(addr);
            }
            StmtKind::Equ(_) | StmtKind::End => {}
            StmtKind::LabelOnly => {
                listing_by_line[stmt.line_0based].0 = Some(addr);
            }
            StmtKind::Db(raw) => match expand_db_items(raw, Some(&sym_map), addr) {
                Ok(bytes) => {
                    total_bytes += bytes.len();
                    push_bytes(&mut segments, addr, &bytes);
                    listing_by_line[stmt.line_0based] = (Some(addr), bytes);
                }
                Err(msg) => errors.push(Diagnostic {
                    line: line_1based,
                    level: DiagLevel::Error,
                    message: msg,
                }),
            },
            StmtKind::Ds(_) => {
                let count = stmt.resolved_size as usize;
                let zeros = vec![0u8; count];
                total_bytes += count;
                push_bytes(&mut segments, addr, &zeros);
                listing_by_line[stmt.line_0based] = (Some(addr), Vec::new());
            }
            StmtKind::Instruction { code, imm, operand } => {
                let mut emitted = Vec::with_capacity(3);
                emitted.push(*code);

                match imm {
                    ImmKind::None => {}
                    ImmKind::Imm8 | ImmKind::Port8 => {
                        let expr = operand.as_deref().unwrap_or("");
                        match eval_expr(expr, &sym_map, addr) {
                            Ok(val) => {
                                let valid = if *imm == ImmKind::Port8 {
                                    (0..=255).contains(&val)
                                } else {
                                    (-128..=255).contains(&val)
                                };
                                if !valid {
                                    errors.push(Diagnostic {
                                        line: line_1based,
                                        level: DiagLevel::Error,
                                        message: format!(
                                            "Operand {} does not fit 8-bit immediate",
                                            val
                                        ),
                                    });
                                    continue;
                                }
                                emitted.push((val as i16 as u16 & 0xFF) as u8);
                            }
                            Err(msg) => {
                                errors.push(Diagnostic {
                                    line: line_1based,
                                    level: DiagLevel::Error,
                                    message: msg,
                                });
                                continue;
                            }
                        }
                    }
                    ImmKind::Imm16 => {
                        let expr = operand.as_deref().unwrap_or("");
                        match eval_expr(expr, &sym_map, addr) {
                            Ok(val) if (-32768..=65535).contains(&val) => {
                                let u16_val = (val as i32 & 0xFFFF) as u16;
                                let [lo, hi] = u16_val.to_le_bytes();
                                emitted.push(lo);
                                emitted.push(hi);
                            }
                            Ok(val) => {
                                errors.push(Diagnostic {
                                    line: line_1based,
                                    level: DiagLevel::Error,
                                    message: format!(
                                        "Operand {} does not fit 16-bit address/immediate",
                                        val
                                    ),
                                });
                                continue;
                            }
                            Err(msg) => {
                                errors.push(Diagnostic {
                                    line: line_1based,
                                    level: DiagLevel::Error,
                                    message: msg,
                                });
                                continue;
                            }
                        }
                    }
                }

                addr_to_line[addr as usize] = stmt.line_0based as i32;
                line_to_addr[stmt.line_0based] = Some(addr);
                total_bytes += emitted.len();
                push_bytes(&mut segments, addr, &emitted);
                listing_by_line[stmt.line_0based] = (Some(addr), emitted);
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut listing = Vec::with_capacity(raw_lines.len());
    for (idx, &raw) in raw_lines.iter().enumerate() {
        let (address, bytes) = listing_by_line[idx].clone();
        listing.push(ListingRow {
            line_no: idx + 1,
            address,
            bytes,
            source: raw.trim_end_matches('\r').to_string(),
        });
    }

    let diagnostics = vec![Diagnostic {
        line: 0,
        level: DiagLevel::Info,
        message: format!(
            "Program assembled successfully ({} bytes at {:04X}h).",
            total_bytes, entry_addr
        ),
    }];

    Ok(AssembledProgram {
        entry_addr,
        segments,
        total_bytes,
        addr_to_line,
        line_to_addr,
        symbols,
        listing,
        auto_breakpoints,
        diagnostics,
    })
}

/// Non-destructive syntax & semantic check (never modifies any `Cpu8085` or active linker state).
pub fn validate(source: &str, load_address: i32) -> Vec<Diagnostic> {
    match assemble(source, load_address) {
        Ok(_) => Vec::new(),
        Err(errs) => errs,
    }
}

/// Non-destructively assemble `source` and verify `cursor_line_0based` has an executable CPU instruction.
/// Returns `Ok((AssembledProgram, target_pc))` only if both assembly succeeds AND `cursor_line_0based` is executable.
pub fn assemble_to_cursor(
    source: &str,
    load_address: i32,
    cursor_line_0based: usize,
) -> Result<(AssembledProgram, u16), Vec<Diagnostic>> {
    let prog = assemble(source, load_address)?;
    if let Some(target_pc) = prog.addr_for_executable_line(cursor_line_0based) {
        Ok((prog, target_pc))
    } else {
        Err(vec![Diagnostic {
            line: cursor_line_0based + 1,
            level: DiagLevel::Error,
            message: "This line has no executable instruction.".to_string(),
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zt47_core::{SliceResult, TraceMode};

    fn run_program_until_halt_or_break(
        src: &str,
        load_addr: i32,
        setup_cpu: impl FnOnce(&mut Cpu8085),
        use_auto_bp: bool,
    ) -> (Cpu8085, AssembledProgram, SliceResult) {
        let prog = assemble(src, load_addr).unwrap_or_else(|e| {
            panic!("Assembly failed: {:?}", e);
        });
        let mut cpu = Cpu8085::new();
        setup_cpu(&mut cpu);
        prog.load_into_cpu(&mut cpu);
        cpu.reg.pc = prog.entry_addr;

        let bp_addrs: Vec<u16> = if use_auto_bp {
            prog.auto_breakpoints
                .iter()
                .filter_map(|&ln| prog.addr_for_executable_line(ln))
                .collect()
        } else {
            Vec::new()
        };

        let mut mode = TraceMode::Run;
        let mut first = true;
        let mut res = SliceResult::More;
        for _ in 0..200 {
            res = cpu.execute_slice(
                10_000,
                &mut mode,
                &mut first,
                |pc| prog.is_executable_addr(pc),
                |pc| bp_addrs.contains(&pc),
            );
            if res != SliceResult::More {
                break;
            }
        }
        (cpu, prog, res)
    }

    #[test]
    fn verify_all_bundled_examples_assemble_and_execute_accurately() {
        assert_eq!(BUNDLED_EXAMPLES.len(), 9);

        // 1. addwithcarry.asm -> 37h - 25h - 1(CY) = 11h
        let (cpu, _, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/addwithcarry.asm"),
            0x4200,
            |_| {},
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        assert_eq!(cpu.reg.a, 0x11);

        // 2. bcd2bin.asm -> BCD 23h -> binary 23 (17h) stored in `bin`
        let (cpu, prog, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/bcd2bin.asm"),
            0x4200,
            |_| {},
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        let bin_sym = prog.symbols.iter().find(|s| s.name == "bin").unwrap();
        assert_eq!(cpu.peek_mem(bin_sym.value), 23);

        // 3. binarysearch.asm -> needle 7 found at index 7 stored at RAM[9]
        let (cpu, _, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/binarysearch.asm"),
            0x4200,
            |_| {},
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        assert_eq!(cpu.peek_mem(9), 7);

        // 4. debugexample.asm -> extracts 2 `;@` auto-breakpoints, detects intentional POP stack imbalance, and pauses at first `;@` with B=45h
        let (cpu, prog, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/debugexample.asm"),
            0x4200,
            |_| {},
            true,
        );
        assert_eq!(prog.auto_breakpoints.len(), 2);
        assert!(matches!(res, SliceResult::PausedBreakpoint(_)));
        assert_eq!(cpu.reg.b, 0x45);
        assert!(cpu.stack_warning.is_some());

        // 5. division.asm -> 7 / 3 -> quotient = 2, remainder = 1
        let (cpu, prog, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/division.asm"),
            0x4200,
            |_| {},
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        let q_addr = prog.symbols.iter().find(|s| s.name == "v_quotient").unwrap().value;
        let r_addr = prog.symbols.iter().find(|s| s.name == "v_remainder").unwrap().value;
        assert_eq!(cpu.peek_mem(q_addr), 2);
        assert_eq!(cpu.peek_mem(r_addr), 1);

        // 6. nqueens.asm -> hits `;@` breakpoint at `ask` with first 8-queens solution [0, 4, 7, 5, 2, 6, 1, 3]!
        let (cpu, prog, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/nqueens.asm"),
            0x4200,
            |_| {},
            true,
        );
        assert_eq!(prog.auto_breakpoints.len(), 1);
        assert!(matches!(res, SliceResult::PausedBreakpoint(_)));
        let board_addr = prog.symbols.iter().find(|s| s.name == "board").unwrap().value;
        let sol: Vec<u8> = (0..8).map(|i| cpu.peek_mem(board_addr + i)).collect();
        assert_eq!(sol, vec![0, 4, 7, 5, 2, 6, 1, 3]);

        // 7. sorting.asm -> sorts 5 elements at decimal address 50 (0x0032..=0x0036)
        let (cpu, _, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/sorting.asm"),
            0x4200,
            |c| c.load_block(50, &[40, 10, 50, 20, 30]),
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        let sorted: Vec<u8> = (0..5).map(|i| cpu.peek_mem(50 + i)).collect();
        assert_eq!(sorted, vec![10, 20, 30, 40, 50]);

        // 8. sumofnumbers.asm -> sums elements from address 50 until 00 sentinel into 0080h/0081h
        let (cpu, _, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/sumofnumbers.asm"),
            0x4200,
            |c| c.load_block(50, &[200, 100, 50, 0]),
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        assert_eq!(cpu.peek_mem16(0x0080), 350);

        // 9. swaphex.asm -> swaps nibbles of 91h -> 19h in A
        let (cpu, _, res) = run_program_until_halt_or_break(
            include_str!("../../../doc/examples/swaphex.asm"),
            0x4200,
            |_| {},
            false,
        );
        assert_eq!(res, SliceResult::Halted);
        assert_eq!(cpu.reg.a, 0x19);
    }

    #[test]
    fn verify_malformed_inputs_limits_and_non_destructive_cursor() {
        // Malformed DB list `db 1,,2`
        let errs = validate("hlt\ndb 1,,2", 0x4200);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].line, 2);

        // Missing operand on line 1
        let errs = validate("mvi a,\njmp undefined\n", 0x4200);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].line, 1);

        // Out-of-range immediate AND undefined label in pass 2 -> both errors collected!
        let errs = validate("mvi a,256\njmp undefined\n", 0x4200);
        assert_eq!(errs.len(), 2);
        assert_eq!(errs[0].line, 1);
        assert_eq!(errs[1].line, 2);

        // Load limits
        assert_eq!(validate("hlt", -1).len(), 1);
        assert_eq!(validate("hlt", 0x10000).len(), 1);
        assert_eq!(validate("mvi a, 1", 0xFFFF).len(), 1);

        // Full 65,536-byte memory span via 131 x `ds 500` + `ds 35` + `hlt` at FFFFh
        let mut full_src = String::new();
        for _ in 0..131 {
            full_src.push_str("ds 500\n");
        }
        full_src.push_str("ds 35\nhlt");
        let full_prog = assemble(&full_src, 0).expect("64 KB program must assemble");
        assert_eq!(full_prog.total_bytes, 65_536);
        assert_eq!(full_prog.source_line_for_addr(0xFFFF), Some(132));
        let mut cpu = Cpu8085::new();
        full_prog.load_into_cpu(&mut cpu);
        assert_eq!(cpu.peek_mem(0xFFFF), 0x76);

        // Identifier, operand, and line count limits
        let long_ident = format!("{}: hlt", "a".repeat(MAX_IDENTIFIER_LEN));
        assert_eq!(validate(&long_ident, 0).len(), 1);
        let long_op = format!("db {}", "1,".repeat(MAX_OPERAND_LEN));
        assert_eq!(validate(&long_op, 0).len(), 1);
        let too_many_lines = "\n".repeat(MAX_SOURCE_LINES);
        let line_err = validate(&too_many_lines, 0);
        assert_eq!(line_err.len(), 1);
        assert_eq!(line_err[0].line, MAX_SOURCE_LINES + 1);

        // Assemble-to-cursor rejects comment, DB, and DS lines while succeeding on executable line
        let candidate = "; header comment\nval: db 10h, 20h\nbuf: ds 4\nmvi a, 1\nhlt";
        for non_exec in 0..3 {
            let err = assemble_to_cursor(candidate, 0x4300, non_exec).err().unwrap();
            assert_eq!(err.len(), 1);
            assert_eq!(err[0].line, non_exec + 1);
        }
        let (_, dest) = assemble_to_cursor(candidate, 0x4300, 3).expect("line 3 executable");
        assert_eq!(dest, 0x4306);

        // ORG, standalone labels, char literals, strings, and arithmetic expressions
        let advanced = "ORG 2000h\nBASE EQU 10h\nMSG: DB \"AZ\", '!', BASE+5\nLOOP:\n  LDA MSG+2\n  HLT\n  END\n  INVALID_AFTER_END";
        let adv_prog = assemble(advanced, 0x0000).expect("ORG/EQU/char/string/END must assemble");
        assert_eq!(adv_prog.entry_addr, 0x2000);
        let mut cpu = Cpu8085::new();
        adv_prog.load_into_cpu(&mut cpu);
        cpu.reg.pc = adv_prog.entry_addr + 4; // LOOP:
        assert_eq!(cpu.step_one(), Ok(false));
        assert_eq!(cpu.reg.a, b'!');
        assert!(adv_prog.format_listing().contains("2004h"));
    }

    #[test]
    fn verify_bulk_memory_parser_and_bounds() {
        assert!(parse_bulk_memory_data(0xFFFF, BulkMemoryFormat::Hex, "2A FF").is_err());
        assert!(parse_bulk_memory_data(0xFFFF, BulkMemoryFormat::Decimal, "256").is_err());
        assert_eq!(
            parse_bulk_memory_data(0xFFFE, BulkMemoryFormat::Decimal, "42, 255").unwrap(),
            vec![0x2A, 0xFF]
        );
        assert_eq!(
            parse_bulk_memory_data(0xFFFF, BulkMemoryFormat::Hex, "10h").unwrap(),
            vec![0x10]
        );
        assert_eq!(
            parse_bulk_memory_data(0x0120, BulkMemoryFormat::Text, "Hi\n\u{00e9}").unwrap(),
            vec![b'H', b'i', b'\n', 0xC3, 0xA9]
        );
    }

    #[test]
    fn fuzz_5000_adversarial_malformed_asm_inputs_zero_panics() {
        let corpus = [
            "",
            ":",
            ":::",
            ";@",
            ";@\n",
            "\"unterminated",
            "'unterminated",
            "db \"\\\"",
            "db '\\'",
            "db 1,,2,",
            "ds -1",
            "ds 501",
            "ds 99999999999999999999999999999",
            "org -50",
            "org 10000h",
            "equ 10",
            "a: equ a + 1",
            "mov a, b, c",
            "mov ,",
            "lxi sp,",
            "mvi m, 'ab'",
            "jmp $+999999",
            "add \u{0627}\u{0644}\u{0633}\u{0644}\u{0627}\u{0645}",
            "lbl_\u{1f680}: db \"\u{1f680}\\n\", '\\'",
            "rst 8",
            "in 256",
            "out -1",
        ];
        for s in corpus {
            let _ = validate(s, 0x4200);
            let _ = assemble_to_cursor(s, 0x4200, 0);
        }

        // Deterministic PRNG xorshift64 generating 5,000 random ASCII + UTF-8 + token soup inputs
        let mut seed: u64 = 0x5A54_3437_8085_CAFE;
        let tokens = [
            "mov", "mvi", "lxi", "db", "ds", "org", "equ", "end", "hlt", "call", "ret", "a", "b",
            "m", "psw", "sp", ":", ",", ";", ";@", "+", "-", "$", "'A'", "'\\'", "\"hi\\\"",
            "0FFh", "1010b", "77q", "0x1234", "\n", " ", "\t", "\u{00e9}", "\u{1f525}",
        ];
        for _ in 0..5_000 {
            let mut s = String::with_capacity(64);
            let count = ((seed >> 11) % 14) + 1;
            for _ in 0..count {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let pick = (seed as usize) % tokens.len();
                s.push_str(tokens[pick]);
            }
            let load = ((seed as i32) & 0x1FFFF) - 256;
            let _ = validate(&s, load);
        }
    }
}
