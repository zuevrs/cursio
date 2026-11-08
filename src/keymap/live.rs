//! What the window knows of its keys while it runs: what a person changed. The hints of the menus and of the palette are read from this, so a key
//! that is given on the Keyboard page shows at once, and a window of a test that never said anything shows the keys that Cursio gives.
//!
//! One window is one thread, so the state is the thread's: a test that binds other keys does not touch another's.

use super::bindings::given;
use super::chains::Armed;
use super::chord::Chord;
use super::edit::Token;
use super::layout::Layout;
use super::modes::Modes;
use super::scripts::Scripts;
use super::table::{row_of, Row};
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
    });
}

/// The keys that run a program: the action of a key names one by its place in this list, so a file that no longer has it runs nothing.
pub fn scripts() -> Rc<Scripts> {
    LIVE.with(|live| live.borrow().scripts.clone())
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
fn kept(text: String) -> &'static str {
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
fn shown_chord(row: &Row, keys: &KeysConfig) -> Option<String> {
    match given(row, keys) {
        Some(list) => list.iter().find_map(|word| Chord::parse(word)).map(|chord| chord.unparse()),
        None => row.default_chords().get(row.hint).or_else(|| row.default_chords().first()).map(|chord| chord.to_string()),
    }
}

/// The keys of command `id`, as a menu or the palette says them (`⇧⌘]`). None for a command that has none, or that the table does not know. A
/// command that the file gave only keys that are more than one chord shows the first sequence (`⌘K ⌘S`).
pub fn hint(id: &str) -> Option<&'static str> {
    let row = row_of(id)?;
    let shown = LIVE.with(|live| {
        let live = live.borrow();
        match shown_chord(row, &live.keys) {
            Some(chord) => Chord::parse(&chord).map(|chord| chord.glyphs()),
            None => given(row, &live.keys)
                .and_then(|list| list.iter().find_map(|word| Token::parse(word).filter(Token::is_sequence)))
                .map(|token| token.glyphs()),
        }
    })?;
    Some(kept(shown))
}

/// `hint`, with an empty text for a command that has no key: what the lines of the menus carry.
pub fn shown(id: &str) -> &'static str {
    hint(id).unwrap_or("")
}
