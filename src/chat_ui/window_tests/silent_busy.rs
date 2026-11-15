//! The line under `Starting` for an agent that never answers says that the Mac is busy when it is (`cards::busy_clause`), for a Thread that runs here: read through the view's own
//! `silent_describe`, the words that the card draws once the wait is over. The load is told by hand (`load_in_test`); the clock and the drawing of the line are `silent_start.rs`'s.

use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::cards::load_in_test;

/// A window over the Thread of `who`, asked for and not up: a `Reset`, and a `Hello` that is not ready.
fn starting(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    slash_window(cx, vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }])
}

#[gpui_kit::test]
fn a_thread_that_starts_on_a_busy_mac_says_so_among_the_words_of_its_silence(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = starting(cx, "Claude Code");
    // A Mac that says nothing of its load (the default of a test) leaves the line as every Thread has it.
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some("It has not answered yet. Its Terminal may show why."));
    {
        let _load = load_in_test(16.0, 10);
        assert_eq!(
            cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(),
            Some("It has not answered yet. The Mac is busy (load 16). Its Terminal may show why.")
        );
    }
    // A load that is a lot for two cores and nothing for ten.
    let _load = load_in_test(6.0, 10);
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some("It has not answered yet. Its Terminal may show why."));
}

#[gpui_kit::test]
fn the_cards_that_know_why_say_it_and_nothing_of_the_load(cx: &mut TestAppContext) {
    let _load = load_in_test(40.0, 10);
    let (_guard, _handle, _terminal, view) = starting(cx, "OpenCode");
    let said = cx.update(|cx| view.read(cx).silent_describe(cx)).expect("the Thread is starting");
    assert!(!said.contains("busy"), "OpenCode's card says why it is silent whatever the machine does: {said}");
}
