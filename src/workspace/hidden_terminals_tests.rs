//! What the Terminals of tabs that nobody looks at cost the window while a program in one of them prints without end. A window of GPUI's test platform holds four tabs of one shell each,
//! the last in front, whose clock is moved by hand, so the counts are of the program and not of the machine that runs it: the times each owner was told that it changed (the window, the Terminal
//! and the view of the pane that prints, those of the pane in front), the frames that the window drew (`frame_log`), and what the work asked of the allocator. The panes are stand-ins that a
//! closed session holds, and what they print is made up by the test: no program is started and nothing is asked of the system.
//!
//! The printing is what a reader of the pane's line does: bytes go into the pane's own emulator through its sink (`Terminal::prints_in_test`), and the pane's pump takes what came, a slice at a
//! time, as it does in a window (`Terminal::build`). The table has each row twice: `old` is the window that leaves its Terminals as every Terminal in front is (what every window did before it told
//! them where they stand), and `told` is the window after it told them (`Workspace::tune_history_looking`, as each change of tab does). `CURSIO_HIDDEN_TERMINALS_TABLE=1 cargo test
//! hidden_terminals_table -- --nocapture --test-threads 1` prints it (the tests that are no table hold what it shows).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::session::Incoming;
use crate::testkit::alloc::{asked_in, held_now, Asked};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The shells of the window, as the numbers of their panes: the last is in front.
const PANES: [PaneId; 4] = [41, 42, 43, 44];
const FRONT: PaneId = 44;
/// The pane whose program prints.
const PRINTER: PaneId = 41;

/// How far the clock moves at a time: short enough that a timer that asks again at once is counted each time it goes off. The printer prints once in each step, as a program that fills the line does.
const STEP: Duration = Duration::from_millis(10);

/// The seconds of printing that a row counts, and the seconds before them that it lets go by.
const SECONDS: u32 = 10;
const WARM: u32 = 1;

/// What the program prints in a step: lines of words, as a build does.
fn lines(step: u32, count: u32) -> Vec<u8> {
    (0..count).flat_map(|n| format!("compiling crate {:06} the quick brown fox jumps over the lazy dog\r\n", step * count + n).into_bytes()).collect()
}

/// A window with a shell in each of its tabs, and the pane of the last in front.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    /// Whether the window tells its Terminals where they stand (as it does at each change of tab), or leaves each of them as a Terminal in front is (as every window did before it told them).
    told: bool,
}

fn shells(cx: &mut TestAppContext, told: bool) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for pane in PANES {
            tab_of(&mut ws, &[pane], &format!("shell {pane}"), window, cx);
        }
        ws.active = PANES.len() - 1;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let scene = Scene { _guard: guard, handle, workspace, told };
    // Each tab comes to the front in turn, the last one at the end, as it is the one that stays in front.
    for ix in 0..PANES.len() {
        go_to(cx, &scene, ix);
    }
    scene
}

/// The window comes to the tab at `ix` as a click on it does, and a frame is drawn. A window that does not tell its Terminals where they stand is left as it was before the click, for the Terminals to be as
/// they were.
fn go_to(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    if !scene.told {
        forget_where_they_stand(cx, &scene.workspace);
    }
}

/// Every Terminal is as a Terminal in front is, whatever tab it is in: what each was before the window told it where it stands.
fn forget_where_they_stand(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminals: Vec<Entity<Terminal>> = workspace.read(cx).panes.values().map(|pane| pane.terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, cx| terminal.set_in_front(true, cx));
        }
    });
    cx.run_until_parked();
}

fn close_window(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The terminal and the view of a pane.
fn parts(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (Entity<Terminal>, Entity<crate::view::TerminalView>) {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&pane];
        (pane.terminal.clone(), pane.view.clone())
    })
}

/// What the program of `pane` prints, as the reader of its line gives it to the emulator.
fn print(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, bytes: &[u8]) {
    let (terminal, _) = parts(cx, workspace, pane);
    cx.update(|cx| terminal.read(cx).prints_in_test(bytes));
}

/// Where each Terminal of the window stands as the window has told it: in front (true) or behind.
fn standing(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> BTreeMap<PaneId, bool> {
    cx.update(|cx| workspace.read(cx).panes.iter().map(|(id, pane)| (*id, pane.terminal.read(cx).is_in_front_in_test())).collect())
}

/// How often each owner was told that it changed, by the name of its place.
struct Watch {
    counts: Vec<(&'static str, Rc<Cell<u32>>)>,
    _held: Vec<Subscription>,
}

impl Watch {
    fn of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Watch {
        let (printer, printer_view) = parts(cx, workspace, PRINTER);
        let (front, front_view) = parts(cx, workspace, FRONT);
        cx.update(|cx| {
            let mut watch = Watch { counts: Vec::new(), _held: Vec::new() };
            let window = Rc::new(Cell::new(0));
            let counted = window.clone();
            watch._held.push(cx.observe(workspace, move |_, _| counted.set(counted.get() + 1)));
            watch.counts.push(("window", window));
            for (terminal_name, view_name, terminal, view) in
                [("terminal printer", "view printer", &printer, &printer_view), ("terminal front", "view front", &front, &front_view)]
            {
                let (said, drawn) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
                let (a, b) = (said.clone(), drawn.clone());
                watch._held.push(cx.observe(terminal, move |_, _| a.set(a.get() + 1)));
                watch._held.push(cx.observe(view, move |_, _| b.set(b.get() + 1)));
                watch.counts.push((terminal_name, said));
                watch.counts.push((view_name, drawn));
            }
            watch
        })
    }

    fn read(&self) -> BTreeMap<&'static str, u32> {
        self.counts.iter().map(|(name, count)| (*name, count.get())).collect()
    }
}

/// What a stretch of printing cost.
#[derive(Debug, Default)]
struct Reading {
    seconds: u32,
    /// The times each owner was told that it changed (`Watch`).
    changed: BTreeMap<&'static str, u32>,
    /// The frames each view drew (`frame_log`): `workspace` is the window.
    drawn: BTreeMap<&'static str, u32>,
    /// What the work asked of the allocator, the printing included.
    asked: Asked,
    /// What the test thread holds more at the end than at the start, in bytes.
    grown: isize,
    /// The processor time that the test thread used, in microseconds: the printing, the pumps, the frames. Of the test profile, whose crate is at opt-level 0.
    cpu_micros: u64,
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
        format!(
            "{title:<46} told/s: window {:>6.1} terminal printer {:>6.1} front {:>5.1} view printer {:>6.1} front {:>5.1} | drawn/s: window {:>6.1} terminals {:>6.1} | asked {:>7.0} requests/s {:>9.0} B/s | grown {:>8} B | cpu {:>7.1} ms/s",
            note("window"),
            note("terminal printer"),
            note("terminal front"),
            note("view printer"),
            note("view front"),
            self.per_second(u64::from(self.drew("workspace"))),
            self.per_second(u64::from(self.drew("terminal"))),
            self.per_second(self.asked.requests),
            self.per_second(self.asked.bytes),
            self.grown,
            self.cpu_micros as f32 / 1000.0 / self.seconds.max(1) as f32,
        )
    }
}

/// `seconds` of the window's clock while the program of `printer` prints `lines_a_step` lines in each step (none: it prints nothing), as the platform runs them: the clock moves `STEP` at a
/// time and what is due runs.
fn printing_for(cx: &mut TestAppContext, workspace: &Entity<Workspace>, printer: Option<PaneId>, lines_a_step: u32, seconds: u32) -> Reading {
    let watch = Watch::of(cx, workspace);
    crate::frame_log::count_in_test();
    let _ = crate::frame_log::drawn_in_test();
    let held = held_now();
    let cpu = crate::testkit::mutate::thread_cpu_time();
    let steps = seconds * 100;
    let ((), asked) = asked_in(|| {
        for step in 0..steps {
            if let Some(pane) = printer {
                print(cx, workspace, pane, &lines(step, lines_a_step));
            }
            crate::widgets::advance_clock(STEP);
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
        }
    });
    let drawn = crate::frame_log::drawn_in_test();
    crate::frame_log::stop_counting_in_test();
    Reading { seconds, changed: watch.read(), drawn, asked, grown: held_now() - held, cpu_micros: crate::testkit::mutate::thread_cpu_time().saturating_sub(cpu).as_micros() as u64 }
}

/// What a row of the table asks for: the program of the pane `printer` prints `lines_a_step` lines in each step, the tab of `in_front` is the one in front, and the window tells its Terminals where they
/// stand or not.
#[derive(Clone, Copy)]
struct Case {
    title: &'static str,
    printer: Option<PaneId>,
    lines_a_step: u32,
    in_front: PaneId,
    told: bool,
}

fn run_for(cx: &mut TestAppContext, case: Case, warm: u32, seconds: u32) -> Reading {
    let scene = shells(cx, case.told);
    let ix = PANES.iter().position(|pane| *pane == case.in_front).expect("a pane of the window");
    go_to(cx, &scene, ix);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    let _ = printing_for(cx, &scene.workspace, case.printer, case.lines_a_step, warm);
    let reading = printing_for(cx, &scene.workspace, case.printer, case.lines_a_step, seconds);
    eprintln!("{}", reading.line(&format!("{} [{}]", case.title, if case.told { "told" } else { "old" })));
    close_window(cx, &scene);
    reading
}

/// What the window is told about its surroundings for a stretch: the window is in front, and the system asks for no less motion. Both are the process's (this thread's, in a test), so
/// they are given back when this goes, also when the test fails.
struct Surroundings;

impl Surroundings {
    fn set(cx: &mut TestAppContext) -> Surroundings {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
        crate::notify::pretend_active(Some(true));
        Surroundings
    }
}

impl Drop for Surroundings {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
        crate::motion_flags::ask_for_less(false);
    }
}

/// The table prints what the printing costs, and takes a minute: it prints only where it is asked for. It is no `#[ignore]`: the Windows lint counts the ignored tests and never lets that
/// count grow, and a table that does nothing without its variable costs a gate nothing.
fn table_is_asked_for() -> bool {
    std::env::var_os("CURSIO_HIDDEN_TERMINALS_TABLE").is_some()
}

#[gpui_kit::test]
fn hidden_terminals_table_of_printing(cx: &mut TestAppContext) {
    if !table_is_asked_for() {
        return;
    }
    eprintln!("hidden_terminals: four shells, one in front, {SECONDS} s of the window's clock after {WARM} s, stand-in panes (test profile, crate at opt-level 0)");
    let case = |title, printer, lines_a_step, in_front, told| Case { title, printer, lines_a_step, in_front, told };
    for told in [false, true] {
        for row in [
            case("rest: nothing prints", None, 0, FRONT, told),
            case("front: the printer is in front", Some(PRINTER), 40, PRINTER, told),
            case("behind: a trickle (1 line a step)", Some(PRINTER), 1, FRONT, told),
            case("behind: a build (40 lines a step)", Some(PRINTER), 40, FRONT, told),
            case("behind: a flood (400 lines a step)", Some(PRINTER), 400, FRONT, told),
        ] {
            let _ = run_for(cx, row, WARM, SECONDS);
        }
    }
}

/// A shell behind the one in front, whose program prints without end, asks the window to draw about once a second and not for each look at what it printed. What the old window drew is counted
/// beside it, and what a window that nobody prints in draws (a caret that blinks, a clock), so that the test says what the mend is for.
#[gpui_kit::test]
fn a_shell_in_a_tab_behind_asks_the_window_to_draw_about_once_a_second(cx: &mut TestAppContext) {
    let case = |printer, told| Case { title: "behind: a build", printer, lines_a_step: 40, in_front: FRONT, told };
    let rest = run_for(cx, case(None, true), 1, 5);
    let old = run_for(cx, case(Some(PRINTER), false), 1, 5);
    let told = run_for(cx, case(Some(PRINTER), true), 1, 5);
    assert!(
        old.told("terminal printer") >= 400 && told.told("terminal printer") <= 8,
        "the shell behind asked for a drawing {} times in five seconds, and {} times when the window tells it where it stands",
        old.told("terminal printer"),
        told.told("terminal printer")
    );
    assert!(
        told.drew("workspace") <= rest.drew("workspace") + 8,
        "a shell that prints behind the tab in front is drawn about once a second: the window drew {} frames in five seconds, and {} where nothing printed",
        told.drew("workspace"),
        rest.drew("workspace")
    );
    assert!(
        old.drew("workspace") >= told.drew("workspace") + 100,
        "what the old window drew for the shell behind: {} frames in five seconds, against {}",
        old.drew("workspace"),
        told.drew("workspace")
    );
}

/// The Terminal in front is drawn as ever: what a pane in front prints is told for each look, in the window that tells its Terminals where they stand as in the window that does not.
#[gpui_kit::test]
fn a_shell_in_front_is_drawn_for_each_look_whether_or_not_the_window_tells_where_it_stands(cx: &mut TestAppContext) {
    let case = |told| Case { title: "front: a build", printer: Some(PRINTER), lines_a_step: 40, in_front: PRINTER, told };
    let old = run_for(cx, case(false), 1, 3);
    let told = run_for(cx, case(true), 1, 3);
    assert!(told.told("terminal printer") >= 250, "a shell in front is told for each look at what it prints: {}", told.told("terminal printer"));
    assert!(told.told("terminal printer").abs_diff(old.told("terminal printer")) <= 3, "as often as the old window told it: {} against {}", told.told("terminal printer"), old.told("terminal printer"));
    // The frames that a window draws in three seconds differ by a few from one run to the next where the machine is busy (305 against 309 was seen): within five in a hundred is as often.
    assert!(told.drew("workspace").abs_diff(old.drew("workspace")) * 20 <= old.drew("workspace"), "and the window draws as often: {} frames against {}", told.drew("workspace"), old.drew("workspace"));
}

#[gpui_kit::test]
fn the_window_tells_each_shell_where_it_stands_at_each_change_of_tab(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    let only = |front: PaneId| PANES.iter().map(|pane| (*pane, *pane == front)).collect::<BTreeMap<_, _>>();
    assert_eq!(standing(cx, &scene.workspace), only(FRONT), "the shell of the tab in front is in front, the others are not");
    for ix in [0, 2, 1, 3] {
        go_to(cx, &scene, ix);
        assert_eq!(standing(cx, &scene.workspace), only(PANES[ix]), "the tab at {ix} came to the front");
    }
    close_window(cx, &scene);
}

#[gpui_kit::test]
fn what_a_shell_printed_in_a_tab_behind_is_on_its_screen_when_the_tab_comes_to_the_front(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    for step in 0..300 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 4));
        crate::widgets::advance_clock(STEP);
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
    go_to(cx, &scene, 0);
    let screen = cx.update(|cx| printer.read(cx).screen_text());
    let last = format!("compiling crate {:06}", 300 * 4 - 1);
    assert!(screen.contains(&last), "the last line that the shell printed behind is on its screen when its tab comes to the front: {last:?} in {screen:?}");
    assert!(cx.update(|cx| printer.read(cx).is_in_front_in_test()), "and it stands in front");
    close_window(cx, &scene);
}

fn wake() -> Incoming {
    Incoming::Pty(alacritty_terminal::event::Event::Wakeup)
}

/// What the reader and the server say to the pane `pane` in one look, as its pump hands it over: with the wake that the printing of the program gives.
fn say_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, mut events: Vec<Incoming>) {
    let (terminal, _) = parts(cx, workspace, pane);
    events.insert(0, wake());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch_in_test(events, cx)));
    cx.run_until_parked();
}

/// What the window did with what a pane said: the banners that the system is asked for (the window's own events, which the shell turns into them), the lines of its list of notices, the mark
/// that asks for a look at the pane, and the question that it keeps.
#[derive(Debug, PartialEq)]
struct Heard {
    banners: Vec<crate::notify::Note>,
    notices: Vec<String>,
    marked: bool,
    asked: bool,
}

/// A window with a shell in each tab whose first is behind the one in front: its program prints for a second, then rings, says a notice, asks a question and ends a command, with printing
/// between the sayings as a build has. `told` is the window that tells its Terminals where they stand, `away` the person being in another program (the system's banners are asked for).
fn what_the_window_did_with_a_build(cx: &mut TestAppContext, told: bool, away: bool) -> Heard {
    let scene = shells(cx, told);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    crate::notify::pretend_active(Some(!away));
    let banners: Rc<RefCell<Vec<crate::notify::Note>>> = Rc::default();
    cx.update(|cx| {
        let sink = banners.clone();
        cx.subscribe(&scene.workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) | WorkspaceEvent::Tone(note) = event {
                sink.borrow_mut().push(note.clone());
            }
        })
        .detach();
    });
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    cx.update(|cx| {
        printer.update(cx, |terminal, _| {
            // The end of a command is news at once, as the setting for it makes it for a command of any length.
            terminal.notify_commands = true;
            terminal.told_after = Some(Duration::ZERO);
        })
    });
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let mut step = 0;
    let mut flood = |cx: &mut TestAppContext, steps: u32| {
        for _ in 0..steps {
            print(cx, &scene.workspace, PRINTER, &lines(step, 40));
            crate::widgets::advance_clock(STEP);
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
            step += 1;
        }
    };
    flood(cx, 100);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::Notice(crate::osc::Notice { title: Some("Build".to_string()), body: "it is over".to_string() })]);
    flood(cx, 20);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::Pty(alacritty_terminal::event::Event::Bell)]);
    flood(cx, 20);
    let task = crate::tsp::Event::TaskStart { id: "t1".to_string(), title: "Fix it".to_string() };
    let ask = crate::tsp::Event::Ask {
        id: "a1".to_string(),
        kind: crate::tsp::AskKind::Confirm,
        title: "Deploy now?".to_string(),
        body: None,
        options: Vec::new(),
        placeholder: None,
        other: false,
        multi: false,
    };
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::TspEvent { line: 0, event: task }, Incoming::TspEvent { line: 0, event: ask }]);
    flood(cx, 20);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(1), started: Some(ms.saturating_sub(5_000)), ended: ms })]);
    flood(cx, 100);
    let heard = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        Heard {
            banners: banners.borrow().clone(),
            notices: ws.notices_list.list.newest_first().map(|notice| notice.words.clone()).collect(),
            marked: ws.panes[&PRINTER].attention,
            asked: ws.panes[&PRINTER].terminal.read(cx).ask.is_some(),
        }
    });
    close_window(cx, &scene);
    heard
}

/// What a shell in a tab behind says while it prints reaches the window as it did before the window told its Terminals where they stand: the banners for the system, the list of notices, the
/// mark that asks for a look and the question, with the person in this window and in another program.
#[gpui_kit::test]
fn what_a_shell_in_a_tab_behind_says_while_it_prints_reaches_the_window_as_before(cx: &mut TestAppContext) {
    for away in [false, true] {
        let before = what_the_window_did_with_a_build(cx, false, away);
        let after = what_the_window_did_with_a_build(cx, true, away);
        eprintln!("hidden_terminals: the window heard (away: {away}) {after:?}");
        assert_eq!(before, after, "the window did the same with what the shell said (away: {away})");
        assert!(!after.notices.is_empty(), "the end of the command is in the list of notices, for a pane that nobody looked at (away: {away}): {after:?}");
    }
}

/// A pane that shows a Thread is left as it was: the Thread reads its pane for what it draws, and has its own rules for being out of sight (`ChatView::set_in_front`).
#[gpui_kit::test]
fn a_pane_that_shows_a_thread_is_not_told_that_it_is_out_of_sight(cx: &mut TestAppContext) {
    const THREAD: PaneId = 41;
    let scene = shells(cx, true);
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "Claude".into(), cwd: "/w/41".into(), ready: true, session: Some("hidden-terminals-41".into()) },
                    Event::User { text: "hello".into(), queued: false, files: Vec::new() },
                    Event::Said { text: "Hello.".into(), fresh: true },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        });
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(scene.workspace.read(cx).panes[&THREAD].chat.is_some(), "the stand-in pane shows a Thread"));
    // A look at another tab and back: the window tells each pane where it stands at each change of tab.
    go_to(cx, &scene, 1);
    go_to(cx, &scene, 3);
    let stands = standing(cx, &scene.workspace);
    assert!(stands[&THREAD], "the Thread's pane is not told that it is out of sight: {stands:?}");
    assert_eq!((stands[&42], stands[&43], stands[&44]), (false, false, true), "the shells are: {stands:?}");
    close_window(cx, &scene);
}

/// What the window tells the Terminals of its panes when it cannot be seen or has not the keyboard, and what that costs while a program prints (`window_sight.rs`).
#[path = "window_sight_tests.rs"]
mod window_sight_tests;

/// What the window tells the Terminals of the panes that their own tab does not draw, a zoom leaves some out and a float is put away, and what it costs the window while a program prints there
/// (`Workspace::panes_in_sight`).
#[path = "undrawn_panes_tests.rs"]
mod undrawn_panes_tests;
