//! The card over the shut row of a search, a fetch or a search of the web (b3270): what the call found, as a short list, after the pointer has rested on the row; gone when the pointer leaves;
//! none for a row that is open, for a call that failed and for a call of another kind. What the list holds and how it is cut is in the tests of `results_card`. No agent runs: the Thread is told by hand.

use super::*;
use crate::chat::Detail;
use crate::chat_ui::results_card::MOST_ROWS;
use std::time::Duration;

/// A turn in which one call of `kind` began and ended with `lines` printed (`ok` false is a call that failed), the turn still at work.
fn said(kind: &str, title: &str, lines: &[String], ok: bool) -> Vec<Event> {
    vec![
        Event::User { text: "find it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "s1".into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "s1".into(), title: title.into(), ok, details: lines.iter().map(|line| Detail::Output(line.clone())).collect(), stopped: false },
    ]
}

fn places(count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("src/part{n}.rs:{}:fn part{n}()", n * 3)).collect()
}

fn open(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = with_test_calls(Calls::Every, || chat_window(cx, true, told));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    (guard, handle, view)
}

fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer goes to the middle of the header of the row `ix` and stays there.
fn point_at_row(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) {
    let at = cx.update_window(handle, |_, window, cx| frames_of(window, cx)[&format!("chat-tool-{ix}")]).unwrap();
    move_to(cx, handle, at.0 + at.2 / 2.0, at.1 + at.3 / 2.0);
}

/// The clock goes on by `by` with the pointer where it is, and the names of what is drawn of the card are read.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration) -> Vec<String> {
    cx.executor().advance_clock(by);
    crate::widgets::advance_clock(by);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| frames_of(window, cx).into_keys().filter(|name| name.starts_with("results-card")).collect()).unwrap()
}

fn rows_of(names: &[String]) -> usize {
    names.iter().filter(|name| name.starts_with("results-card-row-")).count()
}

#[gpui_kit::test]
fn resting_on_a_shut_search_lists_the_places_it_found_and_counts_the_rest(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, said("search", "Grep part", &places(MOST_ROWS + 3), true));
    point_at_row(cx, handle, 1);
    let early = after(cx, handle, Duration::from_millis(100));
    assert!(early.is_empty(), "a moment is not a rest: {early:?}");
    let names = after(cx, handle, Duration::from_millis(600));
    assert!(names.iter().any(|name| name == "results-card"), "the card is open: {names:?}");
    assert_eq!(rows_of(&names), MOST_ROWS, "the places are listed up to the most the card holds: {names:?}");
    assert!(names.iter().any(|name| name == "results-card-more"), "the places left out are counted in a last line: {names:?}");
    // It goes with the pointer.
    move_to(cx, handle, 1.0, 1.0);
    let gone = after(cx, handle, Duration::from_millis(50));
    assert!(gone.is_empty(), "the pointer left the row: {gone:?}");
}

#[gpui_kit::test]
fn a_search_that_found_few_places_lists_them_all_and_counts_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, said("search", "Grep part", &places(3), true));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(700));
    assert_eq!(rows_of(&names), 3, "{names:?}");
    assert!(!names.iter().any(|name| name == "results-card-more"), "none is left out: {names:?}");
}

#[gpui_kit::test]
fn a_search_that_found_nothing_says_so_in_the_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, said("search", "Grep nothing", &["No matches found".to_string()], true));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(700));
    assert!(names.iter().any(|name| name == "results-card-said-0"), "the call's own words: {names:?}");
    assert_eq!(rows_of(&names), 0, "{names:?}");
    drop(_guard);
    let (_guard, handle, _view) = open(cx, said("search", "Grep nothing", &[], true));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(700));
    assert!(names.iter().any(|name| name == "results-card-nothing"), "a call that said nothing: {names:?}");
}

#[gpui_kit::test]
fn a_fetch_and_a_search_of_the_web_have_a_card_of_their_links(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let page = ["# Serde".to_string(), "HTTP/1.1 200 OK".to_string()];
    let (_guard, handle, _view) = open(cx, said("fetch", "https://docs.rs/serde/latest/serde/", &page, true));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(700));
    assert_eq!(rows_of(&names), 1, "a fetch is one place: {names:?}");
    drop(_guard);
    let links = ["- [GPUI](https://www.gpui.rs/)".to_string(), "- [Zed](https://zed.dev/blog)".to_string()];
    let (_guard, handle, _view) = open(cx, said("web_search", "gpui layout", &links, true));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(700));
    assert_eq!(rows_of(&names), 2, "a search of the web lists its links: {names:?}");
}

#[gpui_kit::test]
fn a_row_of_a_call_that_failed_or_of_another_kind_has_no_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (kind, title, ok) in [("search", "Grep part", false), ("read", "Read src/part1.rs", true), ("execute", "ls src", true)] {
        let (_guard, handle, _view) = open(cx, said(kind, title, &places(3), ok));
        point_at_row(cx, handle, 1);
        let names = after(cx, handle, Duration::from_millis(900));
        assert!(names.is_empty(), "{kind} (ok {ok}) has no card of results: {names:?}");
    }
}

#[gpui_kit::test]
fn a_row_that_is_open_shows_its_places_itself_and_has_no_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, said("search", "Grep part", &places(4), true));
    point_at_row(cx, handle, 1);
    assert!(!after(cx, handle, Duration::from_millis(700)).is_empty(), "shut: the card is there");
    // A press on the row opens it; with the pointer on it again after a stay away there is no card over places that are drawn already.
    let at = cx.update_window(handle, |_, window, cx| frames_of(window, cx)["chat-tool-1"]).unwrap();
    super::small_hands::press(cx, handle, at.0 + at.2 / 2.0, at.1 + at.3 / 2.0, gpui_kit::MouseButton::Left, 1);
    move_to(cx, handle, 1.0, 1.0);
    after(cx, handle, Duration::from_millis(100));
    point_at_row(cx, handle, 1);
    let names = after(cx, handle, Duration::from_millis(900));
    assert!(names.is_empty(), "the row is open, its places are in it: {names:?}");
}
