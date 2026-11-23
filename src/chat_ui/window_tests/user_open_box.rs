//! The words of a message of his that is open, as a box (b3259; Cursor's expanded message): where they are more than `user_box::OPEN_MOST` tall they scroll their own lines, the wheel over
//! them is theirs first and the Thread's where they are at an end, the lines that go on past the top or the bottom of the box fade into the card (`msg-open-fade-N-above` and
//! `-below`), a box that holds all its lines has nothing to scroll and no edge, and the foot of the card (`Show less`, the corner) stands under the box in every look. A message that is
//! shut again is opened at its first line. What the box and its edges are in points is not pinned here: the numbers are the constants of `user_box`. No agent runs: the Thread is told
//! by hand.

use super::composer_and_bar::a_message_of_lines;
use super::edit_and_revert::click_named;
use super::message_time::{Boxes, at, boxes, middle, size_to};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::user_box;
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase};

/// A message of `lines` lines first, and sixteen short turns after it, so that the Thread is taller than its pane and the message stands at its top.
fn thread_of_a_long_message(lines: usize) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: a_message_of_lines(lines), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The window of that Thread with its first message open and at the top of the pane, and the boxes as they are drawn.
fn opened(cx: &mut TestAppContext, lines: usize) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Boxes) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, thread_of_a_long_message(lines));
    size_to(cx, handle, 860.0, 640.0);
    cx.update(|cx| view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx)));
    let row = cx.read(|cx| view.read(cx).list_row_of(0)).expect("the message has a row");
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx))));
    let found = boxes(cx, handle);
    (guard, handle, view, found)
}

/// A packet of the wheel over a point of the window, in pixels (`dy` is negative towards the end of a Thread).
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), dy: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .unwrap();
}

/// How far the lines of the box of the first message are taken along (0 at the first line, down to minus its most).
fn box_offset(cx: &mut TestAppContext, view: &Entity<ChatView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).nested.handle(0).offset().y))
}

/// How far the lines of that box can be taken along.
fn box_most(cx: &mut TestAppContext, view: &Entity<ChatView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).nested.handle(0).max_offset().y))
}

/// A window of the look of a card that is whole, so that the pane has a colour of its own (no plain look has: its card is a part of itself).
fn solid_card(theme: Theme) -> Theme {
    Theme { card: gpui_kit::Hsla { a: 1.0, ..theme.card }, ..theme }
}

#[gpui_kit::test]
fn an_open_message_of_more_lines_than_its_box_holds_scrolls_its_own_lines_before_the_thread_does_and_gives_the_wheel_on_at_either_end(cx: &mut TestAppContext) {
    let (_guard, handle, view, found) = opened(cx, 40);
    let (above, below) = (user_box::open_fade_name(0, false), user_box::open_fade_name(0, true));
    let (card, scroller) = (at(&found, "msg-box-0"), at(&found, "msg-open-0"));
    assert!((scroller.3 - user_box::OPEN_MOST).abs() <= 0.5, "forty lines fill the room that the box has: {scroller:?} in {card:?}");
    assert!(box_most(cx, &view) > 100.0, "the box holds more lines than it shows: {}", box_most(cx, &view));
    assert_eq!(box_offset(cx, &view), 0.0, "it begins at its first line");
    assert!(found.contains_key(&below) && !found.contains_key(&above), "at its first line the lines go on below and not above: {:?}", found.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());

    // The Thread can move this way (it is not at its end) and the wheel is the box's all the same: the lines of a message in the middle of a Thread are read where they stand.
    wheel(cx, handle, middle(scroller), -40.0);
    assert_eq!(box_offset(cx, &view), -40.0, "a wheel that goes down moves the lines of the box");
    let moved = boxes(cx, handle);
    assert!((at(&moved, "msg-box-0").1 - card.1).abs() < 0.5, "the Thread stays where it was: {:?} was {card:?}", at(&moved, "msg-box-0"));
    assert!(moved.contains_key(&above) && moved.contains_key(&below), "in the middle of the box the lines go on both ways: {:?}", moved.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());

    // To the last line of the box, and no further: there the lines go on above and not below.
    wheel(cx, handle, middle(at(&moved, "msg-open-0")), -4000.0);
    let most = box_most(cx, &view);
    assert_eq!(box_offset(cx, &view), -most, "the box stops at its last line");
    let at_the_end = boxes(cx, handle);
    assert!(at_the_end.contains_key(&above) && !at_the_end.contains_key(&below), "at its last line the lines go on above and not below: {:?}", at_the_end.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());

    // A wheel that goes on is the Thread's: the box has no use for it.
    let held = at(&at_the_end, "msg-box-0").1;
    wheel(cx, handle, middle(at(&at_the_end, "msg-open-0")), -60.0);
    assert_eq!(box_offset(cx, &view), -most, "the box stays at its last line");
    let after = boxes(cx, handle);
    let went = at(&after, "msg-box-0").1 - held;
    assert!((went + 60.0).abs() < 1.0, "the Thread took what the box left, towards its end: moved {went}");

    // Back up the box, which has lines above it, and the Thread stays.
    let held = at(&after, "msg-box-0").1;
    wheel(cx, handle, middle(at(&after, "msg-open-0")), 4000.0);
    assert_eq!(box_offset(cx, &view), 0.0, "the box goes back to its first line");
    let up = boxes(cx, handle);
    assert!((at(&up, "msg-box-0").1 - held).abs() < 0.5, "the Thread stays where it was: {:?} was {held}", at(&up, "msg-box-0"));
    assert!(up.contains_key(&below) && !up.contains_key(&above), "the edges are those of its first line again");

    // At its first line a wheel that goes up is the Thread's again.
    wheel(cx, handle, middle(at(&up, "msg-open-0")), 30.0);
    let back = boxes(cx, handle);
    let went = at(&back, "msg-box-0").1 - held;
    assert!((went - 30.0).abs() < 1.0, "the Thread took the wheel that goes back up: moved {went}");
    assert_eq!(box_offset(cx, &view), 0.0, "and the box stays at its first line");
}

#[gpui_kit::test]
fn an_open_message_that_fits_its_box_has_nothing_to_scroll_and_no_soft_edge_and_leaves_the_wheel_to_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, view, found) = opened(cx, 6);
    let (card, scroller) = (at(&found, "msg-box-0"), at(&found, "msg-open-0"));
    assert!(scroller.3 < user_box::OPEN_MOST - 1.0, "six lines do not fill the room that the box has: {scroller:?}");
    assert!(box_most(cx, &view) < 0.5, "there is no line past the box: {}", box_most(cx, &view));
    assert!(!found.contains_key(&user_box::open_fade_name(0, false)) && !found.contains_key(&user_box::open_fade_name(0, true)), "so there is no edge: {:?}", found.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());
    wheel(cx, handle, middle(scroller), -40.0);
    assert_eq!(box_offset(cx, &view), 0.0, "a box with nothing to scroll takes no wheel");
    let moved = boxes(cx, handle);
    let went = at(&moved, "msg-box-0").1 - card.1;
    assert!((went + 40.0).abs() < 1.0, "the Thread took it: moved {went}");
}

#[gpui_kit::test]
fn a_message_that_is_shut_again_has_no_box_and_no_edge_and_is_opened_at_its_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, view, found) = opened(cx, 40);
    let (above, below) = (user_box::open_fade_name(0, false), user_box::open_fade_name(0, true));
    wheel(cx, handle, middle(at(&found, "msg-open-0")), -90.0);
    assert_eq!(box_offset(cx, &view), -90.0, "the lines were taken along");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "msg-fold-0")).unwrap();
    assert!(!cx.update(|cx| view.read(cx).is_open(&user_box::key(0), false)), "Show less shuts the message");
    let shut = boxes(cx, handle);
    assert!(!shut.contains_key("msg-open-0") && !shut.contains_key(&above) && !shut.contains_key(&below), "a message that is cut has no box that scrolls and no edge: {:?}", shut.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());
    assert_eq!(box_offset(cx, &view), 0.0, "the lines are taken back to the first while it is shut");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "msg-fold-0")).unwrap();
    let again = boxes(cx, handle);
    assert!(again.contains_key("msg-open-0") && again.contains_key(&below) && !again.contains_key(&above), "opened again it is a box at its first line: {:?}", again.keys().filter(|name| name.starts_with("msg-open")).collect::<Vec<_>>());
    assert_eq!(box_offset(cx, &view), 0.0, "and it begins at its first line");
}

/// How far the top of a button of the foot may reach into the bottom of the box: the foot is as high as a button (`STRIP`) and the card keeps `user_box::FOOT_ROOM` under its words, as a cut message
/// does, so a button begins a few points above the end of the box, where the last line has its own empty leading; a point more is the slack of the layout.
fn reach() -> f32 {
    STRIP - user_box::FOOT_ROOM + 1.0
}

#[gpui_kit::test]
fn show_less_and_the_corner_stand_in_the_foot_under_the_box_of_an_open_message_in_a_plain_look_and_in_one_with_a_colour_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view, _found) = opened(cx, 40);
    for solid in [false, true] {
        if solid {
            let theme = solid_card(Theme::new(Appearance::Dark));
            assert_eq!(user_box::cut_of(&theme), user_box::Cut::Fade, "this look fades a cut message");
            cx.update(|cx| view.update(cx, |view, cx| view.set_theme(theme, cx)));
        }
        let found = boxes(cx, handle);
        let (card, scroller, fold) = (at(&found, "msg-box-0"), at(&found, "msg-open-0"), at(&found, "msg-fold-0"));
        assert!(fold.1 >= scroller.1 + scroller.3 - reach() && fold.1 + fold.3 <= card.1 + card.3 + 1.0, "solid {solid}: Show less is under the box, in the card: {fold:?} under {scroller:?} in {card:?}");
        for name in ["msg-copy-0", "msg-revert-0"] {
            let one = at(&found, name);
            assert!(one.1 >= scroller.1 + scroller.3 - reach() && one.1 + one.3 <= card.1 + card.3 + 1.0, "solid {solid}: {name} is under the box too, not over the lines that scroll: {one:?} under {scroller:?}");
        }
    }
}
