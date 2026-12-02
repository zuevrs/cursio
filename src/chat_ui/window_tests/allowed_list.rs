//! What a Thread was told to allow for the rest of its session, as the page of its agent lists it (`allowed_for_session`) and takes one kind out of it (`forget_allowed`): the kinds in the
//! order of their keys with their words, a kind forgotten is asked about again while the others stay allowed, and once none is left the count of what was answered for the person is back at none.
//! No agent runs: the Thread is told by hand.

use super::menus_and_slash::slash_window;
use super::*;

fn up() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

#[gpui_kit::test]
fn the_kinds_a_thread_allowed_are_listed_by_key_with_their_words_and_one_forgotten_leaves_the_rest_allowed(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = slash_window(cx, vec![up()]);
    view.update(cx, |view, _| {
        view.session_allowed_tools.insert("read".to_string());
        view.session_allowed_tools.insert("execute:cargo test".to_string());
        view.govern.auto = 2;
    });
    let listed = view.read_with(cx, |view, _| view.allowed_for_session());
    assert_eq!(listed, [("execute:cargo test".to_string(), "`cargo test`".to_string()), ("read".to_string(), "reads".to_string())]);

    view.update(cx, |view, cx| view.forget_allowed("read", cx));
    let (left, auto) = view.read_with(cx, |view, _| (view.allowed_for_session(), view.govern.auto));
    assert_eq!(left, [("execute:cargo test".to_string(), "`cargo test`".to_string())], "only the kind that was forgotten is asked about again");
    assert_eq!(auto, 2, "the count of what was answered stays while a kind is still allowed");

    // A kind that was not allowed is nothing to forget.
    view.update(cx, |view, cx| view.forget_allowed("fetch", cx));
    assert_eq!(view.read_with(cx, |view, _| view.allowed_for_session().len()), 1);

    view.update(cx, |view, cx| view.forget_allowed("execute:cargo test", cx));
    let (left, auto) = view.read_with(cx, |view, _| (view.allowed_for_session(), view.govern.auto));
    assert!(left.is_empty() && auto == 0, "{left:?} {auto}");
}
