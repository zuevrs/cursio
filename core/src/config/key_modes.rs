//! `[[key_mode]]` (k2 of `build184_rex_keys_sequences_modes_scripts`; Rex's `KeyMode`): a named set of keys that is on only for a while.
//!
//! ```toml
//! [[key_mode]]
//! name = "panes"
//! until = "escape"          # not said: Escape. Or a command of the mode: the mode ends when a key of it has run that command.
//! takes_input = false       # not said: false. True lets the mode's keys be heard where an agent is typed to as well.
//! [key_mode.keys]
//! h = "focus-pane-left"     # a chord on the left, the id of a command on the right (the ids of `[keys]`, `key-mode:NAME`, `key-mode-leave`)
//! l = "focus-pane-right"
//!
//! [keys]
//! "key-mode:panes" = "ctrl-o"   # a key that turns the mode on, as any command's key
//! ```
//!
//! This module only READS the text, as `project.rs` does: the words stay words (a chord is not parsed here and a command is not looked for, so the
//! headless build keeps and writes the table whole), and what is wrong with a table that is readable is told by the window's side, `keymap::modes`.
//! What cannot be read at all is left out with a line in `KeyModes::problems`, and the file keeps it: this module never writes.

use std::collections::BTreeSet;

/// The most modes a file may define: a mode is a few keys for a while, and a list that is longer than this is a second keymap.
pub const MOST_MODES: usize = 16;

/// The most keys one mode may have.
pub const MOST_KEYS: usize = 64;

/// The most letters of a mode's name: the chip and the palette say it as it is.
pub const MOST_NAME: usize = 24;

/// What ends a mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Until {
    /// Escape, as long as the mode has no key of its own on Escape. What a mode that says nothing has.
    #[default]
    Escape,
    /// The command with this id, when a key of the mode has run it.
    Command(String),
}

/// One key of a mode, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeKey {
    /// The chord, in the words of `[keys]` (`h`, `cmd-j`, `shift-tab`).
    pub chord: String,
    /// What it does: the id of a command.
    pub command: String,
}

/// A mode, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyMode {
    pub name: String,
    pub keys: Vec<ModeKey>,
    pub until: Until,
    /// Whether the keys are heard where the keyboard is an agent's input (a Thread's field, a Terminal pane that runs a program of its own) too.
    pub takes_input: bool,
}

/// What `[[key_mode]]` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyModes {
    pub modes: Vec<KeyMode>,
    /// What could not be read, a line each, in plain words.
    pub problems: Vec<String>,
}

/// What a mode's table may say, for the line that names a word that is none of them.
const SETTINGS: &str = "name, keys, until, takes_input";

/// Whether `name` can be the name of a mode: it stands after `key-mode:` in a key's id and in the chip, so no space, no colon, no control letter.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= MOST_NAME && name.chars().all(|letter| letter.is_alphanumeric() || letter == '-' || letter == '_')
}

impl KeyModes {
    /// Reads the file's `key_mode` (its value in the file's table), a table at a time: one that is wrong is told and left out, the others are kept.
    pub fn read(value: Option<&toml::Value>) -> KeyModes {
        let mut read = KeyModes::default();
        let Some(value) = value else { return read };
        let toml::Value::Array(tables) = value else {
            read.problems.push("key_mode is not a list of tables ([[key_mode]]): it is left out".to_string());
            return read;
        };
        let mut named: BTreeSet<String> = BTreeSet::new();
        for (at, table) in tables.iter().enumerate() {
            if read.modes.len() >= MOST_MODES {
                read.problems.push(format!("key_mode: more than {MOST_MODES} modes, from the {} on they are left out", at + 1));
                break;
            }
            let toml::Value::Table(table) = table else {
                read.problems.push(format!("key_mode {} is not a table: it is left out", at + 1));
                continue;
            };
            if let Some(mode) = read_one(at + 1, table, &mut named, &mut read.problems) {
                read.modes.push(mode);
            }
        }
        read
    }

    /// The mode with this name, as the id `key-mode:NAME` says it (the case of the letters does not matter, for any letter: the way the twice-check of `read_one` lowers them, `fold::lower`
    /// for both, so that two names it takes for one are one here too, and `Работа` is found by `работа` and `İstanbul` by `istanbul`).
    pub fn named(&self, name: &str) -> Option<&KeyMode> {
        let wanted = crate::fold::lower(name);
        self.modes.iter().find(|mode| crate::fold::lower(&mode.name) == wanted)
    }
}

/// One table of `[[key_mode]]`; `at` counts from one, for the words of a table that has no name.
fn read_one(at: usize, table: &toml::Table, named: &mut BTreeSet<String>, problems: &mut Vec<String>) -> Option<KeyMode> {
    let name = match table.get("name") {
        Some(toml::Value::String(name)) if is_name(name.trim()) => name.trim().to_string(),
        Some(toml::Value::String(name)) if name.trim().is_empty() => {
            problems.push(format!("key_mode {at} has an empty name: it is left out"));
            return None;
        }
        Some(toml::Value::String(name)) => {
            let shown: String = name.chars().filter(|letter| !letter.is_control()).collect();
            problems.push(format!(
                "key_mode \"{}\": a name is letters, digits, - and _ ({MOST_NAME} at most), so that key-mode:NAME can say it: it is left out",
                crate::graphemes::head(&shown, 40)
            ));
            return None;
        }
        Some(_) => {
            problems.push(format!("key_mode {at}: name is not text: it is left out"));
            return None;
        }
        None => {
            problems.push(format!("key_mode {at} has no name: it is left out"));
            return None;
        }
    };
    if !named.insert(crate::fold::lower(&name)) {
        problems.push(format!("key_mode \"{name}\" is defined twice: the second is left out"));
        return None;
    }
    let mut mode = KeyMode { name: name.clone(), keys: Vec::new(), until: Until::Escape, takes_input: false };
    for (key, value) in table {
        match key.as_str() {
            "name" => {}
            "keys" => read_keys(&name, value, &mut mode, problems),
            "until" => match value {
                toml::Value::String(word) if word.trim().eq_ignore_ascii_case("escape") => mode.until = Until::Escape,
                toml::Value::String(word) if !word.trim().is_empty() => mode.until = Until::Command(word.trim().to_string()),
                _ => problems.push(format!("key_mode \"{name}\": until is not escape or the id of a command: Escape ends it")),
            },
            "takes_input" => match value {
                toml::Value::Boolean(on) => mode.takes_input = *on,
                _ => problems.push(format!("key_mode \"{name}\": takes_input is not true or false: false is used")),
            },
            other => problems.push(format!("key_mode \"{name}\": {other} is not a setting of a key mode ({SETTINGS}): ignored, and left in the file")),
        }
    }
    Some(mode)
}

/// The `keys` table of one mode: a chord, and the id of a command.
fn read_keys(name: &str, value: &toml::Value, mode: &mut KeyMode, problems: &mut Vec<String>) {
    let toml::Value::Table(table) = value else {
        problems.push(format!("key_mode \"{name}\": keys is not a table of key = command: the mode has no keys"));
        return;
    };
    for (chord, command) in table {
        if mode.keys.len() >= MOST_KEYS {
            problems.push(format!("key_mode \"{name}\": more than {MOST_KEYS} keys, the rest are left out"));
            return;
        }
        match command {
            toml::Value::String(command) if !command.trim().is_empty() => {
                mode.keys.push(ModeKey { chord: chord.trim().to_string(), command: command.trim().to_string() });
            }
            _ => problems.push(format!("key_mode \"{name}\": {chord} is not the id of a command: it is left out")),
        }
    }
}
