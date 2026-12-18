//! The shortcuts that a file may carry: which commands, and how a key is said so that it means the same on a Mac and on Windows.
//!
//! A command travels only if its id is in `SAFE_ACTIONS`, which lists commands that move the view or the focus, change what is shown, or copy and find text: nothing that
//! sends a message, answers an agent, approves or denies, starts or stops a program, closes or ends something, or runs what a person wrote (`send-*`, `key_run`, `key_commands` and the
//! modes of keys are not in the list and never read). A key is `primary-shift-t`, with a word for each modifier that does not depend on the keyboard: `primary` is the key that has the
//! commands, Command on a Mac and Control on Windows; `control` is the Control key of a Mac, which has no twin on Windows. Nothing is changed in a key on the way: the other computer reads
//! the same words with its own `primary`, and says so in the preview, key by key, before anything is written.

use super::Platform;
use super::allow::{Left, Place, Why, tidy};
use crate::keymap::chord::{Chord, Mods};

/// The commands whose keys may travel. A command that is not here is not carried, whatever the file says and whatever the Cursio that wrote it had: a later Cursio's new command has to be put here
/// before a file carries its key.
pub const SAFE_ACTIONS: &[&str] = &[
    // What is shown.
    "minimize",
    "toggle-full-screen",
    "open-settings",
    "open-diagnostics",
    "show-keyboard-shortcuts",
    "zen-mode",
    "glance-at-bar",
    "glance-at-heads",
    "toggle-appearance",
    "bigger-text",
    "smaller-text",
    "actual-text-size",
    "bigger-interface",
    "smaller-interface",
    "reset-interface",
    "toggle-files",
    "toggle-files-fill",
    "show-all-tabs",
    "toggle-activity",
    // Panes.
    "split-right",
    "split-down",
    "split-left",
    "split-up",
    "split-best-fit",
    "next-pane",
    "previous-pane",
    "focus-pane-left",
    "focus-pane-right",
    "focus-pane-up",
    "focus-pane-down",
    "resize-pane-left",
    "resize-pane-right",
    "resize-pane-up",
    "resize-pane-down",
    "move-pane-left",
    "move-pane-right",
    "move-pane-up",
    "move-pane-down",
    "equalize-panes",
    "zoom-pane",
    "switch-form",
    "go-to-recent-pane",
    "go-to-recent-pane-in-tab",
    "focus-back-in-window",
    "focus-back-in-tab",
    "park-pane",
    "parked-panes",
    "pop-out-pane",
    // Tabs.
    "new-tab",
    "new-terminal",
    "new-thread",
    "reopen-closed-tab",
    "pin-tab",
    "rename-tab",
    "mark-as-unread",
    "next-tab",
    "previous-tab",
    "go-to-recent-tab",
    "recent-tabs",
    "recent-tabs-oldest",
    "recent-agents",
    "least-recent-agents",
    "move-tab-left",
    "move-tab-right",
    "move-tab-up",
    "move-tab-down",
    "tab-1",
    "tab-2",
    "tab-3",
    "tab-4",
    "tab-5",
    "tab-6",
    "tab-7",
    "tab-8",
    "tab-9",
    // The Terminal.
    "copy",
    "paste",
    "select-all",
    "clear-screen",
    "previous-prompt",
    "next-prompt",
    "select-last-output",
    "copy-last-output",
    "select-block-output",
    "copy-mode",
    // Finding and going.
    "find",
    "find-next",
    "find-previous",
    "find-file",
    "search-in-files",
    "next-search-result",
    "previous-search-result",
    "go-back",
    "go-forward",
    "go-to-line",
    "go-to-project",
    "go-to-tab",
    "go-to-session",
    "focus-files",
    "focus-changes",
    "focus-sessions",
    "focus-next-area",
    "focus-previous-area",
    "next-unviewed-file",
    "open-branch-picker",
    "command-history",
    "quick-look",
    "next-agent",
    "previous-agent",
    "next-attention",
    "next-computer",
    "previous-computer",
    // The Thread.
    "thread-prev-prompt",
    "thread-next-prompt",
    "thread-page-up",
    "thread-page-down",
    "thread-start",
    "thread-end",
];

/// The id of a command that travels, as the list spells it. None for any other.
pub fn safe_id(id: &str) -> Option<&'static str> {
    SAFE_ACTIONS.iter().copied().find(|safe| *safe == id)
}

/// The most keys that one command carries.
pub const MOST_KEYS_OF_ONE: usize = 4;

/// One key in the words that do not depend on the computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Portable {
    /// Command on a Mac, Control on Windows: the key that has the commands.
    pub primary: bool,
    /// The Control key of a Mac.
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// The key as GPUI names it: a character, or a name (`enter`, `f10`).
    pub key: String,
}

impl Portable {
    /// Reads one key, in the one way that a file writes it: the modifiers in the order `primary`, `control`, `alt`, `shift`, each once, then the key by the name GPUI gives it (small letters).
    /// Nothing for a key said another way: a person's `cmd-t` in a file is not one that this file reads, so that a key has one spelling and no two can differ by it.
    pub fn parse(word: &str) -> Option<Portable> {
        let mut rest = word;
        let mut held = [false; 4];
        for (place, name) in ["primary", "control", "alt", "shift"].into_iter().enumerate() {
            if let Some(after) = rest.strip_prefix(name).and_then(|after| after.strip_prefix('-')).filter(|after| !after.is_empty()) {
                held[place] = true;
                rest = after;
            }
        }
        // What is left is the key alone: a word of a modifier, a capital or a second key in it is not.
        let alone = Chord::parse(rest)?;
        if alone.mods != Mods::NONE || alone.key != rest {
            return None;
        }
        Some(Portable { primary: held[0], control: held[1], alt: held[2], shift: held[3], key: alone.key })
    }

    /// The words of the file for it.
    pub fn word(&self) -> String {
        let mut out = String::new();
        for (held, name) in [(self.primary, "primary"), (self.control, "control"), (self.alt, "alt"), (self.shift, "shift")] {
            if held {
                out.push_str(name);
                out.push('-');
            }
        }
        out.push_str(&self.key);
        out
    }

    /// A key of this computer in the words that fit both. The Windows key has no twin on a Mac, and a Mac's Command none on Windows, so a key with it is not carried.
    pub fn from_chord(chord: &Chord, from: Platform) -> Result<Portable, Why> {
        let held = chord.mods;
        let one = match from {
            Platform::Mac => Portable { primary: held.cmd, control: held.ctrl, alt: held.alt, shift: held.shift, key: chord.key.clone() },
            Platform::Windows if held.cmd => return Err(Why::NotOneKey),
            Platform::Windows => Portable { primary: held.ctrl, control: false, alt: held.alt, shift: held.shift, key: chord.key.clone() },
        };
        Ok(one)
    }

    /// The key as the keymap of the computer `to` says it. None when it cannot be said there: `primary` and `control` together are two Controls on Windows.
    pub fn on(&self, to: Platform) -> Option<Chord> {
        let mods = match to {
            Platform::Mac => Mods { ctrl: self.control, alt: self.alt, shift: self.shift, cmd: self.primary },
            Platform::Windows if self.primary && self.control => return None,
            Platform::Windows => Mods { ctrl: self.primary || self.control, alt: self.alt, shift: self.shift, cmd: false },
        };
        Some(Chord::new(mods, &self.key))
    }

    /// Whether the key is pressed with another physical key on the computer that reads it than on the one that wrote it: the key that has the commands is Command on one and Control on the other.
    pub fn moves_a_modifier(&self, from: Platform, to: Platform) -> bool {
        self.primary && from != to
    }
}

/// One command and the keys that a file gives it. No keys is a command that has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEntry {
    pub id: &'static str,
    pub chords: Vec<Portable>,
}

/// The shortcuts of a person's own `[keys]` table that a file may carry, and what stays behind. Only a command of `SAFE_ACTIONS` is read, and only when each of its words is one plain
/// key of this computer: a sequence, a key after the prefix and a double tap are keys of a way of working that the other computer may not have, so such a command stays whole.
pub fn from_settings(settings: &toml::Table, from: Platform) -> (Vec<KeyEntry>, Vec<Left>) {
    let mut taken = Vec::new();
    let mut left = Vec::new();
    let Some(table) = settings.get("keys").and_then(toml::Value::as_table) else { return (taken, left) };
    for id in SAFE_ACTIONS {
        let Some(value) = table.get(*id) else { continue };
        match entry_of(id, value, from) {
            Ok(entry) => taken.push(entry),
            Err(why) => left.push(Left { place: Place::Named(tidy(id)), why }),
        }
    }
    for id in table.keys().filter(|id| safe_id(id).is_none()) {
        left.push(Left { place: Place::Named(tidy(id)), why: Why::NotCarried });
    }
    (taken, left)
}

fn entry_of(id: &'static str, value: &toml::Value, from: Platform) -> Result<KeyEntry, Why> {
    let words: Vec<&str> = match value {
        toml::Value::String(word) => vec![word.as_str()],
        toml::Value::Array(list) => list.iter().map(|word| word.as_str().ok_or(Why::WrongKind)).collect::<Result<_, _>>()?,
        _ => return Err(Why::WrongKind),
    };
    let mut chords: Vec<Portable> = Vec::new();
    for word in words {
        let chord = Chord::parse(word).ok_or(Why::NotOneKey)?;
        let one = Portable::from_chord(&chord, from)?;
        // The keymap reads a key that is said twice as one key (`edit::tokens_of`): so does a file.
        if !chords.contains(&one) {
            chords.push(one);
        }
    }
    if chords.len() > MOST_KEYS_OF_ONE {
        return Err(Why::OutOfRange);
    }
    Ok(KeyEntry { id, chords })
}
