//! A prefix and the key after it, as tmux has them (k5 of `build83_keys_layer`), and two or three chords one after another (`build184`, k1). With
//! `keymap_prefix = "ctrl-b"` a person presses the prefix, and within `HOLD` a second key, and that runs a command: `c` a new tab, `%` a split to the
//! right. A sequence (`cmd-k>cmd-s` in the file) is the same thing with the first chord a person chose: after each chord the next is waited for for
//! `HOLD`, Esc cancels, and the key after the prefix is a path of two chords whose first is the prefix. Nothing is on unless a prefix or a sequence is
//! set, so a window that never said anything hears every key as before.
//!
//! What a sequence never does is swallow a key: a chord that is the start of a sequence is taken and waited on, and when the next key is none of the
//! sequence's, or the time is over, the chords that were typed are given back to the window as they were pressed (`Broken::Replay`), so the first chord
//! alone still does what it did. The prefix's wait is tmux's and gives nothing back: a mistyped key after it is taken, as tmux takes it.
//!
//! This file is the facts and the arithmetic and holds no window: the table of the tmux set, `Armed` (what a window listens for, made from the
//! file's keys), and `Machine` (what each press does to the wait), with the time given by whoever asks, so a test steps it by hand and never
//! sleeps. `listen.rs` is the one place that reads presses from the window, gives the chords back and runs the commands.

use super::chord::{Chord, Mods};
use super::edit::{self, Token};
use super::layout::Layout;
use super::table::{self, Row};
use super::taps::Tap;
use crate::config::KeysConfig;
use std::time::{Duration, Instant};

/// How long the second key is waited for. Long enough to read the hint and think, short enough that a prefix pressed by mistake is not
/// remembered for the next thing typed.
pub const HOLD: Duration = Duration::from_millis(1500);

/// The keys after the prefix that tmux gives to what Cursio has a command for, as the file writes them (`prefix c`). Source: `tmux list-keys -T
/// prefix` of tmux 3.6a (kept in the report of the task). What tmux has and Cursio has no command for is not here, and so are three it has a
/// command for and the keys are not sure on a Mac: `0` to `9` (tmux counts windows from 0 or 1 as `base-index` says), the resize keys (Control
/// and the arrows, which macOS keeps for Spaces and Mission Control) and `l` (the window used before).
pub const SET: &[(&str, &[&str])] = &[
    ("new-tab", &["prefix c"]),
    ("close-tab", &["prefix &"]),
    ("next-tab", &["prefix n"]),
    ("previous-tab", &["prefix p"]),
    ("rename-tab", &["prefix ,"]),
    ("split-right", &["prefix %"]),
    ("split-down", &["prefix \""]),
    ("close-pane", &["prefix x"]),
    ("zoom-pane", &["prefix z"]),
    ("next-pane", &["prefix o"]),
    ("focus-pane-left", &["prefix left"]),
    ("focus-pane-right", &["prefix right"]),
    ("focus-pane-up", &["prefix up"]),
    ("focus-pane-down", &["prefix down"]),
];

/// The words that a command's keys after the prefix are by default, when a prefix is set: `prefix c`. None for a command that tmux has no key for.
pub fn default_words(id: &str) -> &'static [&'static str] {
    SET.iter().find(|(row, _)| *row == id).map_or(&[], |(_, words)| *words)
}

/// The prefix that a config has, when it names a key. A word that is no key is a problem the page says (`edit::problems`) and turns the prefix off.
pub fn prefix_of(keys: &KeysConfig) -> Option<Chord> {
    keys.prefix.as_deref().and_then(Chord::parse)
}

/// What a window listens for: the prefix, the commands that a key after it runs, the commands that a double tap runs, and the commands that two or
/// three chords one after another run, in the order of the table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Armed {
    pub prefix: Option<Chord>,
    pub chains: Vec<(&'static Row, Chord)>,
    pub taps: Vec<(&'static Row, Tap)>,
    /// A command and the chords one after another that run it (two or three, `edit::SEQUENCE_MOST`).
    pub sequences: Vec<(&'static Row, Vec<Chord>)>,
}

impl Armed {
    /// What `keys` asks to be listened for. No prefix, no double tap and no sequence, nothing at all.
    pub fn of(keys: &KeysConfig) -> Armed {
        let prefix = prefix_of(keys);
        let (mut chains, mut taps, mut sequences) = (Vec::new(), Vec::new(), Vec::new());
        for row in table::all().iter().filter(|row| row.rebindable) {
            for token in edit::tokens_of(row, keys) {
                match token {
                    Token::Chain(chord) if prefix.is_some() => chains.push((row, chord)),
                    Token::Double(tap) => taps.push((row, tap)),
                    Token::Sequence(chords) => sequences.push((row, chords)),
                    _ => {}
                }
            }
        }
        Armed { prefix, chains, taps, sequences }
    }

    /// Whether there is nothing to listen for: no prefix, no double tap and no sequence.
    pub fn is_idle(&self) -> bool {
        self.prefix.is_none() && self.taps.is_empty() && self.sequences.is_empty()
    }

    /// The command that a double tap of `tap` runs.
    pub fn double_of(&self, tap: Tap) -> Option<&'static Row> {
        self.taps.iter().find(|(_, held)| *held == tap).map(|(row, _)| *row)
    }

    /// Every way through the chords that the window waits on: the prefix and a key after it, and each sequence, as lists of chords whatever they are
    /// made of. The keys after the prefix come first, as the table gives them.
    fn paths(&self) -> impl Iterator<Item = Path<'_>> + '_ {
        let chains = self.prefix.as_ref().into_iter().flat_map(move |prefix| {
            self.chains.iter().map(move |(row, chord)| Path { row, first: Some(prefix), rest: std::slice::from_ref(chord) })
        });
        let sequences = self.sequences.iter().map(|(row, chords)| Path { row, first: None, rest: chords });
        chains.chain(sequences)
    }

    /// The command that the chords typed so far are the whole of, when some command has them whole.
    fn exact(&self, typed: &[Chord], layout: Option<&Layout>) -> Option<&'static Row> {
        self.paths().find(|path| path.len() == typed.len() && path.starts_with(typed, layout)).map(|path| path.row)
    }

    /// Whether a chord starts a sequence that is not the prefix's.
    fn starts_a_sequence(&self, press: &Chord, layout: Option<&Layout>) -> bool {
        self.sequences.iter().any(|(_, chords)| chords.first().is_some_and(|first| edit::arrives_as(first, press, layout)))
    }
}

/// One way through the chords: a command and the chords, one after another, that run it.
struct Path<'a> {
    row: &'static Row,
    /// The prefix, for a key after the prefix; a sequence has none and all of its chords in `rest`.
    first: Option<&'a Chord>,
    rest: &'a [Chord],
}

impl<'a> Path<'a> {
    fn len(&self) -> usize {
        usize::from(self.first.is_some()) + self.rest.len()
    }

    fn at(&self, index: usize) -> &'a Chord {
        match (self.first, index) {
            (Some(first), 0) => first,
            (Some(_), index) => &self.rest[index - 1],
            (None, index) => &self.rest[index],
        }
    }

    /// Whether the chords typed so far are the start of this path (or all of it). The key that a press is and the key as the file writes it are
    /// compared as the keymap does (`cmd-shift-]` is `cmd-}`; `%` is `shift-5`), and by its twin where a layout is known.
    fn starts_with(&self, typed: &[Chord], layout: Option<&Layout>) -> bool {
        self.len() >= typed.len() && typed.iter().enumerate().all(|(at, press)| edit::arrives_as(self.at(at), press, layout))
    }
}

/// Whether a press is the prefix: its key as written, or the key that stands for it on the layout in use.
pub fn is_prefix(prefix: &Chord, press: &Chord, layout: Option<&Layout>) -> bool {
    edit::arrives_as(prefix, press, layout)
}

/// A key that is only a modifier: it is held on the way to another key and is no key of its own.
pub fn is_modifier(key: &str) -> bool {
    matches!(key, "shift" | "control" | "alt" | "platform" | "function" | "fn")
}

/// What a press does to the wait for the next chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Not ours: the program in the pane (or the keymap) gets it.
    Pass,
    /// The prefix, or the first or a middle chord of a sequence, was pressed: the next key is waited for, and the press is not sent on.
    Wait,
    /// The last chord: run this command; the press is not sent on.
    Run(&'static Row),
    /// The key after the prefix was not one of the choices, or Esc came in any wait: the wait is over and the press is not sent on, so a mistyped
    /// key is never typed into the program.
    Cancel,
}

#[cfg(test)]
impl Step {
    /// Whether the press is used up here, so that nothing else hears it.
    pub fn takes(self) -> bool {
        !matches!(self, Step::Pass)
    }
}

/// What a wait that ended without a command at its last chord leaves to be done, for the chords that were typed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Broken {
    /// The chords that were typed, oldest first, are the start of no sequence now: each is given back to the window as it was pressed, so the first
    /// chord alone does what it did.
    Replay(Vec<Chord>),
    /// The chords that were typed are a whole key of a command, and a longer one had gone on from them: the command runs.
    Run(&'static Row),
}

/// Whether the wait is on, what has been typed in it, and since when. One for a window; two windows never wait at once because a press is in one of
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// The chords of the wait, oldest first, the prefix first when the wait is the prefix's. Empty: no wait.
    typed: Vec<Chord>,
    /// When the last of them was pressed.
    since: Option<Instant>,
    /// Whether the wait began with the prefix. tmux's rules are then the wait's: a key that goes on from nothing is taken and nothing is given back.
    tmux: bool,
}

impl Machine {
    /// Whether the next chord is being waited for at `now`.
    pub fn waiting(&self, now: Instant) -> bool {
        !self.typed.is_empty() && self.since.is_some_and(|since| now.saturating_duration_since(since) < HOLD)
    }

    /// The chords typed in the wait so far, oldest first.
    pub fn typed(&self) -> &[Chord] {
        &self.typed
    }

    /// When the wait ends, for a test that reads it.
    #[cfg(test)]
    pub fn ends(&self) -> Option<Instant> {
        self.since.map(|since| since + HOLD)
    }

    /// The wait is over and nothing is done about what was typed in it.
    pub fn reset(&mut self) {
        self.typed.clear();
        self.since = None;
        self.tmux = false;
    }

    /// The wait is given up: what is to be done about the chords typed in it. A command that has them whole runs; the chords of a sequence go back
    /// to the window; the prefix's wait gives nothing back.
    pub fn give_up(&mut self, armed: &Armed, layout: Option<&Layout>) -> Option<Broken> {
        let typed = std::mem::take(&mut self.typed);
        let tmux = self.tmux;
        self.reset();
        if typed.is_empty() {
            return None;
        }
        match armed.exact(&typed, layout) {
            Some(row) => Some(Broken::Run(row)),
            None if tmux => None,
            None => Some(Broken::Replay(typed)),
        }
    }

    /// The wait ran out, for a timer to settle: what is to be done about it, once, and nothing while the next chord is still waited for.
    pub fn settle(&mut self, now: Instant, armed: &Armed, layout: Option<&Layout>) -> Option<Broken> {
        if self.typed.is_empty() || self.waiting(now) {
            return None;
        }
        self.give_up(armed, layout)
    }

    /// What a press does, and what the wait that it ends leaves to be done first (a sequence that the press does not go on with, or that ran out
    /// before it). `terminal` says where the keyboard is: the prefix is heard in a terminal pane only (a Thread's field has ⌃B for itself), but the
    /// chords after it, and a sequence's, are heard wherever the wait is on.
    pub fn advance(&mut self, press: &Chord, now: Instant, armed: &Armed, terminal: bool, layout: Option<&Layout>) -> (Option<Broken>, Step) {
        if armed.prefix.is_none() && armed.sequences.is_empty() {
            self.reset();
            return (None, Step::Pass);
        }
        // A modifier by itself is held on the way to a key (Shift for `%`): it neither starts nor ends the wait.
        if is_modifier(&press.key) {
            return (None, Step::Pass);
        }
        // A wait that ran out is over before this press: this one begins again.
        let mut broken = None;
        if !self.typed.is_empty() && !self.waiting(now) {
            broken = self.give_up(armed, layout);
        }
        if self.typed.is_empty() {
            return (broken, self.begin(press, now, armed, terminal, layout));
        }
        if press.key == "escape" && press.mods == Mods::NONE {
            self.reset();
            return (None, Step::Cancel);
        }
        let mut next = self.typed.clone();
        next.push(press.clone());
        let (mut whole, mut goes_on) = (None, false);
        for path in armed.paths().filter(|path| path.starts_with(&next, layout)) {
            if path.len() == next.len() {
                whole.get_or_insert(path.row);
            } else {
                goes_on = true;
            }
        }
        // A command that has these chords whole and a longer one that goes on from them: the longer is waited for, and the command runs if it does not come.
        if goes_on {
            self.typed = next;
            self.since = Some(now);
            return (None, Step::Wait);
        }
        if let Some(row) = whole {
            self.reset();
            return (None, Step::Run(row));
        }
        // Nothing goes on with this press. In the prefix's wait it is taken, but the prefix again is the program's, as tmux's `send-prefix` is.
        if self.tmux {
            let again = self.typed.len() == 1 && armed.prefix.as_ref().is_some_and(|prefix| is_prefix(prefix, press, layout));
            let broken = self.give_up(armed, layout);
            return (broken, if again { Step::Pass } else { Step::Cancel });
        }
        // In a sequence's it is not: what was typed goes back to the window, and the press is heard afresh.
        let broken = self.give_up(armed, layout);
        (broken, self.begin(press, now, armed, terminal, layout))
    }

    /// What the first press of a wait is: the prefix in a terminal pane, or the first chord of a sequence anywhere, but for a letter typed into a field, which the listener
    /// never gives to the machine as a first press (`modes::types_into_text`).
    fn begin(&mut self, press: &Chord, now: Instant, armed: &Armed, terminal: bool, layout: Option<&Layout>) -> Step {
        let prefix = armed.prefix.as_ref().is_some_and(|prefix| is_prefix(prefix, press, layout));
        if prefix && !terminal {
            return Step::Pass;
        }
        if prefix || armed.starts_a_sequence(press, layout) {
            self.typed = vec![press.clone()];
            self.since = Some(now);
            self.tmux = prefix;
            return Step::Wait;
        }
        Step::Pass
    }

    /// What a press does, for a test that has no sequences to give back.
    #[cfg(test)]
    pub fn press(&mut self, press: &Chord, now: Instant, armed: &Armed, terminal: bool, layout: Option<&Layout>) -> Step {
        self.advance(press, now, armed, terminal, layout).1
    }
}

/// One thing that the key after the prefix can do, as the hint lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The key (or the keys, for a family: the four arrows) as a Mac draws them.
    pub keys: String,
    pub words: &'static str,
}

/// The commands that are one choice in the hint: the four ways of moving to a pane are one line, the four arrows and `Focus pane`.
const FAMILIES: [(&str, &str); 1] = [("focus-pane-", tr_const!("Focus pane"))];

/// The arrows in the order they are listed: up, down, left, right.
const ARROWS: &str = "\u{2191}\u{2193}\u{2190}\u{2192}";

impl Armed {
    /// What the hint lists after the prefix alone: each command once, with its key or keys. The window asks `choices_after` with what has been typed, so
    /// this is for the tests that look at the prefix's own hint.
    #[cfg(test)]
    pub fn choices(&self) -> Vec<Choice> {
        self.prefix.clone().map_or_else(Vec::new, |prefix| self.choices_after(&[prefix], None))
    }

    /// What the hint lists after the chords `typed`: each command whose key goes on from them, once, with the chords that are left of its key (a
    /// key after the prefix is the one chord; a sequence may have two left).
    pub fn choices_after(&self, typed: &[Chord], layout: Option<&Layout>) -> Vec<Choice> {
        let mut out: Vec<Choice> = Vec::new();
        for path in self.paths().filter(|path| path.len() > typed.len() && path.starts_with(typed, layout)) {
            let row = path.row;
            let family = FAMILIES.iter().find(|(start, _)| row.id.starts_with(start));
            // The words are the table's English text, which is the key of the language layer; what the hint says is asked for here.
            let words = tr!(family.map_or(row.words, |(_, words)| *words));
            let glyphs = (typed.len()..path.len()).map(|at| path.at(at).glyphs()).collect::<Vec<_>>().join(" ");
            match out.iter_mut().find(|choice| choice.words == words) {
                Some(same) if family.is_some() => same.keys.push_str(&glyphs),
                Some(same) => {
                    same.keys.push(' ');
                    same.keys.push_str(&glyphs);
                }
                None => out.push(Choice { keys: glyphs, words }),
            }
        }
        for choice in out.iter_mut().filter(|choice| FAMILIES.iter().any(|(_, words)| tr!(*words) == choice.words)) {
            let mut arrows: Vec<char> = choice.keys.chars().collect();
            arrows.sort_by_key(|arrow| ARROWS.find(*arrow).unwrap_or(usize::MAX));
            choice.keys = arrows.into_iter().collect();
        }
        out
    }
}

#[cfg(test)]
mod language_tests;
