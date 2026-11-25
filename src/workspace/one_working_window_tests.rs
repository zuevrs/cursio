//! One agent's work is told by ONE thing that moves (A829, `work_motion`). The Thread in front, while its live line stands, tells it by that line: the mark of
//! its tab, the mark in its pane's head and the dot of its pill stand as one still dot of the working colour in the box that the turning dots had, and the pill keeps
//! its place, its words and its time. A tab that is not in front keeps its dots turning, so does a pane whose Thread is not what it shows (the agent's own screen is) and
//! a Thread whose line does not stand because omp waits to ask the provider again; and with the system asked for less motion nothing turns anywhere. What is read is the
//! names that a frame draws (`probe`: `work-turning-ID` or `work-still-ID`, from `work_motion::dots`), the words that shimmer in it and where they stand (`widgets::shimmer_painted`, `shimmer_painted_at`), and what asked for a frame
//! (`widgets::idle_frames_tests`). Time is the window's own clock, pinned by the test. No agent runs: each Thread is told what a session would tell it.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::settle;
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::probe;
use crate::widgets::idle_frames_tests::{frames_drawn, watch};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane of the Thread that is in front, and the pane of the one behind it.
pub(super) const FRONT: PaneId = 96;
const BEHIND: PaneId = 97;

/// A folder that need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/one-working-window-tests";

/// Motion is turned back on when the test ends, well or not (the flag is the process's).
struct Quiet;

impl Drop for Quiet {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// What a test holds while its window is open: the lock on the registry of controls (first, so that it goes before the clock's pin does), the pin of the
/// motion clock, the window, the workspace and the number of each tab.
pub(super) struct Scene {
    _guard: probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    tabs: Vec<u64>,
}

/// A Thread whose agent has been at work for a while on the build, as `rest_asks_window_tests` has it. MENDED to the new fact (b2493, his A987a «Writing нет»): it had the agent's own
/// text as its last row, under which the line said `Writing`; the line says no word there now (the text is the sign that the agent works), so the turn is told as it stands before the
/// agent has said anything, where the line says `Planning next moves`: these tests are about the line that stands, and so is it.
fn at_work(who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: ROOT.into(), ready: true, session: Some(format!("one-working-{who}")) },
        Event::User { text: "Fix the build.".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 4 },
    ]
}

/// What omp says when its provider limits the requests and it waits to ask again: a thought that is the whole notice (the pill says it in a line of its own).
fn waits_to_try_again() -> Event {
    Event::Thought { text: "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests]\n".into() }
}

/// A window with the Thread of `FRONT` at work in the tab in front, and, with `behind`, the Thread of `BEHIND` at work in a second tab. The motion is wanted, as for a
/// person who has not asked the system for less, and the window is drawn until it is at rest.
pub(super) fn open(cx: &mut TestAppContext, behind: bool) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT], "front", window, cx);
        if behind {
            tab_of(&mut ws, &[BEHIND], "behind", window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    let tabs = cx.update(|cx| ws.read(cx).tabs.iter().map(|tab| tab.id).collect());
    let scene = Scene { _guard: guard, _clock: clock, handle, ws, tabs };
    hear(cx, &scene, FRONT, &at_work("Claude Code"));
    if behind {
        hear(cx, &scene, BEHIND, &at_work("Codex"));
    }
    settle(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| scene.ws.read(cx).panes[&FRONT].shows_chat()), "the pane in front shows a Thread");
    scene
}

fn hear(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// What a frame draws: the names of the controls in it, how many times a word shimmered in it and the places where words did (each to the point, once: a word
/// can be painted more than once in a frame, and then stands in the same place each time). The window is drawn once first, so that what the Thread
/// lays out as it comes is laid; the names are forgotten and the shimmers counted from the frame after.
pub(super) struct Frame {
    pub(super) names: String,
    shimmers: usize,
    words: Vec<(i32, i32)>,
}

impl Frame {
    pub(super) fn draws(&self, name: &str) -> bool {
        self.names.lines().any(|line| line.starts_with(&format!("{name}:")))
    }

    /// The box that the control `name` was drawn in, as its left, top, width and height.
    fn box_of(&self, name: &str) -> Option<[f32; 4]> {
        let line = self.names.lines().find(|line| line.starts_with(&format!("{name}:")))?;
        let mut numbers = line[name.len() + 1..].split_whitespace().filter_map(|word| word.parse::<f32>().ok());
        Some([numbers.next()?, numbers.next()?, numbers.next()?, numbers.next()?])
    }
}

pub(super) fn frame(cx: &mut TestAppContext, scene: &Scene) -> Frame {
    let draw = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            scene.ws.update(cx, |ws, cx| {
                for pane in ws.panes.values() {
                    if let Some(chat) = &pane.chat {
                        chat.update(cx, |_, cx| cx.notify());
                    }
                }
                cx.notify();
            });
        });
        cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    };
    draw(cx);
    probe::forget();
    crate::widgets::shimmer_painted();
    crate::widgets::shimmer_painted_at();
    draw(cx);
    let mut words: Vec<(i32, i32)> = crate::widgets::shimmer_painted_at().into_iter().map(|(x, y)| (x.round() as i32, y.round() as i32)).collect();
    words.sort_unstable();
    words.dedup();
    Frame { names: probe::all(), shimmers: crate::widgets::shimmer_painted().len(), words }
}

/// The name that `work_motion::dots` gives the mark of the tab at `ix`, the head of `pane`, and the pill, in the way it is drawn.
pub(super) fn tab_mark(scene: &Scene, ix: usize, way: &str) -> String {
    format!("work-{way}-tab-mark-{}", scene.tabs[ix])
}

pub(super) fn head_mark(pane: PaneId, way: &str) -> String {
    format!("work-{way}-pane-head-mark-{pane}")
}

fn pill_dot(way: &str) -> String {
    format!("work-{way}-chat-working-spin")
}

#[gpui_kit::test]
fn with_its_line_up_the_thread_in_front_has_a_still_mark_on_its_tab_and_its_head_and_no_pill_and_one_word_that_shimmers(cx: &mut TestAppContext) {
    let scene = open(cx, false);
    let seen = frame(cx, &scene);
    let all = || seen.names.lines().map(|line| line.split(':').next().unwrap_or("")).filter(|name| name.contains("mark") || name.contains("working") || name.starts_with("chat-live")).collect::<Vec<_>>();
    assert!(seen.draws("chat-live-line"), "the line stands under the last row: {:?}", all());
    assert!(seen.draws(&tab_mark(&scene, 0, "still")) && !seen.draws(&tab_mark(&scene, 0, "turning")), "the mark of the tab in front stands still: {:?}", all());
    assert!(seen.draws(&head_mark(FRONT, "still")) && !seen.draws(&head_mark(FRONT, "turning")), "the mark in its head stands still: {:?}", all());
    // The pill over the field is not drawn while the line stands (the owner's A933a): it said the same word and the same seconds a second time.
    assert!(!seen.draws(&pill_dot("still")) && !seen.draws(&pill_dot("turning")), "the pill and its dot are not drawn: {:?}", all());
    assert!(!seen.draws("chat-edge") && !seen.draws("chat-edge-time"), "the pill does not say the time a second time: {:?}", all());
    // The words that shimmer are told by where they stand: the one word is the verb of the line and none is the pill's.
    let verb = seen.box_of("chat-live-verb").expect("the verb of the line is drawn");
    assert!(!seen.words.is_empty(), "the verb of the line shimmers");
    for &(x, y) in &seen.words {
        let (x, y) = (x as f32, y as f32);
        let inside = x >= verb[0] - 1.5 && x <= verb[0] + verb[2] + 1.5 && y >= verb[1] - 1.5 && y <= verb[1] + verb[3] + 1.5;
        assert!(inside, "a word shimmers at ({x}, {y}) that is not the verb of the line, whose box is {verb:?}: the places are {:?}", seen.words);
    }
}

#[gpui_kit::test]
fn a_tab_behind_that_works_keeps_its_dots_turning_and_the_tab_in_front_stands_still_and_they_change_places_with_the_tab(cx: &mut TestAppContext) {
    let scene = open(cx, true);
    let seen = frame(cx, &scene);
    assert!(seen.draws(&tab_mark(&scene, 0, "still")), "the tab in front stands still: {}", seen.names);
    assert!(seen.draws(&tab_mark(&scene, 1, "turning")) && !seen.draws(&tab_mark(&scene, 1, "still")), "the tab behind turns: {}", seen.names);
    // The other tab comes to the front: the one that was in front is behind now and turns, the other stands still.
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            ws.active = 1;
            cx.notify();
        })
    });
    settle(cx, scene.handle);
    let swapped = frame(cx, &scene);
    assert!(swapped.draws(&tab_mark(&scene, 0, "turning")) && !swapped.draws(&tab_mark(&scene, 0, "still")), "the tab that went behind turns: {}", swapped.names);
    assert!(swapped.draws(&tab_mark(&scene, 1, "still")) && !swapped.draws(&tab_mark(&scene, 1, "turning")), "the tab that came to the front stands still: {}", swapped.names);
}

#[gpui_kit::test]
fn a_pane_that_shows_the_agents_own_screen_and_not_its_thread_keeps_its_marks_turning(cx: &mut TestAppContext) {
    let scene = open(cx, false);
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            ws.panes.get_mut(&FRONT).expect("the pane").chat_shown = false;
            cx.notify();
        })
    });
    settle(cx, scene.handle);
    let seen = frame(cx, &scene);
    assert!(!seen.draws("chat-live-line"), "no line stands over a screen: {}", seen.names);
    assert!(seen.draws(&tab_mark(&scene, 0, "turning")) && !seen.draws(&tab_mark(&scene, 0, "still")), "nothing else tells the work, so the tab's mark turns: {}", seen.names);
    assert!(seen.draws(&head_mark(FRONT, "turning")) && !seen.draws(&head_mark(FRONT, "still")), "and so does the head's: {}", seen.names);
}

#[gpui_kit::test]
fn a_turn_that_waits_to_ask_the_provider_again_has_no_line_and_its_marks_and_its_pill_turn(cx: &mut TestAppContext) {
    let scene = open(cx, false);
    hear(cx, &scene, FRONT, &[waits_to_try_again()]);
    settle(cx, scene.handle);
    let seen = frame(cx, &scene);
    assert!(!seen.draws("chat-live-line"), "the pill says the wait in a line of its own, and no live line stands: {}", seen.names);
    assert!(seen.draws("chat-retry-line"), "the pill's line is there: {}", seen.names);
    assert!(seen.draws(&tab_mark(&scene, 0, "turning")), "the tab's mark turns: {}", seen.names);
    assert!(seen.draws(&head_mark(FRONT, "turning")), "the head's mark turns: {}", seen.names);
    assert!(seen.draws(&pill_dot("turning")), "the dots beside the pill's line go on turning: {}", seen.names);
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_nothing_turns_or_shimmers_anywhere(cx: &mut TestAppContext) {
    let scene = open(cx, true);
    // The flag is the process's, and every test that reads the working colour (`Theme::working`) reads it too: it is turned for the one frame that is read and
    // given back before anything is asserted, so that a test that runs beside this one finds it as it is.
    let seen = {
        let _quiet = Quiet;
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        settle(cx, scene.handle);
        frame(cx, &scene)
    };
    assert!(!seen.names.contains("work-turning-"), "nothing turns when the system was asked for less: {}", seen.names);
    assert_eq!(seen.shimmers, 0, "and no word shimmers");
    assert!(seen.draws(&tab_mark(&scene, 0, "still")) && seen.draws(&tab_mark(&scene, 1, "still")), "every mark is a still dot, in front or behind: {}", seen.names);
    assert!(seen.draws("chat-live-line"), "and the line is there whole, as it is in every run without motion: {}", seen.names);
}

#[gpui_kit::test]
fn a_window_whose_front_thread_has_its_line_up_asks_for_no_frame_of_its_own(cx: &mut TestAppContext) {
    let scene = open(cx, false);
    let asked = watch(cx, &scene.ws);
    let a_second = frames_drawn(cx, scene.handle, &asked, 60, 2);
    assert!(a_second < 1.0, "the marks of the tab and of the head stand still and ask for nothing: the window was drawn {a_second} times a second");
}

#[gpui_kit::test]
fn a_tab_behind_that_works_is_what_keeps_the_window_drawing_at_the_pace_of_the_dots(cx: &mut TestAppContext) {
    let scene = open(cx, true);
    let asked = watch(cx, &scene.ws);
    let a_second = frames_drawn(cx, scene.handle, &asked, 60, 2);
    // MENDED to the new fact (b3316): the mark of a tab at work is the sign of three dots that light one after the other, asked for at the pulse's 24 a second (the grid's 12 would show its
    // light in steps), so the window that has one on a tab behind is drawn at that pace; the range is the one that `idle_frames_tests` gives what is meant to be 24.
    assert!((15.0..=30.0).contains(&a_second), "one sign of three dots turns at 24 a second, the one on the tab behind: the window was drawn {a_second} times a second");
}
