//! The backgrounds that `chat_ui::backdrops` draws behind the room of an empty Thread (Aurora, Dot grid, Dusk; b2636), in a window: that each is under the room and takes no room, that a window that
//! asked for less motion draws the still picture and makes no timer, that the first message calms it and does not dissolve it, that Aurora keeps where it was when the pane cannot move, that the dots follow the pointer
//! and ask for frames thirty times a second at the most, that a change of the setting takes the one away and brings the other in at the next frame, and that a pane under 300 points has none. No
//! agent runs: the Thread is told by hand. The picture lives by the executor's clock, the field's, and a test steps that clock by hand.

use super::glyph_field::{Elsewhere, asked_for_frames, asleep, box_of, field_asks, first_message, key_to_the_field, live, on, painted as field_painted, pass, without_motion};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::backdrops::{CALM_SECONDS, Draw, FRAMES, LAST, LIST, MARK, Painted, Piece};
use crate::chat_ui::glyph_field::paint::{FRAMES as FIELD_FRAMES, MARK as FIELD_MARK, MIN_WIDTH};
use crate::chat_ui::glyph_field::rhythm::FOLLOWED;
use crate::config::ThreadBackground;
use crate::widgets;
use std::cell::Cell;
use std::time::Duration;

/// A background set for this thread, and the field of glyphs put back when the guard goes, whether the test ended or failed (a thread that a test leaves it on is the next test's). It is taken after the
/// window is made.
struct Chosen;

impl Chosen {
    fn new(setting: impl std::borrow::Borrow<ThreadBackground>) -> Chosen {
        crate::chat_ui::set_thread_background(setting);
        Chosen
    }
}

impl Drop for Chosen {
    fn drop(&mut self) {
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    }
}

/// The settings of the list that are drawn here.
fn drawn_here() -> Vec<ThreadBackground> {
    LIST.iter().filter(|entry| matches!(entry.draw, Draw::Pieces { .. })).map(|entry| entry.setting()).collect()
}

/// What the last frame of the layer painted: none where it painted nothing.
fn shown() -> Option<Painted> {
    LAST.with(|last| last.borrow().clone())
}

/// One more frame of the window, asked for by hand, and what it painted.
fn frame(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> Option<Painted> {
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    shown()
}

/// The window at `width` by `height`, drawn until it settles, and what the layer painted in the last of the frames.
fn picture(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, height: f32) -> Option<Painted> {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        frame(view, window, cx);
    }
    shown()
}

/// The pointer moved to `x`, `y` points from the corner of the room (the picture's own box, where it is drawn: the window's corner where it is not), so that a place is the same place
/// wherever the pane stands in the window.
fn move_pointer(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let (left, top) = box_of(MARK).map_or((0.0, 0.0), |(left, top, ..)| (left, top));
    let k = crate::scale::factor();
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
            position: gpui_kit::point(px(left + x * k), px(top + y * k)),
            pressed_button: None,
            modifiers: gpui_kit::Modifiers::none(),
        }),
        cx,
    );
}

/// How many frames the dots have been asked for by the pointer, on this thread.
fn followed() -> u32 {
    FOLLOWED.with(Cell::get)
}

/// The brightest dot of a picture within `from` points of `at`, and the brightest beyond `to` points of it.
fn brightest(painted: &Painted, at: (f32, f32), from: f32, to: f32) -> (f32, f32) {
    let (mut near, mut far) = (0.0f32, 0.0f32);
    for piece in &painted.plan.pieces {
        if let Piece::Dot { at: dot, ink, .. } = piece {
            let away = (dot.0 - at.0).hypot(dot.1 - at.1);
            if away <= from {
                near = near.max(ink.a);
            } else if away >= to {
                far = far.max(ink.a);
            }
        }
    }
    (near, far)
}

#[gpui_kit::test]
fn a_background_of_the_list_is_under_the_room_takes_no_room_and_is_known_by_its_name(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    const NAMES: [&str; 4] = ["chat-field", "chat-state-room", "chat-new-folder", "chat-new-agent"];
    let boxes = || NAMES.iter().map(|name| (*name, box_of(name))).collect::<Vec<_>>();
    let k = crate::scale::factor();
    // The plain ground is the room as it is without any of them.
    let plain = {
        let _chosen = Chosen::new(ThreadBackground::Off);
        cx.update_window(handle, |_, window, cx| {
            assert!(picture(&view, window, cx, 1440.0, 900.0).is_none(), "plain: nothing is drawn by the layer");
            assert!(field_painted().is_none() && box_of(MARK).is_none() && box_of(FIELD_MARK).is_none(), "and no name of a picture stands");
            boxes()
        })
        .unwrap()
    };
    assert!(plain.iter().any(|(_, found)| found.is_some()), "the room was drawn: {plain:?}");
    for setting in drawn_here() {
        let _chosen = Chosen::new(&setting);
        let with = cx
            .update_window(handle, |_, window, cx| {
                let painted = picture(&view, window, cx, 1440.0, 900.0).unwrap_or_else(|| panic!("{setting:?}: a wide pane has it"));
                assert_eq!(painted.plan.size, (1440.0, 900.0), "{setting:?}: it is the whole pane");
                assert!(!painted.plan.pieces.is_empty(), "{setting:?}: it has pieces");
                let (_, _, w, h) = box_of(MARK).unwrap_or_else(|| panic!("{setting:?}: it is known by its name while it is drawn"));
                assert!((w - 1440.0 * k).abs() < 0.01 && (h - 900.0 * k).abs() < 0.01, "{setting:?}: its box is the pane's: {w} by {h}");
                assert!(field_painted().is_none() && box_of(FIELD_MARK).is_none(), "{setting:?}: the field of letters is not drawn under it");
                boxes()
            })
            .unwrap();
        assert_eq!(with, plain, "{setting:?}: the room stands where it stood, picture or none");
    }
}

#[gpui_kit::test]
fn a_pane_under_three_hundred_points_has_none_and_asks_for_no_frames(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    for setting in drawn_here() {
        let _chosen = Chosen::new(&setting);
        cx.update_window(handle, |_, window, cx| {
            assert!(picture(&view, window, cx, MIN_WIDTH, 700.0).is_some(), "{setting:?}: 300 points is the narrowest pane that has it");
            assert!(box_of(MARK).is_some());
            assert!(picture(&view, window, cx, MIN_WIDTH - 1.0, 700.0).is_none(), "{setting:?}: 299 has none");
            assert!(box_of(MARK).is_none(), "{setting:?}: and its name is gone with it");
            assert!(picture(&view, window, cx, 1024.0, 700.0).is_some(), "{setting:?}: it is back when the pane is wide again");
        })
        .unwrap();
    }
    // The task that was asleep wakes into a pane that did not draw it, and asks for nothing: the first frame of the window sets it again.
    let _chosen = Chosen::new(ThreadBackground::Aurora);
    cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 200.0, 700.0).is_none(), "a pane of 200 has none")).unwrap();
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "no frame was asked for in 30 s for a picture that is not drawn");
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_each_background_is_the_still_picture_and_no_timer_is_made(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    for setting in drawn_here() {
        let _chosen = Chosen::new(&setting);
        without_motion(cx, |cx| {
            key_to_the_field(cx, handle, &view);
            let drawn = cx.update_window(handle, |_, window, cx| picture(&view, window, cx, 1440.0, 900.0)).unwrap().unwrap_or_else(|| panic!("{setting:?}: no motion draws the still picture"));
            assert_eq!((drawn.seconds, drawn.awake, drawn.fade, drawn.pointer), (0.0, 0.0, 1.0, None), "{setting:?}: the moment 0, whole, with no pointer");
            assert!(!on(cx, &view) && !asleep(cx, &view), "{setting:?}: and no task is made");
            let (asked, _watching) = asked_for_frames(cx, &view);
            let (mut at, before) = (Duration::ZERO, field_asks());
            let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
            assert_eq!(field_asks(), before, "{setting:?}: a minute goes by and nothing asks for a frame");
            assert!(frames.is_empty(), "{setting:?}: and nothing else does either: {} of them", frames.len());
            // A pointer that goes over the room changes nothing in it.
            cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 700.0, 300.0)).unwrap();
            let again = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("still drawn");
            assert_eq!(again.plan, drawn.plan, "{setting:?}: the still picture is the same in every frame, pointer or none");
        });
        // With motion back the same window has it, and it moves.
        cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
        assert!(asleep(cx, &view), "{setting:?}: with motion on again it moves");
    }
}

// A1145: the first message used to dissolve the pictures in 400 ms and keep them gone, so a scene was seen on the start screen only. The test that said so is this one, mended to the new fact:
// the picture stays and a conversation stands over it under a stronger veil (`backdrops::Calm`). The field of letters keeps its dissolve (`glyph_field` tests).
#[gpui_kit::test]
fn the_first_message_does_not_dissolve_a_background_it_calms_over_half_a_second_and_the_picture_stays(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for setting in drawn_here() {
        let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
        let _chosen = Chosen::new(&setting);
        key_to_the_field(cx, handle, &view);
        cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 1440.0, 900.0).is_some(), "{setting:?}: it is there before the message")).unwrap();
        // A second on the screen: it has arrived, in the strength that the empty room gives it.
        pass(cx, Duration::from_secs(1));
        let arrived = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
        assert_eq!((arrived.fade, arrived.calm), (1.0, 0.0), "{setting:?}: after a second it has arrived whole, at the empty room's strength");
        // The frame that the message comes in still has it, whole and at that strength: the ramp of the veil begins at this frame.
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
            let first = shown().unwrap_or_else(|| panic!("{setting:?}: it is still there in the frame that the message comes in"));
            assert_eq!((first.fade, first.calm), (1.0, 0.0), "{setting:?}: whole, and not yet calmer");
            assert_eq!(first.seconds, arrived.seconds, "{setting:?}: and it is the picture it had");
            assert!(box_of(MARK).is_some(), "{setting:?}: it is known by its name");
        })
        .unwrap();
        // Half way the veil is about half as much as it will be, and the picture is whole.
        pass(cx, Duration::from_millis((CALM_SECONDS * 500.0) as u64));
        let half = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().unwrap_or_else(|| panic!("{setting:?}: still drawn at 250 ms"));
        assert!(half.calm > 0.3 && half.calm < 0.7, "{setting:?}: {} at 250 ms of a calm that began at 0", half.calm);
        assert_eq!(half.fade, 1.0, "{setting:?}: and the picture is not dissolving");
        // And it has come to the conversation's strength when the half second is over, with its name: it stays.
        pass(cx, Duration::from_millis((CALM_SECONDS * 500.0) as u64 + 60));
        cx.update_window(handle, |_, window, cx| {
            let calm = frame(&view, window, cx).unwrap_or_else(|| panic!("{setting:?}: still drawn after the half second"));
            assert_eq!((calm.calm, calm.fade), (1.0, 1.0), "{setting:?}: calmed and whole");
            assert!(box_of(MARK).is_some(), "{setting:?}: and its name stays");
            assert!(field_painted().is_none() && box_of(FIELD_MARK).is_none(), "{setting:?}: the letters are not drawn in its place");
        })
        .unwrap();
        // It stays as the time goes by.
        pass(cx, Duration::from_secs(30));
        cx.update_window(handle, |_, window, cx| assert!(frame(&view, window, cx).is_some_and(|painted| painted.calm == 1.0), "{setting:?}: and it is drawn still")).unwrap();
    }
}

#[gpui_kit::test]
fn a_thread_that_has_messages_paints_every_picture_of_the_list_at_its_calm_and_none_of_the_letters(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for setting in drawn_here() {
        let (_guard, handle, _terminal, view) = slash_window(cx, first_message());
        let _chosen = Chosen::new(&setting);
        key_to_the_field(cx, handle, &view);
        let before = (FRAMES.with(Cell::get), FIELD_FRAMES.with(Cell::get));
        cx.update_window(handle, |_, window, cx| {
            let painted = picture(&view, window, cx, 1440.0, 900.0).unwrap_or_else(|| panic!("{setting:?}: a Thread with a message has it"));
            assert_eq!(painted.calm, 1.0, "{setting:?}: at the conversation's strength from its first frame, with no ramp from the empty room's");
            assert!(box_of(MARK).is_some(), "{setting:?}: it is known by its name");
        })
        .unwrap();
        assert!(FRAMES.with(Cell::get) > before.0, "{setting:?}: frames of the picture were painted");
        assert_eq!(FIELD_FRAMES.with(Cell::get), before.1, "{setting:?}: no frame of the letters was painted");
    }
}

#[gpui_kit::test]
fn aurora_drifts_with_the_clock_and_keeps_where_it_was_when_the_pane_cannot_move(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(ThreadBackground::Aurora);
    key_to_the_field(cx, handle, &view);
    let first = cx.update_window(handle, |_, window, cx| picture(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is drawn");
    assert_eq!(first.seconds, 0.0, "it is born at the moment 0");
    assert!(asleep(cx, &view), "and a task is asleep for its next tick");
    // Fifteen seconds on its own clock (it rests at twenty): it has drifted.
    pass(cx, Duration::from_secs(15));
    let later = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    assert!((14.0..=16.0).contains(&later.seconds), "it is fifteen seconds into its life: {}", later.seconds);
    assert_ne!(later.plan, first.plan, "it has drifted");
    // The keyboard goes elsewhere: the picture is the one it had, and not the moment 0.
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| window.focus(&elsewhere, cx)).unwrap();
    cx.run_until_parked();
    let kept = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn still");
    assert!(!asleep(cx, &view), "a pane that has not the keyboard has no task");
    assert_eq!((kept.seconds, &kept.plan), (later.seconds, &later.plan), "it keeps where it was, and does not jump back");
    // The keyboard comes back: it goes on from there.
    key_to_the_field(cx, handle, &view);
    pass(cx, Duration::from_secs(3));
    let again = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    assert!(again.seconds >= later.seconds + 2.0, "it goes on: {} after {}", again.seconds, later.seconds);
    assert!(asleep(cx, &view), "and a task is asleep again");
    // The window goes behind another: the same, and it comes back to the front where it was.
    let (other, _other_view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    assert!(!cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap(), "the first window is behind the second");
    let behind = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn still");
    assert!(!asleep(cx, &view), "a window behind another has no task");
    assert_eq!((behind.seconds, &behind.plan), (again.seconds, &again.plan), "it keeps where it was, and does not jump back");
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| assert!(frame(&view, window, cx).is_some())).unwrap();
    assert!(asleep(cx, &view), "in front it moves again");
}

#[gpui_kit::test]
fn the_dots_follow_the_pointer_and_ask_for_frames_thirty_times_a_second_at_the_most(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(ThreadBackground::Dots);
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    // Two seconds go by, the light has come up, and no pointer has been over the pane: no dot is lit.
    pass(cx, Duration::from_secs(2));
    let rest = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    assert_eq!(rest.pointer, None, "the pointer has not been over the pane");
    assert!(rest.awake > 0.9, "the person is at the window: {}", rest.awake);
    // The pointer comes over the room: the next frame has the dots near it up and the rest as they were.
    let before = followed();
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 700.0, 300.0)).unwrap();
    assert_eq!(followed() - before, 1, "the first move over the pane asks for a frame");
    let near = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    let (x, y) = near.pointer.expect("the frame knows where the pointer is");
    assert!((x - 700.0).abs() < 0.01 && (y - 300.0).abs() < 0.01, "at the place that it moved to: {x} {y}");
    let (lit, far) = brightest(&near, (700.0, 300.0), 40.0, 200.0);
    let (_, rest_far) = brightest(&rest, (700.0, 300.0), 40.0, 200.0);
    assert!(lit > 2.0 * far, "the dots at the pointer are up: {lit:.4} against {far:.4} far from it");
    assert_eq!(far, rest_far, "and the ones far from it are as they were");
    // A hand reports itself ninety times a second: twenty moves in one instant ask for one frame, and a move asks again once a thirtieth of a second has gone by.
    pass(cx, Duration::from_millis(100));
    let before = followed();
    cx.update_window(handle, |_, window, cx| (0..20).for_each(|step| move_pointer(window, cx, 400.0 + step as f32 * 7.0, 300.0))).unwrap();
    assert_eq!(followed() - before, 1, "twenty moves in one instant ask for one frame");
    pass(cx, Duration::from_millis(20));
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 560.0, 310.0)).unwrap();
    assert_eq!(followed() - before, 1, "a move 20 ms after is too soon to ask again");
    pass(cx, Duration::from_millis(20));
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 570.0, 312.0)).unwrap();
    assert_eq!(followed() - before, 2, "and one 40 ms after asks again");
    // The pointer goes out of the pane: one frame at once, with the dots as they rest.
    pass(cx, Duration::from_millis(100));
    let before = followed();
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, -40.0, -40.0)).unwrap();
    assert_eq!(followed() - before, 1, "going out of the pane asks for the frame that puts the dots back");
    let gone = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    assert_eq!(gone.pointer, None, "no pointer is over the pane");
    assert_eq!(gone.plan, rest.plan, "the dots are as they rest");
}

#[gpui_kit::test]
fn a_pane_that_has_not_the_keyboard_does_not_follow_the_pointer_and_is_not_asked_to_draw_for_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(ThreadBackground::Dots);
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.focus(&elsewhere, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    let (before, asked) = (followed(), field_asks());
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 700.0, 300.0)).unwrap();
    assert_eq!((followed(), field_asks()), (before, asked), "a pane that stands still is not asked to draw for a pointer");
    let still = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("it is drawn");
    assert_eq!((still.pointer, still.awake), (None, 0.0), "and its dots do not know where the pointer is");
}

#[gpui_kit::test]
fn a_change_of_the_setting_takes_the_one_away_and_brings_the_other_in_at_the_next_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    // The field's own record and name, and this layer's.
    let state = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let painted = frame(&view, window, cx);
            (field_painted().is_some(), box_of(FIELD_MARK).is_some(), painted.is_some(), box_of(MARK).is_some())
        })
        .unwrap()
    };
    cx.update_window(handle, |_, window, cx| assert!(picture(&view, window, cx, 1440.0, 900.0).is_none())).unwrap();
    assert_eq!(state(cx), (true, true, false, false), "glyphs: the field and none of the others");
    for setting in drawn_here() {
        let _chosen = Chosen::new(&setting);
        assert_eq!(state(cx), (false, false, true, true), "{setting:?}: the picture and not the field, each with its own name");
        assert!(asleep(cx, &view), "{setting:?}: it moves by the same clock");
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
        assert_eq!(state(cx), (true, true, false, false), "glyphs again: the field is back and the other's name is gone");
    }
    let _chosen = Chosen::new(ThreadBackground::Dusk);
    assert_eq!(state(cx), (false, false, true, true));
    // Turned to plain while one is on, it is simply gone: no dissolve and no task.
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    assert_eq!(state(cx), (false, false, false, false), "plain: nothing is drawn, in that very frame");
    assert!(!on(cx, &view) && !asleep(cx, &view), "no task is made for nothing");
}

/// What the file says of the projects' own backgrounds, taken away when the guard goes (a slot that a test leaves is the next test's).
struct ProjectsSay;

impl ProjectsSay {
    fn new(text: &str) -> ProjectsSay {
        let config = crate::config::Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        crate::chat_ui::set_thread_projects(&config);
        ProjectsSay
    }
}

impl Drop for ProjectsSay {
    fn drop(&mut self) {
        crate::chat_ui::set_thread_projects(&crate::config::Config::default());
    }
}

#[gpui_kit::test]
fn a_thread_in_a_project_that_says_a_background_draws_it_and_a_thread_in_another_draws_the_setting(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let _chosen = Chosen::new(ThreadBackground::Off);
    // The folders are whole paths of the system that runs the test (`C:\work\alpha` on Windows): a path with no drive is no whole path there and no table holds for it.
    let alpha = crate::testkit::whole("/work/alpha");
    let _says = ProjectsSay::new(&format!("thread_background = \"off\"\n[projects.\"{}\"]\nthread_background = \"aurora\"\n", crate::testkit::in_toml(std::path::Path::new(&alpha))));
    terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from(crate::testkit::whole("/work/alpha/src"))));
    cx.update_window(handle, |_, window, cx| {
        assert!(picture(&view, window, cx, 1440.0, 900.0).is_some(), "the project says Aurora: the Thread in its folder draws it though the setting is plain");
        assert!(box_of(MARK).is_some(), "and it is known by its name as any of the list is");
    })
    .unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from(crate::testkit::whole("/work/beta"))));
    cx.update_window(handle, |_, window, cx| {
        assert!(picture(&view, window, cx, 1440.0, 900.0).is_none(), "another project says nothing: the setting, which is plain, and nothing is drawn");
        assert!(box_of(MARK).is_none(), "and no name of a picture stands");
    })
    .unwrap();
}
