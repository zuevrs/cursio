//! What the password protection does not reach, said where its switch is (b337). `Protect password prompts` turns Secure Keyboard Entry on
//! when the focused pane's terminal has ECHO off and line mode on (`pty::waits_for_a_password`). A program inside tmux asks on a pane of
//! tmux's own: the terminal Cursio holds is tmux's outer one, which stays raw whatever its inner panes do, so nothing is seen there and
//! the lock does not come on by itself. Asking tmux for the tty of its active pane would mend it, and that is not Cursio's to do from
//! the outside of the pty, so the row says it instead of promising a protection that is not there.

use super::*;

/// The words of a row of the Terminal page, as the page draws them.
fn detail_of(view: &Entity<SettingsView>, title: &str, window: &mut Window, cx: &mut gpui_kit::App) -> String {
    view.update(cx, |view, cx| {
        let items = flat_items(view.items(Page::Terminal, window, cx));
        let row = items.iter().find_map(|item| match item {
            Item::Row(row) if row.title == title => Some(row),
            _ => None,
        });
        row.and_then(|row| row.detail.as_ref().map(|(words, _)| words.to_string())).unwrap_or_else(|| panic!("{title} has no words on the page"))
    })
}

#[gpui_kit::test]
fn the_row_of_the_password_protection_says_that_it_does_not_reach_into_tmux(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        let words = detail_of(&view, "Protect password prompts", window, cx);
        assert!(words.contains("tmux"), "the limit is said on the row: {words:?}");
        assert!(words.contains("not inside tmux"), "and said as a limit, not as a feature: {words:?}");
        assert!(!words.contains("by itself"), "the old promise, that any pane that asks is covered, is gone: {words:?}");
        // The other switch is the lock itself and has no such limit: it is held for as long as it is on.
        let lock = detail_of(&view, "Secure Keyboard Entry", window, cx);
        assert!(!lock.contains("tmux"), "{lock:?}");
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_search_finds_the_password_protection_by_tmux_and_the_two_copies_of_its_words_agree(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal));
    let row = searchable.iter().find(|row| row.0 == "Protect password prompts").expect("the row can be searched for");
    assert!(row.2.contains("tmux"), "typing tmux into the search of the settings finds the row: {row:?}");
    // The page and the search keep one copy each of the words: the page's is the one a person reads.
    cx.update_window(handle, |_, window, cx| {
        let page = detail_of(&view, "Protect password prompts", window, cx);
        assert_eq!(page, row.1, "the row on the page and the row in the search say the same");
    })
    .expect("the window is open");
}
