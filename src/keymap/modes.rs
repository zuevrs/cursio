//! Key modes (k2 of `build184_rex_keys_sequences_modes_scripts`; Rex's `KeyMode`): a named set of keys that is on only for a while, defined in the file
//! as `[[key_mode]]` (`config/key_modes.rs` reads the words) and turned on by the entry `key-mode:NAME` of `[keys]`, which has chords as any command
//! has (`"key-mode:panes" = "ctrl-o"`), and by a line of the palette. While a mode is on its keys are heard before the keymap and before the
//! sequences, the entry `key-mode-leave` (and Escape, unless the mode has a key of its own on it, or says another `until`) turns it off, and a quiet
//! chip in the bar says its name and is the way out too.
//!
//! The two entries are not rows of the table (`table.rs`): like `send-KEY` (`send.rs`) they name no command of the window, so they bind chords to an
//! action of their own, `EnterKeyMode` and `KeyModeLeave`, which the app answers (`listen.rs`), and the Keyboard page tells what is wrong with them
//! (`problems`) but does not list them as commands.
//!
//! A mode is an OVERLAY and nothing more: it never changes the keymap, the prefix or a sequence. Turning it on and off moves one name (`Switch`), so
//! leaving it restores the base table as it was, because the base table was never touched. What a press does while a mode is on is `Mode::hear`, a
//! pure function of the press and of where the keyboard is (`Place`); `listen.rs` reads the window for those two and runs what comes out.
//!
//! WHERE A MODE'S KEYS ARE HEARD. In the panes, and on the bare window. Never in a field or a sheet (the palette, the find bar, a rename, the settings:
//! a letter of a mode must not be taken from what a person types there), and, unless the mode says `takes_input = true`, never where an agent is typed
//! to: a Thread's field, and a Terminal pane that runs a program of its own (a screen of its own or no shell at the foreground, `Raw` in the pane's
//! key context). There the keys are the agent's and a mode with plain letters would take them out of a sentence.

use super::chains::is_modifier;
use super::chord::{Chord, Mods};
use super::edit::{self, Token, same_key};
use super::layout::Layout;
use super::table::{Row, row_of};
use crate::config::KeysConfig;
use crate::config::key_modes::Until;
use gpui_kit::{App, KeyBinding};

/// What the id of an entry of `[keys]` that turns a mode on begins with: `key-mode:panes`.
pub const ENTER_PREFIX: &str = "key-mode:";

/// The id of the entry of `[keys]` that turns the mode that is on off.
pub const LEAVE: &str = "key-mode-leave";

/// The context that the keys of these entries live in: the whole window, as most commands do.
const CONTEXT: &str = "Workspace";

/// The name of the mode that an id turns on, when the id is of that kind: `key-mode:panes` names `panes`.
pub fn name_of(id: &str) -> Option<&str> {
    id.strip_prefix(ENTER_PREFIX).filter(|name| !name.is_empty())
}

/// Whether an id of `[keys]` is one of the two entries of this module, whether or not it is any good: the table's own reading leaves it to us.
pub fn is_entry(id: &str) -> bool {
    id == LEAVE || name_of(id).is_some() || id == ENTER_PREFIX.trim_end_matches(':')
}

/// What one entry of `[keys]` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Turns the mode of this name on (the file's spelling of its name).
    Enter(String),
    /// Turns the mode that is on off.
    Leave,
}

/// What the entry with this id does, when it is one whose mode the file defines (`key-mode-leave` always is). None for an id of another kind and for
/// an entry of a mode that is not there, which `problems` tells.
pub fn entry_of(id: &str, keys: &KeysConfig) -> Option<Entry> {
    if id == LEAVE {
        return Some(Entry::Leave);
    }
    keys.modes.named(name_of(id)?).map(|mode| Entry::Enter(mode.name.clone()))
}

/// What a mode's key does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    /// Runs a command of the table.
    Row(&'static Row),
    /// Turns the mode of this name on, in place of the one that is on.
    Enter(String),
    /// Turns the mode off.
    Leave,
}

/// What ends a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Escape, unless the mode has a key of its own on Escape.
    Escape,
    /// The mode ends right after a key of it has done this.
    After(Does),
}

/// A mode as the window works with it: its keys read as chords and commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub keys: Vec<(Chord, Does)>,
    pub until: Ending,
    pub takes_input: bool,
}

/// What a press means to a mode that is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Not the mode's: the press goes on as if no mode were on.
    Pass,
    /// A key of the mode: this is done, and the press is used up.
    Do(Does),
    /// Escape, and the mode ends with it: the press is used up.
    Leave,
}

/// Where the keyboard is, for the one question a mode asks of it: may the mode's keys be heard here?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The panes and the bare window: nothing is typed to here, the keys are heard.
    Free,
    /// An agent is typed to here: a Thread's field, a Terminal pane with a program of its own. Heard only when the mode says `takes_input`.
    AgentInput,
    /// A field or a sheet of the window's own: never heard.
    Text,
}

/// The key context of the question that the first run of a key's program asks (`workspace/key_run.rs`).
pub const KEY_RUN_ASK: &str = "KeyRunAsk";

/// The key context of the sheet that makes or changes an assistant (`workspace/assistant_sheet.rs`). It is spelled as a name that a machine reads, as `CLOSE_ASK` is, so that the language lint does not
/// count it as one more English text of the window.
pub const ASSISTANT_SHEET: &str = "assistant-sheet";

/// The key context of the card that says what would be handed to an assistant (`workspace/handover_card.rs`), spelled as `ASSISTANT_SHEET` is.
pub const HANDOVER_CARD: &str = "handover-card";

/// The key context of the card of what an assistant keeps in mind and what it did (`workspace/assistant_notes.rs`), spelled as `ASSISTANT_SHEET` is.
pub const ASSISTANT_NOTES: &str = "assistant-notes";

/// The key context of the sheet that writes one reply for several Threads (`workspace/reply_sheet.rs`), spelled as `ASSISTANT_SHEET` is.
pub const REPLY_SHEET: &str = "reply-sheet";

/// The key context of the card that closing a tab or a pane with a busy agent asks (`workspace/close_ask.rs`). It is spelled as a name that a machine reads (lower case, hyphens, like the
/// names of the probes) so that the language lint does not count it as one more English text of the window.
pub const CLOSE_ASK: &str = "close-ask";

/// The key contexts of the sheets and the named fields of the window that are typed in or answered with keys: a mode's keys are never heard in them.
pub const TEXT_PLACES: &[&str] = &[
    "Palette", "Field", "Find", "QuickEntry", "Ask", "Permit", "Settings", "Welcome", "Import", "PickerSheet", "OmpSettings", "PictureViewer", "PictureGallery", "EffortCard",
    "PopupMenu", "Region", "SideCard", KEY_RUN_ASK, CLOSE_ASK, ASSISTANT_SHEET, HANDOVER_CARD, ASSISTANT_NOTES, REPLY_SHEET,
];

/// Where the keyboard is, from the key contexts of the element that has it: `has` says whether an identifier is among them (`Terminal`, `Composer`).
/// A sheet or a field of the window's own wins over what is under it; then an agent's input; then any other text field (the kit's `Input`).
pub fn place(has: impl Fn(&str) -> bool) -> Place {
    if TEXT_PLACES.iter().any(|&context| has(context)) {
        Place::Text
    } else if has("Composer") || (has("Terminal") && has("Raw")) {
        Place::AgentInput
    } else if has("Input") {
        Place::Text
    } else {
        Place::Free
    }
}

/// Whether `press` types a character where the keyboard is: a letter, a digit, a sign or the space bar with no Control, Option or Command held (Shift is how a capital or a sign
/// is typed), into a field or a sheet of the window's own or into a Thread's field. Such a press is the field's: it is no start of a sequence, so the letters of a word that is
/// being typed are neither held back for a second and a half nor taken to run a command. A program's own screen in a pane is not a field of ours (`place`), and a sequence that begins
/// with a letter is still heard there. `has` is the same question as `place` asks.
pub fn types_into_text(press: &Chord, has: impl Fn(&str) -> bool) -> bool {
    let held = press.mods;
    let character = press.is_char_key() || press.key == "space";
    character && !(held.ctrl || held.alt || held.cmd) && (place(&has) == Place::Text || has("Composer"))
}

impl Mode {
    /// What a press does while this mode is on. `layout` is the keyboard layout in use, for a key that the layout types another way.
    pub fn hear(&self, press: &Chord, place: Place, layout: Option<&Layout>) -> Heard {
        if place == Place::Text || (place == Place::AgentInput && !self.takes_input) || is_modifier(&press.key) {
            return Heard::Pass;
        }
        if let Some((_, does)) = self.keys.iter().find(|(held, _)| edit::arrives_as(held, press, layout)) {
            return Heard::Do(does.clone());
        }
        if self.until == Ending::Escape && press.key == "escape" && press.mods == Mods::NONE {
            return Heard::Leave;
        }
        Heard::Pass
    }

    /// Whether the mode is over once a key of it has done `does`.
    pub fn ends_after(&self, does: &Does) -> bool {
        *does == Does::Leave || matches!(&self.until, Ending::After(held) if held == does)
    }

    /// What the mode's keys do, one line each, as a person reads it: `H Focus pane left`. For the page, the notice and the scripts.
    pub fn lines(&self) -> Vec<String> {
        self.keys.iter().map(|(chord, does)| format!("{} {}", chord.glyphs(), words_of(does))).collect()
    }

    /// How the mode ends, in a sentence of its own, for the page and the palette: `Esc leaves it`.
    pub fn ending_words(&self) -> String {
        match &self.until {
            Ending::Escape => tr!("Esc leaves it").to_string(),
            Ending::After(Does::Leave) => tr!("Its own leave key ends it").to_string(),
            Ending::After(does) => tr_f!("It ends after {}", words_of(does)),
        }
    }
}

/// What a key's doing is called, in the words of the palette and of the language of the window.
pub fn words_of(does: &Does) -> String {
    match does {
        Does::Row(row) => tr!(row.words).to_string(),
        Does::Enter(name) => tr_f!("Key mode: {name}", name = name),
        Does::Leave => tr!("Leave key mode").to_string(),
    }
}

/// The modes of a file, as the window works with them. A key whose chord is none, whose command is none, or that a key of the same mode has
/// already taken, is left out, and an `until` that cannot end the mode is Escape: `problems` says each in words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    modes: Vec<Mode>,
}

/// The command that an id of a key's doing names: `key-mode-leave`, `key-mode:NAME` of a mode the file defines, or a command of the table.
fn resolve(id: &str, keys: &KeysConfig) -> Option<Does> {
    match entry_of(id, keys) {
        Some(Entry::Leave) => Some(Does::Leave),
        Some(Entry::Enter(name)) => Some(Does::Enter(name)),
        None if is_entry(id) => None,
        None => row_of(id).map(Does::Row),
    }
}

impl Modes {
    /// The modes that `keys` defines.
    pub fn of(keys: &KeysConfig) -> Modes {
        let mut modes = Vec::new();
        for defined in &keys.modes.modes {
            let mut mode = Mode { name: defined.name.clone(), keys: Vec::new(), until: Ending::Escape, takes_input: defined.takes_input };
            for key in &defined.keys {
                let (Some(chord), Some(does)) = (Chord::parse(&key.chord), resolve(&key.command, keys)) else { continue };
                if mode.keys.iter().any(|(held, _)| same_key(held) == same_key(&chord)) {
                    continue;
                }
                mode.keys.push((chord, does));
            }
            if let Until::Command(id) = &defined.until
                && let Some(does) = resolve(id, keys)
                && (does == Does::Leave || mode.keys.iter().any(|(_, held)| *held == does))
            {
                mode.until = Ending::After(does);
            }
            modes.push(mode);
        }
        Modes { modes }
    }

    /// The mode with this name, as the id `key-mode:NAME` says it (the case of the letters does not matter).
    pub fn named(&self, name: &str) -> Option<&Mode> {
        self.modes.iter().find(|mode| mode.name.eq_ignore_ascii_case(name))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Mode> {
        self.modes.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.modes.is_empty()
    }
}

/// What a press did to the mode that is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Nobody's here: the press goes on.
    Pass,
    /// The press was used up and a command is to be run for it.
    Run(&'static Row),
    /// The press was used up and the mode changed or ended: nothing is run.
    Taken,
}

/// Which mode is on, if any: the one thing a mode changes. The keymap stays as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Switch {
    active: Option<String>,
}

impl Switch {
    /// The name of the mode that is on.
    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// Turns the mode `name` on (the file's spelling of it) in place of any that is on; false for a name that is no mode.
    pub fn enter(&mut self, modes: &Modes, name: &str) -> bool {
        match modes.named(name) {
            Some(mode) => {
                self.active = Some(mode.name.clone());
                true
            }
            None => false,
        }
    }

    /// Turns the mode that is on off; false when none was.
    pub fn leave(&mut self) -> bool {
        self.active.take().is_some()
    }

    /// What a press does with the mode that is on. A mode that the file no longer has is off.
    pub fn press(&mut self, modes: &Modes, press: &Chord, place: Place, layout: Option<&Layout>) -> Pressed {
        let Some(name) = self.active.clone() else { return Pressed::Pass };
        let Some(mode) = modes.named(&name) else {
            self.active = None;
            return Pressed::Pass;
        };
        match mode.hear(press, place, layout) {
            Heard::Pass => Pressed::Pass,
            Heard::Leave => {
                self.active = None;
                Pressed::Taken
            }
            Heard::Do(does) => {
                if mode.ends_after(&does) {
                    self.active = None;
                }
                match does {
                    Does::Row(row) => Pressed::Run(row),
                    Does::Leave => {
                        self.active = None;
                        Pressed::Taken
                    }
                    Does::Enter(next) => {
                        self.active = Some(next);
                        Pressed::Taken
                    }
                }
            }
        }
    }
}

/// The entries of `[keys]` that turn a mode on or off, each with its id, what it does and its words: those whose mode the file defines. The others are
/// told by `problems` and bind nothing.
pub fn entries(keys: &KeysConfig) -> impl Iterator<Item = (&str, Entry, &[String])> {
    keys.rows.iter().filter_map(move |(id, words)| entry_of(id, keys).map(|entry| (id.as_str(), entry, words.as_slice())))
}

/// The bindings of those entries: one for each chord of each entry, to `EnterKeyMode` or `KeyModeLeave` in the window's context. A word that is not
/// one chord makes none: an entry of this kind takes chords only, and `problems` says so.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    let mut all = Vec::new();
    for (_, entry, words) in entries(keys) {
        for chord in words.iter().filter_map(|word| Chord::parse(word)) {
            let action: Box<dyn gpui_kit::Action> = match &entry {
                Entry::Enter(name) => Box::new(crate::actions::EnterKeyMode(name.clone())),
                Entry::Leave => Box::new(crate::actions::KeyModeLeave),
            };
            all.extend(super::bindings::bind(&chord.unparse(), action, CONTEXT, cx));
        }
    }
    all
}

/// An entry of this kind and a command of the table that have the same chord where the keyboard can be in both: the entry's id, the command and the key.
/// The entry is bound in the whole window, so every command that has the chord in a context that can be inside the window is met.
fn entry_clashes(keys: &KeysConfig) -> Vec<(&str, &'static Row, Chord)> {
    let mut found: Vec<(&str, &'static Row, Chord)> = Vec::new();
    for (id, _, words) in entries(keys) {
        let mut mine: Vec<Chord> = Vec::new();
        for chord in words.iter().filter_map(|word| Chord::parse(word)).map(|chord| same_key(&chord)) {
            if !mine.contains(&chord) {
                mine.push(chord);
            }
        }
        for row in super::table::all().iter().filter(|row| row.contexts().any(|context| edit::overlap(context, CONTEXT))) {
            for token in edit::tokens_of(row, keys) {
                if let Token::Chord(chord) = token
                    && mine.contains(&same_key(&chord))
                    && !found.iter().any(|(entry, held, key)| *entry == id && held.id == row.id && *key == same_key(&chord))
                {
                    found.push((id, row, same_key(&chord)));
                }
            }
        }
    }
    found
}

/// What is wrong with the modes and with the entries that turn them on, a line each, in plain words. What is right still works.
pub fn problems(keys: &KeysConfig) -> Vec<String> {
    let mut out = keys.modes.problems.clone();
    for defined in &keys.modes.modes {
        let name = &defined.name;
        let mut taken: Vec<(&str, Chord)> = Vec::new();
        for key in &defined.keys {
            let Some(chord) = Chord::parse(&key.chord) else {
                out.push(match Token::parse(&key.chord) {
                    Some(_) => tr_f!(
                        "key_mode \"{name}\": {} is not a single chord: a key of a mode is one chord, like {}: it is left out",
                        key.chord,
                        crate::os_words::example_chord("cmd-j"),
                        name = name
                    ),
                    None => tr_f!(
                        "key_mode \"{name}\": {} is not a key (they are written like h or {}): it is left out",
                        key.chord,
                        crate::os_words::example_chord("cmd-j"),
                        name = name
                    ),
                });
                continue;
            };
            if resolve(&key.command, keys).is_none() {
                out.push(match edit::nearest(&key.command) {
                    Some(near) => tr_f!(
                        "key_mode \"{name}\": {} runs {}, which is not a command (did you mean {near}?): it is left out",
                        key.chord,
                        key.command,
                        name = name,
                        near = near
                    ),
                    None => tr_f!("key_mode \"{name}\": {} runs {}, which is not a command: it is left out", key.chord, key.command, name = name),
                });
                continue;
            }
            if let Some((first, _)) = taken.iter().find(|(_, held)| *held == same_key(&chord)) {
                out.push(tr_f!("key_mode \"{name}\": {first} and {} are the same key: the first is kept", key.chord, name = name, first = first));
                continue;
            }
            taken.push((key.chord.as_str(), same_key(&chord)));
        }
        if let Until::Command(id) = &defined.until {
            let ends = Modes::of(keys).named(name).is_some_and(|mode| matches!(mode.until, Ending::After(_)));
            if resolve(id, keys).is_none() {
                out.push(tr_f!("key_mode \"{name}\": until is {id}, which is not a command: Escape ends it", name = name, id = id));
            } else if !ends {
                out.push(tr_f!("key_mode \"{name}\": until is {id} and no key of the mode does that: Escape ends it", name = name, id = id));
            }
        }
    }
    for (id, words) in &keys.rows {
        if !is_entry(id) {
            continue;
        }
        if entry_of(id, keys).is_none() {
            out.push(match name_of(id) {
                Some(name) => tr_f!("keys.{id}: there is no key mode called {name}: it is left out", id = id, name = name),
                None => tr_f!("keys.{id} is not a command: a key mode's entry is key-mode:NAME, or key-mode-leave: it is left out", id = id),
            });
            continue;
        }
        for word in words {
            if Chord::parse(word).is_some() {
                continue;
            }
            out.push(match Token::parse(word) {
                Some(_) => tr_f!(
                    "keys.{id}: \"{word}\" is not a single chord: an entry for a key mode takes one chord at a time, like ctrl-g: it is left out",
                    id = id,
                    word = word
                ),
                None => tr_f!("keys.{id}: \"{word}\" is not a key (they are written like ctrl-g): it is left out", id = id, word = word),
            });
        }
    }
    for (id, row, chord) in entry_clashes(keys) {
        out.push(tr_f!("keys.{id} and {} both have {}: only one of them runs", tr!(row.words), chord.glyphs(), id = id));
    }
    out
}
