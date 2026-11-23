//! The commands of the palette that the table of keys writes no row for (b3549) stand on the Keyboard page under `More commands`, take a recorded key as any row does, and are none of what
//! a search lists (`keyboard_page::entries`, `Row::searched`): a search that listed them would answer every word with a hundred rows more. What the key does when it is pressed is
//! `keymap/commands.rs` and `workspace/run_command_key_tests.rs`.

use super::keyboard_page::{hit, open, plus, words};
use super::*;

#[gpui_kit::test]
fn a_command_with_no_written_row_is_a_row_of_the_page_takes_a_recorded_key_and_is_listed_by_no_search(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-row-hide-tab-list"), "Hide the tab list has a row on the page, though the table wrote none for it");
    assert!(!boxes.has("key-chord-hide-tab-list-0"), "and Cursio gives it no key");
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "hide-tab-list");
    hit(cx, handle, "alt-cmd-j");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("hide-tab-list", Some(words(&["alt-cmd-j"])))])], "the key is written under the command's id, as any row's is");
    let listed: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Shortcuts)).into_iter().map(|(title, ..)| title).collect();
    assert!(listed.contains(&"New tab"), "the rows that are written are what the search lists: {} of them", listed.len());
    assert!(!listed.contains(&"Hide the tab list"), "and the row that was made is not one of them");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("hide the tab list", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let found: Vec<(Page, &'static str)> = cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect());
    assert!(!found.contains(&(Page::Shortcuts, "Hide the tab list")), "a search for its name does not find it: {found:?}");
}
