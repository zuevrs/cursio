//! What the password protection does not reach, said where its choice is (b337). `Passwords` of the row `Secure Keyboard Entry` turns the lock on
//! when the focused pane's terminal has ECHO off and line mode on (`pty::waits_for_a_password`). A program inside tmux asks on a pane of
//! tmux's own: the terminal Cursio holds is tmux's outer one, which stays raw whatever its inner panes do, so nothing is seen there and
//! the lock does not come on by itself. Asking tmux for the tty of its active pane would mend it, and that is not Cursio's to do from
//! the outside of the pty, so the word says it instead of promising a protection that is not there.

use super::*;
use crate::settings_ui::terminal_page::{SECURE_AT_PROMPTS, SECURE_WORDS};

#[test]
fn the_word_at_prompts_says_that_it_does_not_reach_into_tmux_and_the_lock_itself_has_no_such_limit() {
    // Mended to the NEW fact (fewer rows): the limit was said under the row `Protect password prompts`; the row is a word of the choice of `Secure Keyboard Entry` now and its tip says it.
    let words = crate::i18n::text(SECURE_AT_PROMPTS);
    assert!(words.contains("not inside tmux"), "the limit is said on the word, and as a limit, not as a feature: {words:?}");
    assert!(!words.contains("by itself"), "the old promise, that any pane that asks is covered, is gone: {words:?}");
    // The row's own line is the lock itself and has no such limit: it is held for as long as it is on.
    assert!(!super::super::terminal_page::secure_about().contains("tmux"));
}

#[gpui_kit::test]
fn the_search_finds_the_password_protection_by_tmux_on_the_one_row(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Terminal));
    assert!(!searchable.iter().any(|row| row.0 == "Protect password prompts"), "the old row is no row of its own");
    let row = searchable.iter().find(|row| row.0 == "Secure Keyboard Entry").expect("the row can be searched for");
    assert!(row.2.contains("tmux") && row.2 == SECURE_WORDS, "typing tmux into the search of the settings finds the row: {row:?}");
}
