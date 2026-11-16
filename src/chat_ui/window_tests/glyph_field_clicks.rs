//! The field of letters answering a click on the room (`glyph_field::wake`), in a window: a ring begins at the place of a click and travels out, the pointer's
//! going about makes none and asks the Thread for no frame, a press that a control took and a drag make none, several clicks lie over each other and a fifth
//! takes the oldest away, a ring asks for frames only while it lives, the field rests at twenty seconds as it did, and where the field is not drawn a click
//! changes nothing. No agent runs; time is the executor's, stepped by hand.
//!
//! What the layer painted is read from the record it leaves for the tests (`paint::LAST`), and the light of a point is asked of the engine with that
//! record's seed, moment and wake: the picture is the engine's function of them (the text system of a test lays out no glyphs).

use super::glyph_field::{asked_for_frames, asleep, box_of, field_asks, first_message, key_to_the_field, live, on, painted, pass, sized, without_motion, Elsewhere};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::glyph_field::engine::{CLICK_LIFE, CLICK_STRENGTH, CULL_FADE, Field, LIGHT_MAX, MAX_CLICKS, Moment, Ring};
use crate::chat_ui::glyph_field::paint::{Painted, FRAMES, MARK, MIN_WIDTH};
use crate::chat_ui::glyph_field::rhythm::{CLICK_SLOP, DISSOLVE, REST_AFTER};
use crate::config::ThreadBackground;
use crate::widgets;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// A control's box: left, top, width, height, in the window's points.
type Rect = (f32, f32, f32, f32);

/// The window the tests give the pane: wide enough that the margins of the room are bare.
const WIDE: (f32, f32) = (1440.0, 900.0);

/// A bare place of the room, in the window's points: the top right corner, which the greeting, the tiles and the field do not reach.
const BARE: (f32, f32) = (1400.0, 120.0);

/// A frame at the rate of the field's finest step, with the slack of a timer.
const STEP_OF_A_FRAME: Duration = Duration::from_millis(60);

/// The pointer is at `x`, `y` of the window.
fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// The left button goes down at `x`, `y`.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Left,
            position: gpui_kit::point(px(x), px(y)),
            modifiers: gpui_kit::Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
}

/// The left button comes up at `x`, `y`.
fn release_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
            button: gpui_kit::MouseButton::Left,
            position: gpui_kit::point(px(x), px(y)),
            modifiers: gpui_kit::Modifiers::none(),
            click_count: 1,
        }),
        cx,
    );
}

/// A click: the button goes down and comes up at `x`, `y`.
fn click_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    press_at(window, cx, x, y);
    release_at(window, cx, x, y);
}

/// An empty Thread in a window of `WIDE`, a second on the screen (the light is up), with the keyboard in it.
fn awake(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_some(), "the field is there")).unwrap();
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    (guard, handle, terminal, view)
}

/// A place of the window as the pane's design points: where the engine says it is.
fn in_the_pane(x: f32, y: f32) -> (f32, f32) {
    let (left, top, _, _) = box_of(MARK).expect("the field is drawn");
    (crate::scale::design(x - left), crate::scale::design(y - top))
}

/// The rings of the clicks in a frame.
fn rings(frame: &Painted) -> Vec<Ring> {
    frame.wake.rings().to_vec()
}

/// The frames of a list that painted the field.
fn drawn(frames: &[(Duration, Option<Painted>)]) -> impl Iterator<Item = (Duration, &Painted)> {
    frames.iter().filter_map(|(at, frame)| frame.as_ref().map(|frame| (*at, frame)))
}

#[gpui_kit::test]
fn a_click_sends_a_ring_from_its_place_that_travels_out_and_the_pointers_going_about_sends_none(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (thread_before, field_before) = (asked.get(), field_asks());
    // Forty reports of the pointer in one instant, along a line: it is an input and nothing more, and the Thread is asked for nothing (a frame of it is
    // the whole render).
    // Mended to the new fact (build321_new_tab_pickers_work, the owner's A931d): the line runs down the bare margin at the right of the room, where `BARE` is. It ran across the
    // room at y 400, which is the row of the folder and the place, and those two are chips that open a list now: a chip that is lit by the pointer asks the Thread for the one
    // frame that draws it lit, as every button of the room does, and the pointer's going about over bare room still asks for none.
    cx.update_window(handle, |_, window, cx| {
        for step in 0..40 {
            move_to(window, cx, BARE.0, 100.0 + 10.0 * step as f32);
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(asked.get(), thread_before, "forty moves asked the Thread for a frame");
    assert_eq!(field_asks(), field_before, "and the field for none of its own: the next frame is the one its timer asks for");
    let mut at = Duration::from_secs(1);
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(800));
    assert!(drawn(&frames).count() >= 8, "the field goes on at its twelve a second: {} frames", frames.len());
    assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "the pointer going about sent a ring");
    // A click at a bare place: one frame at once, and then a ring from the place, drawn at thirty a second while it lives.
    let asks = field_asks();
    cx.update_window(handle, |_, window, cx| click_at(window, cx, BARE.0, BARE.1)).unwrap();
    assert_eq!(field_asks(), asks + 1, "a click asks the field for one frame, so that the ring begins as the hand lifts");
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(600));
    let with_ring: Vec<_> = drawn(&frames).filter(|(_, frame)| !rings(frame).is_empty()).collect();
    assert!(with_ring.len() >= 10, "a ring that lives is drawn about thirty times a second, six in the 0.6 s of the picture's twelve: {} frames in 0.6 s of {}", with_ring.len(), frames.len());
    let (place_x, place_y) = in_the_pane(BARE.0, BARE.1);
    let ring = rings(with_ring[0].1)[0];
    assert!((ring.x - place_x).abs() < 0.01 && (ring.y - place_y).abs() < 0.01, "it begins where the click was: {} {} for {place_x} {place_y}", ring.x, ring.y);
    assert_eq!(rings(with_ring[0].1).len(), 1, "one ring for one click");
    // A third of a second on, it has travelled out: the letters in its band are lit, the place it began is dark and a far place has none yet.
    let (_, later) = with_ring.iter().rev().find(|(_, frame)| frame.wake.now() - ring.born >= 0.3).expect("a frame a third of a second after it began");
    let age = later.wake.now() - ring.born;
    let radius = ring.radius(later.wake.now());
    assert!((radius - 500.0 * age).abs() < 1.0, "it travels about five hundred points a second: {radius} after {age}");
    // (Without the calm rings, which are a matter of the seed: what is lit is the click's.)
    let field = Field::new(later.seed, Moment { lit: 0.0, ..later.moment }, WIDE).with_wake(&later.wake);
    assert!(field.light(ring.x, ring.y + radius) > 0.2, "its edge is lit: {}", field.light(ring.x, ring.y + radius));
    assert_eq!(field.light(ring.x, ring.y), 0.0, "the place of the click is dark once the ring has gone");
    assert_eq!(field.light(ring.x, ring.y + radius + ring.front(later.wake.now()) + 4.0), 0.0, "and a place that the front has not reached has none");
    assert!(later.lit > 0, "{} cells are lit", later.lit);
}

#[gpui_kit::test]
fn a_press_that_a_control_took_or_a_drag_or_half_a_click_sends_no_ring_and_a_slight_slip_does(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::from_secs(1);
    // The agent in the row is a button where the pane's head has a door for it (a stand-in window has none, and then it is plain words).
    cx.update(|cx| view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true))));
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_some())).unwrap();
    // What takes a press: the field, the chips of its bar, the tiles of the room, the door, wherever the window has them (a stand-in agent has few).
    const TAKERS: [&str; 5] = ["chat-field", "chat-setting-model", "chat-more", "chat-send", "chat-new-agent"];
    let found: Vec<(&str, Rect)> = TAKERS.iter().filter_map(|name| box_of(name).map(|found| (*name, found))).collect();
    assert!(found.iter().any(|(name, _)| *name == "chat-field"), "the field is in the window: {found:?}");
    for (name, (x, y, w, h)) in &found {
        cx.update_window(handle, |_, window, cx| click_at(window, cx, x + w / 2.0, y + h / 2.0)).unwrap();
        let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(250));
        assert!(drawn(&frames).count() >= 2, "the awake field drew frames while {name} was clicked: {} of them", frames.len());
        assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "a click on {name} sent a ring");
    }
    let none_after = |cx: &mut TestAppContext, at: &mut Duration, what: &str| {
        let frames = live(cx, handle, &asked, at, Duration::from_millis(300));
        assert!(drawn(&frames).count() >= 2, "{what}: the field drew frames: {}", frames.len());
        assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "{what}: a ring was sent");
    };
    // A drag (a hand that selects text): the press and a release far from it make no ring, and nor does a release that has no press before it.
    cx.update_window(handle, |_, window, cx| {
        press_at(window, cx, BARE.0, BARE.1);
        move_to(window, cx, BARE.0 - 2.0 * CLICK_SLOP, BARE.1 + CLICK_SLOP);
        release_at(window, cx, BARE.0 - 3.0 * CLICK_SLOP, BARE.1 + CLICK_SLOP);
    })
    .unwrap();
    none_after(cx, &mut at, "a drag");
    cx.update_window(handle, |_, window, cx| release_at(window, cx, BARE.0, BARE.1)).unwrap();
    none_after(cx, &mut at, "a release with no press before it");
    // Half a click: a press that is never let go, and a later release elsewhere (the press was forgotten by the next press's capture, and a release with no
    // press kept makes none).
    cx.update_window(handle, |_, window, cx| press_at(window, cx, BARE.0, BARE.1)).unwrap();
    none_after(cx, &mut at, "a press that is still down");
    cx.update_window(handle, |_, window, cx| {
        press_at(window, cx, found[0].1.0 + 4.0, found[0].1.1 + 4.0);
        release_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    none_after(cx, &mut at, "a press on the field and a release on the room");
    // A slight slip (half of `CLICK_SLOP`) is a click: the ring is from the place of the press.
    cx.update_window(handle, |_, window, cx| {
        press_at(window, cx, BARE.0, BARE.1);
        release_at(window, cx, BARE.0 + CLICK_SLOP * 0.5, BARE.1);
    })
    .unwrap();
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(300));
    let with_ring: Vec<_> = drawn(&frames).filter(|(_, frame)| !rings(frame).is_empty()).collect();
    assert!(with_ring.len() >= 5, "a slip of half the slop is a click: {} frames with a ring", with_ring.len());
    let (place_x, place_y) = in_the_pane(BARE.0, BARE.1);
    let ring = rings(with_ring[0].1)[0];
    assert!((ring.x - place_x).abs() < 0.01 && (ring.y - place_y).abs() < 0.01, "from the place of the press, not of the release: {ring:?}");
    // And a click outside the pane's box is not the pane's.
    let before = field_asks();
    cx.update_window(handle, |_, window, cx| click_at(window, cx, WIDE.0 + 40.0, BARE.1)).unwrap();
    assert_eq!(field_asks(), before, "a click outside the window's pane asked for nothing");
}

#[gpui_kit::test]
fn several_clicks_lie_over_each_other_and_the_fifth_takes_the_oldest_away_in_a_fade(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::from_secs(1);
    let places = [(1400.0, 200.0), (1380.0, 420.0), (1410.0, 640.0), (1370.0, 300.0), (1395.0, 520.0)];
    let mut seen_at: Vec<Vec<Ring>> = Vec::new();
    for (n, (x, y)) in places.into_iter().enumerate() {
        cx.update_window(handle, |_, window, cx| click_at(window, cx, x, y)).unwrap();
        let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(120));
        let last = drawn(&frames).last().expect("frames").1;
        seen_at.push(rings(last));
        assert!(rings(last).len() <= MAX_CLICKS + 1, "after {} clicks: {:?}", n + 1, rings(last));
    }
    assert_eq!(seen_at[3].len(), 4, "four clicks, four rings that lie over each other");
    assert!(seen_at[3].iter().all(|ring| ring.culled.is_infinite()), "none of them is going yet");
    assert_eq!(seen_at[4].len(), 5, "the fifth click: its ring, the four that are alive and the one that is going");
    assert_eq!(seen_at[4].iter().filter(|ring| ring.culled.is_infinite()).count(), 4, "four alive");
    assert!(seen_at[4][0].culled.is_finite(), "the oldest is the one that is going");
    assert!((seen_at[4][0].x - in_the_pane(places[0].0, places[0].1).0).abs() < 0.01, "and it is the first click's");
    // The fade takes it in `CULL_FADE` seconds and the others go on.
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs_f32(CULL_FADE + 0.15));
    let rest = drawn(&frames).last().expect("frames").1;
    assert_eq!(rings(rest).len(), 4, "after the fade four rings: {:?}", rings(rest));
    assert!(rings(rest).iter().all(|ring| ring.culled.is_infinite() && ring.x != seen_at[4][0].x));
    // Their light is the one light of the pane: it never passes the ceiling, with all of them over each other.
    assert!(rest.peak_light <= LIGHT_MAX && rest.lit > 0);
}

#[gpui_kit::test]
fn a_ring_asks_for_frames_only_while_it_lives_and_the_field_goes_back_to_its_twelve_a_second(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::from_secs(1);
    cx.update_window(handle, |_, window, cx| click_at(window, cx, BARE.0, BARE.1)).unwrap();
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(500));
    let with_ring: Vec<_> = drawn(&frames).filter(|(_, frame)| !rings(frame).is_empty()).collect();
    assert!(with_ring.len() >= 9, "the ring is drawn about thirty times a second while it lives, five in the half second of the picture's twelve: {} frames", with_ring.len());
    let ring = rings(with_ring[0].1)[0];
    assert_eq!((rings(with_ring[0].1).len(), ring.strength), (1, CLICK_STRENGTH), "one ring, whole");
    // It lives `CLICK_LIFE` (the pane's far corner is 1,600 points away, so it has not left the pane), and the frames it asked for go with it.
    // MENDED to the new fact, design37: the soft press lives three seconds, not two, so the watch after the first half second is `CLICK_LIFE` long (2.2 s
    // ended before the ring's end, and its last frame was seen at 2.67 s); what the test asks of the end of the life is as it was.
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs_f32(CLICK_LIFE));
    let alive = |(_, frame): &(Duration, &Painted)| !rings(frame).is_empty();
    let last_alive = drawn(&frames).filter(alive).last().expect("it lives on past half a second").1.wake.now() - ring.born;
    assert!(last_alive <= CLICK_LIFE && last_alive > CLICK_LIFE - 0.1, "its last frame is at the end of its life: {last_alive} s");
    let after: Vec<_> = drawn(&frames).filter(|(_, frame)| frame.wake.now() - ring.born > CLICK_LIFE + 0.05).collect();
    assert!(after.iter().all(|(_, frame)| frame.wake.rings().is_empty()), "nothing of it is left");
    let late = live(cx, handle, &asked, &mut at, Duration::from_secs(2));
    assert!((21..=28).contains(&late.len()), "the field asks twelve times a second again once the ring is gone: {} frames in 2 s", late.len());
}

#[gpui_kit::test]
fn a_pointer_that_moves_or_rests_sends_nothing_and_the_field_rests_at_twenty_as_it_did(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, 500.0, 400.0)).unwrap();
    let mut at = Duration::from_secs(1);
    let mut frames = Vec::new();
    // The pointer moves now and then and rests in between: each move is an input, so the field does not rest until twenty seconds after the last.
    for step in 0..4 {
        frames.extend(live(cx, handle, &asked, &mut at, Duration::from_secs(2)));
        cx.update_window(handle, |_, window, cx| move_to(window, cx, 500.0 + 40.0 * step as f32, 420.0)).unwrap();
    }
    assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "a pointer that moves or rests sent a ring");
    let heard_at = at;
    frames.clear();
    frames.extend(live(cx, handle, &asked, &mut at, Duration::from_secs_f32(REST_AFTER + 1.0)));
    assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "nor did it after it stopped");
    let (last_at, last) = drawn(&frames).last().expect("frames");
    assert!(last_at >= heard_at + Duration::from_secs_f32(REST_AFTER) - STEP_OF_A_FRAME, "the last frame is the rest, at {last_at:?}");
    assert_eq!((last.moment.lit, last.lit), (0.0, 0), "after twenty seconds the field is the neutral layer alone, as it was");
    assert!(!asleep(cx, &view), "and no task is asleep");
    let before = field_asks();
    let quiet = live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "a pointer that rests over the pane for thirty more seconds asks for no frame");
    assert!(quiet.is_empty(), "and nothing else did either: {} frames", quiet.len());
    // A click on the room is an input: the field wakes with its clock where it was left, and a ring from the place.
    cx.update_window(handle, |_, window, cx| click_at(window, cx, BARE.0, BARE.1)).unwrap();
    cx.run_until_parked();
    assert!(field_asks() > before, "a click asked for a frame: the field was resting");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let woken = painted().expect("drawn");
    assert_eq!(rings(&woken).len(), 1, "the click sent its ring");
    assert!(woken.moment.lit < 1.0 && asleep(cx, &view), "the field is awake again, with its light coming up");
}

#[gpui_kit::test]
fn the_first_message_dissolves_the_field_with_its_rings_in_four_hundred_milliseconds(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    cx.update_window(handle, |_, window, cx| click_at(window, cx, BARE.0, BARE.1)).unwrap();
    let mut at = Duration::from_secs(1);
    live(cx, handle, &asked, &mut at, Duration::from_millis(300));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let before = painted().expect("drawn");
    assert!(!rings(&before).is_empty(), "a ring is alive when the message comes");
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
    })
    .unwrap();
    let first = painted().expect("the field is still there in the frame that the message comes in");
    assert_eq!((first.fade, first.wake), (1.0, before.wake), "whole, with the rings it had");
    pass(cx, Duration::from_millis((DISSOLVE * 500.0) as u64));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let half = painted().expect("still going at 200 ms");
    assert!(half.fade < 0.8 && half.fade > 0.2, "{} at 200 ms", half.fade);
    assert_eq!(half.wake, before.wake, "the rings are frozen where they were while it dissolves, and do not go on");
    pass(cx, Duration::from_millis((DISSOLVE * 500.0) as u64 + 60));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none(), "gone after 400 ms");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "nothing is on and no task is asleep");
    // The pointer goes on moving and clicking over a Thread that has a message: nothing is drawn and nothing asks for a frame of the field.
    let before = field_asks();
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 300.0 + 20.0 * step as f32, 500.0);
        }
        click_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(5));
    assert_eq!(field_asks(), before, "the field asks for no frame for a pointer over a Thread with a message");
    assert!(painted().is_none() && crate::probe::drawn_of(MARK).is_none());
}

#[gpui_kit::test]
fn with_the_setting_off_or_a_pane_under_three_hundred_points_or_no_motion_a_click_changes_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::from_secs(1);
    // The setting `off`: nothing is drawn, whatever the pointer does, and nothing asks for a frame of the field.
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_none(), "off: nothing is drawn")).unwrap();
    let (frames_before, asks_before) = (FRAMES.with(Cell::get), field_asks());
    cx.update_window(handle, |_, window, cx| {
        for step in 0..30 {
            move_to(window, cx, 200.0 + 25.0 * step as f32, 300.0);
        }
        click_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(5));
    assert_eq!((FRAMES.with(Cell::get), field_asks()), (frames_before, asks_before), "off: no frame of the layer was painted and none was asked for");
    assert!(painted().is_none() && !on(cx, &view) && !asleep(cx, &view));
    // A pane of 299 points: no field and no name, and a click over it asks for nothing.
    crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, MIN_WIDTH - 1.0, 700.0).is_none(), "299 points: none")).unwrap();
    let before = field_asks();
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 20.0 + 10.0 * step as f32, 300.0);
        }
        click_at(window, cx, 150.0, 300.0);
    })
    .unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(5));
    assert_eq!(field_asks(), before, "a pane that is too narrow has no field to ask a frame for");
    assert!(crate::probe::drawn_of(MARK).is_none());
    // Where motion is not wanted nothing is drawn, not even a still field, and nothing is asked.
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_some(), "wide again: it is back")).unwrap();
    without_motion(cx, |cx| {
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_none(), "no motion: no field")).unwrap();
        let before = field_asks();
        cx.update_window(handle, |_, window, cx| {
            for step in 0..20 {
                move_to(window, cx, 200.0 + 25.0 * step as f32, 300.0);
            }
            click_at(window, cx, BARE.0, BARE.1);
        })
        .unwrap();
        let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(5));
        assert_eq!(field_asks(), before, "no motion: no frame was asked for");
        assert!(frames.iter().all(|(_, frame)| frame.is_none()));
    });
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_has_no_wake_and_a_click_in_it_asks_for_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (_other, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(_other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    assert!(!cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap(), "the first window is behind the second");
    let asks = field_asks();
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 300.0 + 20.0 * step as f32, 400.0);
        }
        click_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    let behind = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, WIDE.0, WIDE.1)).unwrap().expect("it is drawn still");
    assert!(behind.wake.rings().is_empty(), "a window behind another has no rings of the clicks': {:?}", behind.wake);
    assert_eq!(behind.moment.lit, 0.0, "it stands without its light");
    assert!(!asleep(cx, &view), "with no task made");
    assert_eq!(field_asks(), asks, "and a click in it asked the field for nothing");
}
