//! What the window knows of its keys while it runs: what a person changed. The hints of the menus and of the palette are read from this, so a key
//! that is given on the Keyboard page shows at once, and a window of a test that never said anything shows the keys that Cursio gives.
//!
//! One window is one thread, so the state is the thread's: a test that binds other keys does not touch another's.

use super::bindings::given;
use super::chains::Armed;
use super::chord::{Chord, Mods};
use super::edit::Token;
use super::layout::Layout;
use super::modes::Modes;
use super::run_commands::Entries;
use super::scripts::Scripts;
use super::table::{row_of, Row};
use super::windows::windows_keys;
use crate::config::KeysConfig;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Mutex;

#[derive(Default)]
struct Live {
    keys: KeysConfig,
    /// What the window listens for besides chords: the prefix and the keys after it.
    armed: Armed,
    /// The keyboard layout in use, where the system could be asked; the prefix is compared as it arrives on it.
    layout: Option<Rc<Layout>>,
    /// The key modes the file defines, as the window works with them (`modes.rs`): none until the file defines one.
    modes: Rc<Modes>,
    /// The keys that run a program, as the window works with them (`scripts.rs`): none until the file has one.
    scripts: Rc<Scripts>,
    /// The keys that run several commands, as the window works with them (`run_commands.rs`): none until the file has one.
    commands: Rc<Entries>,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::new(Live::default());
}

/// Says what the keymap was made from: the file's changes.
pub fn remember(keys: &KeysConfig) {
    LIVE.with(|live| {
        let mut live = live.borrow_mut();
        live.keys = keys.clone();
        live.armed = Armed::of(keys);
        live.modes = Rc::new(Modes::of(keys));
        live.scripts = Rc::new(Scripts::of(keys));
        live.commands = Rc::new(Entries::of(keys));
    });
}

/// The keys that run a program: the action of a key names one by its place in this list, so a file that no longer has it runs nothing.
pub fn scripts() -> Rc<Scripts> {
    LIVE.with(|live| live.borrow().scripts.clone())
}

/// The keys that run several commands: the action of a key names one by its place in this list, so a file that no longer has it runs nothing.
pub fn key_commands() -> Rc<Entries> {
    LIVE.with(|live| live.borrow().commands.clone())
}

/// What the file says of the keys, as the window works with it now (a copy): a place that has to know the chords that are bound, and not only the ones that the table gives, asks this.
pub fn keys() -> KeysConfig {
    LIVE.with(|live| live.borrow().keys.clone())
}

/// The key modes the file defines: the mode that is on is looked up here by its name each time, so that a file that no longer has it ends it.
pub fn modes() -> Rc<Modes> {
    LIVE.with(|live| live.borrow().modes.clone())
}

/// What the window listens for besides chords: no prefix, nothing at all, until the file sets one.
pub fn armed() -> Armed {
    LIVE.with(|live| live.borrow().armed.clone())
}

/// Says which keyboard layout is in use (none where the system cannot be asked): `layout_keys` tells it each time it reads the layout.
pub fn layout_is(layout: Option<Layout>) {
    LIVE.with(|live| live.borrow_mut().layout = layout.map(Rc::new));
}

/// The keyboard layout in use, as it was last told.
pub fn layout() -> Option<Rc<Layout>> {
    LIVE.with(|live| live.borrow().layout.clone())
}

/// Text that lives as long as the program: a hint is `&'static str` in the palette and in the menus, and the words of the keys that a person
/// gives are few, so each distinct text is kept once.
pub(crate) fn kept(text: String) -> &'static str {
    static POOL: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut pool = POOL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let pool = pool.get_or_insert_with(HashSet::new);
    if let Some(same) = pool.get(text.as_str()) {
        return same;
    }
    let text: &'static str = Box::leak(text.into_boxed_str());
    pool.insert(text);
    text
}

/// The chord that a command is shown with, as its words (`cmd-shift-]`): the first one the file gave it, or the one the table shows. None when it has
/// no key.
fn shown_chord(pc: bool, row: &Row, keys: &KeysConfig) -> Option<String> {
    match given(row, keys) {
        Some(list) => list.iter().find_map(|word| Chord::parse(word)).map(|chord| chord.unparse()),
        None => row.default_chords_as(pc).get(row.hint).or_else(|| row.default_chords_as(pc).first()).map(|chord| chord.to_string()),
    }
}

/// The keys of command `id`, as a menu or the palette says them (`⇧⌘]`, and on a PC `Ctrl+Shift+]`: the chord that the window binds there, in a PC's words).
/// None for a command that has none, or that the table does not know. A command that the file gave only keys that are more than one chord shows the first
/// sequence (`⌘K ⌘S`).
pub fn hint(id: &str) -> Option<&'static str> {
    hint_as(windows_keys(), id).map(kept)
}

/// `hint` for a window of a PC (`pc`) or not, as the text it makes: the system is a parameter so that one test says both.
fn hint_as(pc: bool, id: &str) -> Option<String> {
    let row = row_of(id)?;
    LIVE.with(|live| {
        let live = live.borrow();
        match shown_chord(pc, row, &live.keys) {
            Some(chord) => Chord::parse(&chord).map(|chord| if pc { chord.pc_words() } else { chord.mac_glyphs() }),
            None => given(row, &live.keys)
                .and_then(|list| list.iter().find_map(|word| Token::parse(word).filter(Token::is_sequence)))
                .map(|token| token.glyphs()),
        }
    })
}

/// `hint`, with an empty text for a command that has no key: what the lines of the menus carry.
pub fn shown(id: &str) -> &'static str {
    hint(id).unwrap_or("")
}

/// The keys that a place of the window says for command `id` where its words were written by hand on a Mac (`mac`, as the place has always said them, which
/// is not always the chord that the table shows first): on a Mac and on Linux those words as they were, and on a PC the keys that the window binds for the
/// command, in a PC's words, or none for a command that has no key there.
pub fn keys_or(id: &str, mac: &'static str) -> Option<&'static str> {
    keys_or_as(windows_keys(), id, mac)
}

/// `keys_or` for a window of a PC (`pc`) or not, so that one test says both. A Mac keeps the place's words only while the keys are the ones that Cursio gives: once the file gave the
/// command keys of its own the place says what the window binds now, as the palette does, so that a tooltip never names a key that no longer works.
pub fn keys_or_as(pc: bool, id: &str, mac: &'static str) -> Option<&'static str> {
    if pc || changed(id) { hint_as(pc, id).map(kept) } else { Some(mac) }
}

/// Whether the file gave command `id` keys of its own (a list of none is a command with no key), so that the words that a place wrote for the keys that Cursio gives are no longer the keys.
fn changed(id: &str) -> bool {
    row_of(id).is_some_and(|row| LIVE.with(|live| given(row, &live.borrow().keys).is_some()))
}

/// `keys_or` for the keys of a tooltip, which `widgets::tip` takes as an owned text.
pub fn tip_keys(id: &str, mac: &'static str) -> Option<String> {
    keys_or(id, mac).map(str::to_string)
}

/// The keys of a place that is not a command of the table (`⌘↵` in the palette splits the row that is lit): on a Mac and on Linux the words that the place has always said
/// (`mac`), and on a PC the chord that the place takes there (`pc`, written as the key map writes a chord: `ctrl-enter`) in a PC's words (`Ctrl+Enter`), so that the words
/// of a PC are the key map's and no copy of them is written in the place.
pub fn chord_or(mac: &'static str, pc: &str) -> &'static str {
    chord_or_as(windows_keys(), mac, pc)
}

/// `chord_or` for a window of a PC (`pc_keys`) or not: the system is a parameter so that one test says both. A chord that the key map cannot read leaves the words that the
/// place had.
fn chord_or_as(pc_keys: bool, mac: &'static str, pc: &str) -> &'static str {
    match pc_keys.then(|| Chord::parse(pc)).flatten() {
        Some(chord) => kept(chord.pc_words()),
        None => mac,
    }
}

/// The name of the modifier that the window calls secondary, as a line that tells a person to hold it says it: `⌘` on a Mac and on Linux, `Ctrl` on a PC (`secondary` of
/// `windows.rs` is the one that is read, and this is what it is called).
pub fn secondary_name() -> &'static str {
    secondary_name_as(windows_keys())
}

/// `secondary_name` for a window of a PC (`pc`) or not, so that one test says both.
fn secondary_name_as(pc: bool) -> &'static str {
    let name = Mods::secondary(pc);
    kept(if pc { name.pc_words() } else { name.mac_glyphs() })
}

/// The keys of Go to tab `number` (1 to 9), as a row of the palette says them: the secondary key and the number on a Mac and on Linux (`⌘3`) while the keys are the ones that Cursio gives,
/// and what the window binds for that tab otherwise (on a PC `Ctrl+3`, which `windows.rs` gives), or none where a person took the key away.
pub fn tab_keys(number: usize) -> Option<String> {
    tab_keys_as(windows_keys(), number)
}

/// `tab_keys` for a window of a PC (`pc`) or not, so that one test says both.
fn tab_keys_as(pc: bool, number: usize) -> Option<String> {
    let id = format!("tab-{number}");
    if pc || changed(&id) { hint_as(pc, &id) } else { Some(format!("{}{number}", Mods::secondary(false).mac_glyphs())) }
}

/// The keys of a place that has them on a Mac and no key on a PC (a key that only the Mac's window reads, and no chord of the key table stands for): on a Mac and on Linux the
/// words that the place has always said (`mac`), and on a PC none, which a tooltip says by saying no keys.
pub fn mac_only(mac: &'static str) -> Option<&'static str> {
    mac_only_as(windows_keys(), mac)
}

/// `mac_only` for a window of a PC (`pc`) or not, so that one test says both.
fn mac_only_as(pc: bool, mac: &'static str) -> Option<&'static str> {
    (!pc).then_some(mac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_says_the_keys_that_it_binds_in_its_own_words_and_a_mac_says_its_own_as_glyphs() {
        assert_eq!(hint_as(false, "new-tab").as_deref(), Some("⌘T"));
        assert_eq!(hint_as(true, "new-tab").as_deref(), Some("Ctrl+Shift+T"));
        assert_eq!(hint_as(false, "new-terminal").as_deref(), Some("⌥⌘T"));
        assert_eq!(hint_as(true, "new-terminal").as_deref(), Some("Alt+Shift+N"));
        // The second of the two chords that make the text bigger is the one that is shown, in both.
        assert_eq!(hint_as(false, "bigger-text").as_deref(), Some("⌘+"));
        assert_eq!(hint_as(true, "bigger-text").as_deref(), Some("Ctrl++"));
        // A command that has no key on a PC says none, where the Mac's has one.
        assert_eq!(hint_as(false, "hide").as_deref(), Some("⌘H"));
        assert_eq!(hint_as(true, "hide"), None);
        assert_eq!(hint_as(true, "no-such-command"), None);
    }

    #[test]
    fn what_a_pc_says_of_a_command_is_a_chord_that_it_binds_and_never_a_mac_glyph() {
        for row in super::super::table::ROWS {
            let said = hint_as(true, row.id);
            assert_eq!(said.is_some(), !row.default_chords_as(true).is_empty(), "{}: it says a key if and only if the twin has one", row.id);
            let said = said.unwrap_or_default();
            assert!(!said.chars().any(|ch| "⌘⌥⇧⌃↩⌫⇥⎋".contains(ch)), "{}: {said}", row.id);
        }
    }

    #[test]
    fn a_place_that_wrote_its_keys_by_hand_keeps_them_off_a_pc_and_says_the_command_s_there() {
        // The test's window binds the Mac's keys (`windows_keys`), so the hand-written words stand; the PC's side is `hint`.
        assert_eq!(keys_or("command-palette", "⌘P"), Some("⌘P"));
        assert_eq!(tip_keys("command-palette", "⌘P").as_deref(), Some("⌘P"));
        assert_eq!(hint_as(true, "command-palette").as_deref(), Some("Ctrl+Shift+P"));
        assert_eq!(hint_as(true, "toggle-files").as_deref(), Some("Ctrl+Shift+B"));
    }

    #[test]
    fn a_place_that_is_no_command_says_the_chord_it_takes_on_a_pc_in_the_key_map_s_words_and_its_own_glyphs_on_a_mac() {
        assert_eq!(chord_or_as(false, "⌘↵", "ctrl-enter"), "⌘↵");
        assert_eq!(chord_or_as(true, "⌘↵", "ctrl-enter"), "Ctrl+Enter");
        assert_eq!(chord_or_as(true, "⌘⌫", "ctrl-backspace"), "Ctrl+Backspace");
        assert_eq!(chord_or_as(true, "⇧↵", "shift-enter"), "Shift+Enter");
        assert_eq!(chord_or_as(true, "⌥↵", "alt-enter"), "Alt+Enter");
        // The window of a test is a Mac's on every system, so the words the place wrote stand.
        assert_eq!(chord_or("⌘↵", "ctrl-enter"), "⌘↵");
        // A chord that the key map cannot read is not made into words: the place keeps what it had.
        assert_eq!(chord_or_as(true, "⌘↵", "not a chord"), "⌘↵");
    }

    #[test]
    fn the_modifier_that_a_line_tells_a_person_to_hold_is_the_systems_own() {
        assert_eq!(secondary_name_as(false), "\u{2318}");
        assert_eq!(secondary_name_as(true), "Ctrl");
        // The window of a test is a Mac's on every system.
        assert_eq!(secondary_name(), "\u{2318}");
    }

    #[test]
    fn go_to_tab_n_says_the_secondary_key_and_the_number_on_a_mac_and_what_the_window_binds_on_a_pc() {
        assert_eq!(tab_keys_as(false, 3).as_deref(), Some("\u{2318}3"));
        assert_eq!(tab_keys_as(true, 3).as_deref(), Some("Ctrl+3"));
        assert_eq!(tab_keys_as(true, 9).as_deref(), Some("Ctrl+9"));
        assert_eq!(tab_keys(1).as_deref(), Some("\u{2318}1"), "the window of a test is a Mac's on every system");
    }

    #[test]
    fn a_place_that_is_a_macs_alone_says_its_keys_on_a_mac_and_none_on_a_pc() {
        assert_eq!(mac_only_as(false, "⌥⌘P"), Some("⌥⌘P"));
        assert_eq!(mac_only_as(true, "⌥⌘P"), None);
        // The window of a test is a Mac's on every system.
        assert_eq!(mac_only("⌥⌘P"), Some("⌥⌘P"));
    }
}
