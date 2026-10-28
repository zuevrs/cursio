//! A prefix and the key after it, as tmux has them (k5 of `build83_keys_layer`). With `keymap_prefix = "ctrl-b"` a person presses the prefix, and
//! within `HOLD` a second key, and that runs a command: `c` a new tab, `%` a split to the right. Nothing is on unless the prefix is set, so a
//! window that never said anything hears every key as before.
//!
//! This file is the facts and the arithmetic and holds no window: the table of the tmux set, `Armed` (what a window listens for, made from the
//! file's keys), and `Machine` (what each press does to the wait), with the time given by whoever asks, so a test steps it by hand and never
//! sleeps. `listen.rs` is the one place that reads presses from the window and runs the commands.

use super::chord::{Chord, Mods};
use super::edit::{self, Token};
use super::layout::Layout;
use super::table::{ROWS, Row};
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

/// What a window listens for: the prefix, the commands that a key after it runs, and the commands that a double tap runs, in the order of the table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Armed {
    pub prefix: Option<Chord>,
    pub chains: Vec<(&'static Row, Chord)>,
    pub taps: Vec<(&'static Row, Tap)>,
}

impl Armed {
    /// What `keys` asks to be listened for. No prefix and no double tap, nothing at all.
    pub fn of(keys: &KeysConfig) -> Armed {
        let prefix = prefix_of(keys);
        let (mut chains, mut taps) = (Vec::new(), Vec::new());
        for row in ROWS.iter().filter(|row| row.rebindable) {
            for token in edit::tokens_of(row, keys) {
                match token {
                    Token::Chain(chord) if prefix.is_some() => chains.push((row, chord)),
                    Token::Double(tap) => taps.push((row, tap)),
                    _ => {}
                }
            }
        }
        Armed { prefix, chains, taps }
    }

    /// Whether there is nothing to listen for: no prefix and no double tap.
    pub fn is_idle(&self) -> bool {
        self.prefix.is_none() && self.taps.is_empty()
    }

    /// The command that a double tap of `tap` runs.
    pub fn double_of(&self, tap: Tap) -> Option<&'static Row> {
        self.taps.iter().find(|(_, held)| *held == tap).map(|(row, _)| *row)
    }

    /// The command that the key after the prefix runs. The key that a press is and the key as the file writes it are compared as the keymap does
    /// (`cmd-shift-]` is `cmd-}`; `%` is `shift-5`).
    pub fn run_of(&self, press: &Chord) -> Option<&'static Row> {
        let press = edit::same_key(press);
        self.chains.iter().find(|(_, chord)| edit::same_key(chord) == press).map(|(row, _)| *row)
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

/// What a press does to the wait for the key after the prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Not ours: the program in the pane (or the keymap) gets it.
    Pass,
    /// The prefix was pressed: the next key is waited for, and the press is not sent on.
    Wait,
    /// The second key: run this command; the press is not sent on.
    Run(&'static Row),
    /// The second key was not one of the choices (Esc, or any other): the wait is over and the press is not sent on, so a mistyped key is never
    /// typed into the program.
    Cancel,
}

#[cfg(test)]
impl Step {
    /// Whether the press is used up here, so that nothing else hears it.
    pub fn takes(self) -> bool {
        !matches!(self, Step::Pass)
    }
}

/// Whether the wait is on, and since when. One for a window; two windows never wait at once because a press is in one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    since: Option<Instant>,
}

impl Machine {
    /// Whether the second key is being waited for at `now`.
    pub fn waiting(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.saturating_duration_since(since) < HOLD)
    }

    /// When the wait ends, for a test that reads it.
    #[cfg(test)]
    pub fn ends(&self) -> Option<Instant> {
        self.since.map(|since| since + HOLD)
    }

    /// The wait is over without a key.
    pub fn reset(&mut self) {
        self.since = None;
    }

    /// What a press does. `terminal` says where the keyboard is: the prefix is heard only in a terminal pane (a Thread's field has ⌃B for
    /// itself), but the key after it is heard wherever the wait is on.
    pub fn press(&mut self, press: &Chord, now: Instant, armed: &Armed, terminal: bool, layout: Option<&Layout>) -> Step {
        let Some(prefix) = &armed.prefix else {
            self.since = None;
            return Step::Pass;
        };
        // A modifier by itself is held on the way to a key (Shift for `%`): it neither starts nor ends the wait.
        if is_modifier(&press.key) {
            return Step::Pass;
        }
        let was_waiting = self.waiting(now);
        self.since = None;
        let is_the_prefix = is_prefix(prefix, press, layout);
        if !was_waiting {
            if is_the_prefix && terminal {
                self.since = Some(now);
                return Step::Wait;
            }
            return Step::Pass;
        }
        // The prefix again: the program gets the prefix key itself, as tmux's `send-prefix` does.
        if is_the_prefix {
            return Step::Pass;
        }
        if press.key == "escape" && press.mods == Mods::NONE {
            return Step::Cancel;
        }
        match armed.run_of(press) {
            Some(row) => Step::Run(row),
            None => Step::Cancel,
        }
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
const FAMILIES: [(&str, &str); 1] = [("focus-pane-", "Focus pane")];

/// The arrows in the order they are listed: up, down, left, right.
const ARROWS: &str = "\u{2191}\u{2193}\u{2190}\u{2192}";

impl Armed {
    /// What the hint lists while the second key is waited for: each command once, with its key or keys.
    pub fn choices(&self) -> Vec<Choice> {
        let mut out: Vec<Choice> = Vec::new();
        for (row, chord) in &self.chains {
            let family = FAMILIES.iter().find(|(start, _)| row.id.starts_with(start));
            let words = family.map_or(row.words, |(_, words)| *words);
            let glyphs = chord.glyphs();
            match out.iter_mut().find(|choice| choice.words == words) {
                Some(same) if family.is_some() => same.keys.push_str(&glyphs),
                Some(same) => {
                    same.keys.push(' ');
                    same.keys.push_str(&glyphs);
                }
                None => out.push(Choice { keys: glyphs, words }),
            }
        }
        for choice in out.iter_mut().filter(|choice| FAMILIES.iter().any(|(_, words)| *words == choice.words)) {
            let mut arrows: Vec<char> = choice.keys.chars().collect();
            arrows.sort_by_key(|arrow| ARROWS.find(*arrow).unwrap_or(usize::MAX));
            choice.keys = arrows.into_iter().collect();
        }
        out
    }
}
