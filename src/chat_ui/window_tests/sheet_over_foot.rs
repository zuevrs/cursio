//! A sheet that covers the Thread is painted over every card of the foot, and what is under it takes no press. The cards between a Thread's last row and its field (`foot_card`) are laid after the
//! tree, and a sheet that was only a child of the Thread's tree was painted before them: the notice of the cache lay over the table that `Expand` opens, and a way of a card took the press that was
//! meant for the sheet (`foot_card::sheet_over_cards`). The tests read the ORDER that the window paints in (`probe::painted_over`) and where a real press lands, never a point of a picture. No agent
//! runs: the Thread is told by hand, a turn in two parts as an agent's own words come, and the time is the window's motion clock.

use super::message_time::{boxes, middle, pass, said, size_to, tell, user};
use super::small_hands::press;
use super::*;
use crate::chat::{Event, How};
use crate::probe;
use gpui_kit::MouseButton;
use std::rc::Rc;

const MINUTE: u64 = 60_000;

/// What the agent answers: a table, which has `Expand` under it.
const TABLE: &str = "A table:\n\n| name | size |\n| --- | ---: |\n| one | 1 |\n| two | 22 |\n\nAnd words after it.";

/// A Claude Thread 860 wide whose agent said its context holds `used` tokens of 200k and answered with a table in a turn that was lived here, and that has been quiet for six minutes, which is longer
/// than a cache is kept: where the context is large it has the line that says so, and where the window offers to compact (`offer`) it has the card of that offer in its place.
fn a_quiet_thread(cx: &mut TestAppContext, used: u64, offer: bool) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello, Event::Usage { used, size: 200_000, cost: None }]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update(|cx| view.update(cx, |view, _| view.set_compact_source(Rc::new(move |_: &gpui_kit::App| offer))));
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("what is on the disk"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said(TABLE), Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    pass(cx, handle, &view, 1_000);
    pass(cx, handle, &view, 6 * MINUTE);
    (guard, handle, view)
}

/// Whether `name` was painted over `other` in the frame that is drawn now. Both must be painted in it.
fn over(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, other: &str) -> bool {
    probe::start_counting_places();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(probe::drawn_of(other).is_some(), "{other} is painted in the frame");
    probe::painted_over(name, other).unwrap_or_else(|| panic!("{name} and {other} are both painted in the frame"))
}

/// A press on the `Expand` under the table of the answer: the sheet that holds the table comes.
fn expand_the_table(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let found = boxes(cx, handle);
    let expand: Vec<&String> = found.keys().filter(|name| name.starts_with("chat-table-expand-")).collect();
    assert_eq!(expand.len(), 1, "one Expand for the one table: {expand:?}");
    let (x, y) = middle(found[expand[0]]);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    assert!(boxes(cx, handle).contains_key("chat-table-big"), "the sheet of the table is up");
}

#[gpui_kit::test]
fn the_sheet_that_expand_opens_is_painted_over_the_notice_of_the_cache(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = a_quiet_thread(cx, 84_000, false);
    assert!(boxes(cx, handle).contains_key("chat-cache-notice"), "six minutes on, the notice of the cache is up");
    expand_the_table(cx, handle);
    assert!(over(cx, handle, "chat-table-big", "chat-cache-notice-strip"), "the notice is under the sheet, and not over the table that the person pressed Expand to read");
}

#[gpui_kit::test]
fn the_question_about_a_link_is_painted_over_the_notice_of_the_cache(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = a_quiet_thread(cx, 84_000, false);
    assert!(boxes(cx, handle).contains_key("chat-cache-notice"), "six minutes on, the notice of the cache is up");
    // What a press on a link of another computer does (`press_link`): the question comes before the address is opened.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.press_link("https://example.com/docs", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(boxes(cx, handle).contains_key("chat-link-ask"), "the question about the link is up");
    assert!(over(cx, handle, "chat-link-ask", "chat-cache-notice-strip"), "the notice is under the question");
}

#[gpui_kit::test]
fn a_press_on_a_way_of_a_card_of_the_foot_lands_on_the_sheet_that_covers_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = a_quiet_thread(cx, 120_000, true);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-compact-offer-compact"), "six minutes on, the card that offers to compact has its `Compact`: {:?}", found.keys().filter(|name| name.starts_with("chat-compact")).collect::<Vec<_>>());
    expand_the_table(cx, handle);
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-compact-offer-compact")).expect("the window is open");
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "the press was on the sheet: the card under it was not asked to compact");
}
