//! The chords that the system keeps for itself (b3550; Rex's recorder says that a key is taken by the system, and by whom): a chord that a person records for a command on the Keyboard page and that macOS takes before the window is asked is told under the row, once, with
//! the name of what holds it. A press of such a chord may never reach the window at all (Spotlight opens, the screen locks), or only where the person has
//! turned that shortcut off in System Settings, so the page does not refuse the chord: it says what it knows and the person decides.
//!
//! Only the chords that Apple's own list of shortcuts names are here (the Keyboard Shortcuts pane of System Settings and "Mac keyboard shortcuts" in its
//! support pages); a chord that was not sure is left out and not guessed, and so is every chord that an app's own menu has (Hide, Quit, Full Screen), which
//! the window is asked for. The chords of the table's own commands are never in this list (a test says so), and a PC has no list: the keys of Windows that a
//! program is never given are kept out of the PC's table by `windows_tests`.
//!
//! The chords are the ones that the system ships. A shortcut that System Settings has a switch for (it has a number in `com.apple.symbolichotkeys`) is asked of the system (`switches`): one that the person turned off
//! holds nothing, and one that they gave other keys holds those. A shortcut with no switch there (the app switcher, logging out) is always held.

use super::chord::Chord;
use super::edit::{Token, same_key};
use super::windows::windows_keys;

pub(crate) mod switches;
use switches::{Switch, chord_of};

/// A chord as GPUI writes it and what holds it, in the words that go after `keeps`: `Spotlight` is read as "keeps for Spotlight". The owner is asked for through `tr!` where the sentence is made.
/// The number is the shortcut's place in `com.apple.symbolichotkeys`, where System Settings has a switch for it, and none for a shortcut that it has no switch for.
struct Reserved {
    chord: &'static str,
    owner: &'static str,
    number: Option<u16>,
}

const fn keeps(chord: &'static str, owner: &'static str) -> Reserved {
    Reserved { chord, owner, number: None }
}

const fn keeps_as(number: u16, chord: &'static str, owner: &'static str) -> Reserved {
    Reserved { chord, owner, number: Some(number) }
}

/// The chords of a Mac, each with the one that holds it by default.
const MAC: &[Reserved] = &[
    keeps_as(64, "cmd-space", tr_const!("Spotlight")),
    keeps_as(65, "alt-cmd-space", tr_const!("the file search window")),
    keeps("cmd-tab", tr_const!("switching between apps")),
    keeps("cmd-shift-tab", tr_const!("switching between apps")),
    keeps("ctrl-cmd-q", tr_const!("locking the screen")),
    keeps("alt-cmd-escape", tr_const!("Force Quit")),
    keeps("cmd-shift-q", tr_const!("logging out")),
    keeps("alt-cmd-shift-q", tr_const!("logging out at once")),
    keeps_as(28, "cmd-shift-3", tr_const!("a screenshot of the screen")),
    keeps_as(29, "ctrl-cmd-shift-3", tr_const!("a screenshot of the screen")),
    keeps_as(30, "cmd-shift-4", tr_const!("a screenshot of an area")),
    keeps_as(31, "ctrl-cmd-shift-4", tr_const!("a screenshot of an area")),
    keeps_as(184, "cmd-shift-5", tr_const!("the screenshot and recording tools")),
    keeps_as(32, "ctrl-up", tr_const!("Mission Control")),
    keeps_as(33, "ctrl-down", tr_const!("showing the windows of an app")),
    keeps_as(79, "ctrl-left", tr_const!("moving to the Space on the left")),
    keeps_as(81, "ctrl-right", tr_const!("moving to the Space on the right")),
    keeps_as(60, "ctrl-space", tr_const!("switching the keyboard language")),
    keeps_as(61, "ctrl-alt-space", tr_const!("switching the keyboard language")),
    keeps_as(52, "alt-cmd-d", tr_const!("showing and hiding the Dock")),
];

/// What holds `chord` among the shortcuts of the list, given what the system says of them now: a shortcut that is switched off holds nothing, one that has other keys holds those and not the ones it
/// shipped on (a key that has no name here holds no chord that can be asked of), and one that the system says nothing of, or says is on with no keys, is as it ships. A shortcut with no number is
/// always held.
pub(super) fn owner_among(switches: &[Switch], chord: &Chord) -> Option<&'static str> {
    let key = same_key(chord);
    MAC.iter()
        .filter_map(|held| {
            let said = held.number.and_then(|number| switches.iter().find(|switch| switch.number == number));
            let keys = match said {
                Some(switch) if !switch.on => return None,
                Some(Switch { keys: Some((code, flags)), .. }) => chord_of(*code, *flags),
                _ => Chord::parse(held.chord),
            };
            keys.filter(|keys| same_key(keys) == key).map(|_| held.owner)
        })
        .next()
}

/// The numbers of the shortcuts of the list that System Settings has a switch for.
pub(super) fn numbers() -> Vec<u16> {
    MAC.iter().filter_map(|held| held.number).collect()
}

/// What holds `chord` on a Mac (`pc` false), or on a PC where nothing is listed (`pc` true): none for a chord that is free.
fn owner_as(pc: bool, chord: &Chord) -> Option<&'static str> {
    if pc {
        return None;
    }
    owner_among(&switches::now(&numbers()), chord)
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
