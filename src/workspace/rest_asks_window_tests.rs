//! A window at rest asks for no frame (fix131 r7). A person who sits in front of a Thread and does nothing has a window that stands still:
//! nothing eases, nothing pulses, no timer wakes a view. A task that starts a task for ever (b382, the model walk that never came to rest) and a
//! timer that is set again at each frame are the same fault seen from two sides, and until now nothing pinned the window as a whole: the
//! tests of `widgets::idle_frames_tests` count one animation at a time in a bare view, `widgets::frame_asks_tests` is a table of the places in
//! the code that ask, and `empty_window_tests` counts the window that has no tab. This one opens the window that a person has most of the time
//! (one Thread, the Sessions panel at the left, the Files tree or the Changes at the right), lets the clock run by hand on a display of 60 and
//! of 120 hertz, and counts what asked for a frame, by whom and when: every view that the window draws from is watched (the window, each
//! pane's terminal, its screen, its Thread, the list of computers), and so are the callbacks that the display is asked to run at its next
//! refresh. The panes are stand-ins that no server knows and the panels hold a list that the test gives them (the account's own sessions are
//! not read), so the numbers do not depend on the machine.
//!
//! What it found: after the panels are in (600 ms) the window and the Thread ask for nothing. One view, the screen under the Thread, is told once
//! at about 2 s, which is a scrollbar's hold ending (the library's bar holds itself in view for the 2 s that `theme::scrollbar_motion` gives it
//! after the list last moved, and its timer tells the view that has it, so that the bar may go). After that nothing asks. A Thread whose agent
//! is at work asks by a timer, the same on a display of 60 and one of 120 hertz, and no callback is left for the next refresh: since A829 only the
//! Thread asks, for its live line, which is the one thing that moves for the Thread in front (about 24 times a second; before, the dots of the tab
//! and of the head and the dots and the words of the pill moved too: about 60 for the Thread and 23 for the window), and the window asks for nothing
//! (a tab behind that works is what makes it ask, 24 times a second since b3316, which gave it a sign of three dots in place of the grid: `one_working_window_tests`); within the hold of the live line's words (`Dur::HOLD`, 1.2 s) of the turn's end it all stops.
//!
//! The window of seven tabs (the last test) asks for the next refresh for between 1.5 and 2.7 s of the stepped clock after it comes up, and for
//! nothing after that, except that one screen is told every 1.7 s for as long as the test runs. The first was traced in fix139 (b405 a): it is
//! the library's scrollbar coming into view on each terminal screen (`gpui-base-0.7.3/src/scrollbar.rs`: `visibility.running` and the width's
//! `running` each ask for a frame), which takes the 300 ms of its `enter` by the REAL clock, so a test that steps the clock faster than real time
//! sees it last 1.5 to 2.7 s (a step of a small window costs 2.5 ms of real time, one of seven tabs 10 ms, and 300 ms is a hundred steps or
//! thirty, and on a machine that is loaded a step costs more than the 300 ms and it is ONE: the gate saw `[(16, 11)]` in b432, so the last test
//! holds the window to the steps that its own trace of real time says the entrance owed, and to no number of them); only screens are told, never
//! the window, its strip or its bar; with reduced motion it is the first step and no more (`the_asks_of_a_window_of_terminals_...`, the last test). It is not of the seven tabs: a window of ONE terminal has it too, and "a window of
//! one tab has none" was said of the Thread scene of the first tests, which has no terminal screen. The second is the scrollbar's timer: that
//! is a fault of the test's clocks, not of the window: the bar reads the real clock (`Instant::now`) for when the list
//! last moved, the timer runs on the stepped one, and a test that takes less than 2 s of real time sees a hold that never ends and a timer that
//! is set again at each end (the gaps were 1,700 and 1,667 ms, which is 2,000 less the real milliseconds since the list moved); in a window
//! the two clocks are one and the hold ends once. So this test leaves the screens out. Before fix131 r4 a strip of that kind did not come to
//! rest at all: it changed from one frame to the next, and the window was drawn again at every frame. The test looks at the frames that it
//! draws by hand first and says so, for a window in that loop does not come back from a step of the stepped clock (each draw is a task of
//! the step, and makes the next), and a test that began to run the clock would stand there. Under the old decisions of the strip it fails
//! in five seconds with the strip's room going 288.8, 240.8, 288.8 in three frames.

use super::door_tests::{quiet_workspace, tab_of};
use super::fuzz_found_tests::{a_window_of_tabs, bar_around_the_strip, strip_reports};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;
use crate::testkit::small::user;

/// A folder that need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/rest-asks-window-tests";

/// The pane of the Thread.
const THREAD: PaneId = 7;

/// What a window that stands still may ask for while it comes up (the panels ease in 200 ms, a card rises in 400): after this much of the
/// clock the window and the Thread ask for nothing more.
const SETTLED_AFTER_MS: u64 = 600;

/// A scrollbar holds itself in view for 2 s after the list last moved (`theme::scrollbar_motion`), and the library tells the view that has it
/// once when the hold ends. A list that moved while the window came up has its hold over by this much of the clock, and nothing asks after.
const HOLDS_OVER_MS: u64 = SETTLED_AFTER_MS + 2_000 + 100;

/// A run that waits for the window to come to rest (`run` with `until_quiet`) goes on for no longer than this: a loop of the strip never ends.
const LONGEST_MS: u64 = 12_000;

/// ...and draws no more frames than this. A window of seven tabs that comes up draws a hundred or so before it rests (what eases in is timed by
/// the real clock, so the number follows the speed of the machine); a loop draws at every step, and a draw of a window this size costs a tenth
/// of a second or more in a test build, so the frames are counted and the loop is told in a minute, not in a quarter of an hour.
const FRAMES_AT_MOST: u32 = 300;

/// Nothing asking for this long, but a screen, is rest.
const QUIET_FOR_MS: u64 = 2_000;

/// A run that waits for rest takes at least this much of the clock, so that the panels have eased in and a card has risen.
const QUIET_FROM_MS: u64 = 3_000;

/// What the test runs for, in milliseconds of the clock that it steps by hand: long enough for a timer of three seconds to be heard twice.
const RUN_MS: u64 = 6_000;

/// When the turn of the agent that is at work ends, in the test of a Thread at work.
const TURN_ENDS_MS: u64 = 3_000;

/// How long after the end of a turn the last ask may come: the line that says what the agent does leaves in 300 ms and fades for 150, and a line that was asked for other words
/// just before the turn ended has a look set for the end of their hold (`Roll::wake_at`, `Dur::HOLD`), which still comes up to a hold after the last frame in which the line was
/// drawn. The second that stood here was shorter than that hold: a look at 4025 ms of a turn that ended at 3000 ms failed this test in three runs of five at a load of 25.
/// The hundred milliseconds over are for the step of a loaded machine.
const QUIET_AFTER_TURN_MS: u64 = crate::widgets::Dur::HOLD.as_millis() as u64 + 100;

/// The most asks a second (not frames: the asks of all the views together) that a window with an agent at work may make. The window asks about
/// 25 times a second at 60 Hz and the same at 120 Hz (the Thread's live line, the one thing that moves: A829), since what asks is a timer; a loop
/// that asked at every refresh of a fast display would ask for the 120 of it and more.
const ASKS_A_SECOND_AT_MOST: f32 = 100.0;

/// The most tasks that may run in one step of the clock before the window is said not to come to rest: a window that is at rest runs a few
/// dozen, and a loop (each task starts the next and draws the window again) runs this many in a blink.
const TASKS_AT_MOST: usize = 2_000;

/// The most real time one step of the clock may take before the window is said not to come to rest. A task of a loop of the strip is a whole
/// draw of the window, a tenth of a second or more in a test build, so the count of tasks alone would let a loop run for minutes; a step that
/// is not in a loop takes a few milliseconds, and a load of a hundred does not make it twenty seconds.
const STEP_AT_MOST: Duration = Duration::from_secs(20);

/// A frame is held to have been drawn inside the scrollbar's entrance only when it was drawn with more than this part of the entrance (a tenth)
/// still to go, so that the two readings of the real clock, the library's and the test's, may differ by a little without a red.
const ENTRANCE_SLACK_PARTS: u32 = 10;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A session of Claude Code that was last at work `n` minutes ago, for the list at the left.
fn past(n: u64) -> crate::sessions::Past {
    crate::sessions::Past {
        product: crate::sessions::Product::Claude,
        id: format!("rest-asks-{n}"),
        title: format!("Session number {n}"),
        cwd: PathBuf::from(ROOT),
        at: crate::sessions::wall_now() - Duration::from_secs(60 * n),
        file: None,
        named: false,
        archived: false,
    }
}

/// What the server tells of a pane whose agent is at work, and of the same pane when it has done what it was asked.
fn status(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// A Thread of three rows whose turn is over: what a person leaves behind when they stop to read.
fn at_rest() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("sess".into()) },
        user("Fix the build."),
        Event::Started,
        Event::Said { text: "The build is fixed: one import was missing.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "The build is fixed.".into(), secs: 12 },
    ]
}

/// A Thread whose agent has been at work for a while and has said nothing new: its own words are the last of the Thread, and under them the live line is silent (b2493, his A987a).
fn working() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("sess".into()) },
        user("Fix the build."),
        Event::Started,
        Event::Said { text: "Looking at the build.".into(), fresh: true },
        Event::Working { doing: None, secs: 4 },
    ]
}

/// The same Thread when the last thing was a call that is over: the live line has the work to tell and moves (the roll of its words, b2493).
fn working_after_a_call() -> Vec<Event> {
    let mut told = working();
    told.pop();
    told.push(Event::ToolBegan { id: "last-call".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    told.push(Event::ToolEnded { id: "last-call".into(), title: "Read src/main.rs".into(), ok: true, details: Vec::new(), stopped: false });
    told.push(Event::Working { doing: None, secs: 4 });
    told
}

/// The window with one pane, the Thread, whose conversation is `told`, and the panels at both sides: the list of sessions at the left and
/// `right` (the Files or the Changes) at the right. The motion is wanted, as for a person who has not asked the system for less.
fn open(cx: &mut TestAppContext, told: Vec<Event>, status: Option<PaneStatus>, right: card::View) -> Scene {
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        ws.active = 0;
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.ask_for_the_sessions();
        ws.files.open = true;
        ws.files.card.view = right;
        ws.files.card.set_test_earlier(root, (0..12).map(past).collect());
        ws
    });
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    let (_, handle, view) = &scene;
    cx.update_window(*handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(900.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    // The pane becomes a Thread as the window learns it: the terminal says who it is, and the window makes the view of it.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            terminal.status = status;
        });
    });
    cx.run_until_parked();
    scene
}

/// What asked for the window to be drawn: who was told that it had changed, and when.
#[derive(Default)]
struct Asks {
    /// (milliseconds of the stepped clock, the view that was told).
    told: Vec<(u64, &'static str)>,
}

/// The views of the window that a frame is drawn from, each watched: `now` is the clock of the test, in milliseconds, that the count reads.
fn watch_all(cx: &mut TestAppContext, workspace: &Entity<Workspace>, now: &Rc<Cell<u64>>) -> Entity<Asks> {
    fn one<T: 'static>(asks: &Entity<Asks>, view: &Entity<T>, what: &'static str, now: &Rc<Cell<u64>>, cx: &mut gpui_kit::App) {
        let now = now.clone();
        asks.update(cx, |_, cx| cx.observe(view, move |asks, _, _| asks.told.push((now.get(), what))).detach());
    }
    cx.update(|cx| {
        let asks = cx.new(|_| Asks::default());
        // The views are taken out of the window first: it is borrowed while it is read, and the watching needs the app.
        let (machines, panes) = {
            let ws = workspace.read(cx);
            let panes: Vec<_> = ws.panes.values().map(|pane| (pane.terminal.clone(), pane.view.clone(), pane.tsp.clone(), pane.chat.clone())).collect();
            (ws.machines.clone(), panes)
        };
        one(&asks, workspace, "the window", now, cx);
        one(&asks, &machines, "the computers", now, cx);
        for (terminal, screen, tsp, chat) in &panes {
            one(&asks, terminal, "a terminal", now, cx);
            one(&asks, screen, "a screen", now, cx);
            one(&asks, tsp, "a tsp view", now, cx);
            if let Some(chat) = chat {
                one(&asks, chat, "a Thread", now, cx);
            }
        }
        asks
    })
}

/// Every task that is ready runs, and the tasks they make, but no more than `TASKS_AT_MOST`: a window whose tasks never end says so here and
/// does not make the test stand still. Returns how many ran.
pub(super) fn park(cx: &mut TestAppContext) -> Result<usize, String> {
    let (mut ran, began) = (0usize, std::time::Instant::now());
    while cx.executor().tick() {
        ran += 1;
        if ran > TASKS_AT_MOST || began.elapsed() > STEP_AT_MOST {
            return Err(format!("{ran} tasks ran in {:.1} s of one step of the clock and more were ready: the window does not come to rest", began.elapsed().as_secs_f32()));
        }
    }
    Ok(ran)
}

/// What the window asked for in `RUN_MS` of the clock on a display of `hz`, taken as the platform's frame loop takes it: at each refresh the
/// timers that are due have run, the callbacks left for the next refresh run, and the window is drawn if something asked.
struct Seen {
    told: Vec<(u64, &'static str)>,
    /// (milliseconds, how many callbacks for the next refresh ran).
    callbacks: Vec<(u64, usize)>,
    /// How many refreshes drew a frame.
    drawn: u32,
    /// For a run that ends once the window is quiet (`run` with `until_quiet`): the millisecond of its last ask, when nothing but a screen asked
    /// for the `QUIET_FOR_MS` after it. None when it never came to rest within `LONGEST_MS`.
    rested: Option<u64>,
    /// How much REAL time had passed since the run began when each step ended, its draw included: the first is the frame drawn before step 1, the
    /// next is step 1, and so on. The library's animations read the real clock, so this is what tells how many steps one of them is owed.
    ended: Vec<Duration>,
    /// (milliseconds, how many times) the window asked where a program is while the tasks and the timers of a step ran, before any frame was drawn for it: a timer that does that is
    /// what makes the app look at the folders of the PATH again each second (the table of the answers asks for the next when a reader finds the last a second old).
    read_by_tasks: Vec<(u64, usize)>,
}

impl Seen {
    /// The steps (milliseconds of the stepped clock, as in `callbacks`) that an animation of `length` in REAL time still owes an ask, when it
    /// began no earlier than `lead` before the run did: the frame that comes before a step asked for it if that frame was drawn while the
    /// animation had more than `slack` to go. A machine that is slow enough owes none, and a quick one owes many; what is owed is read from
    /// the run's own trace, so no number of steps is assumed.
    fn owed_by_animation(&self, lead: Duration, length: Duration, slack: Duration, hz: u32) -> Vec<u64> {
        let owed = self.ended.iter().enumerate().take_while(|(_, ended)| lead + **ended + slack < length);
        owed.map(|(before, _)| (before as u64 + 1) * 1000 / u64::from(hz)).collect()
    }

    /// The millisecond of the last ask that was not a screen's, if there was one.
    fn last_ask(&self) -> Option<u64> {
        let told = self.told.iter().filter(|(_, who)| *who != "a screen").map(|(at, _)| *at);
        told.chain(self.callbacks.iter().map(|(at, _)| *at)).max()
    }

    /// What asked after `from` milliseconds, by whom, as one line each.
    fn after(&self, from: u64) -> Vec<String> {
        let told = self.told.iter().filter(|(at, _)| *at > from).map(|(at, who)| format!("{who} was told at {at} ms"));
        let called = self.callbacks.iter().filter(|(at, _)| *at > from).map(|(at, n)| format!("{n} callback(s) for the next refresh ran at {at} ms"));
        told.chain(called).collect()
    }

    /// How many times each view was told between `from` (not counted) and `to` milliseconds.
    fn by_whom(&self, from: u64, to: u64) -> BTreeMap<&'static str, usize> {
        let mut count = BTreeMap::new();
        for (at, who) in &self.told {
            if *at > from && *at <= to {
                *count.entry(*who).or_default() += 1;
            }
        }
        count
    }
}

/// `by_whom` as a line, for what the run says of itself.
fn said(count: &BTreeMap<&'static str, usize>) -> String {
    count.iter().map(|(who, n)| format!("{who} {n}")).collect::<Vec<_>>().join(", ")
}

/// Runs the clock of the window by hand for `RUN_MS`, as a display of `hz` hertz would refresh it. When `turn_ends` is told, the agent's turn
/// ends at that millisecond: the Thread is told it is done and the pane's status says so. With `until_quiet` the run ends instead once
/// nothing but a screen has asked for `QUIET_FOR_MS` (and not before `QUIET_FROM_MS`), and at the latest at `LONGEST_MS`: what a window of tabs
/// asks for while it comes up is timed by the real clock (the library's animations read `Instant::now`), so how long it takes is not a number
/// of the stepped clock.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, hz: u32, turn_ends: Option<u64>, until_quiet: bool) -> Result<Seen, String> {
    let now = Rc::new(Cell::new(0u64));
    let asks = watch_all(cx, workspace, &now);
    let step = Duration::from_secs_f64(1.0 / f64::from(hz));
    let mut seen = Seen { told: Vec::new(), callbacks: Vec::new(), drawn: 0, rested: None, ended: Vec::new(), read_by_tasks: Vec::new() };
    let mut counted = 0usize;
    let (mut counted_not_screens, mut last_ask) = (0usize, 0u64);
    let mut over = false;
    let began = std::time::Instant::now();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    seen.ended.push(began.elapsed());
    for n in 1..=(u64::from(hz) * if until_quiet { LONGEST_MS } else { RUN_MS } / 1000) {
        cx.executor().advance_clock(step);
        crate::widgets::advance_clock(step);
        now.set(n * 1000 / u64::from(hz));
        if !over && turn_ends.is_some_and(|at| now.get() >= at) {
            over = true;
            cx.update(|cx| {
                let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
                terminal.update(cx, |terminal, cx| {
                    terminal.hears(&[Event::Done { how: How::Fine, words: "The build is fixed.".into(), secs: 7 }], cx);
                    terminal.status = Some(status(AgentState::Done));
                });
            });
        }
        let read_before = crate::testkit::programs_first::kept_asks_by_this_thread();
        park(cx)?;
        let read_by_tasks = crate::testkit::programs_first::kept_asks_by_this_thread() - read_before;
        if read_by_tasks > 0 {
            seen.read_by_tasks.push((now.get(), read_by_tasks));
        }
        let callbacks = cx.update_window(handle, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
        if callbacks > 0 {
            seen.callbacks.push((now.get(), callbacks));
            last_ask = now.get();
        }
        let (told, not_screens) = cx.update(|cx| {
            let told = &asks.read(cx).told;
            (told.len(), told.iter().filter(|(_, who)| *who != "a screen").count())
        });
        if not_screens > counted_not_screens {
            counted_not_screens = not_screens;
            last_ask = now.get();
        }
        if told > counted || callbacks > 0 {
            counted = told;
            seen.drawn += 1;
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            park(cx)?;
        }
        seen.ended.push(began.elapsed());
        if until_quiet && now.get() >= QUIET_FROM_MS && now.get() >= last_ask + QUIET_FOR_MS {
            seen.rested = Some(last_ask);
            break;
        }
        if until_quiet && seen.drawn > FRAMES_AT_MOST {
            break;
        }
    }
    seen.told = cx.update(|cx| asks.read(cx).told.clone());
    Ok(seen)
}

/// The count of a window for a display of 60 and one of 120 hertz, each from the same start.
fn at_both(cx: &mut TestAppContext, told: Vec<Event>, status: Option<PaneStatus>, right: card::View, turn_ends: Option<u64>) -> Vec<(u32, Seen)> {
    let mut seen = Vec::new();
    for hz in [60_u32, 120] {
        let (guard, handle, workspace) = open(cx, told.clone(), status.clone(), right);
        let one = run(cx, handle, &workspace, hz, turn_ends, false);
        // The window is closed with what its timers had left: one that stays open goes on asking while the next one is counted.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        let _ = park(cx);
        drop(guard);
        let one = one.unwrap_or_else(|why| panic!("on a display of {hz} Hz {why}"));
        let end = turn_ends.unwrap_or(RUN_MS);
        eprintln!(
            "rest asks: {right:?} at the right, {hz:>3} Hz: {} frames drawn in {} s; asked from 0.6 s to {:.1} s by: {}; after that by: {}; refresh callbacks: {} (the last at {} ms)",
            one.drawn,
            RUN_MS / 1000,
            end as f32 / 1000.0,
            said(&one.by_whom(SETTLED_AFTER_MS, end)),
            said(&one.by_whom(end, RUN_MS)),
            one.callbacks.len(),
            one.callbacks.last().map_or(0, |(at, _)| *at),
        );
        seen.push((hz, one));
    }
    seen
}

/// A window at rest, as a person leaves it: what it may ask for, and when.
fn rests(seen: &Seen, hz: u32) {
    // The window and the Thread are not asked for anything once the panels are in, and nothing is left for the next refresh of the display.
    let by_whom = seen.by_whom(SETTLED_AFTER_MS, RUN_MS);
    for who in by_whom.keys() {
        assert_eq!(*who, "a screen", "on a display of {hz} Hz the {who} asked for a frame after {SETTLED_AFTER_MS} ms: {}", seen.after(SETTLED_AFTER_MS).join(", "));
    }
    assert!(seen.callbacks.iter().all(|(at, _)| *at <= SETTLED_AFTER_MS), "something was left for the next refresh of a display of {hz} Hz: {:?}", seen.callbacks);
    // The screen is told once, when its scrollbar's hold of 2 s ends, and not again.
    assert!(by_whom.get("a screen").copied().unwrap_or(0) <= 1, "on a display of {hz} Hz: {}", seen.after(SETTLED_AFTER_MS).join(", "));
    assert_eq!(seen.after(HOLDS_OVER_MS), Vec::<String>::new(), "a window at rest on a display of {hz} Hz asked for frames after {HOLDS_OVER_MS} ms");
}

#[gpui_kit::test]
fn a_thread_with_the_sessions_and_the_files_open_and_a_person_who_does_nothing_asks_for_no_frame_after_600_ms(cx: &mut TestAppContext) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    for (hz, seen) in at_both(cx, at_rest(), None, card::View::Files, None) {
        rests(&seen, hz);
    }
}

#[gpui_kit::test]
fn a_thread_with_the_sessions_and_the_changes_open_and_a_person_who_does_nothing_asks_for_no_frame_after_600_ms(cx: &mut TestAppContext) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    for (hz, seen) in at_both(cx, at_rest(), None, card::View::Changes, None) {
        rests(&seen, hz);
    }
}

/// A window at rest asks where no program is, and so starts no look at the folders of the PATH. The app reads where a program is from a table in memory, which asks the folders for the next answer
/// on a thread of its own as soon as a reader finds the last one a second old (`os_exec::Kept::read`), so a task or a timer of a window that stands still and asks once a second keeps the folders
/// being looked at for ever: on a Windows PC that look is twelve opens of a file for each folder of the PATH and each name (the `PATHEXT` endings). The draws of a window are the readers, and
/// they come with the frames that something asked for; what is counted here is what the tasks and the timers ask, between the frames, once the panels are in.
#[gpui_kit::test]
fn a_thread_with_the_sessions_and_the_files_open_and_a_person_who_does_nothing_looks_for_no_program_after_600_ms(cx: &mut TestAppContext) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    let _alone = crate::testkit::programs_first::alone();
    let (guard, handle, workspace) = open(cx, at_rest(), None, card::View::Files);
    let seen = run(cx, handle, &workspace, 60, None, false);
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    let _ = park(cx);
    drop(guard);
    let seen = seen.unwrap_or_else(|why| panic!("on a display of 60 Hz {why}"));
    let while_it_comes_up: usize = seen.read_by_tasks.iter().filter(|(at, _)| *at <= SETTLED_AFTER_MS).map(|(_, n)| n).sum();
    eprintln!("rest asks: where a program is was asked {while_it_comes_up} times by the tasks of the first {SETTLED_AFTER_MS} ms and {:?} after that", seen.read_by_tasks.iter().filter(|(at, _)| *at > SETTLED_AFTER_MS).collect::<Vec<_>>());
    let after: Vec<&(u64, usize)> = seen.read_by_tasks.iter().filter(|(at, _)| *at > SETTLED_AFTER_MS).collect();
    assert!(after.is_empty(), "a window at rest asked where a program is, by its tasks and timers, after {SETTLED_AFTER_MS} ms (at these milliseconds, so many times): {after:?}");
}

#[gpui_kit::test]
fn a_thread_whose_agent_is_at_work_asks_by_timers_the_same_on_any_display_and_stops_when_the_turn_ends(cx: &mut TestAppContext) {
    asks_while_at_work(cx, working(), true);
}

/// MENDED to b2493 (found in the whole run of the batch of 2026-11-19): the live line rolls its words in 300 ms, a roll that is drawn at the display's own rate, so a Thread whose line
/// moves asks for about 40 frames a second at 60 Hz and about 50 at 120 Hz (90 and 125 in the 2.4 s that are counted): the claim that the count is the same on any display holds for
/// the Thread whose line is silent (the test above) and no longer for this one. What stays for it is the budget and the quiet after the turn, the two things that cost a person
/// something. That the roll is drawn at the display's rate is a choice for him (filed).
#[gpui_kit::test]
fn a_thread_whose_line_moves_asks_within_the_budget_on_any_display_and_stops_when_the_turn_ends(cx: &mut TestAppContext) {
    asks_while_at_work(cx, working_after_a_call(), false);
}

/// What the Thread asks for while its agent is at work and after its turn has ended, on a display of 60 and on one of 120 hertz. `same`: the counts of the two displays must be the same.
fn asks_while_at_work(cx: &mut TestAppContext, told: Vec<Event>, same: bool) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    let seconds = (TURN_ENDS_MS - SETTLED_AFTER_MS) as f32 / 1000.0;
    let mut asked_by_thread = Vec::new();
    for (hz, seen) in at_both(cx, told, Some(status(AgentState::Working)), card::View::Files, Some(TURN_ENDS_MS)) {
        // While the agent is at work the Thread asks (the line that says what it does: the one thing that moves for the Thread in front, A829) and the window
        // does not (the marks of its tab and of its head stand still while the line stands), and no other view asks but the screen once at the end of a
        // scrollbar's hold.
        let at_work = seen.by_whom(SETTLED_AFTER_MS, TURN_ENDS_MS);
        assert!(at_work.get("a Thread").copied().unwrap_or(0) > 0, "an agent at work is seen at work in the Thread on a display of {hz} Hz: {}", said(&at_work));
        assert_eq!(
            at_work.get("the window").copied().unwrap_or(0),
            0,
            "the work of the Thread in front is told by its line alone, so the window asks for nothing on a display of {hz} Hz: {}",
            said(&at_work)
        );
        for who in at_work.keys() {
            assert!(["a Thread", "the window", "a screen"].contains(who), "on a display of {hz} Hz the {who} asked while the agent was at work: {}", said(&at_work));
        }
        let a_second = at_work.values().sum::<usize>() as f32 / seconds;
        assert!(a_second <= ASKS_A_SECOND_AT_MOST, "a window with an agent at work on a display of {hz} Hz asks {a_second} times a second: {}", said(&at_work));
        asked_by_thread.push(at_work.get("a Thread").copied().unwrap_or(0));
        // The turn ends: the line goes, and the window and the Thread ask for nothing a moment after.
        assert_eq!(
            seen.after(TURN_ENDS_MS + QUIET_AFTER_TURN_MS),
            Vec::<String>::new(),
            "a window whose turn ended asked for frames after {QUIET_AFTER_TURN_MS} ms on a display of {hz} Hz; everything it asked for since the turn ended: {}",
            seen.after(TURN_ENDS_MS).join(", ")
        );
    }
    // The same number of asks of the Thread on a display of 60 hertz and on one of 120: a timer asks, and the refresh does not. Under the agent's own words the line is silent and the Thread
    // asks only a few times (3 and 2), so the ten per cent of such a count is less than one ask: a count is the same when it differs by no more than one (b2493).
    let (slow, fast) = (asked_by_thread[0] as f32, asked_by_thread[1] as f32);
    assert!(!same || (slow - fast).abs() <= (0.1 * slow.max(fast)).max(1.0), "the Thread asked {slow} times at 60 Hz and {fast} at 120 Hz");
}

/// Seed 28 of the model walk (b382, fix131 r4): five of seven tabs pinned at 125 per cent, in a window in which the strip's two tabs fit while
/// the list of all tabs is not there and do not when it is. The window asked for a frame for ever (each frame made the next, and `park` says
/// so). The scene of the tests above has one tab and the strip has nothing to decide there, so none of them would have shown it; a window
/// with this strip does, and it is the one scene of the walk's four that a person could have in front of them.
#[gpui_kit::test]
fn a_window_whose_two_tabs_fit_the_strip_only_without_the_list_of_all_tabs_asks_for_no_frame_at_rest(cx: &mut TestAppContext) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    let (guard, handle, workspace) = a_window_of_tabs(cx, 7, 5, 125);
    let (rest, chip) = bar_around_the_strip(cx, handle, &workspace, 1.25);
    // The room of the strip without the list is a little under what the list takes more than the two tabs need (244 points: 286 to 292 here), and
    // with the list standing it is under 244: the window comes to this width from a narrow one, in which the strip is folded and the list stands.
    let width = rest + (2.0 * tabs::CROWDED_WIDTH + tabs::GAP) * 1.25 + chip - 3.0 * 1.25;
    // A strip that reports something else in each frame tells the window in each frame, so the frames are looked at first: the clock of a window
    // in that loop does not come back from its step at all (the draws are tasks of the step, and each one makes the next), and this test would stand.
    let reports = strip_reports(cx, handle, &workspace, width, 6);
    assert!(
        reports[3..].iter().all(|report| *report == reports[5]),
        "at {width} points the strip went on changing from one frame to the next, and a window whose strip does that is drawn again at every frame: {:?}",
        &reports[3..]
    );
    let seen = run(cx, handle, &workspace, 60, None, true);
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    let _ = park(cx);
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
    drop(guard);
    let seen = seen.unwrap_or_else(|why| panic!("on a display of 60 Hz {why}"));
    eprintln!("rest asks: seven tabs, {width} points wide: its last ask was at {:?} ms, and it asked for nothing but a screen for {QUIET_FOR_MS} ms after", seen.last_ask());
    assert!(
        seen.rested.is_some(),
        "the window had not come to rest on a display of 60 Hz: it drew {} frames (at most {FRAMES_AT_MOST} in {} s are waited for), asked at {} refreshes and for the last time at {:?} ms",
        seen.drawn,
        LONGEST_MS / 1000,
        seen.callbacks.len(),
        seen.last_ask()
    );
}

/// The asks of a window of terminals after it comes up (fix139, b405 a): which view asks, and what ends them. The seven-tab test above waits
/// for rest and counts no seconds; this one says where the asks of the first second come from, so that a view of the window that begins to ask
/// is seen at once and the library's scrollbar is not blamed for it.
#[gpui_kit::test]
fn the_asks_of_a_window_of_terminals_after_it_comes_up_are_the_scrollbars_of_its_screens_and_end_when_motion_is_reduced(cx: &mut TestAppContext) {
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("rest asks: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    for (label, reduced) in [("with motion", false), ("with motion reduced", true)] {
        let scene_began = std::time::Instant::now();
        let (guard, handle, workspace) = a_window_of_tabs(cx, 7, 5, 125);
        let _ = strip_reports(cx, handle, &workspace, 1100.0, 6);
        // Reduce motion reaches the library's animations and Cursio's own together, as the window takes it when it is brought up (`follow_the_system`): a pane
        // whose width changes as the window comes up dissolves its old lines into the new, and under reduced motion it does not (`resize_glide`).
        cx.update(|cx| {
            cx.set_reduce_motion(reduced);
            crate::widgets::follow_the_system(cx);
        });
        let lead = scene_began.elapsed();
        let seen = run(cx, handle, &workspace, 60, None, true);
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        let _ = park(cx);
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
        crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
        drop(guard);
        let seen = seen.unwrap_or_else(|why| panic!("{label}: {why}"));
        let by_whom = seen.by_whom(0, LONGEST_MS);
        eprintln!("rest asks: seven tabs {label}: told {}; {} steps with callbacks, the last at {:?} ms", said(&by_whom), seen.callbacks.len(), seen.callbacks.last().map(|(at, _)| *at));
        assert!(by_whom.keys().all(|who| *who == "a screen"), "{label}: only the screens are told, never the window, its strip or its bar: {}", said(&by_whom));
        if reduced {
            // The scrollbar snaps: what the first frame asked for is all that is left for the next refresh (a screen is still told once, when its
            // hold of 2 s ends, as in the tests above).
            assert!(seen.callbacks.iter().all(|(at, _)| *at <= 1000 / 60 + 1), "{label}: nothing is left for the next refresh after the first frame: {:?}", seen.callbacks);
        } else {
            // The scrollbar comes in over its `enter`, which the library times by the REAL clock, so how many steps of the stepped clock it asks at
            // follows the speed of the machine (23 on a quiet one, one on a loaded one, b432) and no number of steps is held to. What is held to it
            // is what the run's own trace says it owed: a step whose frame before it was drawn well inside the entrance, which began no earlier than
            // the scene did, must have asked. A machine too slow to owe a step owes none and says so. Then the window is at rest (the run ended by rest).
            let enter = cx.update(|cx| gpui_kit::base::Theme::global(cx).scrollbar.motion().enter());
            let owed = seen.owed_by_animation(lead, enter, enter / ENTRANCE_SLACK_PARTS, 60);
            let missing: Vec<u64> = owed.iter().copied().filter(|at| !seen.callbacks.iter().any(|(asked, _)| asked == at)).collect();
            eprintln!("rest asks: seven tabs {label}: the entrance of {enter:?} left room for {} steps on this machine ({lead:?} to come up), and {} of them asked", owed.len(), owed.len() - missing.len());
            assert!(missing.is_empty(), "{label}: the scrollbars' entrance of {enter:?} began no earlier than the scene, which was up {lead:?} before the run; the steps at {missing:?} ms were drawn inside it and asked for nothing (asked at {:?})", seen.callbacks);
            assert!(seen.rested.is_some(), "{label}: the window came to rest: it drew {} frames, the last ask at {:?} ms", seen.drawn, seen.last_ask());
        }
    }
}
