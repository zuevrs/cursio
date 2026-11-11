//! The field of letters answering the pointer (`glyph_field::wake`), in a window: a ring begins where the pointer is and travels out, a move asks the Thread
//! for no frame of its own, a pointer that leaves lets go, a press that nothing took sends a ring, a pointer that rests is heard for six seconds and the field
//! rests at twenty as it did, and where the field is not drawn the pointer changes nothing. No agent runs; time is the executor's, stepped by hand.
//!
//! What the layer painted is read from the record it leaves for the tests (`paint::LAST`), and the light of a point is asked of the engine with that
//! record's seed, moment and wake: the picture is the engine's function of them (the text system of a test lays out no glyphs).

use super::glyph_field::{asked_for_frames, asleep, box_of, field_asks, first_message, inputs, key_to_the_field, live, on, painted, pass, sized, without_motion, Elsewhere};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::glyph_field::engine::{Field, Ring, PRESS_LIFE, SPARK_LIFE};
use crate::chat_ui::glyph_field::paint::{Painted, FRAMES, MARK, MIN_WIDTH};
use crate::chat_ui::glyph_field::rhythm::{DISSOLVE, REST_AFTER};
use crate::chat_ui::glyph_field::wake::{PING_FOR, PING_GAP};
use crate::config::ThreadBackground;
use crate::widgets;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// The window the tests give the pane: wide enough that the margins of the room are bare.
const WIDE: (f32, f32) = (1440.0, 900.0);

/// A bare place of the room, in the window's points: the top right corner, which the greeting, the tiles and the field do not reach.
const BARE: (f32, f32) = (1400.0, 120.0);

/// The pointer is at `x`, `y` of the window.
fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// The left button goes down at `x`, `y` (and stays down: it is what a press is to the layer, and a control that is clicked would do what it does).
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

/// The pointer goes out of the window.
fn out_of_the_window(window: &mut Window, cx: &mut App) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseExited(gpui_kit::MouseExitEvent { position: gpui_kit::point(px(-1.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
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

/// The rings of the pointer's own (a move or a rest), and those of a press, in a frame.
fn sparks(frame: &Painted) -> Vec<Ring> {
    frame.wake.rings().iter().copied().filter(|ring| ring.life == SPARK_LIFE).collect()
}

fn presses(frame: &Painted) -> Vec<Ring> {
    frame.wake.rings().iter().copied().filter(|ring| ring.life == PRESS_LIFE).collect()
}

/// The frames of a list that painted the field.
fn drawn(frames: &[(Duration, Option<Painted>)]) -> impl Iterator<Item = (Duration, &Painted)> {
    frames.iter().filter_map(|(at, frame)| frame.as_ref().map(|frame| (*at, frame)))
}

#[gpui_kit::test]
fn the_pointer_sends_a_ring_from_its_place_that_travels_out_and_a_move_asks_the_thread_for_no_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (thread_before, field_before) = (asked.get(), field_asks());
    // Forty reports of the pointer in one instant, along a line: it is stored, and the Thread is asked for nothing (a frame of it is the whole render).
    cx.update_window(handle, |_, window, cx| {
        for step in 0..40 {
            move_to(window, cx, 300.0 + 10.0 * step as f32, 400.0);
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(asked.get(), thread_before, "forty moves asked the Thread for a frame");
    assert_eq!(field_asks(), field_before, "and the field for none of its own: the next frame is the one its timer asks for");
    // The frames that follow: the ring begins at the first place the pointer was seen (it came in there), at the thirtieth of a second.
    let mut at = Duration::from_secs(1);
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(600));
    let with_ring: Vec<_> = drawn(&frames).filter(|(_, frame)| !sparks(frame).is_empty()).collect();
    assert!(with_ring.len() >= 10, "a ring that lives is drawn about thirty times a second, six in the 0.6 s of the picture's twelve: {} frames in 0.6 s of {}", with_ring.len(), frames.len());
    let (first_x, first_y) = in_the_pane(300.0, 400.0);
    let ring = sparks(with_ring[0].1)[0];
    assert!((ring.x - first_x).abs() < 0.01 && (ring.y - first_y).abs() < 0.01, "it begins where the pointer first was: {} {} for {first_x} {first_y}", ring.x, ring.y);
    assert_eq!(sparks(with_ring[0].1).len(), 1, "one ring, though forty places were reported");
    // A third of a second on, it has travelled out: the letters round its edge are lit, the place it began is dark and a far place has none yet.
    let (_, later) = with_ring.iter().rev().find(|(_, frame)| frame.wake.now() - ring.born >= 0.3).expect("a frame a third of a second after it began");
    let radius = ring.radius(later.wake.now());
    assert!((radius - 500.0 * (later.wake.now() - ring.born)).abs() < 1.0, "it travels about five hundred points a second: {radius} after {}", later.wake.now() - ring.born);
    let field = Field::new(later.seed, later.moment, WIDE).with_wake(&later.wake);
    assert!(field.light(ring.x + radius, ring.y) > 0.2, "its edge is lit: {}", field.light(ring.x + radius, ring.y));
    assert_eq!(field.light(ring.x, ring.y), 0.0, "the place it began in is dark once it has gone");
    assert_eq!(field.light(ring.x + radius + 4.0 * ring.half_width(later.wake.now()), ring.y), 0.0, "and a place the edge has not reached has none");
    assert!(later.lit > 0, "{} cells are lit", later.lit);
}

#[gpui_kit::test]
fn a_pointer_that_leaves_the_pane_or_the_window_sends_nothing_and_lets_go_of_the_field_without_a_jump(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, 600.0, 400.0)).unwrap();
    let mut at = Duration::from_secs(1);
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(1));
    let held = drawn(&frames).last().expect("frames").1.wake.engaged();
    assert!(held > 0.99, "a second after it came in the pointer holds the field: {held}");
    // It goes out of the pane (to a place of the window that the pane does not reach): it is not an input, and no ring is sent.
    let heard = inputs(cx, &view);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, WIDE.0 + 60.0, 400.0)).unwrap();
    assert_eq!(inputs(cx, &view), heard, "a move outside the pane is not an input");
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(3));
    let series: Vec<f32> = drawn(&frames).map(|(_, frame)| frame.wake.engaged()).collect();
    assert!(series.windows(2).all(|pair| pair[1] <= pair[0] + 1e-6), "it only lets go: {series:?}");
    assert!(series.windows(2).all(|pair| pair[0] - pair[1] < 0.1), "and never in a jump (a frame is a thirtieth of a second): {series:?}");
    assert_eq!(*series.last().expect("frames"), 0.0, "three seconds on the pointer holds nothing: the calm rings are the field's again");
    let ended: Vec<_> = drawn(&frames).filter(|(when, _)| *when > Duration::from_secs(2) + Duration::from_millis(700)).collect();
    assert!(ended.len() > 5 && ended.iter().all(|(_, frame)| frame.wake.rings().is_empty()), "no ring was sent after it left, and the last one has ended");
    assert_eq!(drawn(&frames).last().unwrap().1.moment.lit, 1.0, "the field is awake: its calm rings are what it shows");
    // Out of the window: the platform says so, and it is the same.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, 600.0, 400.0)).unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| out_of_the_window(window, cx)).unwrap();
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(2));
    assert_eq!(drawn(&frames).last().expect("frames").1.wake.engaged(), 0.0, "a pointer that has left the window holds nothing");
}

#[gpui_kit::test]
fn a_press_that_nothing_took_sends_a_ring_and_one_on_the_field_a_chip_or_a_tile_does_not(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::from_secs(1);
    // The agent in the row is a button where the pane's head has a door for it (a stand-in window has none, and then it is plain words).
    cx.update(|cx| view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true))));
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, WIDE.0, WIDE.1).is_some())).unwrap();
    // What takes a press: the field, the chips of its bar, the tiles of the room, the door, wherever the window has them (a stand-in agent has few).
    const TAKERS: [&str; 8] = [
        "chat-field",
        "chat-setting-model",
        "chat-more",
        "chat-send",
        "chat-state-starter-explain",
        "chat-state-starter-review",
        "chat-state-starter-tests",
        "chat-new-agent",
    ];
    let found: Vec<(&str, (f32, f32, f32, f32))> = TAKERS.iter().filter_map(|name| box_of(name).map(|found| (*name, found))).collect();
    assert!(found.iter().any(|(name, _)| *name == "chat-field"), "the field is in the window: {found:?}");
    for (name, (x, y, w, h)) in &found {
        cx.update_window(handle, |_, window, cx| press_at(window, cx, x + w / 2.0, y + h / 2.0)).unwrap();
        let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(250));
        assert!(drawn(&frames).count() >= 2, "the awake field drew frames while {name} was pressed: {} of them", frames.len());
        assert!(drawn(&frames).all(|(_, frame)| frame.wake.rings().is_empty()), "a press on {name} sent a ring");
    }
    // A bare place of the room: one ring, whole, from the place, as wide as the calm rings are.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, BARE.0, BARE.1)).unwrap();
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(500));
    let with_ring: Vec<_> = drawn(&frames).filter(|(_, frame)| !presses(frame).is_empty()).collect();
    assert!(with_ring.len() >= 9, "the ring is drawn about thirty times a second while it lives, five in the half second of the picture's twelve: {} frames", with_ring.len());
    let (place_x, place_y) = in_the_pane(BARE.0, BARE.1);
    let ring = presses(with_ring[0].1)[0];
    assert!((ring.x - place_x).abs() < 0.01 && (ring.y - place_y).abs() < 0.01 && ring.strength == 1.0, "from the place that was pressed: {ring:?}");
    assert_eq!(ring.half_width(ring.born), 36.0, "as wide as a calm ring is when it begins");
    assert_eq!(presses(with_ring[0].1).len(), 1);
    // It is gone in a second and a fifth, and the frames it asked for go with it: thirty a second while it lives, the field's twelve after.
    let frames = live(cx, handle, &asked, &mut at, Duration::from_millis(1500));
    let alive = |(_, frame): &(Duration, &Painted)| !presses(frame).is_empty();
    let last_alive = drawn(&frames).filter(alive).last().expect("it lives on past 400 ms").1.wake.now() - ring.born;
    assert!(last_alive <= PRESS_LIFE && last_alive > PRESS_LIFE - 0.1, "its last frame is at the end of its life: {last_alive} s");
    let after: Vec<_> = drawn(&frames).filter(|(_, frame)| frame.wake.now() - ring.born > PRESS_LIFE + 0.05).collect();
    assert!(after.iter().all(|(_, frame)| frame.wake.rings().is_empty()), "nothing of it is left");
    let late = live(cx, handle, &asked, &mut at, Duration::from_secs(2));
    let late_frames = late.len();
    assert!((22..=26).contains(&late_frames), "the field asks twelve times a second again once the ring is gone: {late_frames} frames in 2 s");
}

#[gpui_kit::test]
fn a_pointer_that_rests_over_the_pane_is_heard_for_six_seconds_and_the_field_rests_at_twenty_as_it_did(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, 500.0, 400.0)).unwrap();
    let mut at = Duration::from_secs(1);
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(21));
    let mut born: Vec<f32> = Vec::new();
    for (_, frame) in drawn(&frames) {
        for ring in sparks(frame) {
            if !born.iter().any(|seen| (seen - ring.born).abs() < 1e-3) {
                born.push(ring.born);
            }
        }
    }
    assert_eq!(born.len(), 1 + (PING_FOR / PING_GAP).floor() as usize, "the ring of the arrival and one every {PING_GAP} s for {PING_FOR} s: {born:?}");
    assert!(born.iter().all(|at| at - born[0] < PING_FOR), "none after the six seconds: {born:?}");
    for pair in born.windows(2) {
        assert!((pair[1] - pair[0] - PING_GAP).abs() < 0.1, "a ring about every {PING_GAP} s: {born:?}");
    }
    let (last_at, last) = drawn(&frames).last().expect("frames");
    assert!(last_at >= Duration::from_secs_f32(REST_AFTER) - STEP_OF_A_FRAME, "the last frame is the rest, at {last_at:?}");
    assert_eq!((last.moment.lit, last.lit), (0.0, 0), "after twenty seconds the field is the neutral layer alone, as it was");
    assert!(last.wake.rings().is_empty() && last.wake.engaged() == 0.0, "with nothing of the pointer in it");
    assert!(!asleep(cx, &view), "and no task is asleep");
    let before = field_asks();
    let quiet = live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "a pointer that rests over the pane for thirty more seconds asks for no frame");
    assert!(quiet.is_empty(), "and nothing else did either: {} frames", quiet.len());
    // A press on the room is an input: the field wakes with its clock where it was left, and a ring from the place.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, BARE.0, BARE.1)).unwrap();
    cx.run_until_parked();
    assert!(field_asks() > before, "a press asked for a frame: the field was resting");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let woken = painted().expect("drawn");
    assert_eq!(presses(&woken).len(), 1, "the press sent its ring");
    assert!(woken.moment.lit < 1.0 && asleep(cx, &view), "the field is awake again, with its light coming up");
}

/// A frame at the rate of the field's finest step, with the slack of a timer.
const STEP_OF_A_FRAME: Duration = Duration::from_millis(60);

#[gpui_kit::test]
fn the_first_message_dissolves_the_field_with_its_rings_in_four_hundred_milliseconds(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = awake(cx);
    let (asked, _watching) = asked_for_frames(cx, &view);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, 700.0, 400.0)).unwrap();
    let mut at = Duration::from_secs(1);
    live(cx, handle, &asked, &mut at, Duration::from_millis(300));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let before = painted().expect("drawn");
    assert!(!sparks(&before).is_empty(), "a ring is alive when the message comes");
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
    // The pointer goes on moving over a Thread that has a message: nothing is drawn and nothing asks for a frame of the field.
    let before = field_asks();
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 300.0 + 20.0 * step as f32, 500.0);
        }
        press_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(5));
    assert_eq!(field_asks(), before, "the field asks for no frame for a pointer over a Thread with a message");
    assert!(painted().is_none() && crate::probe::drawn_of(MARK).is_none());
}

#[gpui_kit::test]
fn with_the_setting_off_or_a_pane_under_three_hundred_points_or_no_motion_the_pointer_changes_nothing(cx: &mut TestAppContext) {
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
        press_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    live(cx, handle, &asked, &mut at, Duration::from_secs(5));
    assert_eq!((FRAMES.with(Cell::get), field_asks()), (frames_before, asks_before), "off: no frame of the layer was painted and none was asked for");
    assert!(painted().is_none() && !on(cx, &view) && !asleep(cx, &view));
    // A pane of 299 points: no field and no name, and the pointer over it asks for nothing.
    crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, MIN_WIDTH - 1.0, 700.0).is_none(), "299 points: none")).unwrap();
    let before = field_asks();
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 20.0 + 10.0 * step as f32, 300.0);
        }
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
            press_at(window, cx, BARE.0, BARE.1);
        })
        .unwrap();
        let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(5));
        assert_eq!(field_asks(), before, "no motion: no frame was asked for");
        assert!(frames.iter().all(|(_, frame)| frame.is_none()));
    });
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_has_no_wake_and_the_pointer_over_it_asks_for_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = awake(cx);
    let (_other, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(_other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    assert!(!cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap(), "the first window is behind the second");
    cx.update_window(handle, |_, window, cx| {
        for step in 0..20 {
            move_to(window, cx, 300.0 + 20.0 * step as f32, 400.0);
        }
        press_at(window, cx, BARE.0, BARE.1);
    })
    .unwrap();
    let behind = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, WIDE.0, WIDE.1)).unwrap().expect("it is drawn still");
    assert!(behind.wake.rings().is_empty() && behind.wake.engaged() == 0.0, "a window behind another has no rings of the pointer's: {:?}", behind.wake);
    assert_eq!(behind.moment.lit, 0.0, "it stands without its light");
    assert!(!asleep(cx, &view), "with no task made");
}
