//! The switch `Key sequence hints` on the Keyboard page (b3178): one row with a switch that is on until the file says `chain_hints = false`, and a press that
//! picks the other end. What the card does with the wait for the next key is in `workspace/chain_hint.rs`; that the search finds the row is the lock-step test
//! of `searchable_of`.

use super::keyboard_page::{given, open, touch};
use super::*;

#[gpui_kit::test]
fn the_row_is_named_for_the_scripts_once_and_its_switch_is_on_until_the_file_says_it_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The row stands behind `More`.
    let boxes = drawn_to(cx, handle, &view, "settings-row-key-sequence-hints");
    assert!(boxes.has("settings-row-key-sequence-hints"), "the row is named for its title: {:?}", boxes.0.keys().filter(|name| name.contains("hints")).collect::<Vec<_>>());
    // The file says nothing: the hints are on, so a press turns them off.
    touch(cx, handle, &view, "settings-chain-hints");
    assert_eq!(*picked.borrow(), [Pick::ChainHints(false)]);
    // The file says they are off: a press turns them on.
    let off = given("chain_hints = false\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-chain-hints");
    assert_eq!(*picked.borrow(), [Pick::ChainHints(false), Pick::ChainHints(true)]);
    // The file says they are on in as many words: the same as saying nothing.
    let on = given("chain_hints = true\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-chain-hints");
    assert_eq!(picked.borrow().last(), Some(&Pick::ChainHints(false)));
}
