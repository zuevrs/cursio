//! The creature in the corner of the empty Thread (`mascot`), in a window: where it stands and where it does not, what it paints, how it moves
//! by the clock and when it rests. No agent runs: the Thread is told by hand. The creature lives by the executor's clock, the one that the task
//! that wakes it sleeps by, and a test steps that clock by hand.
//!
//! What the layer painted is read from the record that it leaves for the tests (`paint::LAST`: its box, its state, the quads and paths that it
//! handed to the window and the two colours), and where a test says that the window was given those quads it reads them back from the scene
//! (`Window::painted_quads`), so that the record cannot say something that the screen was not given.

use super::agent_sheet::{open as open_agent_sheet, resize, thread_of};
use super::menus_and_slash::slash_window;
use super::omp_sheet_kit::{as_omp, close_sheet, open_sheet, StandInOmp};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat_ui::mascot::engine::{self, REST_CORNER};
use crate::chat_ui::mascot::paint::{thickness, Painted, CLEAR, LAST, MARK};
use crate::chat_ui::mascot::rhythm::tick_of;
use crate::layout::Rect;
use crate::widgets;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// What a person does to the window, for the tests that say what wakes the creature.
type Input = dyn Fn(&mut Window, &mut App);

/// The pane's id in these windows (`chat_window` makes pane 3), which is the seed of the creature's schedule.
const SEED: u64 = 3;

/// The steps that time goes by in: finer than a tick of the creature's clock (a fifteenth of a second).
const STEP: Duration = Duration::from_millis(20);

/// The creature alone. The tests of this file count the frames that the Thread asks for and say that each of them is the creature's, and the field of
/// letters behind it (`glyph_field`, which asks for frames of its own at the same moments of rest and of wake) would be a second reason for them: it is
/// turned off here, as a person can, and the field's own window tests are in `glyph_field.rs`. (A test is a thread of its own, so the setting needs no
/// guard.)
pub(super) fn creature_alone() -> widgets::TestStepClockGuard {
    crate::chat_ui::set_thread_background(crate::config::ThreadBackground::Off);
    widgets::step_clock_in_test()
}

/// What the creature painted in the last frame: none where it painted nothing.
pub(super) fn painted() -> Option<Painted> {
    LAST.with(|last| last.borrow().clone())
}

/// What an agent that is up says; the Thread that it makes is the plain empty one (`chat_window` has said it already for the pane).
fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The first message of a Thread, as the window hears it.
pub(super) fn first_message() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The window at `width` by `height`, drawn until it settles, and what the creature painted in the last of the frames.
pub(super) fn sized(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, height: f32) -> Option<Painted> {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
    painted()
}

/// Time goes by on the executor's clock, which the creature lives by (it goes from one due timer to the next inside one advance, and a frame
/// that a task asks for is drawn at the time that the task was set for). The window's own animations are pinned and move with it.
pub(super) fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    widgets::advance_clock(by);
    cx.run_until_parked();
}

/// How many times the Thread has asked for a frame (`cx.notify`): a window draws a view that was told so, and none that was not. Keep the
/// second half alive for as long as the count is read.
fn asked_for_frames(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<Cell<u32>>, gpui_kit::Subscription) {
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    let watching = cx.update(|cx| cx.observe(view, move |_, _| count.set(count.get() + 1)));
    (asked, watching)
}

/// What the creature painted while `span` went by in steps of `STEP`, for each frame that the Thread asked for (and no other is drawn, as a
/// window that is not told to draw draws none): the time since the creature came on the screen, `at`, and what it painted.
fn live(cx: &mut TestAppContext, handle: AnyWindowHandle, asked: &Cell<u32>, at: &mut Duration, span: Duration) -> Vec<(Duration, Option<Painted>)> {
    let end = *at + span;
    let mut frames = Vec::new();
    while *at < end {
        let before = asked.get();
        pass(cx, STEP);
        *at += STEP;
        if asked.get() != before {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
            frames.push((*at, painted()));
        }
    }
    frames
}

/// The window is in front and the keyboard is in the field, as it is for a person who has clicked it: the pane is the one that has it. (A
/// window of the test platform is not in front until something brings it, and it is told so when the executor has run.)
pub(super) fn key_to_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Whether a task is asleep for the creature.
fn asleep(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).mascot.is_asleep())
}

/// How many inputs the creature has been told of.
fn inputs(cx: &mut TestAppContext, view: &Entity<ChatView>) -> u32 {
    cx.update(|cx| view.read(cx).mascot.inputs())
}

/// Where a named box was drawn in the last frame: x, y, width, height.
fn box_of(name: &str) -> Option<(f32, f32, f32, f32)> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// Whether a quad of the painted scene lies in a box of points (to the third of a point that the device pixels snap an edge by).
pub(super) fn inside(bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>, scale: f32, (x, y, w, h): (f32, f32, f32, f32)) -> bool {
    let points = |value: gpui_kit::ScaledPixels| f64::from(value) as f32 / scale;
    let (left, top) = (points(bounds.origin.x), points(bounds.origin.y));
    let (right, bottom) = (points(bounds.origin.x + bounds.size.width), points(bounds.origin.y + bounds.size.height));
    left >= x - 0.34 && top >= y - 0.34 && right <= x + w + 0.34 && bottom <= y + h + 0.34
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes
/// its window first (the lock that the window tests share) and only then turns motion off: another test that is running would lose its motion.
pub(super) fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn a_plain_empty_thread_has_the_creature_in_its_lower_right_corner_under_everything_and_it_takes_no_room(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let creature = sized(&view, window, cx, 1440.0, 900.0).expect("a wide pane has the creature in its corner");
        assert_eq!(creature.at, engine::corner_box(Rect::new(0.0, 0.0, 1440.0, 900.0)));
        assert_eq!((creature.at.w, creature.at.h), (79.0, 96.0));
        assert_eq!((1440.0 - creature.at.right(), 900.0 - creature.at.bottom()), (32.0, 44.0), "32 points from the right edge and 44 over the foot");
        assert_eq!(creature.state, engine::state_at(0.0, SEED), "it comes in the picture that its schedule has at its first moment");
        assert!((100..=200).contains(&creature.quads) && creature.paths == 2, "{} quads and {} paths", creature.quads, creature.paths);
        assert_eq!((creature.drawing.quads.len(), creature.drawing.eyes.len()), (creature.quads, creature.paths));

        // It takes no room: the block of the room is as high over as under it, as it is where there is no creature (`new_room`).
        let room = box_of("chat-state-room").expect("the room of the empty Thread is drawn");
        let (over, under) = (room.1, 900.0 - (room.1 + room.3));
        assert!((over - under).abs() <= 1.5, "{over} over the block and {under} under it: {room:?}");

        // Its box is clear of what the room drew, by the clearance, in one direction at least.
        let at = creature.at;
        for name in ["chat-field", "chat-new-folder", "chat-new-agent"] {
            let Some((x, y, w, h)) = box_of(name) else { continue };
            let apart = at.x - (x + w) >= CLEAR || x - at.right() >= CLEAR || at.y - (y + h) >= CLEAR || y - at.bottom() >= CLEAR;
            assert!(apart, "{name} at {:?} is within {CLEAR} points of the creature at {at:?}", (x, y, w, h));
        }

        // The window was given those quads, in the quiet text's colour and inside its box, and gave the field's own after them.
        let scale = window.scale_factor();
        let mut quads = window.painted_quads();
        // Quads of one layer share an order, and the scene keeps them as they were painted: the stable sort is the way that they are laid.
        quads.sort_by_key(|quad| quad.order);
        let box_points = (at.x, at.y, at.w, at.h);
        let ours: Vec<usize> = (0..quads.len()).filter(|&ix| quads[ix].background.as_solid() == Some(creature.ink) && inside(quads[ix].bounds, scale, box_points)).collect();
        assert_eq!(ours.len(), creature.quads, "the scene holds the quads of the creature");
        let field = box_of("chat-field").expect("the field is drawn");
        let theirs = (0..quads.len()).find(|&ix| inside(quads[ix].bounds, scale, field)).expect("the field paints quads");
        let last_of_ours = *ours.last().unwrap();
        assert!(last_of_ours < theirs, "the creature is the first thing painted of the room: its last quad is the {last_of_ours}th painted, the field's first the {theirs}th");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_creature_is_the_themes_quiet_text_with_its_eyes_in_the_ground_for_cursio_dark_cursio_light_and_tokyo_night(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let tokyo = Theme::from_scheme(crate::theme::schemes::find("tokyo-night").expect("a scheme of the list"));
    for (look, theme) in [("Cursio Dark", Theme::new(Appearance::Dark)), ("Cursio Light", Theme::new(Appearance::Light)), ("Tokyo Night", tokyo)] {
        cx.update(|cx| view.update(cx, |view, cx| view.set_theme(theme, cx)));
        cx.update_window(handle, |_, window, cx| {
            let creature = sized(&view, window, cx, 1440.0, 900.0).unwrap_or_else(|| panic!("{look}: the corner has the creature"));
            assert_eq!(creature.ink, theme.text_dim, "{look}: the body is in the theme's dim text, whatever the look");
            assert_eq!(creature.ground, crate::chat_ui::pane(theme), "{look}: the eyes are cut out in the pane's ground");
            assert_ne!(creature.ink, creature.ground, "{look}: and the two are told apart");
            // The look is the ground's: the white creature on a dark scheme, the black one on a light one. Their cells are not the same.
            let dark = theme.appearance == Appearance::Dark;
            assert_eq!(creature.drawing, crate::chat_ui::mascot::paint::drawing(engine::figure(dark), creature.state, creature.at), "{look}: the drawing is the look of its ground");
            // And the window holds the quads, all of that one colour, with no literal colour and no opacity in them.
            let (scale, quads) = (window.scale_factor(), window.painted_quads());
            let box_points = (creature.at.x, creature.at.y, creature.at.w, creature.at.h);
            let inked = quads.iter().filter(|quad| inside(quad.bounds, scale, box_points)).collect::<Vec<_>>();
            assert_eq!(inked.len(), creature.quads, "{look}: every quad in the creature's box is one of its own");
            assert!(inked.iter().all(|quad| quad.background.as_solid() == Some(creature.ink)), "{look}: and each is the dim text's colour exactly");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_first_message_takes_the_creature_away_in_the_frame_that_it_comes_and_its_task_with_it(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "it is there before the message")).unwrap();
    assert!(asleep(cx, &view), "and a task is asleep for its next change");
    // One frame, and no time goes by. Mended to the new fact (F06, b2019): the creature of the room is gone in this frame, with its task and its name, and that is all this
    // pins; it used to be gone from the screen with them, and goes out over 150 ms now as a picture of its own (`mascot_leaves.rs`).
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(painted().is_none(), "the creature of the room is gone in the frame that the message comes in");
    })
    .unwrap();
    assert!(!asleep(cx, &view), "and the task is called off with it");
    // It stays gone as the time goes by, and a frame asked for is not drawn with it.
    pass(cx, Duration::from_secs(30));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_omp_sheet_takes_the_creature_away_and_putting_it_away_brings_it_back(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    as_omp(cx, handle, &terminal);
    key_to_the_field(cx, handle, &view);
    resize(cx, handle, 1440.0, 900.0);
    assert!(painted().is_some(), "omp's empty Thread has the creature as the others do");
    let omp = StandInOmp::new();
    open_sheet(cx, handle, &view, omp.runner());
    assert!(painted().is_none(), "with omp's sheet up the layer is not made");
    assert!(!asleep(cx, &view), "and no task is asleep for it");
    close_sheet(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_some(), "and it is back when the sheet is put away");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sheet_of_another_agent_takes_the_creature_away_and_putting_it_away_brings_it_back(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let home = TestHome::new("creature-under-the-sheet");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    key_to_the_field(cx, handle, &view);
    resize(cx, handle, 1440.0, 900.0);
    assert!(painted().is_some(), "the empty Thread of Codex has the creature");
    open_agent_sheet(cx, handle, &view);
    assert!(painted().is_none(), "with the sheet of the agent up the layer is not made");
    assert!(!asleep(cx, &view), "and no task is asleep for it");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close_settings(window, cx));
        window.render_frame(cx);
        assert!(painted().is_some(), "and it is back when the sheet is put away");
    })
    .unwrap();
}

#[gpui_kit::test]
fn while_the_agent_starts_the_creature_is_in_the_corner_from_the_first_frame_and_stays_when_the_agent_is_up(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    // `Reset` and a `Hello` that is not ready: the program has been asked for and has not said it is up.
    let starting = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }];
    let (_guard, handle, terminal, view) = slash_window(cx, starting);
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        // Mended by fix369 (his A754, «почему анимация в треде появляется не сразу, а только когда прогрузится агент»): this pinned that the corner is the
        // start's and has no creature in it until the agent is up. The room of a Thread in which nothing was said is alive from its first frame, with the field of
        // letters behind it (`glyph_field`) and the creature in its corner where the corner is free.
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "the creature is in the corner from the first frame of the start");
        // Mended by build81 b3 and again by build240 (his A709): the line of the start comes two seconds after the start began (`live_line::START_AFTER`),
        // so the first frame says nothing; the line is there once it has come, and the creature stands in the corner beside it, before and after.
        assert!(box_of("chat-starting").is_none(), "the first frame of the start has no line yet");
        widgets::advance_clock(crate::chat_ui::live_line::START_AFTER);
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "and it is in the corner when the line has come");
        assert!(box_of("chat-starting").is_some(), "this is the start: its line is drawn");
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello()], cx));
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "the creature is there when the agent is up");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_creature_stands_where_the_room_leaves_the_corner_free_and_not_where_it_would_meet_it(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        // The sizes that the owner's brief names: wide and short has it, a phone's size does not.
        assert!(sized(&view, window, cx, 1440.0, 400.0).is_some(), "1,440 by 400: the column is beside the corner");
        // Mended to the new fact (fix394, his A801): the three starters hung under the field of this agent (it told no commands) down to the corner's rows, so at a phone's
        // width the creature was hidden at 410 by 500; the room ends at the field now, and the corner is free from 420 (measured: 410 by 410 has none, 410 by 420 has it).
        assert!(sized(&view, window, cx, 410.0, 380.0).is_none(), "410 by 380: the field stands in the corner's rows");
        assert!(sized(&view, window, cx, 410.0, 460.0).is_some(), "410 by 460: the field ends over the corner, 24 points clear of it, and nothing hangs under the field");
        // In a short pane the room reaches the creature's rows and the width decides: the box is clear of the column from 1,050 points.
        assert!(sized(&view, window, cx, 1050.0, 300.0).is_some(), "1,050 by 300: the column ends 24 points from the box");
        assert!(sized(&view, window, cx, 1049.0, 300.0).is_none(), "and a point less is too near");
        // In a tall pane the corner is under the room and the width does not matter.
        assert!(sized(&view, window, cx, 410.0, 900.0).is_some(), "410 by 900: the field ends well over the corner");
        // A pane too short for the box in it does not have it.
        assert!(sized(&view, window, cx, 1440.0, 160.0).is_none(), "160 high: there is no room for 96 over 44 with the clearance under the top");
        // And it is there again at once when the pane is as it was, drawn from where it comes (one creature, not two).
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_creature_that_the_room_hides_asks_for_no_frames_and_a_wake_that_finds_it_hidden_does_not_draw_it(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    // Mended to the new fact (fix394): 410 by 380 is a size where the field stands in the corner's rows (410 by 500 was, while the starters hung under it).
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 410.0, 380.0).is_none())).unwrap();
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::ZERO;
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert!(frames.is_empty(), "no frame was asked for in 30 s for a creature that is not drawn: {} of them", frames.len());
    assert!(!asleep(cx, &view), "and the task that was asleep woke and was not set again");
    // The pane grows: the creature has had no input for 30 s, so it is drawn at rest, and the first thing that is done wakes it.
    let back = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is drawn again");
    assert_eq!(back.state, REST_CORNER);
    assert!(!asleep(cx, &view), "at rest it has no task");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(700.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(asleep(cx, &view), "the pointer moved: the creature that is drawn again has its task again");
}

#[gpui_kit::test]
fn the_creature_lives_the_engines_schedule_while_the_window_is_in_front_and_the_field_has_the_keyboard(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let first = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("the creature is in the corner");
    assert_eq!(first.state, engine::state_at(0.0, SEED));
    assert!(asleep(cx, &view), "a creature that may move has one task asleep, until its next change");
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::ZERO;
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(19));
    // About a frame in four of the fifteen ticks of a second, as the study counted (87 a minute).
    assert!((10..=60).contains(&frames.len()), "{} frames in 19 s", frames.len());
    assert_eq!(asked.get() as usize, frames.len(), "and one frame was drawn for each time that the Thread was asked: nothing else asked");
    // The frames are the engine's own changes of the picture and no others: the window was asked at each of them once.
    let (mut changes, mut when) = (0, 0.0_f32);
    while let Some(next) = engine::next_change(when, SEED).filter(|&next| next <= 19.0) {
        changes += 1;
        when = next;
    }
    assert_eq!(frames.len(), changes, "one frame for each of the {changes} changes that the schedule has in 19 s");
    let mut blinked = false;
    for (when, frame) in &frames {
        let frame = frame.as_ref().unwrap_or_else(|| panic!("at {when:?} the creature is drawn"));
        assert_eq!(frame.state, engine::state_at(tick_of(when.as_secs_f32()), SEED), "at {when:?} what is painted is the engine's picture of that tick");
        assert!((100..=200).contains(&frame.quads) && frame.paths == 2, "at {when:?}: {} quads and {} paths", frame.quads, frame.paths);
        blinked |= frame.state.open < 0.6;
    }
    assert!(blinked, "an eye was shut in 19 s: a blink is never more than 7 seconds away");
    assert!(asleep(cx, &view), "and there is still a task asleep for the next change");
}

#[gpui_kit::test]
fn a_blink_that_is_at_its_middle_draws_each_eye_as_a_dash_of_three_points_or_less(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    // The first tick at which this pane's eyes are shut, from the schedule itself (the creature is drawn at ticks, and a blink's middle that
    // falls between two of them is not drawn at all), and the clock taken there.
    let tick = |k: u32| k as f32 / engine::TICKS_A_SECOND as f32;
    let shut = (0..19 * engine::TICKS_A_SECOND).map(tick).find(|&t| engine::state_at(t, SEED).open <= 0.081).expect("the eyes are shut at a tick in 19 s");
    let to = Duration::from_secs_f32(shut);
    pass(cx, to);
    let frame = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            painted()
        })
        .unwrap()
        .expect("the creature is drawn at that time");
    assert!(frame.state.open <= 0.1, "the eyes are shut: {:?}", frame.state);
    let lean = engine::figure(true).lean;
    for eye in &frame.drawing.eyes {
        let dash = thickness(eye, lean);
        assert!(dash <= 3.0, "a shut eye is {dash} points thick");
    }
    assert_eq!(frame.paths, 2, "and it is still two paths");
}

#[gpui_kit::test]
fn after_twenty_seconds_without_input_it_rests_once_and_asks_for_no_more_frames_and_each_kind_of_input_wakes_it(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::ZERO;

    // 21 seconds of nobody: it moves, and then it is the rest frame, once.
    let moving = live(cx, handle, &asked, &mut at, Duration::from_secs(21));
    assert!(moving.len() >= 10, "it moved: {} frames", moving.len());
    let (last_at, last) = moving.last().expect("frames");
    assert!(*last_at >= Duration::from_secs(20) - STEP * 2, "the last frame is the one at the rest: at {last_at:?}");
    assert_eq!(last.as_ref().expect("drawn").state, REST_CORNER, "and it is the corner's rest frame");
    assert!(moving.iter().filter(|(_, frame)| frame.as_ref().is_some_and(|frame| frame.state == REST_CORNER)).count() >= 1);
    assert!(!asleep(cx, &view), "and no task is asleep: the creature is waiting for a person");

    // 60 more seconds of nobody: the Thread asks for nothing.
    let quiet = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
    assert!(quiet.is_empty(), "no frame was asked for in 60 s of quiet: {} of them", quiet.len());
    assert!(!asleep(cx, &view));

    // Each kind of input wakes it, and it goes on for another twenty seconds, and rests again.
    let wake: [(&str, &Input); 3] = [
        ("a key", &|window, cx| window.press("x", cx)),
        ("the pointer over the pane", &|window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(700.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
        }),
        ("a scroll over the pane", &|window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                    position: gpui_kit::point(px(700.0), px(300.0)),
                    delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(40.0))),
                    modifiers: gpui_kit::Modifiers::none(),
                    touch_phase: gpui_kit::TouchPhase::Moved,
                    source: gpui_kit::ScrollSource::Pointer,
                }),
                cx,
            );
        }),
    ];
    for (what, input) in wake {
        let (before, heard) = (asked.get(), inputs(cx, &view));
        cx.update_window(handle, |_, window, cx| input(window, cx)).unwrap();
        cx.run_until_parked();
        assert!(inputs(cx, &view) > heard, "{what} was heard by the pane: {heard} inputs before and {} after", inputs(cx, &view));
        assert!(asked.get() > before, "{what} asked for a frame: the creature was resting");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        let woken = painted().unwrap_or_else(|| panic!("{what}: the creature is drawn"));
        // Its clock did not stop at the rest: what it shows is its schedule's picture of this very time, and a task is asleep for the next.
        assert_eq!(woken.state, engine::state_at(at.as_secs_f32(), SEED), "{what}: the picture of its time");
        assert!(asleep(cx, &view), "{what}: it moves again, with a task asleep: the input was heard");
        let again = live(cx, handle, &asked, &mut at, Duration::from_secs(21));
        assert!(again.len() >= 10, "{what}: it moved for the next twenty seconds: {} frames", again.len());
        assert_eq!(again.last().unwrap().1.as_ref().expect("drawn").state, REST_CORNER, "{what}: and it rests again");
        assert!(!asleep(cx, &view), "{what}: with no task");
    }
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_creature_is_drawn_at_rest_and_no_timer_is_made(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let creature = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is drawn still");
        assert_eq!(creature.state, REST_CORNER, "at rest");
        assert!(!asleep(cx, &view), "and no task is made");
        let (asked, _watching) = asked_for_frames(cx, &view);
        let mut at = Duration::ZERO;
        let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
        assert!(frames.is_empty(), "a minute goes by and nothing asks for a frame: {} of them", frames.len());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .unwrap();
        assert_eq!(painted().expect("drawn").state, REST_CORNER, "and it is the same creature a minute after");
        assert!(!asleep(cx, &view));
    });
    // The window is in front and has the keyboard, so it was motion that was missing: with it back, a minute of quiet later the creature is
    // at rest and the first thing that the person does wakes it, and it moves.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .unwrap();
    assert!(!asleep(cx, &view), "a minute without an input is a creature at rest, with motion or without it");
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(700.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(asleep(cx, &view), "the pointer moved: the same creature moves when motion is on again, with a task asleep");
}

#[gpui_kit::test]
fn a_pane_that_has_not_the_keyboard_stands_at_rest_with_no_task_and_moves_when_it_has_it(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    // The window is in front and the keyboard is somewhere else: another control of the window has it.
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.focus(&elsewhere, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let creature = cx.update_window(handle, |_, window, cx| {
        assert!(window.is_window_active(), "the window is in front: only the keyboard is not in the pane");
        sized(&view, window, cx, 1440.0, 900.0)
    })
    .unwrap()
    .expect("it is drawn");
    assert_eq!(creature.state, REST_CORNER, "a pane that does not have the keyboard stands at rest");
    assert!(!asleep(cx, &view), "and no task is made for it");
    // The keyboard comes to it: the next frame lets it move.
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "with the keyboard it moves: a task is asleep");
}

/// What a window that is not in front is: another window opened over it. It has nothing in it.
struct Elsewhere;

impl Render for Elsewhere {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_stands_at_rest_and_moves_when_it_comes_to_the_front(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    assert!(cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap(), "the window is in front");
    assert!(asleep(cx, &view), "in front, with the keyboard: it moves");
    // Another window comes over it.
    let (other, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    let in_front = cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap();
    assert!(!in_front, "the first window is behind the second");
    let keyboard = cx.update_window(handle, |_, window, cx| view.read(cx).focus.contains_focused(window, cx)).unwrap();
    assert!(keyboard, "and its field still has the keyboard of its own window: only the window is not in front");
    let creature = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is drawn still");
    assert_eq!(creature.state, REST_CORNER, "a window behind another stands at rest");
    assert!(!asleep(cx, &view), "with no task made");
    // It comes to the front again.
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "in front it moves again");
    let _ = other;
}

#[gpui_kit::test]
fn a_script_knows_the_creature_by_its_box_while_it_stands_and_by_nothing_in_the_frame_that_it_does_not(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let k = crate::scale::factor();
    cx.update_window(handle, |_, window, cx| {
        let creature = sized(&view, window, cx, 1440.0, 900.0).expect("a wide pane has the creature in its corner");
        let (x, y, w, h) = box_of(MARK).expect("it is known by its name while it stands");
        let at = creature.at;
        for (got, want, what) in [(x, at.x * k, "left"), (y, at.y * k, "top"), (w, at.w * k, "width"), (h, at.h * k, "height")] {
            assert!((got - want).abs() < 0.01, "the {what} of the name is the box of the creature: {got} and {want}");
        }
        // A pane that the creature does not fit in has no creature, and none of its name, in the frame that it is made small (mended in fix394: 410 by 380, which the
        // field stands in the corner's rows of; 410 by 500 was such a size while the starters hung under the field).
        assert!(sized(&view, window, cx, 410.0, 380.0).is_none());
        assert!(box_of(MARK).is_none(), "410 by 380: no creature is drawn and the name is gone with it");
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some());
        assert!(box_of(MARK).is_some(), "and it is known again when the pane is as it was");
        // The first message takes the name away in the frame that it comes in, as it takes the creature of the room (what goes out over 150 ms after that is a picture with no
        // name: F06, `mascot_leaves.rs`).
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(painted().is_none(), "the creature is gone in the frame that the message comes in");
        assert!(box_of(MARK).is_none(), "and the name is gone with it, in that frame");
    })
    .unwrap();
}

/// A script that says `active yes` or `active no` is believed by the creature as by the rest of the window (`notify::window_active`): an offscreen
/// window is never in front for the system, and without this a scripted run of `CURSIO_MOTION=step` could not see the creature move at all.
#[gpui_kit::test]
fn a_script_that_pretends_the_window_is_in_front_or_behind_is_believed_and_one_that_stops_pretending_leaves_it_to_the_window(cx: &mut TestAppContext) {
    struct Unpretend;
    impl Drop for Unpretend {
        fn drop(&mut self) {
            crate::notify::pretend_active(None);
        }
    }
    let _unpretend = Unpretend;
    let _clock = creature_alone();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let (other, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    let draw = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    draw(cx);
    assert!(!asleep(cx, &view), "behind another window it stands at rest");
    crate::notify::pretend_active(Some(true));
    draw(cx);
    assert!(asleep(cx, &view), "a script that says `active yes` has it move in the window that is behind");
    crate::notify::pretend_active(Some(false));
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    draw(cx);
    assert!(!asleep(cx, &view), "and `active no` has it rest in the window that is in front");
    crate::notify::pretend_active(None);
    draw(cx);
    assert!(asleep(cx, &view), "and a script that stops pretending leaves it to the window: in front, it moves");
    let _ = other;
}
