use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimSubMode {
    Normal,
    Insert,
    Replace,
    Visual,
    VisualLine,
    Command,
    SearchForward,
    SearchBackward,
}

impl VimSubMode {
    pub const fn badge_label(self) -> &'static str {
        match self {
            VimSubMode::Normal => "NORMAL",
            VimSubMode::Insert => "INSERT",
            VimSubMode::Replace => "REPLACE",
            VimSubMode::Visual => "VISUAL",
            VimSubMode::VisualLine => "V-LINE",
            VimSubMode::Command => "COMMAND",
            VimSubMode::SearchForward | VimSubMode::SearchBackward => "SEARCH",
        }
    }

    pub const fn is_command_bar(self) -> bool {
        matches!(
            self,
            VimSubMode::Command | VimSubMode::SearchForward | VimSubMode::SearchBackward
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
    Upper,
    Lower,
    Comment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindKind {
    ForwardOn,
    BackwardOn,
    ForwardTill,
    BackwardTill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingState {
    None,
    FindChar(FindKind),
    ReplaceChar,
    GPrefix,
    TextObject { inner: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VimHostCommand {
    Undo,
    Redo,
    Save(Option<String>),
    Quit { force: bool, save_first: bool },
    NewFile,
    OpenDialog,
    Assemble,
    Execute,
    StartDebug,
    StopDebug,
    ToggleBreakpoint,
    ClearBreakpoints,
    ShowListing,
    ResetAll,
    OpenHelp,
    DisableVimMode,
}

#[derive(Default)]
pub struct VimStepOutcome {
    pub text_changed: bool,
    pub start_insert_coalesce: bool,
    pub finish_insert_coalesce: bool,
    pub clipboard_yank: Option<String>,
    pub scroll_to_line: Option<usize>,
    pub host_cmd: Option<VimHostCommand>,
}

pub struct VimState {
    pub mode: VimSubMode,
    pub cursor: usize,
    pub visual_anchor: usize,
    pub sticky_col: usize,

    // Pending operator / count / multi-key sequence in Normal/Visual mode
    count1: usize,
    count2: usize,
    operator: Option<Operator>,
    pending: PendingState,

    // Yank register
    pub yank_text: String,
    pub yank_linewise: bool,

    // Search & Find state
    pub last_search: String,
    pub last_search_forward: bool,
    last_char_find: Option<(FindKind, char)>,

    // Inline `:` / `/` / `?` bar
    pub cmd_input: String,
    pub status_msg: String,

    // Dot-repeat (`.`) recording
    recording_keys: Vec<char>,
    recording_active: bool,
    recording_entered_insert: bool,
    insert_typed: String,
    last_repeat_keys: Vec<char>,
    last_repeat_insert: String,
    replaying_dot: bool,
}

impl Default for VimState {
    fn default() -> Self {
        Self::new()
    }
}

impl VimState {
    pub fn new() -> Self {
        Self {
            mode: VimSubMode::Normal,
            cursor: 0,
            visual_anchor: 0,
            sticky_col: 0,
            count1: 0,
            count2: 0,
            operator: None,
            pending: PendingState::None,
            yank_text: String::new(),
            yank_linewise: false,
            last_search: String::new(),
            last_search_forward: true,
            last_char_find: None,
            cmd_input: String::new(),
            status_msg: String::new(),
            recording_keys: Vec::new(),
            recording_active: false,
            recording_entered_insert: false,
            insert_typed: String::new(),
            last_repeat_keys: Vec::new(),
            last_repeat_insert: String::new(),
            replaying_dot: false,
        }
    }

    pub fn reset_to_normal(&mut self, source: &str) {
        self.mode = VimSubMode::Normal;
        self.clear_pending();
        self.cmd_input.clear();
        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let (ln, col) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
        self.cursor = clamp_normal_col(&bounds, ln, col);
        self.sticky_col = col;
    }

    fn clear_pending(&mut self) {
        self.count1 = 0;
        self.count2 = 0;
        self.operator = None;
        self.pending = PendingState::None;
    }

    fn cancel_recording(&mut self) {
        if !self.replaying_dot {
            self.recording_keys.clear();
            self.recording_active = false;
            self.recording_entered_insert = false;
            self.insert_typed.clear();
        }
    }

    fn commit_recording(&mut self) {
        if !self.replaying_dot && self.recording_active && !self.recording_keys.is_empty() {
            self.last_repeat_keys = self.recording_keys.clone();
            self.last_repeat_insert = self.insert_typed.clone();
        }
        if !self.replaying_dot {
            self.recording_keys.clear();
            self.recording_active = false;
            self.recording_entered_insert = false;
            self.insert_typed.clear();
        }
    }

    pub fn record_insert_text(&mut self, text: &str) {
        if self.recording_entered_insert && !self.replaying_dot {
            self.insert_typed.push_str(text);
        }
    }

    pub fn record_insert_backspace(&mut self) {
        if self.recording_entered_insert && !self.replaying_dot {
            self.insert_typed.pop();
        }
    }

    fn effective_count(&self) -> usize {
        let c1 = if self.count1 == 0 { 1 } else { self.count1 };
        let c2 = if self.count2 == 0 { 1 } else { self.count2 };
        c1.saturating_mul(c2).clamp(1, 9_999)
    }

    fn has_explicit_count(&self) -> bool {
        self.count1 > 0 || self.count2 > 0
    }

    /// Format any pending key sequence (e.g. `2d`, `g`, `ci`) for live status display.
    pub fn pending_display(&self) -> String {
        let mut s = String::new();
        if self.count1 > 0 {
            s.push_str(&self.count1.to_string());
        }
        if let Some(op) = self.operator {
            s.push_str(match op {
                Operator::Delete => "d",
                Operator::Change => "c",
                Operator::Yank => "y",
                Operator::Indent => ">",
                Operator::Outdent => "<",
                Operator::Upper => "gU",
                Operator::Lower => "gu",
                Operator::Comment => "gc",
            });
        }
        if self.count2 > 0 {
            s.push_str(&self.count2.to_string());
        }
        match self.pending {
            PendingState::None => {}
            PendingState::FindChar(FindKind::ForwardOn) => s.push('f'),
            PendingState::FindChar(FindKind::BackwardOn) => s.push('F'),
            PendingState::FindChar(FindKind::ForwardTill) => s.push('t'),
            PendingState::FindChar(FindKind::BackwardTill) => s.push('T'),
            PendingState::ReplaceChar => s.push('r'),
            PendingState::GPrefix => s.push('g'),
            PendingState::TextObject { inner: true } => s.push('i'),
            PendingState::TextObject { inner: false } => s.push('a'),
        }
        s
    }

    /// Return the active visual selection character range `[min..max_exclusive]` for `egui::TextEdit`.
    pub fn visual_char_selection(&self, source: &str) -> Option<(usize, usize)> {
        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        match self.mode {
            VimSubMode::Visual => {
                let a = self.visual_anchor.min(chars.len());
                let b = self.cursor.min(chars.len());
                if a <= b {
                    let end = (b + 1).min(chars.len());
                    Some((a, end))
                } else {
                    let start_anchor = (a + 1).min(chars.len());
                    Some((start_anchor, b))
                }
            }
            VimSubMode::VisualLine => {
                let (la, _) = pos_to_line_col(&bounds, self.visual_anchor.min(chars.len()));
                let (lb, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
                let min_l = la.min(lb);
                let max_l = la.max(lb);
                let start = bounds[min_l].0;
                let end = bounds[max_l].1;
                if la <= lb {
                    Some((start, end))
                } else {
                    Some((end, start))
                }
            }
            _ => None,
        }
    }

    /// Leave Insert or Replace mode back to Normal mode (stepping left 1 char on current line).
    pub fn exit_insert_to_normal(&mut self, source: &str) -> VimStepOutcome {
        let mut out = VimStepOutcome::default();
        if matches!(self.mode, VimSubMode::Insert | VimSubMode::Replace) {
            out.finish_insert_coalesce = true;
            if self.recording_entered_insert {
                self.commit_recording();
            }
        }
        self.mode = VimSubMode::Normal;
        self.clear_pending();
        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let (ln, col) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
        let new_col = col.saturating_sub(1);
        self.cursor = clamp_normal_col(&bounds, ln, new_col);
        self.sticky_col = self.cursor.saturating_sub(bounds[ln].0);
        out
    }

    /// Handle character replacement in `REPLACE` (`R`) mode.
    pub fn handle_replace_text(&mut self, source: &mut String, inserted: &str) -> VimStepOutcome {
        let mut out = VimStepOutcome::default();
        if inserted.is_empty() {
            return out;
        }
        let mut chars: Vec<char> = source.chars().collect();
        self.cursor = self.cursor.min(chars.len());
        for ch in inserted.chars() {
            if ch == '\n' {
                chars.insert(self.cursor, '\n');
                self.cursor += 1;
            } else if self.cursor < chars.len() && chars[self.cursor] != '\n' {
                chars[self.cursor] = ch;
                self.cursor += 1;
            } else {
                chars.insert(self.cursor, ch);
                self.cursor += 1;
            }
        }
        *source = chars.into_iter().collect();
        out.text_changed = true;
        out
    }

    /// Handle Escape key in Normal / Visual / Command modes.
    pub fn handle_escape(&mut self, source: &str) -> VimStepOutcome {
        self.clear_pending();
        self.cancel_recording();
        self.cmd_input.clear();
        self.status_msg.clear();
        if self.mode != VimSubMode::Normal {
            self.mode = VimSubMode::Normal;
            let chars: Vec<char> = source.chars().collect();
            let bounds = line_bounds(&chars);
            let (ln, col) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
            self.cursor = clamp_normal_col(&bounds, ln, col);
            self.sticky_col = self.cursor.saturating_sub(bounds[ln].0);
        }
        VimStepOutcome::default()
    }

    /// Submit the active `:`, `/`, or `?` command bar.
    pub fn submit_command_bar(&mut self, source: &mut String) -> VimStepOutcome {
        let mut out = VimStepOutcome::default();
        let mode = self.mode;
        let raw = self.cmd_input.clone();
        self.cmd_input.clear();
        self.mode = VimSubMode::Normal;

        match mode {
            VimSubMode::SearchForward | VimSubMode::SearchBackward => {
                let forward = mode == VimSubMode::SearchForward;
                if !raw.is_empty() {
                    self.last_search = raw;
                }
                self.last_search_forward = forward;
                self.jump_search(source, forward, 1, &mut out);
            }
            VimSubMode::Command => {
                self.execute_ex_command(source, raw.trim(), &mut out);
            }
            _ => {}
        }
        out
    }

    fn execute_ex_command(&mut self, source: &mut String, cmd: &str, out: &mut VimStepOutcome) {
        let cmd = cmd.trim_start_matches(':').trim();
        if cmd.is_empty() {
            return;
        }

        // `:$` -> last line
        if cmd == "$" {
            let chars: Vec<char> = source.chars().collect();
            let bounds = line_bounds(&chars);
            let last_ln = bounds.len().saturating_sub(1);
            self.cursor = first_non_blank(&chars, bounds[last_ln]);
            self.sticky_col = self.cursor.saturating_sub(bounds[last_ln].0);
            out.scroll_to_line = Some(last_ln);
            return;
        }

        // `:<line_number>` -> jump to 1-based line
        if let Ok(line1) = cmd.parse::<usize>() {
            let chars: Vec<char> = source.chars().collect();
            let bounds = line_bounds(&chars);
            let target = line1.saturating_sub(1).min(bounds.len().saturating_sub(1));
            self.cursor = first_non_blank(&chars, bounds[target]);
            self.sticky_col = self.cursor.saturating_sub(bounds[target].0);
            out.scroll_to_line = Some(target);
            self.status_msg = format!("Line {}", target + 1);
            return;
        }

        // Substitute `:s/pat/rep/[g]` or `:%s/pat/rep/[g]`
        if let Some(rest) = cmd.strip_prefix("%s").or_else(|| cmd.strip_prefix('s')) {
            let whole_file = cmd.starts_with("%s");
            if let Some(delim) = rest.chars().next() {
                if !delim.is_alphanumeric() && !delim.is_whitespace() {
                    self.run_substitute(source, &rest[delim.len_utf8()..], delim, whole_file, out);
                    return;
                }
            }
        }

        // Split verb + optional argument
        let mut parts = cmd.splitn(2, char::is_whitespace);
        let verb = parts.next().unwrap_or("");
        let arg = parts.next().map(|s| s.trim()).filter(|s| !s.is_empty());

        match verb {
            "w" | "write" | "wa" => {
                out.host_cmd = Some(VimHostCommand::Save(arg.map(|s| s.to_string())));
            }
            "q" | "quit" => {
                out.host_cmd = Some(VimHostCommand::Quit {
                    force: false,
                    save_first: false,
                });
            }
            "q!" | "quit!" => {
                out.host_cmd = Some(VimHostCommand::Quit {
                    force: true,
                    save_first: false,
                });
            }
            "wq" | "wq!" | "x" | "xit" => {
                out.host_cmd = Some(VimHostCommand::Quit {
                    force: false,
                    save_first: true,
                });
            }
            "e" | "edit" => {
                out.host_cmd = Some(VimHostCommand::OpenDialog);
            }
            "enew" | "new" => {
                out.host_cmd = Some(VimHostCommand::NewFile);
            }
            "u" | "undo" => {
                out.host_cmd = Some(VimHostCommand::Undo);
            }
            "red" | "redo" => {
                out.host_cmd = Some(VimHostCommand::Redo);
            }
            "asm" | "assemble" | "make" => {
                out.host_cmd = Some(VimHostCommand::Assemble);
            }
            "run" | "exe" | "exec" | "execute" => {
                out.host_cmd = Some(VimHostCommand::Execute);
            }
            "dbg" | "debug" => {
                out.host_cmd = Some(VimHostCommand::StartDebug);
            }
            "stop" => {
                out.host_cmd = Some(VimHostCommand::StopDebug);
            }
            "bp" | "break" => {
                out.host_cmd = Some(VimHostCommand::ToggleBreakpoint);
            }
            "clearbp" | "bclear" => {
                out.host_cmd = Some(VimHostCommand::ClearBreakpoints);
            }
            "list" | "listing" => {
                out.host_cmd = Some(VimHostCommand::ShowListing);
            }
            "reset" => {
                out.host_cmd = Some(VimHostCommand::ResetAll);
            }
            "h" | "help" => {
                out.host_cmd = Some(VimHostCommand::OpenHelp);
            }
            "novim" => {
                out.host_cmd = Some(VimHostCommand::DisableVimMode);
            }
            "vim" if matches!(arg, Some("off") | Some("0") | Some("false")) => {
                out.host_cmd = Some(VimHostCommand::DisableVimMode);
            }
            "noh" | "nohlsearch" => {
                self.status_msg.clear();
            }
            _ => {
                self.status_msg = format!("Unknown command ':{}' (try :w, :q, :%s/a/b/g, :asm, :run, :dbg, :bp, :novim)", cmd);
            }
        }
    }

    fn run_substitute(
        &mut self,
        source: &mut String,
        body: &str,
        delim: char,
        whole_file: bool,
        out: &mut VimStepOutcome,
    ) {
        let segs: Vec<&str> = body.split(delim).collect();
        if segs.len() < 2 {
            self.status_msg = "Invalid substitute syntax (use :s/old/new/g or :%s/old/new/g)".to_string();
            return;
        }
        let pat = segs[0];
        let rep = segs[1];
        let flags = segs.get(2).copied().unwrap_or("");
        let global = flags.contains('g');
        if pat.is_empty() {
            self.status_msg = "Empty substitute pattern".to_string();
            return;
        }

        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let (cur_ln, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));

        let mut lines: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
        let range = if whole_file {
            0..lines.len()
        } else {
            cur_ln..(cur_ln + 1).min(lines.len())
        };

        let mut replacements = 0usize;
        for line in &mut lines[range] {
            if line.contains(pat) {
                if global {
                    let c = line.matches(pat).count();
                    replacements += c;
                    *line = line.replace(pat, rep);
                } else {
                    replacements += 1;
                    *line = line.replacen(pat, rep, 1);
                }
            }
        }

        if replacements > 0 {
            *source = lines.join("\n");
            let new_chars: Vec<char> = source.chars().collect();
            let new_bounds = line_bounds(&new_chars);
            let safe_ln = cur_ln.min(new_bounds.len().saturating_sub(1));
            self.cursor = clamp_normal_col(&new_bounds, safe_ln, self.sticky_col);
            out.text_changed = true;
            self.status_msg = format!("{} substitution(s)", replacements);
        } else {
            self.status_msg = format!("Pattern not found: {}", pat);
        }
    }

    /// Process a single character key in `NORMAL`, `VISUAL`, or `VISUAL LINE` mode.
    pub fn handle_normal_or_visual_key(&mut self, source: &mut String, ch: char) -> VimStepOutcome {
        let mut out = VimStepOutcome::default();
        self.status_msg.clear();

        // Dot repeat (`.`) in Normal mode with no pending state
        if self.mode == VimSubMode::Normal
            && self.operator.is_none()
            && self.pending == PendingState::None
            && !self.has_explicit_count()
            && ch == '.'
        {
            if !self.last_repeat_keys.is_empty() {
                let keys = self.last_repeat_keys.clone();
                let ins = self.last_repeat_insert.clone();
                self.replaying_dot = true;
                for k in keys {
                    let step = self.handle_normal_or_visual_key(source, k);
                    out.text_changed |= step.text_changed;
                }
                if self.mode == VimSubMode::Insert {
                    if !ins.is_empty() {
                        let mut chars: Vec<char> = source.chars().collect();
                        let pos = self.cursor.min(chars.len());
                        let ins_chars: Vec<char> = ins.chars().collect();
                        let n = ins_chars.len();
                        chars.splice(pos..pos, ins_chars);
                        self.cursor = pos + n;
                        *source = chars.into_iter().collect();
                        out.text_changed = true;
                    }
                    let _ = self.exit_insert_to_normal(source);
                }
                self.replaying_dot = false;
            }
            return out;
        }

        if !self.replaying_dot && self.recording_active {
            self.recording_keys.push(ch);
        }

        // 1. Handle multi-key pending states (`f{c}`, `r{c}`, `g...`, `iw`/`aw`)
        match self.pending {
            PendingState::ReplaceChar => {
                self.pending = PendingState::None;
                if ch == '\n' || ch == '\r' {
                    self.clear_pending();
                    self.cancel_recording();
                    return out;
                }
                let count = self.effective_count();
                self.clear_pending();
                let mut chars: Vec<char> = source.chars().collect();
                let bounds = line_bounds(&chars);
                let (ln, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
                let (_, line_end) = bounds[ln];
                if self.cursor + count <= line_end {
                    for idx in self.cursor..(self.cursor + count) {
                        chars[idx] = ch;
                    }
                    self.cursor = (self.cursor + count.saturating_sub(1)).min(line_end.saturating_sub(1));
                    self.sticky_col = self.cursor.saturating_sub(bounds[ln].0);
                    *source = chars.into_iter().collect();
                    out.text_changed = true;
                    self.commit_recording();
                } else {
                    self.cancel_recording();
                }
                return out;
            }
            PendingState::FindChar(kind) => {
                self.pending = PendingState::None;
                self.last_char_find = Some((kind, ch));
                let count = self.effective_count();
                self.apply_char_find(source, kind, ch, count, &mut out);
                return out;
            }
            PendingState::GPrefix => {
                self.pending = PendingState::None;
                return self.handle_g_subcommand(source, ch, &mut out);
            }
            PendingState::TextObject { inner } => {
                self.pending = PendingState::None;
                self.apply_text_object(source, inner, ch, &mut out);
                return out;
            }
            PendingState::None => {}
        }

        // 2. Numeric count accumulation (`1..9`, or `0` once digits have started)
        if ch.is_ascii_digit() {
            let d = (ch as u8 - b'0') as usize;
            if self.operator.is_some() {
                if d > 0 || self.count2 > 0 {
                    self.count2 = (self.count2.saturating_mul(10) + d).min(9_999);
                    if !self.replaying_dot && !self.recording_active {
                        self.recording_active = true;
                        self.recording_keys.push(ch);
                    }
                    return out;
                }
            } else if d > 0 || self.count1 > 0 {
                self.count1 = (self.count1.saturating_mul(10) + d).min(9_999);
                if !self.replaying_dot && !self.recording_active {
                    self.recording_active = true;
                    self.recording_keys.push(ch);
                }
                return out;
            }
        }

        // 3. Visual & Visual-Line specific operators / toggles
        if matches!(self.mode, VimSubMode::Visual | VimSubMode::VisualLine) {
            if let Some(handled) = self.try_handle_visual_command(source, ch, &mut out) {
                return handled;
            }
        }

        // 4. Text object prefix (`i` / `a`) when an operator is pending or in Visual mode!
        if (self.operator.is_some() || matches!(self.mode, VimSubMode::Visual | VimSubMode::VisualLine))
            && (ch == 'i' || ch == 'a')
        {
            self.pending = PendingState::TextObject { inner: ch == 'i' };
            return out;
        }

        // 5. Double-operator line shortcuts (`dd`, `cc`, `yy`, `>>`, `<<`, `gUU`, `guu`, `gcc`)
        if let Some(op) = self.operator {
            let is_line_double = matches!(
                (op, ch),
                (Operator::Delete, 'd')
                    | (Operator::Change, 'c')
                    | (Operator::Yank, 'y')
                    | (Operator::Indent, '>')
                    | (Operator::Outdent, '<')
                    | (Operator::Upper, 'U')
                    | (Operator::Lower, 'u')
                    | (Operator::Comment, 'c')
            );
            if is_line_double {
                let count = self.effective_count();
                self.clear_pending();
                self.apply_linewise_operator(source, op, count, &mut out);
                return out;
            }
        }

        // 6. Start a Normal-mode operator (`d`, `c`, `y`, `>`, `<`)
        if self.mode == VimSubMode::Normal && self.operator.is_none() {
            let op_opt = match ch {
                'd' => Some(Operator::Delete),
                'c' => Some(Operator::Change),
                'y' => Some(Operator::Yank),
                '>' => Some(Operator::Indent),
                '<' => Some(Operator::Outdent),
                _ => None,
            };
            if let Some(op) = op_opt {
                if !self.replaying_dot && !self.recording_active && op != Operator::Yank {
                    self.recording_active = true;
                    self.recording_keys.push(ch);
                }
                self.operator = Some(op);
                return out;
            }
        }

        // 7. `g` prefix (`gg`, `gU`, `gu`, `gc`)
        if ch == 'g' {
            self.pending = PendingState::GPrefix;
            return out;
        }

        // 8. `f`, `F`, `t`, `T` character find
        match ch {
            'f' => {
                self.pending = PendingState::FindChar(FindKind::ForwardOn);
                return out;
            }
            'F' => {
                self.pending = PendingState::FindChar(FindKind::BackwardOn);
                return out;
            }
            't' => {
                self.pending = PendingState::FindChar(FindKind::ForwardTill);
                return out;
            }
            'T' => {
                self.pending = PendingState::FindChar(FindKind::BackwardTill);
                return out;
            }
            ';' | ',' => {
                if let Some((orig_kind, target_ch)) = self.last_char_find {
                    let kind = if ch == ';' {
                        orig_kind
                    } else {
                        invert_find_kind(orig_kind)
                    };
                    let count = self.effective_count();
                    self.apply_char_find(source, kind, target_ch, count, &mut out);
                } else {
                    self.clear_pending();
                    self.cancel_recording();
                }
                return out;
            }
            _ => {}
        }

        // 9. Motions (work identically in Normal, Operator-Pending, Visual, and Visual-Line!)
        if self.try_apply_motion(source, ch, &mut out) {
            return out;
        }

        // 10. Normal-mode standalone commands
        if self.mode == VimSubMode::Normal && self.operator.is_none() {
            self.handle_normal_standalone(source, ch, &mut out);
        } else {
            self.clear_pending();
            self.cancel_recording();
        }

        out
    }

    fn handle_g_subcommand(
        &mut self,
        source: &mut String,
        ch: char,
        out: &mut VimStepOutcome,
    ) -> VimStepOutcome {
        match ch {
            'g' => {
                // `gg` or `[count]gg`
                let chars: Vec<char> = source.chars().collect();
                let bounds = line_bounds(&chars);
                let target_line = if self.has_explicit_count() {
                    self.effective_count()
                        .saturating_sub(1)
                        .min(bounds.len().saturating_sub(1))
                } else {
                    0
                };
                if let Some(op) = self.operator.take() {
                    let (cur_ln, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
                    self.clear_pending();
                    let min_l = cur_ln.min(target_line);
                    let max_l = cur_ln.max(target_line);
                    self.cursor = bounds[min_l].0;
                    self.apply_linewise_operator(source, op, max_l - min_l + 1, out);
                } else {
                    self.clear_pending();
                    self.cursor = first_non_blank(&chars, bounds[target_line]);
                    self.sticky_col = self.cursor.saturating_sub(bounds[target_line].0);
                    out.scroll_to_line = Some(target_line);
                }
            }
            'U' if self.mode == VimSubMode::Normal && self.operator.is_none() => {
                if !self.replaying_dot && !self.recording_active {
                    self.recording_active = true;
                    self.recording_keys.extend(['g', 'U']);
                }
                self.operator = Some(Operator::Upper);
            }
            'u' if self.mode == VimSubMode::Normal && self.operator.is_none() => {
                if !self.replaying_dot && !self.recording_active {
                    self.recording_active = true;
                    self.recording_keys.extend(['g', 'u']);
                }
                self.operator = Some(Operator::Lower);
            }
            'c' if self.mode == VimSubMode::Normal && self.operator.is_none() => {
                if !self.replaying_dot && !self.recording_active {
                    self.recording_active = true;
                    self.recording_keys.extend(['g', 'c']);
                }
                self.operator = Some(Operator::Comment);
            }
            'c' if matches!(self.mode, VimSubMode::Visual | VimSubMode::VisualLine) => {
                let chars: Vec<char> = source.chars().collect();
                let bounds = line_bounds(&chars);
                let (la, _) = pos_to_line_col(&bounds, self.visual_anchor.min(chars.len()));
                let (lb, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
                let min_l = la.min(lb);
                let max_l = la.max(lb);
                self.mode = VimSubMode::Normal;
                self.clear_pending();
                self.cursor = bounds[min_l].0;
                self.apply_linewise_operator(source, Operator::Comment, max_l - min_l + 1, out);
            }
            _ => {
                self.clear_pending();
                self.cancel_recording();
            }
        }
        std::mem::take(out)
    }

    fn try_handle_visual_command(
        &mut self,
        source: &mut String,
        ch: char,
        out: &mut VimStepOutcome,
    ) -> Option<VimStepOutcome> {
        let is_line = self.mode == VimSubMode::VisualLine;
        match ch {
            'v' => {
                if self.mode == VimSubMode::Visual {
                    self.mode = VimSubMode::Normal;
                    self.reset_to_normal(source);
                } else {
                    self.mode = VimSubMode::Visual;
                }
                self.clear_pending();
                return Some(std::mem::take(out));
            }
            'V' => {
                if self.mode == VimSubMode::VisualLine {
                    self.mode = VimSubMode::Normal;
                    self.reset_to_normal(source);
                } else {
                    self.mode = VimSubMode::VisualLine;
                }
                self.clear_pending();
                return Some(std::mem::take(out));
            }
            'o' => {
                std::mem::swap(&mut self.cursor, &mut self.visual_anchor);
                return Some(std::mem::take(out));
            }
            ':' => {
                self.mode = VimSubMode::Command;
                self.cmd_input.clear();
                self.clear_pending();
                return Some(std::mem::take(out));
            }
            'd' | 'x' | 'c' | 's' | 'y' | '>' | '<' | '~' | 'U' | 'u' | 'p' => {
                let chars: Vec<char> = source.chars().collect();
                let bounds = line_bounds(&chars);
                let (la, _) = pos_to_line_col(&bounds, self.visual_anchor.min(chars.len()));
                let (lb, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
                let min_l = la.min(lb);
                let max_l = la.max(lb);

                if matches!(ch, '>' | '<') || is_line {
                    let op = match ch {
                        'd' | 'x' => Operator::Delete,
                        'c' | 's' => Operator::Change,
                        'y' => Operator::Yank,
                        '>' => Operator::Indent,
                        '<' => Operator::Outdent,
                        'U' => Operator::Upper,
                        'u' => Operator::Lower,
                        _ => Operator::Upper,
                    };
                    self.mode = VimSubMode::Normal;
                    self.clear_pending();
                    self.cursor = bounds[min_l].0;
                    if ch == '~' {
                        let start = bounds[min_l].0;
                        let end = bounds[max_l].1;
                        self.transform_char_range(source, start..end, toggle_char_case, out);
                    } else if ch == 'p' {
                        self.apply_linewise_operator(
                            source,
                            Operator::Delete,
                            max_l - min_l + 1,
                            out,
                        );
                        self.paste_yank(source, false, 1, out);
                    } else {
                        self.apply_linewise_operator(source, op, max_l - min_l + 1, out);
                    }
                    return Some(std::mem::take(out));
                }

                // Character-wise Visual range
                let a = self.visual_anchor.min(chars.len());
                let b = self.cursor.min(chars.len());
                let start = a.min(b);
                let end = (a.max(b) + 1).min(chars.len());
                self.mode = VimSubMode::Normal;
                self.clear_pending();

                match ch {
                    'y' => {
                        let yanked: String = chars[start..end].iter().collect();
                        self.yank_text = yanked.clone();
                        self.yank_linewise = false;
                        out.clipboard_yank = Some(yanked);
                        self.cursor = start;
                        self.reset_to_normal(source);
                        self.status_msg = format!("{} char(s) yanked", end - start);
                    }
                    'd' | 'x' => {
                        let yanked: String = chars[start..end].iter().collect();
                        self.yank_text = yanked.clone();
                        self.yank_linewise = false;
                        out.clipboard_yank = Some(yanked);
                        let mut new_chars = chars;
                        new_chars.drain(start..end);
                        *source = new_chars.into_iter().collect();
                        self.cursor = start;
                        self.reset_to_normal(source);
                        out.text_changed = true;
                    }
                    'c' | 's' => {
                        let yanked: String = chars[start..end].iter().collect();
                        self.yank_text = yanked.clone();
                        self.yank_linewise = false;
                        out.clipboard_yank = Some(yanked);
                        let mut new_chars = chars;
                        new_chars.drain(start..end);
                        *source = new_chars.into_iter().collect();
                        self.cursor = start;
                        self.mode = VimSubMode::Insert;
                        out.start_insert_coalesce = true;
                        out.text_changed = true;
                    }
                    '~' => {
                        self.transform_char_range(source, start..end, toggle_char_case, out);
                    }
                    'U' => {
                        self.transform_char_range(source, start..end, |c| c.to_ascii_uppercase(), out);
                    }
                    'u' => {
                        self.transform_char_range(source, start..end, |c| c.to_ascii_lowercase(), out);
                    }
                    'p' => {
                        let paste_str = self.yank_text.clone();
                        let mut new_chars = chars;
                        let ins: Vec<char> = paste_str.chars().collect();
                        let ins_len = ins.len();
                        new_chars.splice(start..end, ins);
                        *source = new_chars.into_iter().collect();
                        self.cursor = (start + ins_len.saturating_sub(1)).max(start);
                        self.reset_to_normal(source);
                        out.text_changed = true;
                    }
                    _ => {}
                }
                return Some(std::mem::take(out));
            }
            _ => None,
        }
    }

    fn transform_char_range<F: Fn(char) -> char>(
        &mut self,
        source: &mut String,
        range: Range<usize>,
        f: F,
        out: &mut VimStepOutcome,
    ) {
        let mut chars: Vec<char> = source.chars().collect();
        let start = range.start.min(chars.len());
        let end = range.end.min(chars.len());
        for c in &mut chars[start..end] {
            *c = f(*c);
        }
        *source = chars.into_iter().collect();
        self.cursor = start;
        self.reset_to_normal(source);
        out.text_changed = true;
    }

    fn apply_char_find(
        &mut self,
        source: &mut String,
        kind: FindKind,
        target: char,
        count: usize,
        out: &mut VimStepOutcome,
    ) {
        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let (ln, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
        let (line_start, line_end) = bounds[ln];

        let mut pos = self.cursor.clamp(line_start, line_end);
        let mut found = false;
        for _ in 0..count {
            found = false;
            match kind {
                FindKind::ForwardOn | FindKind::ForwardTill => {
                    let mut idx = pos + 1;
                    while idx < line_end {
                        if chars[idx] == target {
                            pos = if kind == FindKind::ForwardTill {
                                idx.saturating_sub(1)
                            } else {
                                idx
                            };
                            found = true;
                            break;
                        }
                        idx += 1;
                    }
                }
                FindKind::BackwardOn | FindKind::BackwardTill => {
                    if pos > line_start {
                        let mut idx = pos - 1;
                        loop {
                            if chars[idx] == target {
                                pos = if kind == FindKind::BackwardTill {
                                    (idx + 1).min(line_end.saturating_sub(1))
                                } else {
                                    idx
                                };
                                found = true;
                                break;
                            }
                            if idx == line_start {
                                break;
                            }
                            idx -= 1;
                        }
                    }
                }
            }
            if !found {
                break;
            }
        }

        let op_opt = self.operator.take();
        self.clear_pending();

        if !found {
            self.cancel_recording();
            return;
        }

        if let Some(op) = op_opt {
            let a = self.cursor.min(pos);
            let b = (self.cursor.max(pos) + 1).min(line_end);
            self.apply_charwise_operator(source, op, a..b, out);
        } else {
            self.cursor = pos;
            self.sticky_col = pos.saturating_sub(line_start);
        }
    }

    fn apply_text_object(
        &mut self,
        source: &mut String,
        inner: bool,
        obj: char,
        out: &mut VimStepOutcome,
    ) {
        let chars: Vec<char> = source.chars().collect();
        let range_opt = match obj {
            'w' | 'W' => find_word_object(&chars, self.cursor, inner, obj == 'W'),
            '"' | '\'' | '`' => find_quote_object(&chars, self.cursor, obj, inner),
            '(' | ')' | 'b' => find_pair_object(&chars, self.cursor, '(', ')', inner),
            '[' | ']' => find_pair_object(&chars, self.cursor, '[', ']', inner),
            '{' | '}' | 'B' => find_pair_object(&chars, self.cursor, '{', '}', inner),
            '<' | '>' => find_pair_object(&chars, self.cursor, '<', '>', inner),
            _ => None,
        };

        let op_opt = self.operator.take();
        self.clear_pending();

        let Some(range) = range_opt else {
            self.cancel_recording();
            return;
        };

        if matches!(self.mode, VimSubMode::Visual | VimSubMode::VisualLine) {
            self.mode = VimSubMode::Visual;
            self.visual_anchor = range.start;
            self.cursor = range.end.saturating_sub(1).max(range.start);
            return;
        }

        if let Some(op) = op_opt {
            self.apply_charwise_operator(source, op, range, out);
        }
    }

    fn try_apply_motion(
        &mut self,
        source: &mut String,
        ch: char,
        out: &mut VimStepOutcome,
    ) -> bool {
        let chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let total_lines = bounds.len();
        let count = self.effective_count();
        let has_count = self.has_explicit_count();
        let cur = self.cursor.min(chars.len());
        let (cur_ln, cur_col) = pos_to_line_col(&bounds, cur);

        // Returns `(new_pos, inclusive_for_operator, linewise_for_operator, update_sticky)`
        let motion_res: Option<(usize, bool, bool, Option<usize>)> = match ch {
            'h' => {
                let col = cur_col.saturating_sub(count);
                let p = bounds[cur_ln].0 + col;
                Some((p, false, false, Some(col)))
            }
            'l' | ' ' => {
                let max_col = if self.operator.is_some() || self.mode == VimSubMode::Visual {
                    bounds[cur_ln].1.saturating_sub(bounds[cur_ln].0)
                } else {
                    bounds[cur_ln]
                        .1
                        .saturating_sub(bounds[cur_ln].0)
                        .saturating_sub(1)
                };
                let col = (cur_col + count).min(max_col);
                let p = bounds[cur_ln].0 + col;
                Some((p, false, false, Some(col)))
            }
            'j' => {
                let next_ln = (cur_ln + count).min(total_lines - 1);
                let p = clamp_motion_col(&bounds, next_ln, self.sticky_col, self.mode);
                out.scroll_to_line = Some(next_ln);
                Some((p, false, true, None))
            }
            'k' => {
                let prev_ln = cur_ln.saturating_sub(count);
                let p = clamp_motion_col(&bounds, prev_ln, self.sticky_col, self.mode);
                out.scroll_to_line = Some(prev_ln);
                Some((p, false, true, None))
            }
            '+' | '\n' | '\r' => {
                let next_ln = (cur_ln + count).min(total_lines - 1);
                let p = first_non_blank(&chars, bounds[next_ln]);
                let col = p.saturating_sub(bounds[next_ln].0);
                out.scroll_to_line = Some(next_ln);
                Some((p, false, true, Some(col)))
            }
            '-' => {
                let prev_ln = cur_ln.saturating_sub(count);
                let p = first_non_blank(&chars, bounds[prev_ln]);
                let col = p.saturating_sub(bounds[prev_ln].0);
                out.scroll_to_line = Some(prev_ln);
                Some((p, false, true, Some(col)))
            }
            '0' => {
                let p = bounds[cur_ln].0;
                Some((p, false, false, Some(0)))
            }
            '^' | '_' => {
                let p = first_non_blank(&chars, bounds[cur_ln]);
                Some((p, false, false, Some(p.saturating_sub(bounds[cur_ln].0))))
            }
            '$' => {
                let target_ln = (cur_ln + count.saturating_sub(1)).min(total_lines - 1);
                let (ls, le) = bounds[target_ln];
                let p = if self.operator.is_some() || self.mode == VimSubMode::Visual {
                    le
                } else if le > ls {
                    le - 1
                } else {
                    ls
                };
                Some((p, false, false, Some(usize::MAX)))
            }
            'w' | 'W' => {
                let big = ch == 'W';
                let is_change = self.operator == Some(Operator::Change);
                let p = if is_change {
                    // In Vim, `cw` behaves like `ce` (doesn't eat trailing whitespace after word!)
                    move_word_end(&chars, cur, count, big)
                } else {
                    move_word_forward(&chars, cur, count, big)
                };
                let (ln, col) = pos_to_line_col(&bounds, p);
                let _ = ln;
                Some((p, is_change, false, Some(col)))
            }
            'b' | 'B' => {
                let p = move_word_backward(&chars, cur, count, ch == 'B');
                let (_, col) = pos_to_line_col(&bounds, p);
                Some((p, false, false, Some(col)))
            }
            'e' | 'E' => {
                let p = move_word_end(&chars, cur, count, ch == 'E');
                let (_, col) = pos_to_line_col(&bounds, p);
                Some((p, true, false, Some(col)))
            }
            'G' => {
                let target_ln = if has_count {
                    count.saturating_sub(1).min(total_lines - 1)
                } else {
                    total_lines - 1
                };
                let p = first_non_blank(&chars, bounds[target_ln]);
                let col = p.saturating_sub(bounds[target_ln].0);
                out.scroll_to_line = Some(target_ln);
                Some((p, false, true, Some(col)))
            }
            '{' => {
                let mut ln = cur_ln;
                for _ in 0..count {
                    while ln > 0 && is_blank_line(&chars, bounds[ln]) {
                        ln -= 1;
                    }
                    while ln > 0 && !is_blank_line(&chars, bounds[ln]) {
                        ln -= 1;
                    }
                }
                let p = bounds[ln].0;
                out.scroll_to_line = Some(ln);
                Some((p, false, false, Some(0)))
            }
            '}' => {
                let mut ln = cur_ln;
                for _ in 0..count {
                    while ln + 1 < total_lines && is_blank_line(&chars, bounds[ln]) {
                        ln += 1;
                    }
                    while ln + 1 < total_lines && !is_blank_line(&chars, bounds[ln]) {
                        ln += 1;
                    }
                }
                let p = bounds[ln].0;
                out.scroll_to_line = Some(ln);
                Some((p, false, false, Some(0)))
            }
            '%' => {
                if let Some(m) = find_matching_bracket(&chars, cur, bounds[cur_ln]) {
                    let (mln, mcol) = pos_to_line_col(&bounds, m);
                    out.scroll_to_line = Some(mln);
                    Some((m, true, false, Some(mcol)))
                } else {
                    self.clear_pending();
                    self.cancel_recording();
                    return true;
                }
            }
            _ => None,
        };

        let Some((new_pos, inclusive, linewise, new_sticky)) = motion_res else {
            return false;
        };

        let op_opt = self.operator.take();
        self.clear_pending();

        if let Some(op) = op_opt {
            if linewise {
                let (dest_ln, _) = pos_to_line_col(&bounds, new_pos.min(chars.len()));
                let min_l = cur_ln.min(dest_ln);
                let max_l = cur_ln.max(dest_ln);
                self.cursor = bounds[min_l].0;
                self.apply_linewise_operator(source, op, max_l - min_l + 1, out);
            } else {
                let a = cur.min(new_pos);
                let mut b = cur.max(new_pos);
                if inclusive {
                    b = (b + 1).min(chars.len());
                }
                self.apply_charwise_operator(source, op, a..b, out);
            }
        } else {
            self.cursor = if self.mode == VimSubMode::Normal {
                let (nln, ncol) = pos_to_line_col(&bounds, new_pos.min(chars.len()));
                clamp_normal_col(&bounds, nln, ncol)
            } else {
                new_pos.min(chars.len())
            };
            if let Some(st) = new_sticky {
                self.sticky_col = st;
            }
        }
        true
    }

    fn handle_normal_standalone(
        &mut self,
        source: &mut String,
        ch: char,
        out: &mut VimStepOutcome,
    ) {
        let count = self.effective_count();
        self.clear_pending();

        let mut chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let cur = self.cursor.min(chars.len());
        let (ln, _col) = pos_to_line_col(&bounds, cur);
        let (ls, le) = bounds[ln];

        // Start dot-repeat recording on edit-initiating standalone commands
        let is_repeatable_edit = matches!(
            ch,
            'i' | 'I' | 'a' | 'A' | 'o' | 'O' | 's' | 'S' | 'C' | 'D' | 'x' | 'X' | 'r' | '~' | 'J' | 'p' | 'P'
        );
        if is_repeatable_edit && !self.replaying_dot {
            self.recording_active = true;
            if count > 1 {
                for dc in count.to_string().chars() {
                    if !self.recording_keys.contains(&dc) {
                        self.recording_keys.push(dc);
                    }
                }
            }
            if self.recording_keys.last() != Some(&ch) {
                self.recording_keys.push(ch);
            }
        }

        match ch {
            // --- Enter Insert / Replace modes ---
            'i' => {
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
            }
            'I' => {
                self.cursor = first_non_blank(&chars, (ls, le));
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
            }
            'a' => {
                self.cursor = if le > ls { (cur + 1).min(le) } else { ls };
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
            }
            'A' => {
                self.cursor = le;
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
            }
            'o' => {
                let indent = leading_indent(&chars, (ls, le));
                let ins_str = format!("\n{}", indent);
                let ins_chars: Vec<char> = ins_str.chars().collect();
                let n = ins_chars.len();
                chars.splice(le..le, ins_chars);
                *source = chars.into_iter().collect();
                self.cursor = le + n;
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
                out.text_changed = true;
                out.scroll_to_line = Some(ln + 1);
            }
            'O' => {
                let indent = leading_indent(&chars, (ls, le));
                let ins_str = format!("{}\n", indent);
                let ins_chars: Vec<char> = ins_str.chars().collect();
                let indent_len = indent.chars().count();
                chars.splice(ls..ls, ins_chars);
                *source = chars.into_iter().collect();
                self.cursor = ls + indent_len;
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
                out.text_changed = true;
                out.scroll_to_line = Some(ln);
            }
            'R' => {
                self.mode = VimSubMode::Replace;
                out.start_insert_coalesce = true;
            }
            's' => {
                let end = (cur + count).min(le);
                self.recording_entered_insert = true;
                self.apply_charwise_operator(source, Operator::Change, cur..end, out);
            }
            'S' => {
                self.recording_entered_insert = true;
                self.apply_linewise_operator(source, Operator::Change, count, out);
            }
            'C' => {
                self.recording_entered_insert = true;
                self.apply_charwise_operator(source, Operator::Change, cur..le, out);
            }
            'D' => {
                self.apply_charwise_operator(source, Operator::Delete, cur..le, out);
            }
            'Y' => {
                self.apply_linewise_operator(source, Operator::Yank, count, out);
            }

            // --- Single-key Normal edits ---
            'x' => {
                if le > ls {
                    let end = (cur + count).min(le);
                    self.apply_charwise_operator(source, Operator::Delete, cur..end, out);
                } else {
                    self.cancel_recording();
                }
            }
            'X' => {
                if cur > ls {
                    let start = cur.saturating_sub(count).max(ls);
                    self.apply_charwise_operator(source, Operator::Delete, start..cur, out);
                } else {
                    self.cancel_recording();
                }
            }
            'r' => {
                self.count1 = count;
                self.pending = PendingState::ReplaceChar;
            }
            '~' => {
                if le > ls {
                    let end = (cur + count).min(le);
                    for c in &mut chars[cur..end] {
                        *c = toggle_char_case(*c);
                    }
                    *source = chars.into_iter().collect();
                    self.cursor = end.min(le.saturating_sub(1));
                    self.sticky_col = self.cursor.saturating_sub(ls);
                    out.text_changed = true;
                    self.commit_recording();
                } else {
                    self.cancel_recording();
                }
            }
            'J' => {
                let joins = count.max(1);
                let mut changed = false;
                for _ in 0..joins {
                    let cur_chars: Vec<char> = source.chars().collect();
                    let cur_bounds = line_bounds(&cur_chars);
                    let (cln, _) = pos_to_line_col(&cur_bounds, self.cursor.min(cur_chars.len()));
                    if cln + 1 >= cur_bounds.len() {
                        break;
                    }
                    let (_, cle) = cur_bounds[cln];
                    let (nls, nle) = cur_bounds[cln + 1];
                    let mut trim_end = nls;
                    while trim_end < nle && cur_chars[trim_end].is_whitespace() {
                        trim_end += 1;
                    }
                    let mut updated = cur_chars;
                    let need_space = cle > cur_bounds[cln].0
                        && !updated[cle - 1].is_whitespace()
                        && trim_end < nle;
                    if need_space {
                        updated.splice(cle..trim_end, [' ']);
                    } else {
                        updated.drain(cle..trim_end);
                    }
                    self.cursor = cle;
                    *source = updated.into_iter().collect();
                    changed = true;
                }
                if changed {
                    out.text_changed = true;
                    self.commit_recording();
                } else {
                    self.cancel_recording();
                }
            }
            'p' => {
                self.paste_yank(source, true, count, out);
                self.commit_recording();
            }
            'P' => {
                self.paste_yank(source, false, count, out);
                self.commit_recording();
            }

            // --- Undo / Redo ---
            'u' => {
                out.host_cmd = Some(VimHostCommand::Undo);
            }
            'U' => {
                out.host_cmd = Some(VimHostCommand::Redo);
            }

            // --- Visual Modes ---
            'v' => {
                self.mode = VimSubMode::Visual;
                self.visual_anchor = cur;
            }
            'V' => {
                self.mode = VimSubMode::VisualLine;
                self.visual_anchor = cur;
            }

            // --- Command & Search Bars ---
            ':' => {
                self.mode = VimSubMode::Command;
                self.cmd_input.clear();
            }
            '/' => {
                self.mode = VimSubMode::SearchForward;
                self.cmd_input.clear();
            }
            '?' => {
                self.mode = VimSubMode::SearchBackward;
                self.cmd_input.clear();
            }
            'n' => {
                self.jump_search(source, self.last_search_forward, count, out);
            }
            'N' => {
                self.jump_search(source, !self.last_search_forward, count, out);
            }
            '*' | '#' => {
                if let Some(word_range) = find_word_object(&chars, cur, true, false) {
                    let word: String = chars[word_range].iter().collect();
                    if !word.trim().is_empty() {
                        self.last_search = word;
                        let forward = ch == '*';
                        self.last_search_forward = forward;
                        self.jump_search(source, forward, count, out);
                    }
                }
            }
            _ => {
                self.cancel_recording();
            }
        }
    }

    fn apply_charwise_operator(
        &mut self,
        source: &mut String,
        op: Operator,
        range: Range<usize>,
        out: &mut VimStepOutcome,
    ) {
        let mut chars: Vec<char> = source.chars().collect();
        let start = range.start.min(chars.len());
        let end = range.end.min(chars.len()).max(start);

        match op {
            Operator::Yank => {
                let yanked: String = chars[start..end].iter().collect();
                self.yank_text = yanked.clone();
                self.yank_linewise = false;
                out.clipboard_yank = Some(yanked);
                self.cursor = start;
                self.reset_to_normal(source);
                self.status_msg = format!("{} char(s) yanked", end - start);
                self.cancel_recording();
            }
            Operator::Delete => {
                let yanked: String = chars[start..end].iter().collect();
                self.yank_text = yanked.clone();
                self.yank_linewise = false;
                out.clipboard_yank = Some(yanked);
                chars.drain(start..end);
                *source = chars.into_iter().collect();
                self.cursor = start;
                self.reset_to_normal(source);
                out.text_changed = true;
                self.commit_recording();
            }
            Operator::Change => {
                let yanked: String = chars[start..end].iter().collect();
                self.yank_text = yanked.clone();
                self.yank_linewise = false;
                out.clipboard_yank = Some(yanked);
                chars.drain(start..end);
                *source = chars.into_iter().collect();
                self.cursor = start;
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
                out.text_changed = true;
            }
            Operator::Upper => {
                self.transform_char_range(source, start..end, |c| c.to_ascii_uppercase(), out);
                self.commit_recording();
            }
            Operator::Lower => {
                self.transform_char_range(source, start..end, |c| c.to_ascii_lowercase(), out);
                self.commit_recording();
            }
            Operator::Indent | Operator::Outdent | Operator::Comment => {
                let bounds = line_bounds(&chars);
                let (l1, _) = pos_to_line_col(&bounds, start);
                let (l2, _) = pos_to_line_col(&bounds, end.saturating_sub(1).max(start));
                self.cursor = bounds[l1].0;
                self.apply_linewise_operator(source, op, l2 - l1 + 1, out);
            }
        }
    }

    fn apply_linewise_operator(
        &mut self,
        source: &mut String,
        op: Operator,
        line_count: usize,
        out: &mut VimStepOutcome,
    ) {
        let mut chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let (start_ln, _) = pos_to_line_col(&bounds, self.cursor.min(chars.len()));
        let end_ln = (start_ln + line_count.saturating_sub(1)).min(bounds.len() - 1);
        let count_actual = end_ln - start_ln + 1;

        match op {
            Operator::Yank => {
                let slice_start = bounds[start_ln].0;
                let slice_end = bounds[end_ln].1;
                let mut yanked: String = chars[slice_start..slice_end].iter().collect();
                yanked.push('\n');
                self.yank_text = yanked.clone();
                self.yank_linewise = true;
                out.clipboard_yank = Some(yanked);
                self.status_msg = format!("{} line(s) yanked", count_actual);
                self.cancel_recording();
            }
            Operator::Delete => {
                let slice_start = bounds[start_ln].0;
                let slice_end = bounds[end_ln].1;
                let mut yanked: String = chars[slice_start..slice_end].iter().collect();
                yanked.push('\n');
                self.yank_text = yanked.clone();
                self.yank_linewise = true;
                out.clipboard_yank = Some(yanked);

                let (drain_start, drain_end) = if end_ln + 1 < bounds.len() {
                    (slice_start, slice_end + 1)
                } else if start_ln > 0 {
                    (slice_start.saturating_sub(1), slice_end)
                } else {
                    (slice_start, slice_end)
                };
                chars.drain(drain_start..drain_end);
                *source = chars.into_iter().collect();

                let new_chars: Vec<char> = source.chars().collect();
                let new_bounds = line_bounds(&new_chars);
                let target_ln = start_ln.min(new_bounds.len() - 1);
                self.cursor = first_non_blank(&new_chars, new_bounds[target_ln]);
                self.sticky_col = self.cursor.saturating_sub(new_bounds[target_ln].0);
                out.text_changed = true;
                self.status_msg = format!("{} line(s) deleted", count_actual);
                self.commit_recording();
            }
            Operator::Change => {
                let indent = leading_indent(&chars, bounds[start_ln]);
                let slice_start = bounds[start_ln].0;
                let slice_end = bounds[end_ln].1;
                let mut yanked: String = chars[slice_start..slice_end].iter().collect();
                yanked.push('\n');
                self.yank_text = yanked.clone();
                self.yank_linewise = true;
                out.clipboard_yank = Some(yanked);

                let indent_chars: Vec<char> = indent.chars().collect();
                let indent_len = indent_chars.len();
                chars.splice(slice_start..slice_end, indent_chars);
                *source = chars.into_iter().collect();
                self.cursor = slice_start + indent_len;
                self.mode = VimSubMode::Insert;
                self.recording_entered_insert = true;
                out.start_insert_coalesce = true;
                out.text_changed = true;
            }
            Operator::Indent | Operator::Outdent => {
                let mut lines: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
                for line in &mut lines[start_ln..=end_ln] {
                    if op == Operator::Indent {
                        if !line.is_empty() {
                            line.insert_str(0, "    ");
                        }
                    } else if let Some(stripped) = line.strip_prefix('\t') {
                        *line = stripped.to_string();
                    } else {
                        let spaces = line.chars().take(4).take_while(|&c| c == ' ').count();
                        if spaces > 0 {
                            line.drain(..spaces);
                        }
                    }
                }
                *source = lines.join("\n");
                let new_chars: Vec<char> = source.chars().collect();
                let new_bounds = line_bounds(&new_chars);
                self.cursor = first_non_blank(&new_chars, new_bounds[start_ln]);
                self.sticky_col = self.cursor.saturating_sub(new_bounds[start_ln].0);
                out.text_changed = true;
                self.commit_recording();
            }
            Operator::Upper => {
                let start = bounds[start_ln].0;
                let end = bounds[end_ln].1;
                self.transform_char_range(source, start..end, |c| c.to_ascii_uppercase(), out);
                self.commit_recording();
            }
            Operator::Lower => {
                let start = bounds[start_ln].0;
                let end = bounds[end_ln].1;
                self.transform_char_range(source, start..end, |c| c.to_ascii_lowercase(), out);
                self.commit_recording();
            }
            Operator::Comment => {
                // Smart 8085 `; ` line comment toggle across `[start_ln..=end_ln]`
                let mut lines: Vec<String> = source.split('\n').map(|s| s.to_string()).collect();
                let all_commented = lines[start_ln..=end_ln]
                    .iter()
                    .filter(|l| !l.trim().is_empty())
                    .all(|l| l.trim_start().starts_with(';'));

                for line in &mut lines[start_ln..=end_ln] {
                    if all_commented {
                        let ws_bytes: usize = line
                            .chars()
                            .take_while(|c| c.is_whitespace())
                            .map(|c| c.len_utf8())
                            .sum();
                        if line[ws_bytes..].starts_with("; ") {
                            line.replace_range(ws_bytes..ws_bytes + 2, "");
                        } else if line[ws_bytes..].starts_with(';') {
                            line.replace_range(ws_bytes..ws_bytes + 1, "");
                        }
                    } else if !line.trim().is_empty() {
                        let ws_bytes: usize = line
                            .chars()
                            .take_while(|c| c.is_whitespace())
                            .map(|c| c.len_utf8())
                            .sum();
                        line.insert_str(ws_bytes, "; ");
                    }
                }
                *source = lines.join("\n");
                let new_chars: Vec<char> = source.chars().collect();
                let new_bounds = line_bounds(&new_chars);
                self.cursor = first_non_blank(&new_chars, new_bounds[start_ln]);
                self.sticky_col = self.cursor.saturating_sub(new_bounds[start_ln].0);
                out.text_changed = true;
                self.commit_recording();
            }
        }
    }

    fn paste_yank(
        &mut self,
        source: &mut String,
        after: bool,
        count: usize,
        out: &mut VimStepOutcome,
    ) {
        if self.yank_text.is_empty() {
            return;
        }
        let mut chars: Vec<char> = source.chars().collect();
        let bounds = line_bounds(&chars);
        let cur = self.cursor.min(chars.len());
        let (ln, _) = pos_to_line_col(&bounds, cur);
        let (ls, le) = bounds[ln];

        if self.yank_linewise {
            let clean = self
                .yank_text
                .strip_suffix('\n')
                .unwrap_or(&self.yank_text);
            let mut block = String::new();
            for i in 0..count {
                if i > 0 {
                    block.push('\n');
                }
                block.push_str(clean);
            }
            if after {
                let ins = format!("\n{}", block);
                let ins_chars: Vec<char> = ins.chars().collect();
                chars.splice(le..le, ins_chars);
                *source = chars.into_iter().collect();
                let new_chars: Vec<char> = source.chars().collect();
                let new_bounds = line_bounds(&new_chars);
                let dest_ln = (ln + 1).min(new_bounds.len() - 1);
                self.cursor = first_non_blank(&new_chars, new_bounds[dest_ln]);
                self.sticky_col = self.cursor.saturating_sub(new_bounds[dest_ln].0);
            } else {
                let ins = format!("{}\n", block);
                let ins_chars: Vec<char> = ins.chars().collect();
                chars.splice(ls..ls, ins_chars);
                *source = chars.into_iter().collect();
                let new_chars: Vec<char> = source.chars().collect();
                let new_bounds = line_bounds(&new_chars);
                self.cursor = first_non_blank(&new_chars, new_bounds[ln]);
                self.sticky_col = self.cursor.saturating_sub(new_bounds[ln].0);
            }
        } else {
            let repeated = self.yank_text.repeat(count);
            let ins_chars: Vec<char> = repeated.chars().collect();
            let ins_len = ins_chars.len();
            let pos = if after && le > ls {
                (cur + 1).min(le)
            } else {
                cur
            };
            chars.splice(pos..pos, ins_chars);
            *source = chars.into_iter().collect();
            self.cursor = pos + ins_len.saturating_sub(1);
            self.reset_to_normal(source);
        }
        out.text_changed = true;
    }

    fn jump_search(
        &mut self,
        source: &str,
        forward: bool,
        count: usize,
        out: &mut VimStepOutcome,
    ) {
        if self.last_search.is_empty() {
            self.status_msg = "No previous search pattern".to_string();
            return;
        }
        let smart_case_sensitive = self.last_search.chars().any(|c| c.is_uppercase());
        let hay_chars: Vec<char> = source.chars().collect();
        let needle_chars: Vec<char> = self.last_search.chars().collect();
        let nlen = needle_chars.len();
        if nlen == 0 || hay_chars.len() < nlen {
            self.status_msg = format!("Pattern not found: {}", self.last_search);
            return;
        }

        let mut matches: Vec<usize> = Vec::new();
        for i in 0..=(hay_chars.len() - nlen) {
            let ok = if smart_case_sensitive {
                hay_chars[i..i + nlen] == needle_chars[..]
            } else {
                hay_chars[i..i + nlen]
                    .iter()
                    .zip(needle_chars.iter())
                    .all(|(a, b)| a.eq_ignore_ascii_case(b))
            };
            if ok {
                matches.push(i);
            }
        }

        if matches.is_empty() {
            self.status_msg = format!("Pattern not found: {}", self.last_search);
            return;
        }

        let mut pos = self.cursor.min(hay_chars.len());
        for _ in 0..count {
            if forward {
                if let Some(&m) = matches.iter().find(|&&m| m > pos) {
                    pos = m;
                } else {
                    pos = matches[0];
                    self.status_msg = format!("/{} (wrapped to TOP)", self.last_search);
                }
            } else if let Some(&m) = matches.iter().rev().find(|&&m| m < pos) {
                pos = m;
            } else {
                pos = *matches.last().unwrap_or(&0);
                self.status_msg = format!("?{} (wrapped to BOTTOM)", self.last_search);
            }
        }

        let bounds = line_bounds(&hay_chars);
        let (ln, col) = pos_to_line_col(&bounds, pos);
        self.cursor = clamp_normal_col(&bounds, ln, col);
        self.sticky_col = self.cursor.saturating_sub(bounds[ln].0);
        out.scroll_to_line = Some(ln);
        if self.status_msg.is_empty() {
            let idx = matches.iter().position(|&m| m == pos).unwrap_or(0) + 1;
            self.status_msg = format!(
                "{}{}  [{}/{}]",
                if forward { '/' } else { '?' },
                self.last_search,
                idx,
                matches.len()
            );
        }
    }
}

// ============================================================================
// Pure UTF-8 Char-Index Geometry & Motion Helpers (Zero Panics Guaranteed)
// ============================================================================

pub fn line_bounds(chars: &[char]) -> Vec<(usize, usize)> {
    let mut bounds = Vec::new();
    let mut start = 0usize;
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' {
            bounds.push((start, i));
            start = i + 1;
        }
    }
    bounds.push((start, chars.len()));
    bounds
}

pub fn pos_to_line_col(bounds: &[(usize, usize)], pos: usize) -> (usize, usize) {
    for (ln, &(s, e)) in bounds.iter().enumerate() {
        if pos >= s && pos <= e {
            return (ln, pos - s);
        }
    }
    let last = bounds.len().saturating_sub(1);
    let (s, e) = bounds[last];
    (last, e.saturating_sub(s))
}

pub fn clamp_normal_col(bounds: &[(usize, usize)], line: usize, col: usize) -> usize {
    let (s, e) = bounds[line.min(bounds.len() - 1)];
    if e <= s {
        s
    } else {
        s + col.min(e - s - 1)
    }
}

fn clamp_motion_col(
    bounds: &[(usize, usize)],
    line: usize,
    col: usize,
    mode: VimSubMode,
) -> usize {
    if mode == VimSubMode::Visual {
        let (s, e) = bounds[line.min(bounds.len() - 1)];
        s + col.min(e.saturating_sub(s))
    } else {
        clamp_normal_col(bounds, line, col)
    }
}

fn first_non_blank(chars: &[char], (s, e): (usize, usize)) -> usize {
    let mut i = s;
    while i < e && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= e && e > s {
        e - 1
    } else {
        i
    }
}

fn is_blank_line(chars: &[char], (s, e): (usize, usize)) -> bool {
    chars[s..e].iter().all(|c| c.is_whitespace())
}

fn leading_indent(chars: &[char], (s, e): (usize, usize)) -> String {
    chars[s..e]
        .iter()
        .take_while(|c| **c == ' ' || **c == '\t')
        .collect()
}

fn toggle_char_case(c: char) -> char {
    if c.is_ascii_lowercase() {
        c.to_ascii_uppercase()
    } else if c.is_ascii_uppercase() {
        c.to_ascii_lowercase()
    } else {
        c
    }
}

fn invert_find_kind(k: FindKind) -> FindKind {
    match k {
        FindKind::ForwardOn => FindKind::BackwardOn,
        FindKind::BackwardOn => FindKind::ForwardOn,
        FindKind::ForwardTill => FindKind::BackwardTill,
        FindKind::BackwardTill => FindKind::ForwardTill,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Space,
    Word,
    Punct,
}

fn char_class(c: char, big_word: bool) -> CharClass {
    if c.is_whitespace() {
        CharClass::Space
    } else if big_word || c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else {
        CharClass::Punct
    }
}

fn move_word_forward(chars: &[char], mut pos: usize, count: usize, big_word: bool) -> usize {
    let n = chars.len();
    if n == 0 {
        return 0;
    }
    pos = pos.min(n - 1);
    for _ in 0..count {
        let cls = char_class(chars[pos], big_word);
        if cls != CharClass::Space {
            while pos < n && char_class(chars[pos], big_word) == cls && chars[pos] != '\n' {
                pos += 1;
            }
        }
        // In Vim, `w` stops on an empty line or advances to first non-space
        while pos < n && chars[pos].is_whitespace() {
            if chars[pos] == '\n' && pos + 1 < n && chars[pos + 1] == '\n' {
                pos += 1;
                break;
            }
            pos += 1;
        }
        if pos >= n {
            return n.saturating_sub(1);
        }
    }
    pos.min(n)
}

fn move_word_backward(chars: &[char], mut pos: usize, count: usize, big_word: bool) -> usize {
    let n = chars.len();
    if n == 0 {
        return 0;
    }
    pos = pos.min(n);
    for _ in 0..count {
        if pos == 0 {
            return 0;
        }
        pos -= 1;
        while pos > 0 && chars[pos].is_whitespace() {
            pos -= 1;
        }
        let cls = char_class(chars[pos], big_word);
        while pos > 0 && char_class(chars[pos - 1], big_word) == cls && chars[pos - 1] != '\n' {
            pos -= 1;
        }
    }
    pos
}

fn move_word_end(chars: &[char], mut pos: usize, count: usize, big_word: bool) -> usize {
    let n = chars.len();
    if n == 0 {
        return 0;
    }
    pos = pos.min(n - 1);
    for _ in 0..count {
        if pos + 1 < n {
            pos += 1;
        }
        while pos < n && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos >= n {
            return n - 1;
        }
        let cls = char_class(chars[pos], big_word);
        while pos + 1 < n && char_class(chars[pos + 1], big_word) == cls && chars[pos + 1] != '\n'
        {
            pos += 1;
        }
    }
    pos.min(n - 1)
}

fn find_word_object(
    chars: &[char],
    pos: usize,
    inner: bool,
    big_word: bool,
) -> Option<Range<usize>> {
    let n = chars.len();
    if n == 0 {
        return None;
    }
    let idx = pos.min(n - 1);
    if chars[idx] == '\n' {
        return None;
    }
    let cls = char_class(chars[idx], big_word);
    let mut s = idx;
    while s > 0 && chars[s - 1] != '\n' && char_class(chars[s - 1], big_word) == cls {
        s -= 1;
    }
    let mut e = idx + 1;
    while e < n && chars[e] != '\n' && char_class(chars[e], big_word) == cls {
        e += 1;
    }
    if !inner && cls != CharClass::Space {
        let orig_e = e;
        while e < n && (chars[e] == ' ' || chars[e] == '\t') {
            e += 1;
        }
        if e == orig_e {
            while s > 0 && (chars[s - 1] == ' ' || chars[s - 1] == '\t') {
                s -= 1;
            }
        }
    }
    Some(s..e)
}

fn find_quote_object(
    chars: &[char],
    pos: usize,
    quote: char,
    inner: bool,
) -> Option<Range<usize>> {
    let bounds = line_bounds(chars);
    let (ln, _) = pos_to_line_col(&bounds, pos.min(chars.len()));
    let (ls, le) = bounds[ln];
    let q_positions: Vec<usize> = (ls..le).filter(|&i| chars[i] == quote).collect();
    for pair in q_positions.chunks_exact(2) {
        let open = pair[0];
        let close = pair[1];
        if pos <= close {
            return if inner {
                Some((open + 1)..close)
            } else {
                Some(open..(close + 1))
            };
        }
    }
    None
}

fn find_pair_object(
    chars: &[char],
    pos: usize,
    open_ch: char,
    close_ch: char,
    inner: bool,
) -> Option<Range<usize>> {
    let n = chars.len();
    if n == 0 {
        return None;
    }
    let cur = pos.min(n - 1);

    // Search backward for matching `open_ch`
    let mut depth = 0i32;
    let mut open_pos = None;
    let mut i = cur;
    loop {
        if chars[i] == close_ch && i != cur {
            depth += 1;
        } else if chars[i] == open_ch {
            if depth == 0 {
                open_pos = Some(i);
                break;
            }
            depth -= 1;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    let open = open_pos?;

    // Search forward from `open + 1` for matching `close_ch`
    let mut fdepth = 0i32;
    let mut close_pos = None;
    for (j, &ch) in chars.iter().enumerate().skip(open + 1) {
        if ch == open_ch {
            fdepth += 1;
        } else if ch == close_ch {
            if fdepth == 0 {
                close_pos = Some(j);
                break;
            }
            fdepth -= 1;
        }
    }
    let close = close_pos?;
    if inner {
        Some((open + 1)..close)
    } else {
        Some(open..(close + 1))
    }
}

fn find_matching_bracket(
    chars: &[char],
    pos: usize,
    (ls, le): (usize, usize),
) -> Option<usize> {
    let n = chars.len();
    if n == 0 {
        return None;
    }
    let cur = pos.min(n - 1);
    let pairs = [('(', ')'), ('[', ']'), ('{', '}')];

    // Find bracket at cursor or first bracket forward on same line
    let mut bpos = None;
    for i in cur..le.max(cur + 1).min(n) {
        if pairs.iter().any(|&(o, c)| chars[i] == o || chars[i] == c) {
            bpos = Some(i);
            break;
        }
    }
    let idx = bpos?;
    let ch = chars[idx];

    for &(o, c) in &pairs {
        if ch == o {
            let mut depth = 0i32;
            for (j, &jc) in chars.iter().enumerate().skip(idx + 1) {
                if jc == o {
                    depth += 1;
                } else if jc == c {
                    if depth == 0 {
                        return Some(j);
                    }
                    depth -= 1;
                }
            }
        } else if ch == c {
            let mut depth = 0i32;
            let mut j = idx;
            while j > 0 {
                j -= 1;
                if chars[j] == c {
                    depth += 1;
                } else if chars[j] == o {
                    if depth == 0 {
                        return Some(j);
                    }
                    depth -= 1;
                }
            }
        }
    }
    let _ = ls;
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press_seq(vim: &mut VimState, src: &mut String, seq: &str) -> VimStepOutcome {
        let mut last = VimStepOutcome::default();
        for ch in seq.chars() {
            last = vim.handle_normal_or_visual_key(src, ch);
        }
        last
    }

    #[test]
    fn test_motions_counts_and_sticky_col() {
        let mut src = "START: MVI A, 05H\n\n\tMOV B, A\n\tHLT".to_string();
        let mut vim = VimState::new();
        press_seq(&mut vim, &mut src, "$");
        assert_eq!(vim.cursor, 16); // 'H' at end of line 0
        press_seq(&mut vim, &mut src, "j");
        assert_eq!(vim.cursor, 18); // empty line 1
        press_seq(&mut vim, &mut src, "j");
        // Sticky `$` hugs the end of line 2 (`\tMOV B, A` -> 'A')
        assert_eq!(src.chars().nth(vim.cursor), Some('A'));
        press_seq(&mut vim, &mut src, "gg");
        assert_eq!(vim.cursor, 0);
        press_seq(&mut vim, &mut src, "3G");
        assert_eq!(src.chars().nth(vim.cursor), Some('M'));
    }

    #[test]
    fn test_operators_text_objects_and_paste() {
        let mut src = "MVI A, 0FFH\nADD B\nHLT".to_string();
        let mut vim = VimState::new();

        // Change inner word on `0FFH`
        press_seq(&mut vim, &mut src, "f0ciw");
        assert_eq!(vim.mode, VimSubMode::Insert);
        assert_eq!(src, "MVI A, \nADD B\nHLT");

        // Simulate typing `42H` then Esc
        src.insert_str(vim.cursor, "42H");
        vim.record_insert_text("42H");
        vim.cursor += 3;
        vim.exit_insert_to_normal(&src);
        assert_eq!(vim.mode, VimSubMode::Normal);
        assert_eq!(src, "MVI A, 42H\nADD B\nHLT");

        // Yank & paste line (`yy` + `p`)
        press_seq(&mut vim, &mut src, "yyp");
        assert_eq!(src, "MVI A, 42H\nMVI A, 42H\nADD B\nHLT");

        // Delete 2 lines (`2dd`)
        press_seq(&mut vim, &mut src, "gg2dd");
        assert_eq!(src, "ADD B\nHLT");
    }

    #[test]
    fn test_8085_comment_toggle_and_uppercase_and_dot_repeat() {
        let mut src = "\tmvi a, 05h\n\tinr a\n\thlt".to_string();
        let mut vim = VimState::new();

        // Uppercase whole line 1 with `gUU`, then move down and repeat with `.`!
        press_seq(&mut vim, &mut src, "gUUj.");
        assert_eq!(src, "\tMVI A, 05H\n\tINR A\n\thlt");

        // Toggle 8085 `; ` comment on 2 lines with `gg2gcc`, then uncomment with `2gcc`
        press_seq(&mut vim, &mut src, "gg2gcc");
        assert_eq!(src, "\t; MVI A, 05H\n\t; INR A\n\thlt");
        press_seq(&mut vim, &mut src, "2gcc");
        assert_eq!(src, "\tMVI A, 05H\n\tINR A\n\thlt");
    }

    #[test]
    fn test_visual_and_ex_commands_and_search() {
        let mut src = "LOOP:\n\tDCR C\n\tJNZ LOOP\n\tHLT".to_string();
        let mut vim = VimState::new();

        // `*` jumps to next occurrence of `LOOP`
        press_seq(&mut vim, &mut src, "*");
        assert_eq!(vim.cursor, 18); // `LOOP` on line 3

        // Ex substitute `:%s/LOOP/AGAIN/g`
        press_seq(&mut vim, &mut src, ":");
        assert_eq!(vim.mode, VimSubMode::Command);
        vim.cmd_input = "%s/LOOP/AGAIN/g".to_string();
        let out = vim.submit_command_bar(&mut src);
        assert!(out.text_changed);
        assert_eq!(src, "AGAIN:\n\tDCR C\n\tJNZ AGAIN\n\tHLT");

        // `:novim` emits DisableVimMode host command
        press_seq(&mut vim, &mut src, ":");
        vim.cmd_input = "novim".to_string();
        let out2 = vim.submit_command_bar(&mut src);
        assert_eq!(out2.host_cmd, Some(VimHostCommand::DisableVimMode));
    }

    #[test]
    fn test_empty_and_utf8_crash_safety() {
        let mut src = String::new();
        let mut vim = VimState::new();
        // Fuzz arbitrary Normal/Visual sequences on empty buffer and UTF-8 buffer
        press_seq(&mut vim, &mut src, "hjkl0$^wbeGggddyyppPxX~J*#nNgg5ddvV");
        let _ = vim.handle_escape(&src);
        assert_eq!(src, "");

        let mut utf8_src = "; کوردی — αβγ 🚀\nMVI A, 01H".to_string();
        let mut vim2 = VimState::new();
        press_seq(&mut vim2, &mut utf8_src, "$hlwbe~j0f1r2");
        assert!(utf8_src.ends_with("MVi A, 02H"));
    }
}
