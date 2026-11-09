//! Which key a person presses for a chord, on the keyboard layout in use.
//!
//! GPUI tells a key press by the character that the key types, not by where it is. So `cmd-shift-]` is never what a press makes: on a US keyboard
//! the press arrives as `cmd-}` (Shift is spent on turning `]` into `}`), and on a French AZERTY keyboard `]` cannot be typed under Command at
//! all. Apple's own menus solve this by moving a shortcut to another key where it cannot be typed as written, and by reading a shortcut with Shift
//! as the shifted sign. The window's keymap gets neither, so a chord with a sign in it works only where it happens to be typed.
//!
//! This is the model of that, as plain data and arithmetic with no window in it: a `Layout` says what each key of the main block types in the four
//! states that GPUI reads; `delivered` is GPUI's own rule (`parse_keystroke` in `gpui-pre-macos`, `events.rs`) for what a press arrives as; `reach`
//! says whether a chord can be made at all; and `twin_of` is the chord to bind BESIDE one so that the key which stands for it on this layout fires
//! it too. The rule is the one the system's menus keep:
//!
//! 1. A chord whose character the layout types under Command (Dvorak and Colemak move letters, and a Russian or Greek keyboard types Latin under
//!    Command) is met at the key that types it, with Shift read the way GPUI reads it.
//! 2. A chord whose character cannot be typed there is met at the key that Apple's table of moved shortcuts names (`^` for `[` on a French
//!    keyboard, `ö` on a German one).
//! 3. A chord that Shift reaches as it is written (`cmd-+`, which is Shift and the `=` key on a US keyboard) is left alone: it works.
//! 4. Any other is met at the key that has its place on a US keyboard.

use super::chord::{Chord, Mods};
use std::collections::HashMap;

/// The keys of the main block that a layout can put a character on, as `(key code, the legend on a US keyboard)`. The key between the left
/// Shift and `z` of a keyboard with an ISO board (code 10) has no legend: a US keyboard has none there.
pub const POSITIONS: [(u16, &str); 48] = [
    (0, "a"), (1, "s"), (2, "d"), (3, "f"), (4, "h"), (5, "g"), (6, "z"), (7, "x"), (8, "c"), (9, "v"), (10, "iso"), (11, "b"), (12, "q"),
    (13, "w"), (14, "e"), (15, "r"), (16, "y"), (17, "t"), (18, "1"), (19, "2"), (20, "3"), (21, "4"), (22, "6"), (23, "5"), (24, "="), (25, "9"),
    (26, "7"), (27, "-"), (28, "8"), (29, "0"), (30, "]"), (31, "o"), (32, "u"), (33, "["), (34, "i"), (35, "p"), (37, "l"), (38, "j"), (39, "'"),
    (40, "k"), (41, ";"), (42, "\\"), (43, ","), (44, "/"), (45, "n"), (46, "m"), (47, "."), (50, "`"),
];

/// The states of a key that GPUI reads, in the order of a row.
const PLAIN: usize = 0;
const CMD: usize = 2;
const CMD_SHIFT: usize = 3;

/// How a chord is reached on a layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Some key, pressed with exactly the chord's modifiers, arrives as the chord.
    AsWritten,
    /// Only with Shift held as well, which the chord does not have (`cmd-+` is Shift and the `=` key).
    WithShift,
    /// No key makes it.
    No,
}

/// How a chord fires on a layout once its twin is bound: what the audit table says for each chord and layout.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fires {
    AsWritten,
    WithShift,
    /// Only through this chord, which is bound beside it.
    Twin(Chord),
    No,
}

/// A keyboard layout: what each key of the main block types.
#[derive(Clone, Debug)]
pub struct Layout {
    /// For each of `POSITIONS`, what is typed with nothing held, with Shift, with Command, and with Command and Shift.
    keys: Vec<[String; 4]>,
    /// Apple's table of the shortcuts that this layout moves: what a shortcut written for a US keyboard is on the key it moves to.
    moved: HashMap<char, char>,
}

impl Layout {
    /// A layout from the cells of each key, one row for each of `POSITIONS` in its order, and the table of moved shortcuts (empty where the
    /// layout has none).
    #[cfg(any(not(windows), test))]
    pub fn new(keys: Vec<[String; 4]>, moved: HashMap<char, char>) -> Layout {
        assert_eq!(keys.len(), POSITIONS.len(), "a row for each key of the main block");
        Layout { keys, moved }
    }

    /// A layout written out as in the fixtures: `(legend, [plain, shift, cmd, cmd+shift])`, in the order of `POSITIONS`.
    #[cfg(test)]
    pub fn from_rows(rows: &[(&str, [&str; 4])], moved: &[(char, char)]) -> Layout {
        for (row, (_, legend)) in rows.iter().zip(POSITIONS) {
            assert_eq!(row.0, legend, "a fixture has its keys in the order of POSITIONS");
        }
        let keys = rows.iter().map(|(_, cells)| cells.map(str::to_string)).collect();
        Layout::new(keys, moved.iter().copied().collect())
    }

    fn cell(&self, position: usize, state: usize) -> &str {
        &self.keys[position][state]
    }

    /// Whether the layout types something that is not ASCII with nothing held, and ASCII under Command, on the key of `a`: a Russian, Greek,
    /// Hebrew or Arabic keyboard. GPUI then reads EVERY chord from the Command row, so a chord is met at the key's place by its US legend.
    pub fn commands_read_latin(&self) -> bool {
        !self.cell(0, PLAIN).is_ascii() && self.cell(0, CMD).is_ascii()
    }

    /// What a press of the key at `position` (an index into `POSITIONS`) arrives as with `held` modifiers, by GPUI's rule: the Command row is
    /// read when Command is held or the layout is one that types Latin under it; Shift is spent on turning a sign into its shifted sign and
    /// stays only on a small letter.
    pub fn delivered(&self, position: usize, held: Mods) -> Chord {
        let mut ignoring = self.cell(position, PLAIN).to_string();
        let mut with_shift = self.cell(position, 1).to_string();
        if held.cmd || self.commands_read_latin() {
            let with_cmd = self.cell(position, CMD);
            let with_both = self.cell(position, CMD_SHIFT);
            // Not when the shifted Command key types what the plain one does (a Norwegian keyboard's), and not for the Ukrainian case, where
            // Command with Shift reports a letter without its capital.
            if with_both != with_cmd {
                with_shift = with_both.to_string();
            } else if with_cmd.to_ascii_uppercase() != with_cmd {
                with_shift = with_cmd.to_ascii_uppercase();
            }
            ignoring = with_cmd.to_string();
        }
        let (key, shift) = if held.shift && ignoring.chars().all(|c| c.is_ascii_lowercase()) {
            (ignoring, true)
        } else if held.shift {
            (with_shift, false)
        } else {
            (ignoring, false)
        };
        Chord { mods: held.with_shift(shift), key }
    }

    /// Whether a press arrives as `chord` with exactly the chord's modifiers, or only with Shift added.
    pub fn reach(&self, chord: &Chord) -> Reach {
        let arrives = |held: Mods| (0..POSITIONS.len()).any(|position| self.delivered(position, held) == *chord);
        if arrives(chord.mods) {
            Reach::AsWritten
        } else if !chord.mods.shift && arrives(chord.mods.with_shift(true)) {
            Reach::WithShift
        } else {
            Reach::No
        }
    }

    /// The chord that a person means by a press, written as the table writes its own. A press with no Shift that arrives as a sign (`cmd-}`) is
    /// the key of another sign with Shift held (`cmd-shift-]` on a US keyboard) where the layout has a key whose shifted state types exactly
    /// this one and whose plain state types the other: that is how Shift and `]` are said in the table, in the menus and by a Mac's own
    /// shortcuts, and it is the same chord whatever keyboard it was recorded on. Any other press is itself.
    pub fn spelled(&self, press: &Chord) -> Chord {
        if press.mods.shift || !press.is_char_key() {
            return press.clone();
        }
        for position in 0..POSITIONS.len() {
            if self.delivered(position, press.mods.with_shift(true)) != *press {
                continue;
            }
            let plain = self.delivered(position, press.mods);
            if plain != *press && plain.is_char_key() && plain.mods == press.mods && !plain.key.chars().any(char::is_alphabetic) {
                return Chord { mods: press.mods.with_shift(true), key: plain.key };
            }
        }
        press.clone()
    }

    /// The key that types `character` on the row a chord with `command` held is read from; a key of the ISO board only when no other types it.
    fn typing(&self, command: bool, character: &str) -> Option<usize> {
        let state = if command || self.commands_read_latin() { CMD } else { PLAIN };
        let types = |position: &usize| self.cell(*position, state) == character;
        let iso = POSITIONS.iter().position(|(_, legend)| *legend == "iso");
        (0..POSITIONS.len()).filter(|position| Some(*position) != iso).find(types).or_else(|| iso.filter(types))
    }

    /// The key that has the place of `character` on a US keyboard, by the sign it is drawn with there.
    fn legend(&self, character: &str) -> Option<usize> {
        POSITIONS.iter().position(|(_, legend)| *legend == character)
    }

    /// The chord to bind beside `chord`, so that the key that stands for it on this layout fires it too; nothing when the chord is fired as it
    /// is written (or by Shift as written), when it is not a command chord, or when its key has a name and not a sign. See the top of the file
    /// for the rule; the twin is always one that a press arrives as.
    pub fn twin_of(&self, chord: &Chord) -> Option<Chord> {
        if !chord.is_char_key() || !chord.is_command_chord() {
            return None;
        }
        let reach = self.reach(chord);
        if reach == Reach::AsWritten {
            return None;
        }
        let command = chord.mods.cmd;
        let mut place = self.typing(command, &chord.key);
        if place.is_none()
            && let Some(moved) = chord.key.chars().next().and_then(|sign| self.moved.get(&sign))
        {
            place = self.typing(command, &moved.to_string());
        }
        if place.is_none() {
            if reach == Reach::WithShift {
                return None;
            }
            place = self.legend(&chord.key);
        }
        let twin = self.delivered(place?, chord.mods);
        (twin != *chord).then_some(twin)
    }

    /// How a chord fires here once its twin is bound.
    #[cfg(test)]
    pub fn fires(&self, chord: &Chord) -> Fires {
        if !chord.is_char_key() || !chord.is_command_chord() {
            return Fires::AsWritten;
        }
        match (self.reach(chord), self.twin_of(chord)) {
            (Reach::AsWritten, _) => Fires::AsWritten,
            (_, Some(twin)) => Fires::Twin(twin),
            (Reach::WithShift, None) => Fires::WithShift,
            (Reach::No, None) => Fires::No,
        }
    }
}
