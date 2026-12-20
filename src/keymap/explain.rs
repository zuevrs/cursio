//! One press, explained and run by nobody: what the keymap would do with it where the keyboard is now (`Explain a shortcut` in the palette).
//!
//! It asks the keymap that dispatches (`Keymap::bindings_for_input`, over the contexts of the element that has the keyboard), so the order is the one a real press takes: the deepest place first
//! and, within a place, the key that was bound last. Nothing is dispatched and nothing is written; what comes back is the facts a person asks for, and `Said::words` says them in one
//! sentence: the key as it arrived, the commands that have it (the first runs; the others stand behind it and get the press only if it is passed on), what the window waits for after it
//! (the prefix, the start of a sequence: `live::armed`), and, where no command has it, who gets it instead and why. A key that the system keeps for itself never arrives, so it is not asked.

use super::chains::Armed;
use super::chord::Chord;
use super::edit::{self, Token};
use super::layout::Layout;
use super::table::{self, Row};
use crate::config::KeysConfig;
use gpui_kit::{Action, KeyContext, Keymap, Keystroke};

/// The key context of the palette, spelled with `stringify!` as `table::CHAT` is: a name of the keymap that nobody reads as words.
const PALETTE: &str = stringify!(Palette);

/// What has the keyboard, as far as a press that no command has is concerned: the one that is given it then. The first three are what a pane has at rest; the others are what it has in a state of its own, where it
/// reads the press itself (`Reads`) and the program or the field is not given it the way it is at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// A Terminal pane: the shell or the program in it.
    Terminal,
    /// A Thread: its message field.
    Thread,
    /// Any other pane or panel: whatever it keeps its keyboard for.
    Other,
    /// A Terminal pane in copy mode: every key moves its cursor over what the pane keeps, or does nothing, and the program hears none.
    CopyMode,
    /// A Terminal pane at the prompt of a shell that Tab asks what the line can be completed with.
    Completion,
    /// A Terminal pane in which Option is Alt: the program is given an Escape before the key.
    AltKey,
    /// A Terminal pane in which Option types what the keyboard makes of the key: the program is given that text.
    OptionText,
    /// A Thread with a question that waits, whose card has the keyboard.
    Question,
    /// A Terminal pane that shows an earlier time (`replay`): typing is off, so it takes every key and the program is given none; Escape goes back to Now.
    Replay,
    /// A Terminal pane in which an input method is composing text: its keys are the method's, and the program is given none of them until the text is committed; Escape ends the composition.
    Composing,
}

/// What a pane says of a press that it reads by itself, in the state it is in: the part of the answer that the keymap cannot give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reads {
    /// The press is a command of the pane's own, which no row of the table has: its words and its place.
    Command(String, Place),
    /// The press is not the program's or the field's at rest: this is who gets it.
    GivenTo(Where),
}

/// Where a command's key works, as the table has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The whole window.
    Window,
    /// A Terminal pane.
    Terminal,
    /// A Terminal whose shell waits for a command.
    Prompt,
    /// A Thread.
    Thread,
    /// The palette.
    Palette,
    /// Another place of the window (a change that is looked at, a Browser).
    Else,
}

impl Place {
    fn of(context: &str) -> Place {
        match context {
            "" | table::WORKSPACE => Place::Window,
            table::TERMINAL => Place::Terminal,
            table::PROMPT => Place::Prompt,
            table::CHAT => Place::Thread,
            PALETTE => Place::Palette,
            _ => Place::Else,
        }
    }

    /// The place as one noun, for the line that says where a command's key works.
    pub fn word(self) -> &'static str {
        match self {
            Place::Window => tr!("window"),
            Place::Terminal => tr!("Terminal"),
            Place::Prompt => tr!("shell prompt"),
            Place::Thread => tr!("Thread"),
            Place::Palette => tr!("palette"),
            Place::Else => tr!("this place"),
        }
    }
}

/// A command that has the press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// What the command is called: its words in the palette; a key of a field or of an editor, which no row of the table has, is called by the name of its action.
    pub title: String,
    /// Where its key works; none for a key that is no row of the table.
    pub place: Option<Place>,
    /// The key the command is bound to, when the press arrived as another (the key that stands for it on this keyboard).
    pub bound: Option<String>,
}

impl Holder {
    /// `Clear screen (Terminal)`.
    fn said(&self) -> String {
        match self.place {
            Some(place) => tr_f!("{command} ({place})", command = self.title, place = place.word()),
            None => self.title.clone(),
        }
    }
}

/// What the window's own listener takes the press for before the keymap is asked about it: what it waits for after it (a prefix, the first key of a sequence), or a key of the key mode that is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Starts {
    /// The press is the prefix: the key after it picks a command, and the pane is not given it.
    Prefix,
    /// The press is the first key of a sequence of this command.
    Sequence(&'static str),
    /// The press is a key of the key mode that is on, which hears it before the prefix and the keymap do: the name of the mode and what its key does, in the window's words (`listen::mode_would`).
    Mode(String, String),
}

/// What a press comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// The press as the person knows it, written as the window writes keys: the chord as it arrived, or, for a letter typed on a keyboard of another alphabet, that letter (`named`).
    pub received: String,
    /// The commands that have it, the one that runs first first.
    pub holders: Vec<Holder>,
    pub starts: Option<Starts>,
    /// Who is given the press when no command has it; none when one does.
    pub goes_to: Option<Where>,
    /// What the window's taking the key costs the programs in a pane, when it does.
    pub cost: Option<String>,
}

/// What the keymap would do with `press`, with the contexts of the element that has the keyboard as they stand (`stack`, from the root of the window), asked as a dry run.
/// `keys` is what the file says of the keys, `layout` the keyboard in use where the system can say it (the key that stands for a chord is told from it), `armed` what the window listens for besides
/// chords, and `here` what has the keyboard.
pub fn said(press: &Keystroke, stack: &[KeyContext], keymap: &Keymap, keys: &KeysConfig, layout: Option<&Layout>, armed: &Armed, here: Where) -> Said {
    said_with(press, stack, keymap, keys, layout, armed, here, &|_| true)
}

/// `said` for a pane that leaves the press of a command's key to what is behind it in some states: `takes` says, for the action of each binding, whether its handler takes the press as the pane
/// stands now. A handler that passes the press on is no holder of it, and is not told as one: the press goes to the next binding, and where there is none to the pane.
#[allow(clippy::too_many_arguments)]
pub fn said_with(
    press: &Keystroke,
    stack: &[KeyContext],
    keymap: &Keymap,
    keys: &KeysConfig,
    layout: Option<&Layout>,
    armed: &Armed,
    here: Where,
    takes: &dyn Fn(&dyn Action) -> bool,
) -> Said {
    let chord = Chord::new(edit::mods_of(press), &press.key);
    let (found, _) = keymap.bindings_for_input(std::slice::from_ref(press), stack);
    let mut holders: Vec<Holder> = Vec::new();
    for binding in &found {
        let action = binding.action();
        if !takes(action) {
            continue;
        }
        let row = table::all().iter().find(|row| row.action().partial_eq(action));
        let holder = match row {
            Some(row) => Holder { title: row.title().to_string(), place: place_in(row, stack), bound: stands_for(row, keys, &chord, layout) },
            None => Holder { title: plain_words(action.name()), place: None, bound: None },
        };
        if !holders.iter().any(|held| held.title == holder.title && held.place == holder.place) {
            holders.push(holder);
        }
    }
    let starts = starts_of(&chord, layout, armed, here);
    let goes_to = (holders.is_empty() && starts.is_none()).then_some(here);
    let cost = (!holders.is_empty() && here == Where::Terminal).then(|| edit::care(&Token::Chord(edit::same_key(&chord)))).flatten();
    Said { received: named(press, &chord).glyphs(), holders, starts, goes_to, cost }
}

/// The chord that names a press to the person. On a keyboard whose plain keys type another alphabet (Russian, Greek, Hebrew, Arabic) GPUI names the key of EVERY press by the Latin letter of its
/// place, a bare one too (`layout.rs`: the key is read from the Command row), and the letter that was typed comes beside it as `key_char`. A press with no Control, Option or Command is that letter, so it
/// is told by it: the Latin one is on no cap of that keyboard. The keymap is still asked with the key as it arrived; only the words change. Any other press is its own chord.
fn named(press: &Keystroke, chord: &Chord) -> Chord {
    let held = &press.modifiers;
    if held.control || held.alt || held.platform || held.function || !chord.key.is_ascii() {
        return chord.clone();
    }
    let mut typed = press.key_char.as_deref().unwrap_or_default().chars();
    match (typed.next(), typed.next()) {
        (Some(letter), None) if letter.is_alphabetic() && !letter.is_ascii() => Chord::new(chord.mods, &letter.to_lowercase().to_string()),
        _ => chord.clone(),
    }
}

/// The key that a command is written under when the press is not it but arrives for it: the key that stands for it on this keyboard (its twin).
fn stands_for(row: &Row, keys: &KeysConfig, press: &Chord, layout: Option<&Layout>) -> Option<String> {
    let own: Vec<Chord> = edit::tokens_of(row, keys).into_iter().filter_map(|token| if let Token::Chord(held) = token { Some(held) } else { None }).collect();
    if own.iter().any(|held| edit::same_key(held) == edit::same_key(press)) {
        return None;
    }
    own.iter().find(|held| edit::arrives_as(held, press, layout)).map(Chord::glyphs)
}

/// What the window waits for after this press. A sequence that begins with a plain character is heard in a pane and never in a field of text, which is what a Thread has (`listen.rs`).
fn starts_of(chord: &Chord, layout: Option<&Layout>, armed: &Armed, here: Where) -> Option<Starts> {
    let same = |held: &Chord| edit::arrives_as(held, chord, layout);
    if armed.prefix.as_ref().is_some_and(same) {
        return Some(Starts::Prefix);
    }
    let plain = !chord.mods.cmd && !chord.mods.ctrl && !chord.mods.alt && chord.is_char_key();
    if plain && here != Where::Terminal {
        return None;
    }
    armed.sequences.iter().find(|(_, path)| path.first().is_some_and(same)).map(|(row, _)| Starts::Sequence(row.title()))
}

/// The deepest place of the stack in which the row has a key. A context that has no word of its own (the bar over a selection, which is inside a Thread) is said by the nearest one around it that has.
fn place_in(row: &Row, stack: &[KeyContext]) -> Option<Place> {
    let at = |name: &str| stack.iter().rposition(|context| context.contains(name));
    let own = row.contexts().filter(|name| !name.is_empty() && *name != table::WORKSPACE);
    let deepest = own.filter_map(|name| at(name).map(|depth| (depth, name))).max_by_key(|(depth, _)| *depth);
    match deepest {
        Some((depth, name)) => match Place::of(name) {
            Place::Else => stack[..=depth].iter().rev().find_map(known_place).or(Some(Place::Else)),
            place => Some(place),
        },
        None => row.contexts().any(|name| name.is_empty() || name == table::WORKSPACE).then_some(Place::Window),
    }
}

/// The place that a context of the stack is, when it is one that has a word.
fn known_place(context: &KeyContext) -> Option<Place> {
    [PALETTE, table::CHAT, table::PROMPT, table::TERMINAL].into_iter().find(|name| context.contains(name)).map(Place::of)
}

/// The name of an action as a person reads it: `MoveToBeginning` is `Move to beginning`.
fn plain_words(action: &str) -> String {
    let last = action.rsplit("::").next().unwrap_or(action);
    let mut out = String::new();
    for (at, ch) in last.chars().enumerate() {
        if at == 0 {
            out.extend(ch.to_uppercase());
        } else if ch.is_uppercase() {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

impl Said {
    /// The press is a key of the key mode that is on (`listen::mode_would`): the mode hears it before the prefix, the sequences and the keymap, so its command is the one that runs and the pane is given
    /// nothing. What the keymap has for the press stays told behind it: it is what runs when no mode is on.
    pub fn in_key_mode(mut self, mode: &str, does: &str) -> Said {
        self.starts = Some(Starts::Mode(mode.to_string(), does.to_string()));
        self.goes_to = None;
        self
    }

    /// The pane reads the press by itself (the keys of a Thread's own, which no row of the table has): that is the last place the press goes to, behind the commands of the keymap, which have it first
    /// and pass it on only if they do not take it. It is not the field of text that gets the press then. A press that the window's listener takes first (a prefix, a sequence, a mode) never gets to the pane.
    pub fn read_by_the_pane(mut self, what: &str, place: Place) -> Said {
        if self.starts.is_some() {
            return self;
        }
        if !self.holders.iter().any(|held| held.title == what && held.place == Some(place)) {
            self.holders.push(Holder { title: what.to_string(), place: Some(place), bound: None });
        }
        self.goes_to = None;
        self
    }

    /// The pane reads the press in a way of its own, as it stands now (`Reads`): a command of its own, which is the last place the press goes to like the keys a Thread reads (`read_by_the_pane`), or a
    /// recipient other than the one it has at rest. A recipient is told only where no command has the press and no listener of the window took it first: there is nobody else to say it of.
    pub fn read_by(self, reads: Reads) -> Said {
        match reads {
            Reads::Command(what, place) => self.read_by_the_pane(&what, place),
            Reads::GivenTo(who) if self.starts.is_none() && self.goes_to.is_some() => Said { goes_to: Some(who), ..self },
            Reads::GivenTo(_) => self,
        }
    }

    /// The whole answer in one line, in the order a person asks: what the key does, and then what is behind it.
    pub fn words(&self) -> String {
        let keys = self.received.as_str();
        let first = match (&self.starts, self.holders.first(), self.goes_to) {
            (Some(Starts::Prefix), _, _) => tr_f!("{keys} is the prefix: the key after it picks a command, and the pane is not given it", keys = keys),
            (Some(Starts::Sequence(command)), _, _) => tr_f!("{keys} starts the keys of {command}: the next keys follow one after another", keys = keys, command = *command),
            (Some(Starts::Mode(mode, does)), _, _) => tr_f!("{keys} runs {command} in the key mode {mode}, and the pane is not given it", keys = keys, command = does, mode = mode),
            (None, Some(first), _) => {
                let others: Vec<String> = self.holders.iter().skip(1).map(Holder::said).collect();
                if others.is_empty() {
                    tr_f!("{keys} runs {command}", keys = keys, command = first.said())
                } else {
                    tr_f!("{keys} runs {command}, and then {others} if it is passed on", keys = keys, command = first.said(), others = others.join(", "))
                }
            }
            (None, None, Some(Where::Terminal)) => tr_f!("{keys} is no key of a command here, so the shell or program in this pane gets it", keys = keys),
            (None, None, Some(Where::Thread)) => tr_f!("{keys} is no key of a command here, so the message field of this Thread gets it", keys = keys),
            (None, None, Some(Where::CopyMode)) => tr_f!("{keys} is no key of a command here, so copy mode takes it and the program in this pane is not given it", keys = keys),
            (None, None, Some(Where::Completion)) => tr_f!("{keys} is no key of a command here, so this pane asks the shell what the line can be completed with: with two answers or more a list opens, and with fewer the shell is given the Tab", keys = keys),
            (None, None, Some(Where::AltKey)) => tr_f!("{keys} is no key of a command here, so the shell or program in this pane gets it as Alt: an Escape before the key", keys = keys),
            (None, None, Some(Where::OptionText)) => tr_f!("{keys} is no key of a command here, so this pane types what the key makes on this keyboard, and the shell or program gets that text", keys = keys),
            (None, None, Some(Where::Question)) => tr_f!("{keys} is no key of a command here, so the card of the question that waits gets it", keys = keys),
            (None, None, Some(Where::Replay)) => tr_f!("{keys} is no key of a command here, so this pane, which shows an earlier time, takes it and the program is not given it: typing is off, and Escape goes back to Now", keys = keys),
            (None, None, Some(Where::Composing)) => tr_f!("{keys} is no key of a command here, so the input method takes it while text is being composed in this pane, and the program is not given it: Escape ends the composition", keys = keys),
            (None, None, _) => tr_f!("{keys} is no key of a command here, so this pane gets it", keys = keys),
        };
        // A press that arrived as another key than the command's own (its twin on this keyboard): the key the command is written under.
        let stands_for = self.holders.first().and_then(|held| held.bound.as_deref()).filter(|_| self.starts.is_none());
        let stands_for = stands_for.map(|bound| tr_f!("On this keyboard {keys} stands for {bound}", keys = keys, bound = bound));
        let behind = match (&self.starts, self.holders.first()) {
            (Some(Starts::Prefix) | Some(Starts::Mode(..)), Some(held)) => Some(tr_f!("{command} has the same key and never gets it", command = held.said())),
            (Some(Starts::Sequence(_)), Some(held)) => Some(tr_f!("When no next key comes, {command} runs", command = held.said())),
            _ => None,
        };
        [Some(first), stands_for, behind, self.cost.clone()].into_iter().flatten().collect::<Vec<_>>().join(". ")
    }
}

#[cfg(test)]
mod reads_tests;
