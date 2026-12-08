//! The keys of an agent's own settings file that the page changes by a press and that are no start row: for Cursor Agent its Vim keys, the thinking that its screen draws and the line numbers that
//! it puts on code, for pi its theme and whether its screen hides the thinking. Each is a key that the card marks as written (`KeyKind::Toggle`, `KeyKind::Pick`), is read by the sheet as every key is, and is written by the one writer
//! (`agent_sheet::write`) when a person presses its switch or picks a word, one at a time, with an `Undo`. Nothing here reads a file or draws: it is given what `Data` read, so that each promise
//! is a test.
//!
//! The four keys of Codex's file that the start rows hold (`starts`) are not here, and no other agent's key is: a key is a row only where the agent is in `FILE_KEYS_OF` AND the card marks it, and
//! a card that marks a key that no row draws fails a test (`file_keys_tests`).
//!
//! A key that the file does not set is the agent's own default, which is what the control shows (the switches here are all off in the agent's own defaults: Cursor Agent's default
//! configuration and pi's `docs/settings.md` say so, read on 2026-12-06; the configuration guide that Cursor ships with its CLI says it of the line numbers, read on 2026-12-08). A switch writes `true` and `false`; the entry `Default` of a menu takes the key out of the file, so that the agent is
//! on its own default again, and a word that the file holds and the card does not list (a theme of a person's own) is shown as the file spells it and kept until a word is picked. A value
//! that is neither side of a switch is said as the file spells it, and the switch is not offered: a press would write over what the person put there.

use super::starts::{Choice, Source};
use crate::agent_sheet::{Held, Setting};
use crate::vendors::VendorId;
use crate::vendors::settings_sheet::{KeyKind, SettingKey};

/// The agents whose own file these rows write, besides Codex's start rows: the keys of their cards that are marked as written, and no other.
pub const FILE_KEYS_OF: [VendorId; 2] = [VendorId::Cursor, VendorId::Pi];

/// What a row has at its right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    /// A switch, with the side that it stands on: what the file says, or where it says nothing the agent's own default (off).
    Switch { on: bool },
    /// A menu of words after the entry `Default`: the entry that is lit, or none where the file holds a word that is no entry, which the chip says as the file spells it.
    Menu { choices: Vec<Choice>, lit: Option<usize>, stands: String },
    /// Nothing to press: the value is only said, as the file spells it. The file cannot be written now (it cannot be read, or its folder is not there), or it holds a value that is neither of the
    /// two sides of a switch and a press would write over what the person put there.
    Said { words: String },
}

/// One key of the agent's own file, as a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRow {
    /// The id of the key in the card (`SettingKey::id`): what the writer is asked for and what a script knows the row by.
    pub id: &'static str,
    pub title: &'static str,
    /// The one line that says what the key changes.
    pub about: String,
    pub control: Control,
    /// Where the value comes from, as the rows of a start say it.
    pub source: Source,
}

impl KeyRow {
    /// Whether a press on the control writes the file. Only the tests ask: the window matches the control.
    #[cfg(test)]
    pub fn can_press(&self) -> bool {
        !matches!(self.control, Control::Said { .. })
    }
}

/// The words of a key that the page draws: its title and the line that says what it changes, for the agent called `agent`. None for a key that is not one of the rows: a key that a card marks as
/// written and that has no words here is not drawn, and a test says so.
fn words(card: VendorId, id: &str, agent: &str) -> Option<(&'static str, String)> {
    Some(match (card, id) {
        (VendorId::Cursor, "vim") => (tr!("Vim keys"), tr_f!("Vim-style keys in the input of {agent}\u{2019}s own screen", agent = agent)),
        (VendorId::Cursor, "thinking") => (tr!("Show thinking"), tr_f!("Draws what the model thinks in {agent}\u{2019}s own screen", agent = agent)),
        (VendorId::Cursor, "line_numbers") => (tr!("Line numbers"), tr_f!("Numbers the lines of code in {agent}\u{2019}s own screen", agent = agent)),
        (VendorId::Pi, "theme") => (tr!("Theme"), tr_f!("The colors of {agent}\u{2019}s own screen", agent = agent)),
        (VendorId::Pi, "hide_thinking") => (tr!("Hide thinking"), tr_f!("Leaves what the model thinks out of {agent}\u{2019}s own screen", agent = agent)),
        _ => return None,
    })
}

/// The rows of the keys of `card`'s own file that the page changes: in the order of the card, none for an agent that is not in `FILE_KEYS_OF`. `file` is what the file holds at the keys of the
/// card (`Facts::settings`), `label` the file as a person writes its place, `can_write` whether a key may be changed now (`Facts::can_change`) and `unreadable` why the file is there and cannot
/// be read, where it cannot.
pub fn rows(card: VendorId, file: &[Setting], label: Option<&str>, can_write: bool, unreadable: Option<&str>) -> Vec<KeyRow> {
    if !FILE_KEYS_OF.contains(&card) {
        return Vec::new();
    }
    let Some(sheet) = card.spec().settings_sheet else { return Vec::new() };
    let label = label.unwrap_or_default();
    sheet.keys.iter().filter(|key| key.kind.is_written()).filter_map(|key| row_of(card, key, file, label, can_write, unreadable)).collect()
}

/// The entry that is the agent's own default: it has no value, and a pick of it takes the key out of the file.
fn own() -> Choice {
    Choice { value: None, shown: tr!("Default").to_string() }
}

fn row_of(card: VendorId, key: &SettingKey, file: &[Setting], label: &str, can_write: bool, unreadable: Option<&str>) -> Option<KeyRow> {
    let (title, about) = words(card, key.id, card.spec().display_name)?;
    let setting = file.iter().find(|setting| setting.key.id == key.id);
    let held = setting.map_or(Held::Unset, |setting| setting.held);
    let shown = setting.and_then(|setting| setting.shown.clone()).unwrap_or_default();
    let row = |control: Control, source: Source| Some(KeyRow { id: key.id, title, about: about.clone(), control, source });
    // What is not known is not said as a default: a file that cannot be read says why, and offers nothing to press.
    if let Some(why) = unreadable {
        return row(Control::Said { words: tr!("Unknown").to_string() }, Source::Unreadable(label.to_string(), why.to_string()));
    }
    let source = if held == Held::Unset { Source::OwnDefault } else { Source::SavedInFile(label.to_string()) };
    match key.kind {
        KeyKind::Toggle => {
            let on = match held {
                Held::Unset => false,
                Held::Flag(on) => on,
                // Neither side: the value is said as the file spells it and is never written over.
                Held::Word(_) | Held::Other => return row(Control::Said { words: shown }, source),
            };
            let control = if can_write { Control::Switch { on } } else { Control::Said { words: if on { tr!("On") } else { tr!("Off") }.to_string() } };
            row(control, source)
        }
        KeyKind::Pick(pick) => {
            let mut choices = vec![own()];
            choices.extend(pick.words.iter().map(|word| Choice { value: Some(word.value.to_string()), shown: word.shown.to_string() }));
            let (lit, stands) = match held {
                Held::Unset => (Some(0), String::new()),
                Held::Word(word) => (choices.iter().position(|choice| choice.value.as_deref() == Some(word)), String::new()),
                Held::Flag(_) | Held::Other => (None, shown),
            };
            let control = if can_write {
                Control::Menu { choices, lit, stands }
            } else {
                Control::Said { words: lit.and_then(|at| choices.get(at)).map_or(stands, |choice| choice.shown.clone()) }
            };
            row(control, source)
        }
        _ => None,
    }
}
