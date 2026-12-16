use crate::platform::user_config_dir;
use crate::themes::ThemeId;
use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    NewFile,
    OpenFile,
    SaveFile,
    SaveFileAs,
    Assemble,
    Execute,
    StartDebug,
    StepIn,
    StepOver,
    StepOut,
    RunToCursor,
    Continue,
    StopDebug,
    ToggleBreakpoint,
    Watchpoints,
    ShowListing,
    ResetAll,
    FindGoto,
    ZoomIn,
    ZoomOut,
    ToggleVimMode,
    UserGuide,
}

impl Action {
    pub const ALL: [Action; 22] = [
        Action::Execute,
        Action::StartDebug,
        Action::ResetAll,
        Action::Assemble,
        Action::StepIn,
        Action::StepOver,
        Action::StepOut,
        Action::RunToCursor,
        Action::Continue,
        Action::StopDebug,
        Action::ToggleBreakpoint,
        Action::Watchpoints,
        Action::ShowListing,
        Action::FindGoto,
        Action::ToggleVimMode,
        Action::ZoomIn,
        Action::ZoomOut,
        Action::UserGuide,
        Action::NewFile,
        Action::OpenFile,
        Action::SaveFile,
        Action::SaveFileAs,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Action::NewFile => "New Program",
            Action::OpenFile => "Open File",
            Action::SaveFile => "Save File",
            Action::SaveFileAs => "Save File As",
            Action::Assemble => "Assemble Only",
            Action::Execute => "Assemble & Execute",
            Action::StartDebug => "Start Live Debug",
            Action::StepIn => "Step In",
            Action::StepOver => "Step Over",
            Action::StepOut => "Step Out",
            Action::RunToCursor => "Run to Cursor",
            Action::Continue => "Continue Execution",
            Action::StopDebug => "Stop Execution / Debug",
            Action::ToggleBreakpoint => "Toggle Breakpoint",
            Action::Watchpoints => "Memory Watchpoints",
            Action::ShowListing => "Show Assembler Listing",
            Action::ResetAll => "Reset All CPU State",
            Action::FindGoto => "Find / Go to Line",
            Action::ZoomIn => "Increase Editor Font",
            Action::ZoomOut => "Decrease Editor Font",
            Action::ToggleVimMode => "Toggle Vim Mode",
            Action::UserGuide => "Interactive HTML User Guide",
        }
    }

    pub fn default_chord(self) -> KeyChord {
        match self {
            Action::NewFile => KeyChord::ctrl(Key::N),
            Action::OpenFile => KeyChord::ctrl(Key::O),
            Action::SaveFile => KeyChord::ctrl(Key::S),
            Action::SaveFileAs => KeyChord::ctrl_shift(Key::S),
            Action::Assemble => KeyChord::bare(Key::F8),
            Action::Execute => KeyChord::ctrl(Key::X),
            Action::StartDebug => KeyChord::ctrl(Key::D),
            Action::StepIn => KeyChord::bare(Key::F5),
            Action::StepOver => KeyChord::bare(Key::F6),
            Action::StepOut => KeyChord::bare(Key::F7),
            Action::RunToCursor => KeyChord::bare(Key::F4),
            Action::Continue => KeyChord::bare(Key::F9),
            Action::StopDebug => KeyChord {
                key: Key::F5,
                ctrl: false,
                shift: true,
                alt: false,
            },
            Action::ToggleBreakpoint => KeyChord::ctrl(Key::B),
            Action::Watchpoints => KeyChord::ctrl_shift(Key::W),
            Action::ShowListing => KeyChord::ctrl(Key::L),
            Action::ResetAll => KeyChord::ctrl(Key::R),
            Action::FindGoto => KeyChord::ctrl(Key::F),
            Action::ZoomIn => KeyChord::ctrl(Key::Plus),
            Action::ZoomOut => KeyChord::ctrl(Key::Minus),
            Action::ToggleVimMode => KeyChord {
                key: Key::V,
                ctrl: false,
                shift: false,
                alt: true,
            },
            Action::UserGuide => KeyChord::bare(Key::F1),
        }
    }
}

mod key_serde {
    use eframe::egui::Key;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(key: &Key, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(key.name())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Key, D::Error> {
        let s = String::deserialize(deserializer)?;
        Key::from_name(&s).ok_or_else(|| serde::de::Error::custom(format!("Unknown key '{}'", s)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyChord {
    #[serde(with = "key_serde")]
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyChord {
    pub const fn bare(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub const fn ctrl(key: Key) -> Self {
        Self {
            key,
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    pub const fn ctrl_shift(key: Key) -> Self {
        Self {
            key,
            ctrl: true,
            shift: true,
            alt: false,
        }
    }

    pub fn modifiers(&self) -> Modifiers {
        Modifiers {
            alt: self.alt,
            ctrl: self.ctrl,
            shift: self.shift,
            mac_cmd: false,
            command: self.ctrl,
        }
    }

    pub fn format(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        let k_str = match self.key {
            Key::Plus | Key::Equals => "+",
            Key::Minus => "-",
            other => other.name(),
        };
        s.push_str(k_str);
        s
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppPreferences {
    pub theme: ThemeId,
    pub font_size: f32,
    pub load_address_hex: String,
    pub show_side_inspector: bool,
    #[serde(default)]
    pub vim_mode: bool,
    #[serde(default = "default_left_width")]
    pub left_sidebar_width: f32,
    #[serde(default = "default_right_width")]
    pub right_inspector_width: f32,
    #[serde(default = "default_diag_height")]
    pub diagnostics_height: f32,
    #[serde(default)]
    pub recent_files: Vec<String>,
    #[serde(default)]
    pub custom_keybinds: HashMap<Action, KeyChord>,
}

fn default_left_width() -> f32 {
    212.0
}
fn default_right_width() -> f32 {
    440.0
}
fn default_diag_height() -> f32 {
    120.0
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeId::ZT47,
            font_size: 14.5,
            load_address_hex: String::new(),
            show_side_inspector: true,
            vim_mode: false,
            left_sidebar_width: default_left_width(),
            right_inspector_width: default_right_width(),
            diagnostics_height: default_diag_height(),
            recent_files: Vec::new(),
            custom_keybinds: HashMap::new(),
        }
    }
}

impl AppPreferences {
    pub fn config_file_path() -> PathBuf {
        user_config_dir().join("preferences.json")
    }

    pub fn load() -> Self {
        let path = Self::config_file_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(mut prefs) = serde_json::from_str::<Self>(text.trim_start_matches('\u{feff}')) {
                prefs.font_size = prefs.font_size.clamp(9.0, 38.0);
                if prefs.load_address_hex.trim().eq_ignore_ascii_case("4200h") {
                    prefs.load_address_hex.clear();
                }
                return prefs;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = user_config_dir();
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let tmp = dir.join("preferences.json.tmp");
                let dst = dir.join("preferences.json");
                if std::fs::write(&tmp, json.as_bytes()).is_ok() {
                    let _ = std::fs::rename(&tmp, &dst)
                        .or_else(|_| std::fs::copy(&tmp, &dst).map(|_| ()));
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn chord_for(&self, action: Action) -> KeyChord {
        self.custom_keybinds
            .get(&action)
            .copied()
            .unwrap_or_else(|| action.default_chord())
    }

    pub fn shortcut_label(&self, action: Action) -> String {
        self.chord_for(action).format()
    }

    pub fn set_keybind(&mut self, action: Action, chord: KeyChord) {
        // Remove conflicting action if reassigned to the same chord
        let conflicts: Vec<Action> = Action::ALL
            .into_iter()
            .filter(|&a| a != action && self.chord_for(a) == chord)
            .collect();
        for c in conflicts {
            self.custom_keybinds.remove(&c);
        }
        if chord == action.default_chord() {
            self.custom_keybinds.remove(&action);
        } else {
            self.custom_keybinds.insert(action, chord);
        }
        self.save();
    }

    pub fn reset_keybinds(&mut self) {
        self.custom_keybinds.clear();
        self.save();
    }

    pub fn push_recent_file(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_files.retain(|p| p != trimmed);
        self.recent_files.insert(0, trimmed.to_string());
        if self.recent_files.len() > 10 {
            self.recent_files.truncate(10);
        }
        self.save();
    }

    /// Poll and consume matching global shortcut keys before editor input sees them.
    pub fn poll_triggered_action(&self, ctx: &egui::Context) -> Option<Action> {
        ctx.input_mut(|input| {
            // Also accept Ctrl+= for ZoomIn and Ctrl+0 will be checked separately
            for action in Action::ALL {
                let chord = self.chord_for(action);
                let mods = chord.modifiers();
                let triggered = input.consume_key(mods, chord.key)
                    || (action == Action::ZoomIn
                        && chord.ctrl
                        && (input.consume_key(Modifiers::COMMAND, Key::Equals)
                            || input.consume_key(
                                Modifiers::COMMAND | Modifiers::SHIFT,
                                Key::Plus,
                            )
                            || input.consume_key(
                                Modifiers::COMMAND | Modifiers::SHIFT,
                                Key::Equals,
                            )));
                if triggered {
                    // Prevent Ctrl+X bound to Execute (or any Ctrl+C/V/X bound to an action) from mutating editor text!
                    if chord.ctrl && chord.key == Key::X {
                        input.events.retain(|e| !matches!(e, egui::Event::Cut));
                    }
                    return Some(action);
                }
            }
            None
        })
    }
}
