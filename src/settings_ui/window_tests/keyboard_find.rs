//! Settings, Keyboard: the box `Filter` can listen for a shortcut (`keys-find`). The next shortcut that is pressed is the words of the box, so that the commands that have it are listed; while it
//! listens the keyboard is the page's, so no command runs and no key of any command changes. Esc leaves it, Backspace empties the box (and Command Z brings its words back), a press that is no shortcut
//! says why and the listening goes on, and a recording of a key of a command, or leaving the page, ends it. The box is found by the name of a command in the language of the window too.

use super::keyboard_page::{hit, open, plus, touch};
use super::*;
use crate::i18n::Lang;
use std::cell::Cell;

/// What the box holds now.
fn boxed(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).keys_filter.read(cx).text().to_string())
}

/// Words typed into the box, as a person types them.
fn type_into_box(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_keys_filter(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// How many times the window was asked to be put away: `Command W` does that out of a listening, and is the key that a listening must not run.
fn count_closes(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<Cell<usize>>, gpui_kit::Subscription) {
    let closed = Rc::new(Cell::new(0));
    let counted = closed.clone();
    let asked = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                counted.set(counted.get() + 1);
            }
        })
    });
    (closed, asked)
}

#[gpui_kit::test]
fn a_shortcut_that_is_pressed_is_the_words_of_the_box_and_nothing_runs_or_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (closed, _asked) = count_closes(cx, &view);
    // Control: out of a listening the key does what it does.
    hit(cx, handle, "cmd-w");
    assert_eq!(closed.get(), 1, "a press of Command W in this window asks for it to be put away");
    touch(cx, handle, &view, "keys-find");
    assert!(said(cx, &view).contains("keys: finding by key"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("keys-find-hint"), "the page says what to press");
    hit(cx, handle, "cmd-w");
    assert_eq!(closed.get(), 1, "while the box listens the key is the page's and the window is not put away");
    assert!(picked.borrow().is_empty(), "and no key of any command is written: {:?}", picked.borrow());
    assert_eq!(boxed(cx, &view), "\u{2318}W", "the key is the words of the box, as the page draws it");
    assert!(!said(cx, &view).contains("finding by key"), "one key is asked about, and the listening ends with it: {}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-row-close-pane"), "the commands that have the key are listed");
    assert!(!boxes.has("key-row-new-tab"), "and the others are not");
    assert!(!boxes.has("keys-find-hint"), "the line of what to press is gone with the listening");
}

#[gpui_kit::test]
fn the_words_of_the_box_are_put_in_place_of_what_was_there_and_one_undo_brings_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    type_into_box(cx, handle, &view, "split");
    touch(cx, handle, &view, "keys-find");
    hit(cx, handle, "cmd-t");
    assert_eq!(boxed(cx, &view), "\u{2318}T", "the key replaces the words, it is not added to them");
    // The words that were there are not lost: Command Z in the box brings them back.
    hit(cx, handle, "cmd-z");
    assert_eq!(boxed(cx, &view), "split", "{}", said(cx, &view));
}

#[gpui_kit::test]
fn escape_leaves_the_box_as_it_was_and_backspace_empties_it_and_undo_brings_its_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    type_into_box(cx, handle, &view, "split");
    touch(cx, handle, &view, "keys-find");
    hit(cx, handle, "escape");
    assert!(!said(cx, &view).contains("finding by key"), "Esc ends it: {}", said(cx, &view));
    assert_eq!(boxed(cx, &view), "split", "and leaves the words as they were");
    touch(cx, handle, &view, "keys-find");
    hit(cx, handle, "backspace");
    assert!(!said(cx, &view).contains("finding by key"), "Backspace ends it too: {}", said(cx, &view));
    assert_eq!(boxed(cx, &view), "", "and empties the box");
    hit(cx, handle, "cmd-z");
    assert_eq!(boxed(cx, &view), "split", "the words are one Command Z away");
    assert!(picked.borrow().is_empty(), "nothing of a command's keys was written: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_press_that_is_no_shortcut_says_why_and_the_listening_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    type_into_box(cx, handle, &view, "split");
    touch(cx, handle, &view, "keys-find");
    for plain in ["x", "shift-x", "enter", "space"] {
        hit(cx, handle, plain);
        assert!(said(cx, &view).contains("keys: finding by key (refused: Hold"), "{plain} is no shortcut of the window: {}", said(cx, &view));
    }
    assert_eq!(boxed(cx, &view), "split", "a refused press changes nothing in the box");
    // A press that an input method has taken (Windows names it `process`) is no key at all, and the box is not given it as one.
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke { modifiers: Default::default(), key: "process".to_string(), key_char: None }, cx);
    })
    .expect("the window is open");
    assert_eq!(boxed(cx, &view), "split");
    assert!(said(cx, &view).contains("keys: finding by key"), "{}", said(cx, &view));
    // A modifier alone is nobody's yet.
    hit(cx, handle, "shift");
    assert!(said(cx, &view).contains("keys: finding by key"));
    // A function key may stand alone. A key with no modifier is not read back from the glyphs of its cap (`Chord::typed` wants a modifier and a key), so the box has the word that the file writes.
    hit(cx, handle, "f9");
    assert_eq!(boxed(cx, &view), "f9");
    assert!(!said(cx, &view).contains("finding by key"));
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_recording_of_a_key_ends_the_listening_and_the_other_way_round(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    touch(cx, handle, &view, "keys-find");
    assert!(said(cx, &view).contains("keys: finding by key"));
    plus(cx, handle, &view, "new-tab");
    assert!(said(cx, &view).contains("keys: recording new-tab (adding)"), "{}", said(cx, &view));
    assert!(!said(cx, &view).contains("finding by key"), "one thing listens at a time: {}", said(cx, &view));
    touch(cx, handle, &view, "keys-find");
    assert!(said(cx, &view).contains("keys: finding by key") && !said(cx, &view).contains("recording new-tab"), "{}", said(cx, &view));
    // The button again leaves it.
    touch(cx, handle, &view, "keys-find");
    assert!(!said(cx, &view).contains("finding by key"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn leaving_the_page_ends_the_listening(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    touch(cx, handle, &view, "keys-find");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!said(cx, &view).contains("finding by key"), "{}", said(cx, &view));
    // Back on the page, a key is a key again: nothing listens for it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Shortcuts, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!drawn(cx, handle).has("keys-find-hint"));
}

#[gpui_kit::test]
fn a_command_is_found_by_its_name_in_the_language_of_the_window(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (_guard, handle, view) = open(cx, &Config::default());
    let russian = crate::keymap::table::row_of("new-tab").expect("a command").title();
    assert_ne!(russian, "New tab", "the table has the name of the command in Russian");
    type_into_box(cx, handle, &view, russian);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-row-new-tab"), "the name that the window shows finds the command: {russian}");
    assert!(!boxes.has("key-row-quit"), "and not every command");
    // A key pressed is found in Russian too: the words that the page draws for it are the same.
    touch(cx, handle, &view, "keys-find");
    hit(cx, handle, "cmd-t");
    assert!(drawn(cx, handle).has("key-row-new-tab"));
}

#[test]
fn every_key_that_can_be_pressed_for_a_search_reads_back_as_the_key_that_was_pressed() {
    use crate::keymap::chord::{Chord, Mods};
    use crate::keymap::edit;
    let mut tried = 0;
    let letters = ["a", "k", "t", "p", "]", "[", "-", "=", ",", ".", "/", ";", "'", "\\", "`", "1", "0", "tab", "space", "enter", "left", "right", "up", "down", "f1", "f6", "f12", "pageup", "home"];
    for mods in [
        Mods { cmd: true, ..Mods::NONE },
        Mods { ctrl: true, ..Mods::NONE },
        Mods { alt: true, ..Mods::NONE },
        Mods { cmd: true, shift: true, ..Mods::NONE },
        Mods { ctrl: true, shift: true, ..Mods::NONE },
        Mods { ctrl: true, alt: true, ..Mods::NONE },
        Mods { cmd: true, alt: true, shift: true, ..Mods::NONE },
    ] {
        for key in letters {
            let chord = Chord::new(mods, key);
            if Chord::parse(&chord.unparse()).as_ref() != Some(&chord) {
                continue;
            }
            let said = crate::settings_ui::keyboard_page::query_of(&chord);
            let read = Chord::typed(&said).or_else(|| Chord::parse(&said));
            assert!(read.is_some_and(|read| edit::same_key(&read) == edit::same_key(&chord)), "{chord:?} was said as {said:?}, which is read as another key");
            tried += 1;
        }
    }
    assert!(tried > 150, "the keys that were tried: {tried}");
}
