//! A key that runs several commands one after another (b3659; Cursor's `runCommands`, and the shortcuts of Rex that hold a list), written in the file as
//! `[[key_commands]]` (`config/key_commands.rs` reads the words): `keys` (each ONE chord) and `commands` (the ids that `[keys]` takes, in the order they run).
//!
//! The entries are not rows of the table (`table.rs`) and not entries of `[keys]`: each key is bound to the action `RunKeyCommands` with the entry's place in
//! `Entries`, which the window answers (`workspace/key_commands.rs`), and the Keyboard page tells what is wrong with them (`problems`).
//!
//! A command is sent as the action of its own key, the way a press of that key sends it, to whatever has the keyboard at that moment. The first goes at once and
//! each of the others goes when the place that has the keyboard says that it is ready for it (`Ready`), and never sooner than two frames after the one before it (`send`), so that a
//! command that moves the keyboard (the next pane, a new tab) has done it, and the window has drawn the place that it moved it to, when the next one asks where the keyboard is. A command that has nothing to do where it is (a copy with
//! nothing selected) does nothing, as its key would, and the rest still run. The commands of an entry are the commands of the table and nothing else: no program (that is `[[key_run]]`), no key mode.

use super::bindings::bind;
use super::chord::Chord;
use super::edit::{self, Token, same_key};
use super::scripts::may_run;
use super::table::{ROWS, Row, row_of};
use crate::actions::RunKeyCommands;
use crate::config::KeysConfig;
use crate::config::key_commands::KeyCommand;
use gpui_kit::{Action, App, KeyBinding, NoAction, Window};
use std::rc::Rc;

/// The context that the keys of these entries live in: the whole window, as most commands do. And the one that they are quiet in. They are names of contexts and never read
/// as words, so they are spelled with `stringify!`, which is no text of a window (see `table::CHAT`).
const CONTEXT: &str = stringify!(Workspace);
const PALETTE: &str = stringify!(Palette);

/// A readable entry of the file, as the window runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its place in `Entries`: what the action of its keys carries.
    pub at: usize,
    /// What it is called: the entry's `name`, else the names of its commands with a `+` between them.
    pub name: String,
    /// The ids of its commands, in the order they run: the ones that the table has. The others are told by `problems`.
    pub ids: Vec<&'static str>,
    /// The keys that run it: one chord each, the same key not twice.
    pub keys: Vec<Chord>,
}

impl Entry {
    /// The commands, as rows of the table, in the order they run.
    pub fn rows(&self) -> impl Iterator<Item = &'static Row> + '_ {
        self.ids.iter().filter_map(|id| row_of(id))
    }

    /// What it does, in the words of the page: `Runs Split right, then Pane right`.
    pub fn says(&self) -> String {
        let words: Vec<&str> = self.rows().map(|row| tr!(row.words)).collect();
        tr_f!("Runs {}", words.join(tr!(", then ")))
    }
}

/// The entries of a file that can be run: the ones that have a command of the table and a key that is one chord. The others are told by `problems`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entries {
    list: Vec<Entry>,
}

impl Entries {
    pub fn of(keys: &KeysConfig) -> Entries {
        let mut list: Vec<Entry> = Vec::new();
        for entry in &keys.commands.entries {
            let ids: Vec<&'static str> = entry.commands.iter().filter_map(|word| row_of(word)).map(|row| row.id).collect();
            let chords = chords_of(entry);
            if ids.is_empty() || chords.is_empty() {
                continue;
            }
            let name = entry.name.clone().unwrap_or_else(|| ids.iter().filter_map(|id| row_of(id)).map(|row| tr!(row.words)).collect::<Vec<_>>().join(" + "));
            list.push(Entry { at: list.len(), name, ids, keys: chords });
        }
        Entries { list }
    }

    /// The entry that the action of a key names.
    pub fn get(&self, at: usize) -> Option<&Entry> {
        self.list.get(at)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.list.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// The chords of an entry that are one chord each and may run something, the same key once. A key may run what a program's key may (`scripts::may_run`): a
/// plain key, or Shift with a letter, is what is typed, and a binding on it would take that letter from every field and every program in the window.
fn chords_of(entry: &KeyCommand) -> Vec<Chord> {
    let mut out: Vec<Chord> = Vec::new();
    for chord in entry.keys.iter().filter_map(|word| Chord::parse(word)).filter(may_run) {
        if !out.iter().any(|held| same_key(held) == same_key(&chord)) {
            out.push(chord);
        }
    }
    out
}

/// The bindings of the entries: one for each chord of each, to `RunKeyCommands` in the window's context, and with the palette open the key does nothing, as the
/// keys of the table's own do not change the window behind it.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    let mut all = Vec::new();
    for entry in Entries::of(keys).iter() {
        for chord in &entry.keys {
            all.extend(bind(&chord.unparse(), Box::new(RunKeyCommands(entry.at)), CONTEXT, cx));
            all.extend(bind(&chord.unparse(), Box::new(NoAction), PALETTE, cx));
        }
    }
    all
}

/// Whether the place that has the keyboard is ready for the next command, as the window that sends them says it (`Workspace::keyboard_pane_is_up`: a pane that was just made is not, until the
/// server has been asked to start its program). It is asked in each frame that the next command waits, and the first frame that finds it so lets the command go. A window that has nothing to wait for says yes.
pub type Ready = Rc<dyn Fn(&Window, &mut App) -> bool>;

/// The most frames that a command waits for the place to be ready (some five seconds of a display of 60 hertz, more than the pane takes to come back from a resume): a pane whose program is held back, or
/// that never says it is ready, does not hold the rest of the keys for ever, and the commands go on, two frames apart, as they would where nothing says anything.
pub(crate) const WAIT_FRAMES: usize = 300;

/// Sends the commands of an entry one after another, in the order of the file, each when the place that has the keyboard is `ready` for it.
pub fn run(entry: &Entry, ready: Ready, window: &mut Window, cx: &mut App) {
    send(entry.rows().map(|row| (row.make)()).collect(), ready, window, cx);
}

/// Sends the actions one after another, in the window of `window`: the first now, and each of the others when the one before it has been drawn and the place that has the keyboard is `ready`. An action goes to what
/// has the keyboard when it is sent, and `Window::dispatch_action` takes that place when it is called and delivers a moment later, looking for it in the last frame that
/// was DRAWN: a place that the one before made (a pane that was just split off, the tab that was just put in front) is not in that frame yet, and an action for a place
/// that is not in it goes to the root of the window, which none of the handlers of the commands is under, and is lost. The frame after the call draws what the
/// first action changed, and the one after that is the first whose start finds it drawn. A pane that was just made is laid out, told its size and asked to start its program some frames after that, and
/// a count of frames cannot say when: from the second frame on the next action waits until the place says that it is ready (`go_on`), at the most `WAIT_FRAMES`.
pub fn send(actions: Vec<Box<dyn Action>>, ready: Ready, window: &mut Window, cx: &mut App) {
    let mut actions = actions.into_iter();
    let Some(first) = actions.next() else { return };
    window.dispatch_action(first, cx);
    let rest: Vec<Box<dyn Action>> = actions.collect();
    if rest.is_empty() {
        return;
    }
    window.on_next_frame(move |window, _| window.on_next_frame(move |window, cx| go_on(rest, ready, WAIT_FRAMES, window, cx)));
}

/// A frame in which the next action may go: it goes when the place that has the keyboard is ready, or when the frames that it may wait are used up; else one more frame is asked for, and the
/// same is asked of it again.
fn go_on(rest: Vec<Box<dyn Action>>, ready: Ready, frames_left: usize, window: &mut Window, cx: &mut App) {
    if frames_left > 0 && !ready(window, cx) {
        window.on_next_frame(move |window, cx| go_on(rest, ready, frames_left - 1, window, cx));
        return;
    }
    send(rest, ready, window, cx);
}

/// How an entry is called in the lines of `problems`: its name, else its commands.
fn who_of(entry: &KeyCommand) -> String {
    let shown = entry.name.clone().unwrap_or_else(|| entry.commands.join(" + "));
    tr_f!("key_commands \"{name}\"", name = crate::graphemes::head(&shown, 40))
}

/// What is wrong with the entries, a line each, in plain words: what the file's reading could not take, a command that is none, a key that is not one chord,
/// and a key that something else has. What is right still works.
pub fn problems(keys: &KeysConfig) -> Vec<String> {
    let mut out = keys.commands.problems.clone();
    for entry in &keys.commands.entries {
        let who = who_of(entry);
        let mut worked = 0;
        for word in &entry.commands {
            if row_of(word).is_some() {
                worked += 1;
            } else {
                out.push(match edit::nearest(word) {
                    Some(near) => tr_f!("{who}: {word} is not a command (did you mean {near}?): it is left out", who = who, word = word, near = near),
                    None => tr_f!("{who}: {word} is not a command: it is left out", who = who, word = word),
                });
            }
        }
        if worked == 0 {
            out.push(tr_f!("{who} has no command that works: it is left out", who = who));
        }
        let mut held: Vec<Chord> = Vec::new();
        for word in &entry.keys {
            match Chord::parse(word) {
                Some(chord) if !may_run(&chord) => out.push(tr_f!(
                    "{who}: {word} is a key that is typed with: a key that runs commands holds {}, or is a function key: it is left out",
                    crate::os_words::held_with(),
                    who = who,
                    word = word
                )),
                Some(chord) if held.iter().any(|known| same_key(known) == same_key(&chord)) => {
                    out.push(tr_f!("{who}: {word} is there twice: once is enough", who = who, word = word));
                }
                Some(chord) => held.push(chord),
                None => out.push(match Token::parse(word) {
                    Some(_) => tr_f!(
                        "{who}: {word} is not one key: a key that runs commands is one chord, like {}, not a sequence, a key after the prefix or a double tap: it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        who = who,
                        word = word
                    ),
                    None => tr_f!(
                        "{who}: {word} is not a key (they are written like {}): it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        who = who,
                        word = word
                    ),
                }),
            }
        }
        if held.is_empty() {
            out.push(tr_f!("{who} has no key that works: it is left out", who = who));
        }
    }
    out.extend(clashes(keys));
    out
}

/// A key that an entry has and that a command, a mode's entry, a program's key or another entry has too, where the keyboard can be in both: a line each. An
/// entry is bound after the table, but a command bound for a nearer context (a pane's own) is heard first where the keyboard is in it, so which of the two
/// runs is not said: only that one of them does.
fn clashes(keys: &KeysConfig) -> Vec<String> {
    let entries = Entries::of(keys);
    let scripts = super::scripts::Scripts::of(keys);
    let mut out: Vec<String> = Vec::new();
    for entry in entries.iter() {
        for chord in &entry.keys {
            let key = same_key(chord);
            for row in ROWS.iter().filter(|row| row.contexts().any(|context| edit::overlap(context, CONTEXT))) {
                let has = edit::tokens_of(row, keys).iter().any(|token| matches!(token, Token::Chord(held) if same_key(held) == key));
                if has {
                    out.push(tr_f!("key_commands \"{}\" and {} both have {}: only one of them runs", entry.name, tr!(row.words), chord.glyphs()));
                }
            }
            for other in entries.iter().filter(|other| other.at > entry.at) {
                if other.keys.iter().any(|held| same_key(held) == key) {
                    out.push(tr_f!("key_commands \"{}\" and \"{}\" both have {}: only one of them runs", entry.name, other.name, chord.glyphs()));
                }
            }
            for script in scripts.iter() {
                if script.keys.iter().any(|held| same_key(held) == key) {
                    out.push(tr_f!("key_commands \"{}\" and key_run \"{}\" both have {}: only one of them runs", entry.name, script.name, chord.glyphs()));
                }
            }
            for (id, _, words) in super::modes::entries(keys) {
                if words.iter().filter_map(|word| Chord::parse(word)).any(|held| same_key(&held) == key) {
                    out.push(tr_f!("key_commands \"{}\" and keys.{id} both have {}: only one of them runs", entry.name, chord.glyphs(), id = id));
                }
            }
        }
    }
    out
}
