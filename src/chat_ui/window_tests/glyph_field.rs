//! The field of letters behind the room of an empty Thread (`glyph_field`), in a window: where it is and where it is not, when it asks the window for a
//! frame and when it asks for none. No agent runs: the Thread is told by hand. The field lives by the executor's clock, the one that the task which wakes it
//! sleeps by, and a test steps that clock by hand.
//!
//! The text system of a test lays out no glyphs, so what the layer painted is read from the record that it leaves for the tests (`paint::LAST`: its box, the
//! moment it drew, how much of it showed and how many cells stood and were lit), not from the scene.

use super::agent_sheet::{open as open_agent_sheet, resize, thread_of};
use super::menus_and_slash::slash_window;
use super::omp_field_stays::{hello as omp_hello, omp_window, Begins};
use super::omp_sheet_kit::{as_omp, close_sheet, open_sheet, StandInOmp};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat_ui::glyph_field::engine::{Moment, TICKS_A_SECOND};
use crate::chat_ui::glyph_field::paint::{Painted, FRAMES, LAST, MARK, MIN_WIDTH};
use crate::chat_ui::glyph_field::rhythm::{ASKED, DISSOLVE, FALL, REST_AFTER, RISE};
use crate::config::{AgentIcons, ThreadBackground};
use crate::layout::Rect;
use crate::widgets;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// What a person does to the window, for the tests that say what wakes the field.
type Input = dyn Fn(&mut Window, &mut App);

/// The steps that time goes by in: finer than a tick of the field's clock (a twelfth of a second).
pub(super) const STEP: Duration = Duration::from_millis(20);

/// What the field painted in the last frame: none where it painted nothing.
pub(super) fn painted() -> Option<Painted> {
    LAST.with(|last| last.borrow().clone())
}

/// What an agent that is up says; the Thread that it makes is the plain empty one.
fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The first message of a Thread, as the window hears it.
pub(super) fn first_message() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The window at `width` by `height`, drawn until it settles, and what the field painted in the last of the frames.
pub(super) fn sized(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, height: f32) -> Option<Painted> {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
    painted()
}

/// Time goes by on the executor's clock, which the field lives by, and on the window's own (its animations are pinned and move with it).
pub(super) fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    widgets::advance_clock(by);
    cx.run_until_parked();
}

/// How many times the Thread has asked for a frame (`cx.notify`): a window draws a view that was told so, and none that was not. Keep the second half
/// alive for as long as the count is read.
pub(super) fn asked_for_frames(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<Cell<u32>>, gpui_kit::Subscription) {
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    let watching = cx.update(|cx| cx.observe(view, move |_, _| count.set(count.get() + 1)));
    (asked, watching)
}

/// What the field painted while `span` went by in steps of `STEP`, for each frame that the Thread asked for (and no other is drawn, as a window that is not
/// told to draw draws none): the time since the field came on the screen, `at`, and what it painted.
pub(super) fn live(cx: &mut TestAppContext, handle: AnyWindowHandle, asked: &Cell<u32>, at: &mut Duration, span: Duration) -> Vec<(Duration, Option<Painted>)> {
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

/// The window is in front and the keyboard is in the field, as it is for a person who has clicked it.
pub(super) fn key_to_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// How many frames the field itself has asked the window for: the window has other reasons for frames (the corner creature's, the working line's), which
/// these tests must not be blamed for.
pub(super) fn field_asks() -> u32 {
    ASKED.with(Cell::get)
}

/// Whether a task is asleep for the field.
pub(super) fn asleep(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).glyphs.is_asleep())
}

/// Whether the field is on the screen or going from it.
pub(super) fn on(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).glyphs.is_on())
}

/// How many inputs the field has been told of.
pub(super) fn inputs(cx: &mut TestAppContext, view: &Entity<ChatView>) -> u32 {
    cx.update(|cx| view.read(cx).glyphs.inputs())
}

/// Where a named box was drawn in the last frame: x, y, width, height.
pub(super) fn box_of(name: &str) -> Option<(f32, f32, f32, f32)> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes its window
/// first (the lock that the window tests share) and only then turns motion off: another test that is running would lose its motion.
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

/// A tick of the field's clock that the time `at` since it came on the screen falls in.
fn tick_of(at: Duration) -> u32 {
    (at.as_secs_f32() * TICKS_A_SECOND as f32).floor() as u32
}

/// The pointer moved over the pane.
fn pointer(window: &mut Window, cx: &mut App) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(700.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

#[gpui_kit::test]
fn a_plain_empty_thread_has_the_field_under_the_room_and_it_takes_no_room(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    const NAMES: [&str; 7] = ["chat-field", "chat-state-room", "chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests", "chat-new-folder", "chat-new-agent"];
    let boxes = || NAMES.iter().map(|name| (*name, box_of(name))).collect::<Vec<_>>();
    let k = crate::scale::factor();
    let with = cx
        .update_window(handle, |_, window, cx| {
            let field = sized(&view, window, cx, 1440.0, 900.0).expect("a wide pane has the field");
            assert_eq!(field.pane, Rect::new(0.0, 0.0, 1440.0, 900.0), "it is the whole pane");
            assert_eq!(field.moment, Moment { tick: 0, lit: 0.0 }, "it comes at its first tick with no light yet");
            assert!(field.glyphs > 150, "{} cells stand in a pane of 1,440 by 900", field.glyphs);
            assert_eq!(field.lit, 0, "and none is lit");
            // It is known by its name, with the pane's box.
            let (_, _, w, h) = box_of(MARK).expect("it is known by its name while it is drawn");
            assert!((w - 1440.0 * k).abs() < 0.01 && (h - 900.0 * k).abs() < 0.01, "its box is the pane's: {w} by {h}");
            boxes()
        })
        .unwrap();
    assert!(with.iter().any(|(_, found)| found.is_some()), "the room was drawn: {with:?}");
    // It takes no room: with the setting `off` every box of the room is where it was.
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    let without = cx
        .update_window(handle, |_, window, cx| {
            assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "off: nothing is drawn");
            boxes()
        })
        .unwrap();
    assert_eq!(with, without, "the room stands where it stood, field or none");
}

#[gpui_kit::test]
fn the_first_message_dissolves_the_field_in_four_hundred_milliseconds_and_it_stays_gone(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "it is there before the message")).unwrap();
    assert!(asleep(cx, &view), "and a task is asleep for its next tick");
    // A second on the screen: it has arrived, so there is something to dissolve (a field that was never seen is not dissolved, it is simply not made).
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let arrived = painted().expect("it is drawn");
    assert_eq!(arrived.fade, 1.0, "after a second it has arrived whole");
    // The frame that the message comes in still has it, whole: it is the time that goes, not the frame.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        let first = painted().expect("the field is still there in the frame that the message comes in");
        assert_eq!(first.fade, 1.0, "whole");
        assert_eq!(first.moment, arrived.moment, "and it is the picture it had");
        assert!(box_of(MARK).is_some(), "it is known by its name");
    })
    .unwrap();
    assert!(on(cx, &view), "it is going");
    assert!(asleep(cx, &view), "with a short task of its own for the steps of the dissolve");
    // Half way it is about half as much as it was.
    pass(cx, Duration::from_millis((DISSOLVE * 500.0) as u64));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let half = painted().expect("it is still going at 200 ms").fade;
    assert!(half < 0.8 && half > 0.2, "{half} at 200 ms of a fade that began whole");
    // And it is gone when the 400 ms are over, with its name.
    pass(cx, Duration::from_millis((DISSOLVE * 500.0) as u64 + 60));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none(), "gone after 400 ms");
        assert!(box_of(MARK).is_none(), "and its name with it");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "nothing is on and no task is asleep");
    // It stays gone as the time goes by, and the field asks for no frame (the working line, which the message began, asks for its own).
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "a Thread with a message asks for no frame for a field");
    assert!(frames.iter().all(|(_, frame)| frame.is_none()), "and none of the {} frames that were drawn has it", frames.len());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert!(painted().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_has_messages_pays_nothing_for_the_field(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, first_message());
    key_to_the_field(cx, handle, &view);
    assert_eq!(FRAMES.with(Cell::get), 0, "a fresh thread has painted no frame of the layer");
    let before = FRAMES.with(Cell::get);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "a Thread with a message has no field");
        assert!(box_of(MARK).is_none());
    })
    .unwrap();
    assert_eq!(FRAMES.with(Cell::get), before, "no frame of the layer was ever painted");
    assert!(!on(cx, &view) && !asleep(cx, &view), "no clock was read and no task was made");
    assert_eq!(inputs(cx, &view), 0, "and it was told of no input");
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "the field asks for no frame");
    assert_eq!(FRAMES.with(Cell::get), 0, "and still no frame of the layer was painted");
}

#[gpui_kit::test]
fn an_omp_sheet_takes_the_field_away_and_putting_it_away_brings_it_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    as_omp(cx, handle, &terminal);
    key_to_the_field(cx, handle, &view);
    resize(cx, handle, 1440.0, 900.0);
    assert!(painted().is_some(), "omp's empty Thread has the field as the others do");
    let omp = StandInOmp::new();
    open_sheet(cx, handle, &view, omp.runner());
    // The sheet covers the room: the field dissolves (what is not yet there is not made) and no task is asleep for it a moment later.
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none(), "with omp's sheet up the layer is not made");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is asleep for it");
    close_sheet(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_some(), "and it is back when the sheet is put away");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sheet_of_another_agent_takes_the_field_away_and_putting_it_away_brings_it_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let home = TestHome::new("field-under-the-sheet");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    key_to_the_field(cx, handle, &view);
    resize(cx, handle, 1440.0, 900.0);
    assert!(painted().is_some(), "the empty Thread of Codex has the field");
    open_agent_sheet(cx, handle, &view);
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none(), "with the sheet of the agent up the layer is not made");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is asleep for it");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close_settings(window, cx));
        window.render_frame(cx);
        assert!(painted().is_some(), "and it is back when the sheet is put away");
    })
    .unwrap();
}

#[gpui_kit::test]
fn while_the_agent_starts_the_field_is_there_from_the_first_frame_and_goes_on_when_the_agent_is_up(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // `Reset` and a `Hello` that is not ready: the program has been asked for and has not said it is up. Nothing is said in the Thread and nothing covers its room.
    let starting = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }];
    let (_guard, handle, terminal, view) = slash_window(cx, starting);
    key_to_the_field(cx, handle, &view);
    // Mended by fix369 (his A754, «почему анимация в треде появляется не сразу, а только когда прогрузится агент»): this pinned that the room of a start has no
    // field behind it and that the field comes when the agent is up, so a person who opened a Thread looked at a bare room for as long as the agent took (dsh:
    // five to ten seconds) and the animation came with everything else. The room of a Thread in which nothing was said is alive from its first frame.
    let first = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("the room of a start has the field from its first frame");
    assert_eq!(first.moment, Moment { tick: 0, lit: 0.0 }, "it is born with the start, at its first tick and with no light yet");
    assert!(first.glyphs > 150, "{} cells stand in a pane of 1,440 by 900", first.glyphs);
    assert!(asleep(cx, &view), "and it moves: a task is asleep for its next tick");
    // The start takes its time, and the field lives through it on the tick of its own clock, arrived whole.
    pass(cx, Duration::from_secs(6));
    let waiting = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            painted()
        })
        .unwrap()
        .expect("it is still there while the agent is still not up");
    assert_eq!(waiting.fade, 1.0, "it has arrived whole");
    assert!(waiting.moment.tick >= tick_of(Duration::from_secs(6)), "it is six seconds into its life: tick {}", waiting.moment.tick);
    // The agent says that it is up: the field that stood goes on. It is not dissolved and born again (that would be a fade from nothing at the moment
    // the agent is up, which is what a person saw before), so it is whole and on the tick it was on.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello()], cx));
        let up = sized(&view, window, cx, 1440.0, 900.0).expect("the field is there when the agent is up");
        assert_eq!(up.fade, 1.0, "it is the same field and not a new one that arrives");
        assert!(up.moment.tick >= waiting.moment.tick, "its clock went on: tick {} after {}", up.moment.tick, waiting.moment.tick);
        assert!(box_of(MARK).is_some(), "and it is known by its name");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_start_that_a_card_covers_or_that_began_anew_has_no_field_before_the_agent_is_up(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The wait for a session that was asked for is the card's room, and a Thread that began anew has the room that it always had (`field_wants_middle`): the
    // field is not behind either while the agent starts, as it never was. Only the room of a new Thread in which nothing is covered has it from the first frame.
    for (what, begins) in [("a session was asked for: the card says that it loads", Begins::Asked("s-1")), ("it began anew", Begins::Anew)] {
        let (_guard, handle, _terminal, view) = omp_window(cx, begins, vec![Event::Reset, omp_hello(false, None)]);
        key_to_the_field(cx, handle, &view);
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "{what}: no field in its first frame")).unwrap();
        // The line of a start has come by now (`live_line::START_AFTER`), and the room is still not the field's.
        widgets::advance_clock(crate::chat_ui::live_line::START_AFTER);
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "{what}: and none when the line of the start has come")).unwrap();
        assert!(!on(cx, &view) && !asleep(cx, &view), "{what}: no clock was read and no task was made");
    }
}

#[gpui_kit::test]
fn a_start_that_has_something_said_in_it_or_is_signing_in_or_is_over_has_no_field(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Not the room of a Thread in which nothing was said while its agent starts: a word of the agent, a failure that was told, the sign-in that goes on at the
    // terminal, and a program that ended. (`chat_states::starts_empty` says the same of each log, and of a Thread with no agent, with no window.)
    let cases: [(&str, Vec<Event>); 4] = [
        ("the agent said something", vec![Event::Reset, omp_hello(false, None), Event::Said { text: "Working on it".into(), fresh: true }]),
        ("a failure was told", vec![Event::Reset, omp_hello(false, None), Event::Note { text: "it failed".into(), bad: true }]),
        ("the sign-in goes on at the terminal", vec![Event::Reset, omp_hello(false, None), Event::Login { on: true }]),
        ("the program ended", vec![Event::Reset, omp_hello(false, None), Event::Over]),
    ];
    for (what, told) in cases {
        let (_guard, handle, _terminal, view) = omp_window(cx, Begins::New, told);
        key_to_the_field(cx, handle, &view);
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "{what}: no field")).unwrap();
        assert!(!on(cx, &view) && !asleep(cx, &view), "{what}: no clock was read and no task was made");
    }
}

#[gpui_kit::test]
fn the_sheet_of_the_agent_takes_the_field_of_a_start_away_and_putting_it_away_brings_it_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let home = TestHome::new("field-under-the-sheet-of-a-start");
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    // The agent is on its way again: not up, nothing said in the Thread.
    let project = home.project();
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "Codex".into(), cwd: project.to_string_lossy().into_owned(), ready: false, session: None }], cx)
        });
    })
    .unwrap();
    key_to_the_field(cx, handle, &view);
    resize(cx, handle, 1440.0, 900.0);
    assert!(painted().is_some(), "the start of a Codex Thread has the field");
    open_agent_sheet(cx, handle, &view);
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted().is_none(), "with the sheet of the agent up the layer is not made, as it is not for a Thread that is up");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is asleep for it");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close_settings(window, cx));
        window.render_frame(cx);
        assert!(painted().is_some(), "and it is back when the sheet is put away");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pane_under_three_hundred_points_has_no_field_and_asks_for_no_frames(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, MIN_WIDTH, 700.0).is_some(), "300 points is the narrowest pane that has it");
        assert!(box_of(MARK).is_some());
        assert!(sized(&view, window, cx, MIN_WIDTH - 1.0, 700.0).is_none(), "299 has none");
        assert!(box_of(MARK).is_none(), "and its name is gone with it");
        assert!(sized(&view, window, cx, 1024.0, 700.0).is_some(), "it is back when the pane is wide again");
        assert!(sized(&view, window, cx, 200.0, 700.0).is_none(), "and a pane of 200 has none");
    })
    .unwrap();
    // The task that was asleep wakes into a pane that did not draw the field, and asks for nothing: the first frame of the window sets it again.
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    live(cx, handle, &asked, &mut at, Duration::from_secs(30));
    assert_eq!(field_asks(), before, "no frame was asked for in 30 s for a field that is not drawn");
}

#[gpui_kit::test]
fn with_the_setting_off_nothing_is_drawn_and_nothing_asks_for_a_frame_and_glyphs_brings_it_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "off: no field")).unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is made");
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    live(cx, handle, &asked, &mut at, Duration::from_secs(60));
    assert_eq!(field_asks(), before, "a minute goes by and the field asks for no frame");
    crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some(), "glyphs: it is there")).unwrap();
    assert!(asleep(cx, &view), "and it moves");
    // Turned off while it is on, it is simply gone: no dissolve and no task.
    crate::chat_ui::set_thread_background(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert!(painted().is_none(), "turned off, it is gone in that frame");
    })
    .unwrap();
    assert!(!on(cx, &view) && !asleep(cx, &view));
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_nothing_is_drawn_and_no_timer_is_made(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_none(), "no motion: no field, not even a still one")).unwrap();
        assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is made");
        let (asked, _watching) = asked_for_frames(cx, &view);
        let (mut at, before) = (Duration::ZERO, field_asks());
        let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
        assert_eq!(field_asks(), before, "a minute goes by and the field asks for no frame");
        assert!(frames.is_empty(), "and nothing else does either: {} of them", frames.len());
        assert!(box_of(MARK).is_none());
    });
    // With motion back the same window has it, and it moves.
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1440.0, 900.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "with motion on again the field moves");
}

#[gpui_kit::test]
fn the_field_moves_by_the_ticks_of_its_clock_at_most_twelve_a_second_and_the_light_comes_up(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "a field that may move has one task asleep, until its next tick");
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    let frames = live(cx, handle, &asked, &mut at, Duration::from_secs(10));
    let asks = field_asks() - before;
    assert!((110..=125).contains(&asks), "{asks} frames asked for by the field in 10 s: twelve a second");
    // The frames that were drawn for the creature's asks show the same picture as the one before them: the pictures are the ticks'.
    let mut ticks: Vec<u32> = frames.iter().filter_map(|(_, frame)| frame.as_ref().map(|frame| frame.moment.tick)).collect();
    ticks.dedup();
    assert!(ticks.windows(2).all(|pair| pair[1] > pair[0]), "the picture only goes forward: {ticks:?}");
    assert!((110..=125).contains(&ticks.len()), "{} different pictures in 10 s", ticks.len());
    let (mut most, mut lit_cells) = (0.0f32, 0usize);
    for (when, frame) in &frames {
        let frame = frame.as_ref().unwrap_or_else(|| panic!("at {when:?} the field is drawn"));
        assert!(frame.moment.tick.abs_diff(tick_of(*when)) <= 1, "at {when:?} the tick is the clock's: {}", frame.moment.tick);
        most = most.max(frame.moment.lit);
        lit_cells = lit_cells.max(frame.lit);
        assert!(frame.glyphs > 150, "at {when:?}: {} cells stand", frame.glyphs);
    }
    // Never more than twelve different pictures in one second of the clock.
    for second in 0..9u32 {
        let from = Duration::from_secs(second as u64);
        let mut in_second: Vec<u32> = frames
            .iter()
            .filter(|(when, _)| *when >= from && *when < from + Duration::from_secs(1))
            .filter_map(|(_, frame)| frame.as_ref().map(|frame| frame.moment.tick))
            .collect();
        in_second.dedup();
        assert!(in_second.len() <= TICKS_A_SECOND as usize + 1, "{} pictures in the second from {second}", in_second.len());
    }
    // The light comes up from nothing over `RISE` seconds, and the rings light cells.
    assert!(frames[0].1.as_ref().unwrap().moment.lit < 0.2, "the first frame has hardly any light");
    let at_rise = frames.iter().find(|(when, _)| when.as_secs_f32() >= RISE + 0.1).and_then(|(_, frame)| frame.clone()).expect("a frame after the rise");
    assert_eq!(at_rise.moment.lit, 1.0, "the light is whole after {RISE} s");
    assert!(most == 1.0 && lit_cells > 0, "the rings lit {lit_cells} cells at most, with the light at {most}");
    assert!(asleep(cx, &view), "and there is still a task asleep for the next tick");
}

#[gpui_kit::test]
fn after_twenty_seconds_without_input_the_field_rests_once_and_asks_for_no_more_frames_and_each_kind_of_input_wakes_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    let (asked, _watching) = asked_for_frames(cx, &view);
    let mut at = Duration::ZERO;

    // 21 seconds of nobody: it moves, the light goes down in the last `FALL`, and the last frame is the rest, with no light.
    let moving = live(cx, handle, &asked, &mut at, Duration::from_secs(21));
    assert!(moving.len() >= 200, "it moved: {} frames", moving.len());
    let (last_at, last) = moving.last().expect("frames");
    assert!(*last_at >= Duration::from_secs_f32(REST_AFTER) - STEP * 2, "the last frame is the one at the rest: at {last_at:?}");
    let rest = last.clone().expect("drawn");
    assert_eq!((rest.moment.lit, rest.lit, rest.peak_light), (0.0, 0, 0.0), "the rest is the neutral layer alone");
    assert!(rest.glyphs > 100, "and the layer is still there: {} cells", rest.glyphs);
    let falling = moving.iter().filter(|(when, _)| when.as_secs_f32() > REST_AFTER - FALL && when.as_secs_f32() < REST_AFTER - 0.2).filter_map(|(_, frame)| frame.as_ref()).map(|frame| frame.moment.lit);
    assert!(falling.clone().any(|lit| lit > 0.0 && lit < 1.0), "the light goes down before the rest");
    assert!(!asleep(cx, &view), "and no task is asleep: the field is waiting for a person");

    // 60 more seconds of nobody: the Thread asks for nothing, and a frame drawn for another reason is the same picture.
    let before = field_asks();
    let quiet = live(cx, handle, &asked, &mut at, Duration::from_secs(60));
    assert_eq!(field_asks(), before, "the field asked for no frame in 60 s of quiet");
    assert!(quiet.is_empty(), "and the window had no frame asked for it by anything else: {} of them", quiet.len());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(painted().expect("drawn").moment, rest.moment, "a frame drawn for another reason is the picture of the rest");
    assert!(!asleep(cx, &view));

    // Each kind of input wakes it, with its clock where it stopped, and it goes on for another twenty seconds, and rests again.
    let wake: [(&str, &Input); 3] = [
        ("a key", &|window, cx| window.press("x", cx)),
        ("the pointer over the pane", &|window, cx| pointer(window, cx)),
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
    let mut resting = rest.moment.tick;
    for (what, input) in wake {
        let (before, heard) = (field_asks(), inputs(cx, &view));
        cx.update_window(handle, |_, window, cx| input(window, cx)).unwrap();
        cx.run_until_parked();
        assert!(inputs(cx, &view) > heard, "{what} was heard by the pane: {heard} inputs before and {} after", inputs(cx, &view));
        assert!(field_asks() > before, "{what} asked for a frame: the field was resting");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        let woken = painted().unwrap_or_else(|| panic!("{what}: the field is drawn"));
        // Its clock did not run while it rested: it is where it was left (a tick or two on at the most), not a minute on.
        assert!(woken.moment.tick >= resting && woken.moment.tick <= resting + 2, "{what}: the clock was at {resting} and is at {}", woken.moment.tick);
        assert!(woken.moment.lit < 1.0, "{what}: the light comes up from where it was, it is not switched on");
        assert!(asleep(cx, &view), "{what}: it moves again, with a task asleep: the input was heard");
        let again = live(cx, handle, &asked, &mut at, Duration::from_secs(21));
        assert!(again.len() >= 200, "{what}: it moved for the next twenty seconds: {} frames", again.len());
        let end = again.last().unwrap().1.clone().expect("drawn");
        assert_eq!(end.moment.lit, 0.0, "{what}: and it rests again");
        assert!(!asleep(cx, &view), "{what}: with no task");
        resting = end.moment.tick;
    }
}

#[gpui_kit::test]
fn a_pane_that_has_not_the_keyboard_stands_still_with_no_task_and_moves_when_it_has_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    // The window is in front and the keyboard is somewhere else: another control of the window has it.
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.focus(&elsewhere, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let still = cx
        .update_window(handle, |_, window, cx| {
            assert!(window.is_window_active(), "the window is in front: only the keyboard is not in the pane");
            sized(&view, window, cx, 1024.0, 700.0)
        })
        .unwrap()
        .expect("it is drawn");
    assert_eq!(still.moment, Moment::STILL, "a pane that does not have the keyboard stands still: the neutral layer at tick 0");
    assert!(!asleep(cx, &view), "and no task is made for it");
    // The keyboard comes to it: the next frame lets it move.
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "with the keyboard it moves: a task is asleep");
}

/// What a window that is not in front is: another window opened over it. It has nothing in it.
pub(super) struct Elsewhere;

impl Render for Elsewhere {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_stands_still_and_moves_when_it_comes_to_the_front(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "in front, with the keyboard: it moves");
    // Another window comes over it.
    let (other, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Elsewhere))).expect("a second window");
    cx.update_window(other, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    assert!(!cx.update_window(handle, |_, window, _| window.is_window_active()).unwrap(), "the first window is behind the second");
    let behind = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1024.0, 700.0)).unwrap().expect("it is drawn still");
    assert_eq!(behind.moment.lit, 0.0, "a window behind another stands without its light");
    assert!(!asleep(cx, &view), "with no task made");
    // It comes to the front again.
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| assert!(sized(&view, window, cx, 1024.0, 700.0).is_some())).unwrap();
    assert!(asleep(cx, &view), "in front it moves again");
    let _ = other;
}

#[gpui_kit::test]
fn the_light_is_the_agents_own_colour_in_the_colour_look_and_the_texts_in_the_plain_look(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    widgets::set_agent_icons(AgentIcons::Plain);
    let plain = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1024.0, 700.0)).unwrap().expect("drawn");
    assert_eq!(plain.inks.lit, plain.inks.neutral, "plain: a brighter neutral with no hue");
    widgets::set_agent_icons(AgentIcons::Colour);
    let colour = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1024.0, 700.0)).unwrap().expect("drawn");
    assert_eq!(colour.inks.lit, gpui_kit::Hsla::from(gpui_kit::rgb(crate::mark::auto_rgb("Claude Code"))), "colour: the agent's own");
    assert_eq!(colour.inks.neutral, plain.inks.neutral, "and the neutral layer is the same in both");
    assert!(colour.inks.lit_alpha > plain.inks.lit_alpha, "the colour has more alpha, since it is not the text's brightness");
}

#[gpui_kit::test]
fn a_script_knows_the_field_by_its_box_while_it_is_drawn_and_by_nothing_in_the_frame_that_it_is_not(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some());
        assert!(box_of(MARK).is_some(), "it is known by its name while it is drawn");
    })
    .unwrap();
    // A second on the screen: it has arrived, so the first message has something to dissolve.
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        // A pane that is too narrow has none, and no name, in the frame that it is made so.
        assert!(sized(&view, window, cx, 250.0, 900.0).is_none());
        assert!(box_of(MARK).is_none(), "250 wide: no field and no name");
        assert!(sized(&view, window, cx, 1440.0, 900.0).is_some());
        assert!(box_of(MARK).is_some(), "and it is known again when the pane is as it was");
        // The first message takes the field's name away when its dissolve is over, and not before.
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(box_of(MARK).is_some(), "in the frame that the message comes in the field is still on its way out");
    })
    .unwrap();
    pass(cx, Duration::from_secs(1));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(box_of(MARK).is_none(), "a second later it is gone, and its name with it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_resized_pane_is_a_new_grid_and_the_field_goes_on_in_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let small = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 560.0, 700.0)).unwrap().expect("a pane of 560 has the field");
    let large = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("and so has one of 1,440");
    assert_eq!(small.pane, Rect::new(0.0, 0.0, 560.0, 700.0));
    assert_eq!(large.pane, Rect::new(0.0, 0.0, 1440.0, 900.0));
    assert!(large.glyphs > small.glyphs, "{} cells in the wide pane and {} in the narrow", large.glyphs, small.glyphs);
    assert_eq!(small.moment, large.moment, "the moment is the field's, not the pane's");
}
