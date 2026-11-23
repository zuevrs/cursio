//! The chords that the system keeps for itself (b3550; Rex's recorder says that a key is taken by the system, and by whom): a chord that a person records for a command on the Keyboard page and that macOS takes before the window is asked is told under the row, once, with
//! the name of what holds it. A press of such a chord may never reach the window at all (Spotlight opens, the screen locks), or only where the person has
//! turned that shortcut off in System Settings, so the page does not refuse the chord: it says what it knows and the person decides.
//!
//! Only the chords that Apple's own list of shortcuts names are here (the Keyboard Shortcuts pane of System Settings and "Mac keyboard shortcuts" in its
//! support pages); a chord that was not sure is left out and not guessed, and so is every chord that an app's own menu has (Hide, Quit, Full Screen), which
//! the window is asked for. The chords of the table's own commands are never in this list (a test says so), and a PC has no list: the keys of Windows that a
//! program is never given are kept out of the PC's table by `windows_tests`.

use super::chord::Chord;
use super::edit::{Token, same_key};
use super::windows::windows_keys;

/// A chord as GPUI writes it and what holds it, in the words that go after `keeps`: `Spotlight` is read as "keeps for Spotlight". The owner is asked for through `tr!` where the sentence is made.
struct Reserved {
    chord: &'static str,
    owner: &'static str,
}

const fn keeps(chord: &'static str, owner: &'static str) -> Reserved {
    Reserved { chord, owner }
}

/// The chords of a Mac, each with the one that holds it by default.
const MAC: &[Reserved] = &[
    keeps("cmd-space", tr_const!("Spotlight")),
    keeps("alt-cmd-space", tr_const!("the file search window")),
    keeps("cmd-tab", tr_const!("switching between apps")),
    keeps("cmd-shift-tab", tr_const!("switching between apps")),
    keeps("ctrl-cmd-q", tr_const!("locking the screen")),
    keeps("alt-cmd-escape", tr_const!("Force Quit")),
    keeps("cmd-shift-q", tr_const!("logging out")),
    keeps("alt-cmd-shift-q", tr_const!("logging out at once")),
    keeps("cmd-shift-3", tr_const!("a screenshot of the screen")),
    keeps("ctrl-cmd-shift-3", tr_const!("a screenshot of the screen")),
    keeps("cmd-shift-4", tr_const!("a screenshot of an area")),
    keeps("ctrl-cmd-shift-4", tr_const!("a screenshot of an area")),
    keeps("cmd-shift-5", tr_const!("the screenshot and recording tools")),
    keeps("ctrl-up", tr_const!("Mission Control")),
    keeps("ctrl-down", tr_const!("showing the windows of an app")),
    keeps("ctrl-left", tr_const!("moving to the Space on the left")),
    keeps("ctrl-right", tr_const!("moving to the Space on the right")),
    keeps("ctrl-space", tr_const!("switching the keyboard language")),
    keeps("ctrl-alt-space", tr_const!("switching the keyboard language")),
    keeps("alt-cmd-d", tr_const!("showing and hiding the Dock")),
];

/// What holds `chord` on a Mac (`pc` false), or on a PC where nothing is listed (`pc` true): none for a chord that is free.
fn owner_as(pc: bool, chord: &Chord) -> Option<&'static str> {
    if pc {
        return None;
    }
    let key = same_key(chord);
    MAC.iter().find(|held| Chord::parse(held.chord).is_some_and(|held| same_key(&held) == key)).map(|held| held.owner)
}

/// What holds `chord` in this window: none for a chord that is free, and always none in a window of a PC.
pub fn owner_of(chord: &Chord) -> Option<&'static str> {
    owner_as(windows_keys(), chord)
}

/// The sentence for a key that the system holds, when the key just given is one: the chord, or the first chord of a sequence (the system takes it before the
/// sequence is heard). A key after the prefix and a double tap are no chord of the system's.
pub fn care(token: &Token) -> Option<String> {
    let chord = match token {
        Token::Chord(chord) => chord,
        Token::Sequence(chords) => chords.first()?,
        Token::Chain(_) | Token::Double(_) => return None,
    };
    let owner = owner_of(chord)?;
    Some(tr_f!("{keys} is a key that macOS keeps for {owner}, so the window may never be given it", keys = chord.glyphs(), owner = tr!(owner)))
}

#[cfg(test)]
pub(super) fn listed() -> impl Iterator<Item = (&'static str, &'static str)> {
    MAC.iter().map(|held| (held.chord, held.owner))
}

#[cfg(test)]
pub(super) fn owner_in(pc: bool, chord: &Chord) -> Option<&'static str> {
    owner_as(pc, chord)
}
