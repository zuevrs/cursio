//! The cards that stand between a Thread's last row and its field (`foot_card.rs`) keep the field still: a card that comes takes its room from the list over it and nothing from the
//! field, and the list gives back exactly what the card took when it goes. Where the field stands in the middle of the pane (an empty Thread) the card takes nothing from anyone, for it
//! hangs over the field's top edge. No agent runs: the Thread is told by hand and the time is the window's motion clock.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::slash_window;
use super::message_time::{Boxes, at, boxes, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use crate::dictation::{Bar, Stage};
use std::rc::Rc;

const MINUTE: u64 = 60_000;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// A Thread of Claude Code whose context holds 120k of 200k tokens and in which one turn was lived, in a window 860 wide: after five quiet minutes the cache has expired and the offer to compact
/// stands over the field.
fn quiet_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Claude Code"), Event::Usage { used: 120_000, size: 200_000, cost: None }]);
    size_to(cx, handle, 860.0, 760.0);
    cx.update(|cx| view.update(cx, |view, _| view.set_compact_source(Rc::new(|_: &gpui_kit::App| true))));
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5 && (a.2 - b.2).abs() < 0.5 && (a.3 - b.3).abs() < 0.5
}

fn names(found: &Boxes) -> Vec<&String> {
    found.keys().filter(|name| name.starts_with("chat-compact") || name.starts_with("chat-cache")).collect()
}

#[gpui_kit::test]
fn a_card_that_comes_takes_its_room_from_the_list_and_none_from_the_field_and_the_list_gets_it_back_when_it_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = quiet_thread(cx);
    let rest = boxes(cx, handle);
    let (field, list) = (at(&rest, "chat-field"), at(&rest, "chat-transcript"));
    assert!(!rest.contains_key("chat-compact-offer"), "the cache is warm and nothing stands over the field: {:?}", names(&rest));
    pass(cx, handle, &view, 6 * MINUTE);
    let up = boxes(cx, handle);
    assert!(up.contains_key("chat-compact-offer"), "six quiet minutes on the card stands: {:?}", names(&up));
    let (strip, field_up, list_up) = (at(&up, "chat-compact-offer-strip"), at(&up, "chat-field"), at(&up, "chat-transcript"));
    assert!(same(field, field_up), "the field did not move for the card: {field:?} then {field_up:?}");
    assert!((list_up.1 - list.1).abs() < 0.5 && (list_up.2 - list.2).abs() < 0.5, "the list keeps its top and its width: {list:?} then {list_up:?}");
    assert!((list.3 - list_up.3 - strip.3).abs() < 1.0, "the list gave up the card's room and its gap and no more: {list:?} then {list_up:?} for a strip {strip:?}");
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, "chat-compact-offer-not-now")).unwrap();
    pass(cx, handle, &view, 1_000);
    let gone = boxes(cx, handle);
    assert!(!gone.contains_key("chat-compact-offer"), "put away: {:?}", names(&gone));
    assert!(same(field, at(&gone, "chat-field")), "the field did not move for the card going");
    assert!(!gone.contains_key("chat-compact-offer-strip"), "and nothing of the card's room stays: {:?}", names(&gone));
}

#[gpui_kit::test]
fn the_card_over_an_empty_threads_field_hangs_over_its_edge_and_the_field_stays_in_the_middle(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let rest = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    let field = at(&rest, "chat-field");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_dictation(Some(Bar { stage: Stage::Listening, words: "fix the login".into(), levels: vec![0.4; 5] }), cx))).unwrap();
    let heard = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(heard.contains_key("chat-dictation"), "the card stands while the person talks: {:?}", heard.keys().filter(|name| name.starts_with("chat-dictation")).collect::<Vec<_>>());
    assert!(same(field, at(&heard, "chat-field")), "the field stays where it stood: {field:?} then {:?}", at(&heard, "chat-field"));
    let card = at(&heard, "chat-dictation");
    assert!(card.1 + card.3 <= field.1 + 0.5, "over the field and not on it: {card:?} {field:?}");
}

/// A turn of the wheel, `by` points: positive takes the reader up in the conversation. Three frames after it, as a window draws them.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, by: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(430.0), px(300.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_comes_does_not_move_the_rows_of_a_reader_who_is_away_from_the_end(cx: &mut TestAppContext) {
    use super::follow_and_line as line;
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = line::thread_at_work(12);
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    super::effort_card_frames::bring_to_front(cx, handle);
    line::drawn(cx, handle, &view);
    line::pass(300);
    line::drawn(cx, handle, &view);
    line::pass(500);
    line::drawn(cx, handle, &view);
    wheel(cx, handle, &view, 200.0);
    let rest = line::drawn(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the reader went up by two hundred points");
    let (name, was) = rest.iter().find(|(name, _)| name.starts_with("msg-box-")).map(|(name, place)| (name.clone(), place.1)).expect("a message is in sight");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_dictation(Some(Bar { stage: Stage::Listening, words: "fix the login".into(), levels: vec![0.4; 5] }), cx))).unwrap();
    let heard = line::drawn(cx, handle, &view);
    assert!(heard.contains_key("chat-dictation"), "the card stands while the person talks: {:?}", heard.keys().filter(|name| name.starts_with("chat-dictation")).collect::<Vec<_>>());
    let now = heard.get(&name).map(|place| place.1).expect("the same message is still in sight");
    assert!((now - was).abs() <= 1.0, "a reader away from the end keeps the rows where they stood when a card comes: {was:.1} then {now:.1}");
}
