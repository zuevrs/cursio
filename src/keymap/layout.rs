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
//!
//! Windows names a press by the same kind of rule and has its own faults (`twin_of` on a layout that `Layout::windows` made). GPUI there takes the key
//! from the VIRTUAL key (`MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR)`, `gpui-pre-windows` `keyboard.rs`, `get_key_from_vkey`), which for a letter is the Latin
//! letter on every layout, a Russian one included: Ctrl and the key that types `с` arrives as `ctrl-c`, and no letter needs a twin. The signs and the digits are
//! another matter. A press with Shift on one of them arrives as the sign it types (`ctrl-}`, never `ctrl-shift-]`), so a chord of the table that has Shift and a
//! sign (`ctrl-shift-]`, `alt-shift--`) is matched by no press on ANY layout; and a layout that types its own letters or signs there (`х ъ ж э б ю ё` on a
//! Russian one) makes `ctrl-х` of the key where `ctrl-[` has its place on a US keyboard. The twin of such a chord is the one that the key at its place on a US
//! keyboard arrives as, the way GPUI's own `use_key_equivalents` reads a chord (`WindowsKeyboardMapper::map_key_equivalent`), except that the place is the SCAN
//! CODE's (where the key is on every keyboard) and not the virtual key's (which a layout may give to another key).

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

/// The scan code of each key of `POSITIONS`, in the same order: where the key is on every keyboard, which is what a layout on Windows is read by
/// (`MapVirtualKeyW` with `MAPVK_VSC_TO_VK_EX` says which virtual key the layout gives it). A US keyboard types each key's legend there, which a test says.
#[cfg(any(windows, test))]
pub const SCAN_CODES: [u32; 48] = [
    0x1e, 0x1f, 0x20, 0x21, 0x23, 0x22, 0x2c, 0x2d, 0x2e, 0x2f, 0x56, 0x30, 0x10, 0x11, 0x12, 0x13, 0x15, 0x14, 0x02, 0x03, 0x04, 0x05, 0x07, 0x06, 0x0d, 0x0a, 0x08, 0x0c, 0x09,
    0x0b, 0x1b, 0x18, 0x16, 0x1a, 0x17, 0x19, 0x26, 0x24, 0x28, 0x25, 0x27, 0x2b, 0x33, 0x35, 0x31, 0x32, 0x34, 0x29,
];

/// The states of a key that GPUI reads, in the order of a row.
const PLAIN: usize = 0;
const SHIFT: usize = 1;
const CMD: usize = 2;
const CMD_SHIFT: usize = 3;

/// The signs and the digits of a US keyboard's main block, as `(what the key types, what it types with Shift)`: the words that a chord of the table is written in.
const US_SIGNS: [(char, char); 21] = [
    ('`', '~'), ('1', '!'), ('2', '@'), ('3', '#'), ('4', '$'), ('5', '%'), ('6', '^'), ('7', '&'), ('8', '*'), ('9', '('), ('0', ')'), ('-', '_'),
    ('=', '+'), ('[', '{'), (']', '}'), ('\\', '|'), (';', ':'), ('\'', '"'), (',', '<'), ('.', '>'), ('/', '?'),
];

/// The place (an index into `POSITIONS`) of the key that types `sign` on a US keyboard, and whether it takes Shift to type it there.
fn us_place(sign: char) -> Option<(usize, bool)> {
    let (plain, shifted) = US_SIGNS.iter().find(|(plain, shifted)| *plain == sign || *shifted == sign)?;
    let place = POSITIONS.iter().position(|(_, legend)| legend.chars().eq([*plain]))?;
    Some((place, sign == *shifted))
}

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
    /// Whether this is a layout as Windows reads it (`Layout::windows`), whose twins are found by the place of a key and not by the rule of Apple's menus.
    positional: bool,
}

impl Layout {
    /// A layout from the cells of each key, one row for each of `POSITIONS` in its order, and the table of moved shortcuts (empty where the
    /// layout has none).
    #[cfg(any(not(windows), test))]
    pub fn new(keys: Vec<[String; 4]>, moved: HashMap<char, char>) -> Layout {
        assert_eq!(keys.len(), POSITIONS.len(), "a row for each key of the main block");
        Layout { keys, moved, positional: false }
    }

    /// A layout as Windows gives it, one row of `[what the key types, what it types with Shift]` for each of `POSITIONS` in its order. The first is what GPUI makes of
    /// the key (`MapVirtualKeyW` with `MAPVK_VK_TO_CHAR`, in small letters), the second what `ToUnicode` makes of it with Shift held. There is no Command row on Windows
    /// and nothing moves a shortcut there, so the Command cells are the plain ones and the table of moved shortcuts is empty.
    #[cfg(any(windows, test))]
    pub fn windows(keys: Vec<[String; 2]>) -> Layout {
        assert_eq!(keys.len(), POSITIONS.len(), "a row for each key of the main block");
        let keys = keys.into_iter().map(|[plain, shift]| [plain.clone(), shift.clone(), plain, shift]).collect();
        Layout { keys, moved: HashMap::new(), positional: true }
    }

    /// A layout as Windows gives it, written out as in the fixtures (`keymap/win_layout_fixtures_tests.rs`): `(legend, [plain, shift])`.
    #[cfg(test)]
    pub fn windows_from_rows(rows: &[(&str, [&str; 2])]) -> Layout {
        for (row, (_, legend)) in rows.iter().zip(POSITIONS) {
            assert_eq!(row.0, legend, "a fixture has its keys in the order of POSITIONS");
        }
        Layout::windows(rows.iter().map(|(_, cells)| cells.map(str::to_string)).collect())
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

    /// The language that the letters of this layout are of, for the one language of another script that dictation has a word for: a layout whose key of `a` types a Cyrillic letter is Russian
    /// (`ru-RU`). Every other layout says nothing, and that includes the ones of Latin letters, which are a US, a German and a French keyboard alike, and the ones of other scripts that the row
    /// of the language has no word for. Read by `Automatic` dictation and by a spoken conversation (`voice::language_for`), which a Mac and a Windows PC have.
    #[cfg(any(target_os = "macos", windows, test))]
    pub fn typing_language(&self) -> Option<&'static str> {
        let letter = self.cell(0, PLAIN).chars().next()?;
        ('\u{400}'..='\u{52f}').contains(&letter).then_some(crate::config::VOICE_RUSSIAN)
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

    /// The chords to bind beside `chord`: the one of `twin_of` on a layout as the Mac reads it, and on one as Windows reads it (`Layout::windows`) the ones of
    /// `windows_twins_of`.
    pub fn twins_of(&self, chord: &Chord) -> Vec<Chord> {
        if self.positional { self.windows_twins_of(chord) } else { self.twin_of(chord).into_iter().collect() }
    }

    /// The twins of a chord on a layout as Windows reads it. A chord with Control or Alt (Win is the system's) and a sign or a digit is met at two keys, and each
    /// is a chord that a press arrives as: the key that types the sign (`ctrl-shift-]` on a Dvorak keyboard is the key that is labelled `=` on a US one, and arrives
    /// as `ctrl-}`), and the key at the place of the sign on a US keyboard, found by the scan code (the key of `]` is right of `p` on every keyboard; it arrives as
    /// `ctrl-}` on a US layout and as `ctrl-Ъ` on a Russian one). Nothing for a letter, which GPUI names by the virtual key and which arrives as written on every
    /// layout; nothing for a key that arrives as the chord itself, and nothing for a place that a layout has given to a letter (a Dvorak keyboard's, where the
    /// chord of the letter is another command's).
    pub fn windows_twins_of(&self, chord: &Chord) -> Vec<Chord> {
        if !chord.is_char_key() || chord.mods.cmd || !(chord.mods.ctrl || chord.mods.alt) || chord.key.chars().all(|c| c.is_ascii_alphabetic()) {
            return Vec::new();
        }
        let kept = chord.mods.shift;
        // A key of the ISO board only when no other types the sign.
        let iso = POSITIONS.iter().position(|(_, legend)| *legend == "iso");
        let typed = |state: usize| {
            let types = |position: &usize| self.cell(*position, state) == chord.key;
            (0..POSITIONS.len()).filter(|position| Some(*position) != iso).find(types).or_else(|| iso.filter(types))
        };
        let by_typing = match (typed(PLAIN), typed(SHIFT)) {
            (Some(position), _) => Some(self.delivered(position, chord.mods)),
            (None, Some(position)) if !kept => Some(self.delivered(position, chord.mods.with_shift(true))),
            _ => None,
        };
        let by_place = chord
            .key
            .chars()
            .next()
            .and_then(us_place)
            .map(|(place, shifted)| self.delivered(place, chord.mods.with_shift(kept || shifted)))
            .filter(|arrives| !arrives.key.chars().any(|c| c.is_ascii_alphabetic()));
        let mut found: Vec<Chord> = Vec::new();
        for arrives in [by_typing, by_place].into_iter().flatten() {
            if !arrives.key.is_empty() && arrives != *chord && !found.contains(&arrives) {
                found.push(arrives);
            }
        }
        found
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
