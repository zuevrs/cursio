//! What the Threads of tabs that nobody looks at keep doing while the window stands still: how often they wake, what they ask the window to draw, and what that costs.
//! One Thread is in front and five are behind it, in a window of GPUI's test platform whose clock is moved by hand, so the counts are of the program and not of the machine that
//! runs it: the owners that keep a clock (the beat of a Thread and the timer of the pace of its answer: `keeps_the_beat`, `has_pace_timer`), the times each owner told that it changed,
//! the frames each view drew (`frame_log`), and what the work asked of the allocator. The panes are stand-ins whose Threads are told what an agent would say; no agent is started and nothing
//! is asked of the system. The window's own look once a second (`look_for_quiet`) is left off in the stand-in, as it is in every other test of the window, so what is counted is what the
//! Threads own. The timers that went off are in the scheduler's own log, which `DEBUG_SCHEDULER=1` turns on, between the lines that say `measuring` and `measured`.
//!
//! The table has each row twice: `old` is the window that has not told its Threads where they stand, so each of them keeps the clocks of a Thread in front (what every window did
//! before it told them), and `told` is the window after it told them (`Workspace::focus_current`, as each change of tab does). `CURSIO_HIDDEN_THREADS_TABLE=1 cargo test
//! hidden_threads_table -- --nocapture --test-threads 1` prints it (and the tests that are no table hold what it shows).

use super::away_status_tests::{marked, prints, says, scene, up, THREAD};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{AskKind, Detail, Event, How, Shape};
use crate::testkit::alloc::{asked_in, held_now, Asked};
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The Threads of the window, as the numbers of their panes: the last is in front.
const PANES: [PaneId; 6] = [91, 92, 93, 94, 95, 96];
const FRONT: PaneId = 96;

/// How far the clock moves at a time: short enough that a timer that asks again at once is counted each time it goes off.
const STEP: Duration = Duration::from_millis(10);

/// The seconds of stillness that a row counts, and the seconds before them that it lets go by, for a Thread that was told it stands behind to have ended what it had begun.
const SECONDS: u32 = 20;
const WARM: u32 = 2;

fn words(count: usize) -> String {
    (0..count).map(|n| format!("word{n} ")).collect()
}

/// The program of a pane tells `events`, as the pump of the pane does: the events, and the one `notify` that ends a batch of them (`Terminal::hears` is the events alone and tells nobody,
/// so the Thread over the pane would hear of nothing).
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

fn hello(pane: PaneId) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("hidden-threads-{pane}")) }]
}

/// A turn that ended and left nothing running.
fn at_rest(pane: PaneId) -> Vec<Event> {
    let mut events = hello(pane);
    events.extend([Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Said { text: "Hello.".into(), fresh: true }]);
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    events
}

/// What the Thread of a pane is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    /// Its turn ended: nothing runs.
    Rest,
    /// A turn began and has said nothing yet.
    Work,
    /// A turn at work whose answer has begun: more of it comes from `stream_into`.
    Stream,
    /// A turn at work that stopped to ask the person a question.
    Ask,
}

impl Doing {
    /// What the program says after the Thread stood at rest, when it begins this: the message, the start, and the word of what it is doing (the line over the field counts the
    /// seconds of a turn from it). Nothing where the Thread stays at rest.
    fn turn(self) -> Vec<Event> {
        if self == Doing::Rest {
            return Vec::new();
        }
        let mut events = vec![
            Event::User { text: "go".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: Some("thinking".into()), secs: 0 },
        ];
        match self {
            Doing::Stream => events.push(Event::Said { text: words(8), fresh: true }),
            Doing::Ask => events.push(Event::Ask {
                id: 7,
                what: AskKind::Question,
                title: "Which one?".into(),
                details: Vec::new(),
                offers: vec!["A".into(), "B".into()],
                shape: Shape::default(),
            }),
            Doing::Rest | Doing::Work => {}
        }
        events
    }
}

/// Which of the six Threads do it: the one in front, the five behind it, or all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Front,
    Behind,
    All,
}

impl Who {
    fn panes(self) -> Vec<PaneId> {
        PANES.iter().copied().filter(|pane| self == Who::All || (self == Who::Front) == (*pane == FRONT)).collect()
    }
}

/// A window with Threads in its tabs, and what it cost to set up.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    /// Whether the window tells its Threads where they stand (as it does at each change of tab), or leaves each of them as a Thread in front is (as every window did before it told them).
    told: bool,
    /// What the window and its Threads hold in the heap of the test, in bytes.
    built: isize,
    /// How long the first frame of the window took to draw, which is wall time (so it is for a look at the order, not a pin).
    first_frame: Duration,
}

/// A window whose tabs hold the panes of `tabs` (the last tab is in front). Each Thread stood at rest and has been in front once, so that its rows were drawn to their end, as a
/// Thread that a person has been in and left is; then the Threads of `who` begin what `doing` says, and the others stay at rest. With `told` the window tells its Threads where they stand
/// at each change of tab; without it each Thread is as a Thread in front is.
fn threads_in(cx: &mut TestAppContext, tabs: &[&[PaneId]], doing: Doing, who: Who, told: bool) -> Scene {
    let began = held_now();
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for panes in tabs {
            tab_of(&mut ws, panes, &format!("thread {}", panes[0]), window, cx);
        }
        ws.active = tabs.len() - 1;
        ws.focus_current(window, cx);
        ws
    });
    for pane in tabs.iter().flat_map(|panes| panes.iter().copied()) {
        tell(cx, &workspace, pane, &at_rest(pane));
    }
    cx.update(|cx| {
        for pane in tabs.iter().flat_map(|panes| panes.iter().copied()) {
            assert!(workspace.read(cx).panes[&pane].chat.is_some(), "the stand-in pane {pane} shows a Thread");
        }
    });
    let first = std::time::Instant::now();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let first_frame = first.elapsed();
    let mut scene = Scene { _guard: guard, handle, workspace, told, built: 0, first_frame };
    // Each tab comes to the front in turn, the last one at the end, as it is the one that stays in front.
    for ix in 0..tabs.len() {
        go_to(cx, &scene, ix);
    }
    for pane in who.panes() {
        let events = doing.turn();
        if !events.is_empty() {
            tell(cx, &scene.workspace, pane, &events);
        }
    }
    scene.built = held_now() - began;
    scene
}

/// The window of six tabs of one Thread each.
fn six_threads(cx: &mut TestAppContext, doing: Doing, who: Who, told: bool) -> Scene {
    let tabs: Vec<[PaneId; 1]> = PANES.iter().map(|pane| [*pane]).collect();
    let tabs: Vec<&[PaneId]> = tabs.iter().map(|panes| panes.as_slice()).collect();
    threads_in(cx, &tabs, doing, who, told)
}

/// The window tells each Thread where it stands, as it does at each change of focus.
fn tell_the_threads(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Every Thread is as a Thread in front is, whatever tab it is in: what each Thread was before the window told it where it stands.
fn forget_where_they_stand(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let chats: Vec<Entity<crate::chat_ui::ChatView>> = workspace.read(cx).panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            chat.update(cx, |chat, cx| chat.set_in_front(true, cx));
        }
    });
    cx.run_until_parked();
}

fn close_window(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The window comes to the tab at `ix` as a click on it does, and a frame is drawn: how long that took (wall time). A window that does not tell its Threads where they stand is
/// left as it was before the click, for the Threads to be as they were.
fn go_to(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> Duration {
    let began = std::time::Instant::now();
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let took = began.elapsed();
    cx.run_until_parked();
    if !scene.told {
        forget_where_they_stand(cx, &scene.workspace);
    }
    took
}

/// Where each Thread of the window stands as the window has told it: in front (true) or behind.
fn standing(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> BTreeMap<PaneId, bool> {
    cx.update(|cx| workspace.read(cx).panes.iter().filter_map(|(id, pane)| Some((*id, pane.chat.as_ref()?.read(cx).is_in_front()))).collect())
}

/// Tells each Thread of `panes` the next piece of its answer.
fn stream_into(cx: &mut TestAppContext, workspace: &Entity<Workspace>, panes: &[PaneId], chunk: &str) {
    cx.update(|cx| {
        for pane in panes {
            let terminal = workspace.read(cx).panes[pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Said { text: chunk.to_string(), fresh: false }], cx);
                cx.notify();
            });
        }
    });
}

/// How often each owner was told that it changed, by the name of its place: `window` is the workspace, the others are the Thread and the program model of the pane in front
/// and of the five behind it.
struct Watch {
    counts: Vec<(&'static str, Rc<Cell<u32>>)>,
    _held: Vec<Subscription>,
}

impl Watch {
    fn of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Watch {
        cx.update(|cx| {
            let mut watch = Watch { counts: Vec::new(), _held: Vec::new() };
            let window = Rc::new(Cell::new(0));
            let counted = window.clone();
            watch._held.push(cx.observe(workspace, move |_, _| counted.set(counted.get() + 1)));
            watch.counts.push(("window", window));
            let panes: Vec<(PaneId, Entity<crate::chat_ui::ChatView>, Entity<Terminal>)> =
                workspace.read(cx).panes.iter().filter_map(|(id, pane)| Some((*id, pane.chat.clone()?, pane.terminal.clone()))).collect();
            let (thread_front, thread_behind) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
            let (program_front, program_behind) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
            for (id, chat, terminal) in panes {
                let (thread, program) = if id == FRONT { (&thread_front, &program_front) } else { (&thread_behind, &program_behind) };
                let (thread, program) = (thread.clone(), program.clone());
                watch._held.push(cx.observe(&chat, move |_, _| thread.set(thread.get() + 1)));
                watch._held.push(cx.observe(&terminal, move |_, _| program.set(program.get() + 1)));
            }
            watch.counts.push(("thread front", thread_front));
            watch.counts.push(("thread behind", thread_behind));
            watch.counts.push(("program front", program_front));
            watch.counts.push(("program behind", program_behind));
            watch
        })
    }

    fn read(&self) -> BTreeMap<&'static str, u32> {
        self.counts.iter().map(|(name, count)| (*name, count.get())).collect()
    }
}

/// What a stretch of still seconds cost.
#[derive(Debug, Default)]
struct Reading {
    seconds: u32,
    /// The times each owner was told that it changed (`Watch`).
    changed: BTreeMap<&'static str, u32>,
    /// The frames each view drew (`frame_log`): `workspace` is the window, `thread` each Thread that was drawn.
    drawn: BTreeMap<&'static str, u32>,
    /// What the work asked of the allocator, the feed included.
    asked: Asked,
    /// What the test thread holds more at the end than at the start, in bytes.
    grown: isize,
}

impl Reading {
    fn per_second(&self, count: u64) -> f32 {
        count as f32 / self.seconds.max(1) as f32
    }

    fn told(&self, name: &str) -> u32 {
        self.changed.get(name).copied().unwrap_or(0)
    }

    fn drew(&self, name: &str) -> u32 {
        self.drawn.get(name).copied().unwrap_or(0)
    }

    fn line(&self, title: &str) -> String {
        let note = |name: &str| self.per_second(u64::from(self.told(name)));
        let draw = |name: &str| self.per_second(u64::from(self.drew(name)));
        format!(
            "{title:<46} told: window {:>6.1} thread front {:>5.1} behind {:>5.1} program front {:>5.1} behind {:>5.1} | drawn: window {:>6.1} threads {:>6.1} rows {:>6.1} | asked {:>7.0} requests/s {:>9.0} B/s | grown {:>8} B",
            note("window"),
            note("thread front"),
            note("thread behind"),
            note("program front"),
            note("program behind"),
            draw("workspace"),
            draw("thread"),
            draw("rows-built"),
            self.per_second(self.asked.requests),
            self.per_second(self.asked.bytes),
            self.grown,
        )
    }
}

/// `seconds` of the window's clock with nobody touching it, as the platform runs them: the clock moves `STEP` at a time and what is due runs (the executor of the test runs every task that is due
/// inside the step, so the timers that went off are counted by the scheduler's own log, which `DEBUG_SCHEDULER=1` turns on and the two lines that say `measuring` and `measured` fence), and
/// `feed` is called once for each tenth of a second first (with the number of the tenth), for an agent that goes on writing.
fn idle_for(cx: &mut TestAppContext, workspace: &Entity<Workspace>, seconds: u32, feed: &mut dyn FnMut(&mut TestAppContext, u32)) -> Reading {
    let watch = Watch::of(cx, workspace);
    crate::frame_log::count_in_test();
    let _ = crate::frame_log::drawn_in_test();
    let held = held_now();
    eprintln!("hidden_threads: measuring {seconds} s");
    let ((), asked) = asked_in(|| {
        for tenth in 0..seconds * 10 {
            feed(cx, tenth);
            for _ in 0..10 {
                crate::widgets::advance_clock(STEP);
                cx.executor().advance_clock(STEP);
            }
        }
    });
    eprintln!("hidden_threads: measured");
    let drawn = crate::frame_log::drawn_in_test();
    crate::frame_log::stop_counting_in_test();
    Reading { seconds, changed: watch.read(), drawn, asked, grown: held_now() - held }
}

/// What the window is told about its surroundings for a stretch: less motion asked for or not, and in front or not. Both are the process's (this thread's, in a test), so
/// they are given back when this goes, also when the test fails.
struct Surroundings;

impl Surroundings {
    fn set(cx: &mut TestAppContext, less_motion: bool, in_front: Option<bool>) -> Surroundings {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(less_motion);
            crate::widgets::follow_the_system(cx);
        });
        crate::notify::pretend_active(in_front);
        Surroundings
    }
}

impl Drop for Surroundings {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
        crate::motion_flags::ask_for_less(false);
    }
}

/// What a row of the table asks for: the Threads of `who` are doing `doing`, in the surroundings given, with the window telling its Threads where they stand or not.
#[derive(Clone, Copy)]
struct Case {
    title: &'static str,
    doing: Doing,
    who: Who,
    less_motion: bool,
    in_front: Option<bool>,
    told: bool,
}

/// What a row measured, and what the window cost to set up.
struct Row {
    reading: Reading,
    runs: Runs,
    built: isize,
    first_frame: Duration,
}

/// How many Threads have the beat of a second running, and a timer set for the next step of the pace of an answer: `(beats, pace timers)`, of the Thread in front and of the five behind it.
#[derive(Clone, Copy, Debug, Default)]
struct Runs {
    front: (usize, usize),
    behind: (usize, usize),
}

fn what_runs(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Runs {
    cx.update(|cx| {
        let mut runs = Runs::default();
        for (id, pane) in &workspace.read(cx).panes {
            let Some(chat) = pane.chat.as_ref() else { continue };
            let chat = chat.read(cx);
            let place = if *id == FRONT { &mut runs.front } else { &mut runs.behind };
            place.0 += usize::from(chat.keeps_the_beat());
            place.1 += usize::from(chat.has_pace_timer());
        }
        runs
    })
}

/// The marks of work that the window drew, by the names of their probes (`work-turning-...` moves and asks its window for frames, `work-still-...` stands), to say which of them move.
fn marks_drawn() -> String {
    let all = crate::probe::all();
    let mut names: Vec<&str> = all.lines().filter_map(|line| line.split(':').next()).filter(|name| name.starts_with("work-")).collect();
    names.sort_unstable();
    names.join(" ")
}

/// One row of the table: the six Threads set up as `case` says, then `WARM` seconds that are not counted and `SECONDS` of stillness that are (the Threads that stream go on writing).
fn run(cx: &mut TestAppContext, case: Case) -> Row {
    run_for(cx, case, WARM, SECONDS)
}

/// `run`, with the seconds that are let go by and the seconds that are counted given.
fn run_for(cx: &mut TestAppContext, case: Case, warm: u32, seconds: u32) -> Row {
    let scene = six_threads(cx, case.doing, case.who, case.told);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx, case.less_motion, case.in_front);
    let streaming = if case.doing == Doing::Stream { case.who.panes() } else { Vec::new() };
    let workspace = scene.workspace.clone();
    let mut feed = |cx: &mut TestAppContext, tenth: u32| {
        if !streaming.is_empty() {
            stream_into(cx, &workspace, &streaming, &format!("more{tenth} {}", words(6)));
        }
    };
    let _ = idle_for(cx, &scene.workspace, warm, &mut feed);
    let reading = idle_for(cx, &scene.workspace, seconds, &mut feed);
    let runs = what_runs(cx, &scene.workspace);
    let label = format!("{} [{}]", case.title, if case.told { "told" } else { "old" });
    eprintln!("{}", reading.line(&label));
    eprintln!("{:<46} at the end: beats front {} behind {}, pace timers front {} behind {}", "", runs.front.0, runs.behind.0, runs.front.1, runs.behind.1);
    eprintln!("{:<46} marks of work in the last frame: {}", "", marks_drawn());
    let row = Row { reading, runs, built: scene.built, first_frame: scene.first_frame };
    close_window(cx, &scene);
    row
}

const SEEN: Option<bool> = Some(true);
const UNSEEN: Option<bool> = Some(false);

fn rss() -> u64 {
    crate::project::proc_stat_of(std::process::id(), 0).map_or(0, |stat| stat.rss_bytes as u64)
}

/// The tables print what the Threads cost, and take minutes: each prints only where it is asked for (`CURSIO_HIDDEN_THREADS_TABLE=1 DEBUG_SCHEDULER=1 cargo test ... hidden_threads_table --
/// --nocapture --test-threads 1`). They are no `#[ignore]`: the Windows lint counts the ignored tests and never lets that count grow, and a table that does nothing without its variable costs
/// a gate nothing.
fn table_is_asked_for() -> bool {
    std::env::var_os("CURSIO_HIDDEN_THREADS_TABLE").is_some()
}

#[gpui_kit::test]
fn hidden_threads_table_of_idle_wakes(cx: &mut TestAppContext) {
    if !table_is_asked_for() {
        return;
    }
    eprintln!("hidden_threads: one Thread in front and five behind, {SECONDS} s of the window's clock after {WARM} s, stand-in panes (test profile, crate at opt-level 0)");
    let case = |title, doing, who, less_motion, in_front, told| Case { title, doing, who, less_motion, in_front, told };
    let mut built = Vec::new();
    for told in [false, true] {
        for row in [
            case("rest: all six", Doing::Rest, Who::All, false, SEEN, told),
            case("work: the front one", Doing::Work, Who::Front, false, SEEN, told),
            case("work: the five behind", Doing::Work, Who::Behind, false, SEEN, told),
            case("work: the five behind, window not in front", Doing::Work, Who::Behind, false, UNSEEN, told),
            case("work: the five behind, less motion", Doing::Work, Who::Behind, true, SEEN, told),
            case("stream: the front one", Doing::Stream, Who::Front, false, SEEN, told),
            case("stream: the five behind", Doing::Stream, Who::Behind, false, SEEN, told),
            case("stream: the five behind, window not in front", Doing::Stream, Who::Behind, false, UNSEEN, told),
            case("stream: the five behind, less motion", Doing::Stream, Who::Behind, true, SEEN, told),
            case("ask: the five behind", Doing::Ask, Who::Behind, false, SEEN, told),
        ] {
            let done = run(cx, row);
            built.push((row.title, row.told, done.built, done.first_frame));
        }
    }
    for (title, told, bytes, first) in built {
        eprintln!("setup {title:<46} [{}] the window and its six Threads hold {bytes} B, first frame {first:?}", if told { "told" } else { "old" });
    }
    eprintln!("resident size of the test process at the end of the table: {} B", rss());
}

/// The Thread in front at work, in a window that told its Threads where they stand and in one that did not, by turns: what it asks the window to draw is its own and the same in both.
#[gpui_kit::test]
fn hidden_threads_table_of_the_front_thread(cx: &mut TestAppContext) {
    if !table_is_asked_for() {
        return;
    }
    eprintln!("hidden_threads: the Thread in front at work, window told or not, by turns");
    for told in [false, true, false, true] {
        let _ = run(cx, Case { title: "work: the front one, by turns", doing: Doing::Work, who: Who::Front, less_motion: false, in_front: SEEN, told });
    }
}

/// A window whose five Threads behind the one in front stream their answers, then each of the five is brought to the front in turn: what the click costs up to the first frame (wall
/// time, so the middle one of the five is told), and what the second after it costs.
#[gpui_kit::test]
fn hidden_threads_table_of_reveals(cx: &mut TestAppContext) {
    if !table_is_asked_for() {
        return;
    }
    eprintln!("hidden_threads: the five Threads behind stream for {SECONDS} s, then each comes to the front");
    for told in [false, true] {
        let scene = six_threads(cx, Doing::Stream, Who::Behind, told);
        let _clock = crate::widgets::step_clock_in_test();
        let _surroundings = Surroundings::set(cx, false, SEEN);
        let behind = Who::Behind.panes();
        let workspace = scene.workspace.clone();
        let mut feed = |cx: &mut TestAppContext, tenth: u32| stream_into(cx, &workspace, &behind, &format!("more{tenth} {}", words(6)));
        let _ = idle_for(cx, &scene.workspace, WARM, &mut feed);
        let _ = idle_for(cx, &scene.workspace, SECONDS, &mut feed);
        let mut clicks = Vec::new();
        let mut after = Vec::new();
        for ix in 0..PANES.len() - 1 {
            clicks.push(go_to(cx, &scene, ix));
            let mut keep_on = |cx: &mut TestAppContext, tenth: u32| {
                let panes: Vec<PaneId> = Who::Behind.panes().into_iter().filter(|pane| *pane != PANES[ix]).collect();
                stream_into(cx, &scene.workspace, &panes, &format!("again{tenth} {}", words(6)));
            };
            after.push(idle_for(cx, &scene.workspace, 1, &mut keep_on));
            go_to(cx, &scene, PANES.len() - 1);
        }
        clicks.sort();
        let label = if told { "told" } else { "old" };
        eprintln!("reveal [{label}] click to first frame: middle {:?}, longest {:?}; held {} B; resident {} B", clicks[clicks.len() / 2], clicks[clicks.len() - 1], held_now(), rss());
        for (ix, reading) in after.iter().enumerate() {
            eprintln!("{}", reading.line(&format!("reveal [{label}] second after tab {} came to the front", ix + 1)));
        }
        close_window(cx, &scene);
    }
}

// ---- what the window tells its Threads, and what stays as it was ----

#[gpui_kit::test]
fn each_thread_is_told_where_it_stands_as_the_tabs_come_and_go(cx: &mut TestAppContext) {
    let scene = six_threads(cx, Doing::Rest, Who::All, true);
    let only = |front: &[PaneId], now: &BTreeMap<PaneId, bool>| {
        PANES.iter().all(|pane| now[pane] == front.contains(pane))
    };
    let now = standing(cx, &scene.workspace);
    assert!(only(&[FRONT], &now), "the Thread of the tab in front is in front and the five others are behind it: {now:?}");
    for ix in [0, 3, 5, 1, 5] {
        go_to(cx, &scene, ix);
        let now = standing(cx, &scene.workspace);
        assert!(only(&[PANES[ix]], &now), "the window came to tab {ix}: {now:?}");
    }
    close_window(cx, &scene);
}

#[gpui_kit::test]
fn the_panes_of_a_tab_in_front_are_all_in_front_whatever_their_number(cx: &mut TestAppContext) {
    // Tabs of 91; 92 and 93 side by side; 94. The tab in the middle is in front.
    let scene = threads_in(cx, &[&[91], &[92, 93], &[94]], Doing::Rest, Who::All, true);
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.active = 1));
    tell_the_threads(cx, scene.handle, &scene.workspace);
    let now = standing(cx, &scene.workspace);
    assert_eq!(now.into_iter().collect::<Vec<_>>(), [(91, false), (92, true), (93, true), (94, false)], "both panes of the tab in front stand in front");
    close_window(cx, &scene);
}

#[gpui_kit::test]
fn a_question_that_waits_in_a_tab_behind_is_still_there_and_has_the_keyboard_each_time_its_tab_comes_to_the_front(cx: &mut TestAppContext) {
    let scene = six_threads(cx, Doing::Ask, Who::Behind, true);
    let asks = |cx: &mut TestAppContext, pane: PaneId| {
        cx.update(|cx| scene.workspace.read(cx).panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()))
    };
    let keyboard_in = |cx: &mut TestAppContext, pane: PaneId| {
        cx.update_window(scene.handle, |_, window, cx| scene.workspace.read(cx).panes[&pane].holds_keyboard(window, cx)).expect("the window is open")
    };
    for round in 0..6 {
        for ix in [0, 1, 2] {
            let pane = PANES[ix];
            go_to(cx, &scene, ix);
            let now = standing(cx, &scene.workspace);
            assert!(now[&pane] && now.iter().filter(|(_, in_front)| **in_front).count() == 1, "round {round}: tab {ix} is the one in front: {now:?}");
            assert!(asks(cx, pane), "round {round}: the question of pane {pane} waits");
            assert!(keyboard_in(cx, pane), "round {round}: the keyboard is in pane {pane}, where its tab came to the front");
            go_to(cx, &scene, PANES.len() - 1);
            assert!(asks(cx, pane), "round {round}: the question of pane {pane} waits behind its tab too");
            assert!(!standing(cx, &scene.workspace)[&pane], "round {round}: pane {pane} is behind again");
        }
    }
    for pane in &PANES[..5] {
        assert!(asks(cx, *pane), "the five questions are all still there");
    }
    close_window(cx, &scene);
}

#[gpui_kit::test]
fn what_a_thread_behind_is_told_is_in_its_rows_when_its_tab_comes_to_the_front(cx: &mut TestAppContext) {
    let scene = six_threads(cx, Doing::Stream, Who::Behind, true);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx, false, SEEN);
    let behind = Who::Behind.panes();
    for tenth in 0..30 {
        stream_into(cx, &scene.workspace, &behind, &format!("piece{tenth} "));
        crate::widgets::advance_clock(STEP * 10);
        cx.executor().advance_clock(STEP * 10);
        cx.run_until_parked();
    }
    for ix in [0, 4] {
        go_to(cx, &scene, ix);
        let said = cx.update(|cx| {
            let ws = scene.workspace.read(cx);
            ws.panes[&PANES[ix]].terminal.read(cx).chat().and_then(|log| {
                log.items.iter().rev().find_map(|item| match item {
                    crate::chat::Item::Said(text) => Some(text.clone()),
                    _ => None,
                })
            })
        });
        let said = said.expect("the Thread has an answer");
        assert!(said.contains("piece0 ") && said.contains("piece29 "), "all that came while the tab was behind is in the answer of the Thread: {said:?}");
    }
    close_window(cx, &scene);
}

/// The beat of a second runs in the Thread of the tab in front and in no other, whichever tab that is: the Thread that comes to the front begins it at once, and the one that leaves the
/// front ends its own at its next second.
#[gpui_kit::test]
fn the_beat_of_a_turn_at_work_runs_in_the_thread_in_front_and_in_no_other(cx: &mut TestAppContext) {
    let scene = six_threads(cx, Doing::Work, Who::All, true);
    let beating = |cx: &mut TestAppContext| -> Vec<PaneId> {
        let mut ids: Vec<PaneId> = cx.update(|cx| {
            let ws = scene.workspace.read(cx);
            ws.panes.iter().filter(|(_, pane)| pane.chat.as_ref().is_some_and(|chat| chat.read(cx).keeps_the_beat())).map(|(id, _)| *id).collect()
        });
        ids.sort();
        ids
    };
    let two_seconds = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    };
    two_seconds(cx);
    assert_eq!(beating(cx), [FRONT], "of six Threads at work only the one in front is beaten");
    for ix in [0, 3, 5, 2] {
        go_to(cx, &scene, ix);
        assert!(beating(cx).contains(&PANES[ix]), "the Thread of tab {ix} came to the front: its beat begins at once");
        two_seconds(cx);
        assert_eq!(beating(cx), [PANES[ix]], "and the Thread that it came after has none");
    }
    close_window(cx, &scene);
}

/// The last answer that the program of `pane` has told, whole.
fn last_said(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        let terminal = terminal.read(cx);
        terminal
            .chat()
            .and_then(|log| log.items.iter().rev().find_map(|item| if let crate::chat::Item::Said(text) = item { Some(text.clone()) } else { None }))
            .unwrap_or_default()
    })
}

/// What the rail, the tabs and the Dock say of a Thread that is behind is read from what its program told and what the server said, never from the Thread's own view, so a turn that is
/// answered and ended behind rings its pane as it did, and the click that brings the Thread to the front puts the ring out and finds the whole answer.
#[gpui_kit::test]
fn a_thread_behind_that_answers_and_ends_rings_its_pane_and_the_reveal_puts_the_ring_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _told, _away) = scene(cx, false);
    prints(cx, &workspace, up());
    tell_the_threads(cx, handle, &workspace);
    assert!(!standing(cx, &workspace)[&THREAD], "the Thread of the second tab is behind the shell's");
    says(cx, &workspace, AgentState::Working, "");
    prints(cx, &workspace, vec![Event::Said { text: "The tests ".into(), fresh: true }]);
    for piece in 0..30 {
        prints(cx, &workspace, vec![Event::Said { text: format!("pass {piece} "), fresh: false }]);
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert!(!marked(cx, &workspace), "nothing rings while the agent works");
    prints(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    says(cx, &workspace, AgentState::Done, "all the tests pass");
    assert!(marked(cx, &workspace), "the end of a turn that was behind rings the pane");
    assert!(!standing(cx, &workspace)[&THREAD], "and what was told in the meantime did not bring the Thread to the front");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal(THREAD, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!marked(cx, &workspace), "the reveal puts the ring out");
    assert!(standing(cx, &workspace)[&THREAD], "and the Thread is in front");
    let said = last_said(cx, &workspace, THREAD);
    assert!(said.starts_with("The tests pass 0 ") && said.ends_with("pass 29 "), "the answer is whole: {said:?}");
}

/// A question that a Thread asks behind is a pane that wants a look as soon as the server says so, the one that the key to the next pane goes to, and it stays asked
/// through the tabs coming and going.
#[gpui_kit::test]
fn a_question_asked_behind_is_wanted_at_once_and_stays_asked_as_the_tabs_come_and_go(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _told, _away) = scene(cx, false);
    prints(cx, &workspace, up());
    tell_the_threads(cx, handle, &workspace);
    let began = Event::ToolBegan { id: "call-1".into(), title: "cargo".into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let ask = Event::Ask {
        id: 1,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: Shape::default(),
    };
    prints(cx, &workspace, vec![began, ask]);
    says(cx, &workspace, AgentState::Waiting, "Permission: cargo test");
    assert!(marked(cx, &workspace));
    assert_eq!(cx.update(|cx| workspace.read(cx).next_wanted(cx)), Some(THREAD), "the key to the next pane goes to the Thread that asks");
    let asked = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()));
    for round in 0..3 {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert!(standing(cx, &workspace)[&THREAD], "round {round}: in front");
        assert!(asked(cx), "round {round}: the question is there");
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
        cx.run_until_parked();
        assert!(!standing(cx, &workspace)[&THREAD], "round {round}: behind");
        assert!(asked(cx), "round {round}: still asked");
    }
    assert_eq!(cx.update(|cx| workspace.read(cx).next_wanted(cx)), Some(THREAD), "and it is still the one that is wanted");
}

/// What the Threads behind the tab in front keep when they work, write or ask, in a window that has told them where they stand and in one that has not (what every window was): the
/// first keeps no beat of a second and no timer for the pace of an answer, and a Thread of it changes only when its program told something; the second keeps the beat, which is what gives the
/// comparison its meaning. The Threads were in front once and are at the end of their rows, as a Thread that a person has been in and left is.
#[gpui_kit::test]
fn threads_behind_keep_no_beat_and_no_pace_once_the_window_has_told_them_where_they_stand(cx: &mut TestAppContext) {
    let case = |title, doing, told| Case { title, doing, who: Who::Behind, less_motion: false, in_front: SEEN, told };
    let run = |cx: &mut TestAppContext, case| run_for(cx, case, 2, 5);
    let floor = run(cx, case("rest: the five behind", Doing::Rest, true));
    assert_eq!(floor.runs.behind, (0, 0), "Threads at rest keep nothing: {:?}", floor.runs);
    assert_eq!(floor.reading.told("thread behind"), 0, "and are told of nothing: {:?}", floor.reading);
    for (title, doing) in [("work: the five behind", Doing::Work), ("stream: the five behind", Doing::Stream), ("ask: the five behind", Doing::Ask)] {
        let told = run(cx, case(title, doing, true));
        assert_eq!(told.runs.behind, (0, 0), "{title}: Threads behind that the window told so keep no beat and set no timer for a pace: {:?}", told.runs);
        assert!(
            told.reading.told("thread behind") <= told.reading.told("program behind"),
            "{title}: and each time one of them changes it is because its program told something: {:?}",
            told.reading
        );
        if doing != Doing::Ask {
            let old = run(cx, case(title, doing, false));
            assert_eq!(old.runs.behind.0, 5, "{title}: Threads that are not told keep the beat of a Thread in front: {:?}", old.runs);
            assert!(
                old.reading.told("thread behind") >= old.reading.told("program behind") + old.reading.seconds * 3,
                "{title}: and change by it, besides what their programs told: {:?}",
                old.reading
            );
        }
    }
}
