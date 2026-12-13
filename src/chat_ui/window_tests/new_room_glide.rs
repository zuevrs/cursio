//! The glide of the field (`newroom::slide`) in a window: where the field stands changes with the first message and with a list of offers or
//! a menu that would reach over the head, and the card goes from where it was drawn to where it is laid out over `slide::TEMPO` instead of
//! being there in one frame. The clock of the motion is pinned and stepped by hand, so that a frame is drawn at the start of a move, in the
//! middle of it and at its end; where the card is drawn is read from the box that it is known by (`chat-field`).

use super::edit_and_revert::click_named;
use super::menus_and_slash::{slash_window, write_and_send};
use super::*;
use crate::chat_ui::newroom::slide::TEMPO;
use crate::chat_ui::newroom::{menu_list_for, MENU_OVER_CHIP};
use crate::widgets;
use std::time::Duration;

/// How near the drawn card is to the place that the curve says: the library puts what moves on a whole point, and the layout is not measured
/// to the last bit.
const NEAR: f32 = 1.5;

fn hello(cwd: &str) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }
}

/// A window over the empty Thread of an agent that is up in `cwd` (and has said `said` after that).
fn room_window(cx: &mut TestAppContext, cwd: &str, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![hello(cwd)];
    events.extend(said);
    slash_window(cx, events)
}

/// `count` commands that the agent says it has, so that a `/` lists as many rows.
fn commands(count: usize) -> Event {
    Event::Commands { items: (1..=count).map(|n| chat::Command { name: format!("tool{n}"), about: "does a thing".into(), hint: None }).collect() }
}

/// The first message of a Thread, as the window hears it.
fn first_message() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// A quiet note that a plain start of omp puts into the log by itself once it is up.
fn by_itself() -> Event {
    Event::Note { text: "omp ended before it answered. This Thread starts it again with omp acp.".into(), bad: false }
}

/// `n` frames of the window, the view asked to draw each of them.
fn frames(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, n: usize) {
    for _ in 0..n {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
}

/// The window at `width` by `height`, drawn until it settles (no time goes by on the clock of the motion).
fn sized(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, height: f32) {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    frames(view, window, cx, 4);
}

/// Where a named box was drawn in the last frame: x, y, width, height.
fn box_of(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn drawn(name: &str) -> bool {
    crate::probe::drawn_of(name).is_some()
}

/// What a frame drew of the field and of what stands on it.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// The top and the bottom of the card of the field.
    field: (f32, f32),
    /// The top and the bottom of the list of offers over it, where one is open.
    list: Option<(f32, f32)>,
    /// Whether the block of the room (the row and the card) is drawn: the field is laid out in the middle.
    room: bool,
    /// The list of messages: its top and its height.
    transcript: (f32, f32),
    /// How many times the field was placed (and so drawn) in the frame: one, in every frame.
    placed: u64,
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5
}

/// One frame of the window, `ms` of the clock of the motion after the last, and what it drew.
fn frame(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, ms: u64) -> Seen {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    let before = view.read(cx).placing.slide.borrow().placed();
    frames(view, window, cx, 1);
    let placed = view.read(cx).placing.slide.borrow().placed() - before;
    let (field, transcript) = (box_of("chat-field"), box_of("chat-transcript"));
    Seen {
        field: (field.1, field.1 + field.3),
        list: drawn("chat-offers").then(|| box_of("chat-offers")).map(|list| (list.1, list.1 + list.3)),
        room: drawn("chat-state-room"),
        transcript: (transcript.1, transcript.3),
        placed,
    }
}

/// The frames of a move that begins with the frame that is drawn first, at these times (ms since that frame, which is `0`).
fn timeline(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, times: &[u64]) -> Vec<(u64, Seen)> {
    let mut at = 0;
    times
        .iter()
        .map(|&time| {
            let seen = frame(view, window, cx, time - at);
            at = time;
            (time, seen)
        })
        .collect()
}

/// The times that a move is looked at: its first frame, the next few, the middle, the last of its time, its end and past it.
const TIMES: [u64; 10] = [0, 8, 24, 40, 70, 100, 150, 199, 200, 400];

/// Where the card is on a move of `from` points that is `ms` old, laid out at `place`.
fn expected(place: f32, from: f32, ms: u64) -> f32 {
    place + from * (1.0 - TEMPO.curve.at(ms as f32 / TEMPO.time.as_millis() as f32))
}

fn moving(view: &Entity<ChatView>, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| view.read(cx).placing.slide.borrow().moving())
}

fn placed(view: &Entity<ChatView>, cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| view.read(cx).placing.slide.borrow().placed())
}

/// How tall the list of offers that is open is, as the rule for the field is given it.
fn list_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| view.read(cx).open_list_height().expect("a list is open"))
}

/// The window of a Thread that began with the first message, at `width` by `height`: where its card is at the foot, and its list of messages.
fn at_the_foot(cx: &mut TestAppContext, width: f32, height: f32) -> Seen {
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", first_message());
    cx.update_window(handle, |_, window, cx| {
        sized(&view, window, cx, width, height);
        widgets::advance_clock(Duration::from_millis(600));
        frame(&view, window, cx, 0)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_first_message_glides_the_field_down_from_where_it_stood_while_the_list_is_laid_out_as_it_will_be(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for (width, height) in [(900.0f32, 600.0f32), (1320.0, 836.0)] {
        let foot = at_the_foot(cx, width, height);
        let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
        let middle = cx
            .update_window(handle, |_, window, cx| {
                sized(&view, window, cx, width, height);
                frame(&view, window, cx, 0)
            })
            .unwrap();
        assert!(middle.room && middle.field.0 > height / 3.0 && middle.field.1 < height * 2.0 / 3.0, "{width}x{height}: the field stands in the middle: {middle:?}");
        let from = middle.field.0 - foot.field.0;
        assert!(from < -100.0, "{width}x{height}: the foot is well under the middle: {middle:?} {foot:?}");
        let moved = cx
            .update_window(handle, |_, window, cx| {
                terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
                view.update(cx, |view, cx| view.sync(cx));
                timeline(&view, window, cx, &TIMES)
            })
            .unwrap();
        // The frame of the message: the layout is the foot's (no row), and the card is drawn where it stood.
        let first = moved[0].1;
        assert!(!first.room && !drawn("chat-new-folder"), "{width}x{height}: the room is not laid out: {first:?}");
        assert!((first.field.0 - middle.field.0).abs() <= NEAR, "{width}x{height}: drawn where it stood: {first:?} and {middle:?}");
        for (ms, seen) in &moved {
            let place = expected(foot.field.0, from, *ms);
            assert!((seen.field.0 - place).abs() <= NEAR, "{width}x{height}: at {ms} ms the card is at {} and the curve says {place}: {seen:?}", seen.field.0);
            assert!(((seen.field.1 - seen.field.0) - (foot.field.1 - foot.field.0)).abs() <= 0.5, "{width}x{height}: it is the same card all the way: {seen:?}");
            // The list is not shifted for the move: it has its box of the foot from the first frame to the last, and nothing jumps up.
            assert!(near(seen.transcript, foot.transcript), "{width}x{height}: at {ms} ms the list of messages is where it will stay: {seen:?} {foot:?}");
            assert!(seen.field.0 >= middle.field.0 - NEAR && seen.field.0 <= foot.field.0 + NEAR, "{width}x{height}: no overshoot, at {ms} ms: {seen:?}");
            // The glide is not a second drawing of the field: it is placed once in a frame, and the one place is where it is drawn.
            assert_eq!(seen.placed, 1, "{width}x{height}: at {ms} ms the field is placed once in the frame: {seen:?}");
        }
        let tops: Vec<f32> = moved.iter().map(|(_, seen)| seen.field.0).collect();
        assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "{width}x{height}: it only goes down: {tops:?}");
        let half = moved.iter().find(|(ms, _)| *ms == 40).unwrap().1;
        assert!(half.field.0 > middle.field.0 + 20.0 && half.field.0 < foot.field.0 - 1.0, "{width}x{height}: in the middle of the move it is between: {half:?}");
        // At the end it is where the Thread that began with the message has it, and nothing asks for another frame.
        let end = moved.last().unwrap().1;
        assert!(near(end.field, foot.field), "{width}x{height}: in its place when the time is gone: {end:?} {foot:?}");
        assert!(!moving(&view, cx), "{width}x{height}: no move is left");
    }
}

#[gpui_kit::test]
fn a_message_that_is_sent_is_told_at_once_and_is_not_held_for_the_glide_that_it_begins(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 900.0, 600.0)).unwrap();
    forget_told();
    // The words are written in the field of the room and sent: the agent is told in that same update, whatever the field is about to do.
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "fix the build", window, cx);
        assert_eq!(view.read(cx).draft(cx), "", "the field took the words");
        assert!(said_so().iter().any(|input| matches!(input, chat::Input::Say { text, .. } if text == "fix the build")), "the agent was told at once: {:?}", said_so());
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        let moved = timeline(&view, window, cx, &[0, 30, 60]);
        assert!(moved[2].1.field.0 > moved[0].1.field.0 + 5.0, "the field is on its way down: {moved:?}");
        // Another message in the middle of the move: the field takes it, the agent is told at once, and the move goes on.
        write_and_send(&view, "and the tests", window, cx);
        assert!(said_so().iter().any(|input| matches!(input, chat::Input::Say { text, .. } if text == "and the tests")), "told in the middle of the move: {:?}", said_so());
        assert!(view.read(cx).placing.slide.borrow().moving(), "and the move was not cut short by it");
        let later = timeline(&view, window, cx, &[0, 400]);
        assert!(later[1].1.field.0 > later[0].1.field.0, "it goes on down to the foot: {later:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_of_offers_that_brings_the_field_down_glides_with_it_and_is_never_over_the_head(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Eight commands: the list of them stands 8 points over the card and is `list_of` tall, and the card in the middle of a pane of 520 is
    // nearer the top than that.
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![commands(8)]);
    let middle = cx
        .update_window(handle, |_, window, cx| {
            sized(&view, window, cx, 900.0, 520.0);
            frame(&view, window, cx, 0)
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    let tall = list_of(&view, cx);
    assert!(middle.room && middle.list.is_none() && middle.field.0 < tall + S2, "the card is where a list would reach over the head: {middle:?} and a list of {tall}");
    let down = cx.update_window(handle, |_, window, cx| timeline(&view, window, cx, &TIMES)).unwrap();
    let (first, foot) = (down[0].1, down.last().unwrap().1);
    assert!(!foot.room && 520.0 - foot.field.1 < 40.0, "it ends at the foot, where it is in every Thread: {foot:?}");
    // The list is under the head from the first frame to the last, and stands on the card (8 points over it) wherever the card is; the card
    // is held where the list allows, so it begins at the highest place that the list can stand in.
    for (ms, seen) in &down {
        let list = seen.list.unwrap_or_else(|| panic!("the list is drawn at {ms} ms: {seen:?}"));
        assert!(list.0 >= -0.5, "at {ms} ms the list does not reach over the head: {seen:?}");
        assert!((seen.field.0 - list.1 - S2).abs() <= NEAR, "at {ms} ms the list stands on the card, which it moves with: {seen:?}");
        assert!(near(seen.transcript, foot.transcript), "the list of messages is not shifted at {ms} ms: {seen:?}");
        assert!(seen.field.0 <= foot.field.0 + NEAR, "no overshoot at {ms} ms: {seen:?}");
    }
    assert!((first.field.0 - (tall + S2)).abs() <= NEAR, "it begins where the list is just under the head, which is lower than where it stood: {first:?} and a list of {tall}");
    assert!(first.field.0 > middle.field.0 && first.field.0 < foot.field.0 - 20.0, "and that is between the middle and the foot: {first:?} {middle:?} {foot:?}");
    let tops: Vec<f32> = down.iter().map(|(_, seen)| seen.field.0).collect();
    assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "it only goes down: {tops:?}");
    assert!(tops.iter().any(|top| *top > first.field.0 + 20.0 && *top < foot.field.0 - 5.0), "and a frame of it is in the middle of the way: {tops:?}");
    let list = foot.list.unwrap();
    assert!((list.1 - list.0 - tall).abs() <= 1.5, "the list that is drawn is the list that the rule is given: {list:?} and {tall}");
    // The list is shut: the field goes back to the middle from where it is, and comes to rest where it stood before the list.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.offer_close(cx))).unwrap();
    let up = cx.update_window(handle, |_, window, cx| timeline(&view, window, cx, &TIMES)).unwrap();
    assert!(up[0].1.room && up[0].1.list.is_none(), "the room is laid out in the first frame, and the list is gone: {:?}", up[0].1);
    assert!((up[0].1.field.0 - foot.field.0).abs() <= NEAR, "the card is drawn where it was: {:?} {foot:?}", up[0].1);
    let tops: Vec<f32> = up.iter().map(|(_, seen)| seen.field.0).collect();
    assert!(tops.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "it only goes up: {tops:?}");
    assert!(tops.iter().all(|top| *top >= middle.field.0 - 0.01), "and does not pass the middle: {tops:?}");
    assert!(tops.iter().any(|top| *top > middle.field.0 + 5.0 && *top < foot.field.0 - 5.0), "and a frame of it is in the middle of the way: {tops:?}");
    assert!(near(up.last().unwrap().1.field, middle.field), "it is where it stood before the list, to the last bit: {:?} {middle:?}", up.last().unwrap().1);
}

#[gpui_kit::test]
fn a_menu_that_brings_the_field_down_rides_with_its_chip_and_is_held_where_it_is_under_the_head(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Mended again for `build115` t1: a menu is as tall as its plan says (`newroom::menus`) and the field comes down only for one that has no
    // room over its chip, so the option has ten values here (a menu of about 355) where `claude_settings` has three (104, which fits at 520). (Mended to the new fact: the rows of a menu are
    // lower now, so eight values come to about 290, which fits over the chip at 520 and the field does not come down for it; and a menu that is no more than `MENU_CLAMP_SLACK` too tall for the
    // room over its chip is held to that room and scrolls, so the field comes down only in a pane whose room is that much short of the menu: 460 points here, as in `new_room_menu`.)
    // Mended for the owner's A1399: the mode is no chip, so the chip that rides with its menu is the sandbox's, an option with ten values.
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Cursor Agent".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, super::new_room_menu::claude_with_options(10)]);
    let middle = cx
        .update_window(handle, |_, window, cx| {
            sized(&view, window, cx, 900.0, 460.0);
            let middle = frame(&view, window, cx, 0);
            click_named(window, cx, "chat-setting-sandbox");
            middle
        })
        .unwrap();
    cx.run_until_parked();
    assert!(middle.room);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).placing.menu, "the menu is open and the Thread knows it");
        // The chip stands in the card, 8 under its top where it is the one row (a pane of 700 is wide enough) and lower where it is stacked (mended to the new fact, the owner's A1395:
        // it stood in the line under the card), and a menu clears the CARD, so what it keeps clear is the card from its top.
        let chip_under = field::model_under_in(view.read(cx).row.shape, field::rest_height(view.read(cx).row.shape));
        // The boxes that are read are those of the frame that was drawn last, so the menu is measured in each frame as it is drawn.
        let (mut at, mut samples) = (0, Vec::new());
        for ms in TIMES {
            let seen = frame(&view, window, cx, ms - at);
            at = ms;
            // The menu is read by its own box: the list of this option has a head with its words over the rows and is held to the height a menu is cut at, so its last row is where the
            // list is scrolled to and not at the menu's foot.
            let (chip, menu) = (box_of("chat-setting-sandbox"), box_of(crate::controls::dropdown::DROPDOWN));
            samples.push((ms, seen, chip.1 - seen.field.0, chip.1 - (menu.1 + menu.3)));
        }
        for (ms, seen, under, over) in &samples {
            assert!((under - chip_under).abs() <= 1.0, "at {ms} ms the chip is on the card: {under} under it: {seen:?}");
            assert!((0.0..=chip_under + MENU_OVER_CHIP + 12.0).contains(over), "at {ms} ms the menu ends {over} over its chip, which it rides with: {seen:?}");
        }
        let tops: Vec<f32> = samples.iter().map(|(_, seen, ..)| seen.field.0).collect();
        assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "the field goes down: {tops:?}");
        // The card is held where the menu is under the head from the first frame: the card is as far under the top as the menu is tall.
        let tall = view.read(cx).open_menu().expect("the menu is open").1;
        let need = menu_list_for(tall, 0.0) + S2;
        assert!(tops[0] >= need - 1.0 && tops[0] > middle.field.0, "the card is {} under the top and the menu needs {need}: {tops:?}", tops[0]);
        let foot = samples.last().unwrap().1;
        assert!(!foot.room && 460.0 - foot.field.1 < 40.0, "and it ends at the foot: {foot:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_second_change_on_the_way_goes_on_from_where_the_field_is_and_does_not_begin_again(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![commands(8)]);
    let middle = cx
        .update_window(handle, |_, window, cx| {
            sized(&view, window, cx, 900.0, 520.0);
            frame(&view, window, cx, 0)
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    // The field goes down; 40 ms into it the list is shut.
    let (on_the_way, turned) = cx
        .update_window(handle, |_, window, cx| {
            let down = timeline(&view, window, cx, &[0, 40]);
            let on_the_way = down[1].1;
            view.update(cx, |view, cx| view.offer_close(cx));
            // The same instant of the clock: the frame that draws the change of stand.
            (on_the_way, frame(&view, window, cx, 0))
        })
        .unwrap();
    assert!(turned.room, "the field is laid out in the middle again: {turned:?}");
    assert!((turned.field.0 - on_the_way.field.0).abs() <= NEAR, "it is drawn where it was in the frame before: {turned:?} and {on_the_way:?}");
    assert!(turned.field.0 > middle.field.0 + 5.0, "and that is not where it began: {turned:?} {middle:?}");
    // It goes up from there to where it stood, and takes the time of a move to do it from where it is.
    let up = cx.update_window(handle, |_, window, cx| timeline(&view, window, cx, &[0, 60, 120, 199, 200, 300])).unwrap();
    let tops: Vec<f32> = up.iter().map(|(_, seen)| seen.field.0).collect();
    assert!(tops.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "it only goes up: {tops:?}");
    assert!(tops.iter().all(|top| *top >= middle.field.0 - 0.01), "and does not pass the middle: {tops:?}");
    assert!(up[2].1.field.0 > middle.field.0 + 0.5, "at 120 ms of the second move it is not there yet: {tops:?}");
    assert!(near(up[4].1.field, middle.field), "and when the time of the second move is gone it is: {tops:?} {middle:?}");
}

#[gpui_kit::test]
fn a_resize_on_the_way_moves_the_place_the_field_goes_to_and_the_move_goes_on(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let foot_600 = at_the_foot(cx, 900.0, 600.0);
    let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
    let middle = cx
        .update_window(handle, |_, window, cx| {
            sized(&view, window, cx, 900.0, 600.0);
            frame(&view, window, cx, 0)
        })
        .unwrap();
    let from = middle.field.0 - foot_600.field.0;
    let (at_60, resized) = cx
        .update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
            view.update(cx, |view, cx| view.sync(cx));
            let at_60 = timeline(&view, window, cx, &[0, 60])[1].1;
            // The window is made 100 points taller in the middle of the move, and the next frame is drawn at the same time.
            window.resize(gpui_kit::size(px(900.0), px(700.0)));
            window.bounds_changed(cx);
            (at_60, frame(&view, window, cx, 0))
        })
        .unwrap();
    // The card goes on to the foot of the taller window.
    let end = cx.update_window(handle, |_, window, cx| timeline(&view, window, cx, &[0, 140, 400])).unwrap();
    let foot = end.last().unwrap().1;
    assert!(foot.field.1 > 700.0 - 40.0 && foot.field.0 > foot_600.field.0 + 50.0, "the card ends at the foot of the taller window: {foot:?}");
    // The way that was left at 60 ms is the way that is left after the resize: the move did not begin again (that would be all of the way)
    // and it was not over (that would be none of it), and the way that is left is the one that the curve gives.
    let left_before = at_60.field.0 - foot_600.field.0;
    let left_after = resized.field.0 - foot.field.0;
    assert!((left_before - from * (1.0 - TEMPO.curve.at(0.3))).abs() <= NEAR, "{left_before} of {from} is left at 60 ms");
    assert!(left_after < -5.0, "the move is not over: {left_after}");
    assert!((left_after - left_before).abs() <= NEAR + 1.0, "the way that is left is the way that was left: {left_before} before and {left_after} after");
    let tops: Vec<f32> = end.iter().map(|(_, seen)| seen.field.0).collect();
    assert!(tops.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "and it goes on down to the new foot: {tops:?}");
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_field_is_at_the_foot_in_the_frame_that_the_message_comes_and_nothing_is_made(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let foot = at_the_foot(cx, 900.0, 600.0);
    let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 900.0, 600.0)).unwrap();
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let middle = cx.update_window(handle, |_, window, cx| frame(&view, window, cx, 0)).unwrap();
        assert!(middle.room);
        let before = placed(&view, cx);
        let first = cx
            .update_window(handle, |_, window, cx| {
                terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
                view.update(cx, |view, cx| view.sync(cx));
                frame(&view, window, cx, 0)
            })
            .unwrap();
        assert!(!first.room, "{first:?}");
        assert!(near(first.field, foot.field), "the field is where it will be, in the frame that the message comes: {first:?} {foot:?}");
        assert!(near(first.transcript, foot.transcript));
        assert_eq!(placed(&view, cx), before, "no element placed the field: nothing is made for a move that is not wanted");
        assert!(!moving(&view, cx) && cx.update(|cx| view.read(cx).placing.slide.borrow().shown().is_none()), "and nothing is kept");
    }));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn a_thread_that_has_a_quiet_note_in_it_from_its_start_has_the_field_in_the_middle(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = room_window(cx, "/w", vec![by_itself()]);
    let seen = cx
        .update_window(handle, |_, window, cx| {
            sized(&view, window, cx, 900.0, 700.0);
            frame(&view, window, cx, 0)
        })
        .unwrap();
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map(|log| log.items.len())), Some(1), "the note is in the Thread: it is told, and not hidden");
    assert!(seen.room, "the field stays in the middle for it: {seen:?}");
    assert!(seen.field.0 > 700.0 / 3.0 && seen.field.1 < 700.0 * 2.0 / 3.0, "{seen:?}");
}

#[gpui_kit::test]
fn a_quiet_note_that_comes_by_itself_does_not_move_the_field_and_a_note_of_a_failure_brings_it_down_gliding(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        sized(&view, window, cx, 900.0, 700.0);
        let before = frame(&view, window, cx, 0);
        // The note comes to a room that is drawn: the field does not move, and no move is begun.
        terminal.update(cx, |terminal, cx| terminal.hears(&[by_itself()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        for (ms, seen) in timeline(&view, window, cx, &[0, 30, 200]) {
            assert!(seen.room, "at {ms} ms: still in the room: {seen:?}");
            assert_eq!(seen.field, before.field, "at {ms} ms the field has not moved: {seen:?}");
        }
        assert!(!view.read(cx).placing.slide.borrow().moving(), "no move was begun");
        // A note of something that went wrong ends the room, and the field goes down from where it stands.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Note { text: "it said no".into(), bad: true }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let ended = timeline(&view, window, cx, &[0, 400]);
        assert!(!ended[0].1.room, "{:?}", ended[0].1);
        assert!((ended[0].1.field.0 - before.field.0).abs() <= NEAR, "it begins where it stood: {:?}", ended[0].1);
        assert!(ended[1].1.field.0 > before.field.0 + 20.0, "and ends at the foot: {:?}", ended[1].1);
    })
    .unwrap();
}
