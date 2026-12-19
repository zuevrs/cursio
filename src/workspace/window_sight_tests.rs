//! What the window tells the Terminals of its panes when it cannot be seen, or can be seen and has not the keyboard, and what a program that fills the line costs the window then
//! (`window_sight.rs`). The window and its stand-in panes are those of `hidden_terminals_tests`: four shells in four tabs, the clock moved by hand, nothing started and nothing asked of the
//! system. The window is put in the state that a person puts it in as the system says it, one word after the other: the test platform's word that the window is covered, minimised or on another
//! Space (`simulate_window_visibility_change`), and its word that the window is in front or is not. `old` rows are the window as it was before it knew either, that tells a pane only whether its
//! tab is in front (`tab_only`); `told` rows are the window as it is. The test platform draws a window that cannot be seen all the same, which no system does, so what a hidden window costs is
//! read in the times its Terminals asked it to draw and not in its frames. `CURSIO_HIDDEN_TERMINALS_TABLE=1 cargo test hidden_terminals_table_of_windows -- --nocapture --test-threads 1` prints
//! the table (the tests that are no table hold what it shows).

use super::*;
use crate::terminal::TerminalEvent;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{VisualTestContext, WindowVisibility};

/// The pane of the Thread that the flows keep behind the printer's tab.
const THREAD: PaneId = 42;

/// What the system says the window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    /// It can be seen and has the keyboard: the window that a person works in.
    Keys,
    /// It can be seen, and the keyboard is in another window.
    Aside,
    /// It cannot be seen (covered, minimised, on another Space), and the keyboard is in another window.
    Hidden,
    /// It cannot be seen and has the keyboard: the display sleeps under the window that was worked in.
    Asleep,
}

fn can_be_seen(is: Is) -> bool {
    matches!(is, Is::Keys | Is::Aside)
}

/// The system says what the window is, as it does when a person goes to another window, another Space or another program: whether the window can be seen, and whether it has the keyboard,
/// each as the platform says it and a moment apart.
fn put(cx: &mut TestAppContext, scene: &Scene, is: Is) {
    let seen = if can_be_seen(is) { WindowVisibility::Visible } else { WindowVisibility::Hidden };
    cx.simulate_window_visibility_change(scene.handle, seen);
    cx.run_until_parked();
    // The test platform keeps its own note of which window is in front, and it has none until a window is asked to be: a window that was never in front has nothing to lose, and the loss
    // would be no event at all.
    cx.update_window(scene.handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    if matches!(is, Is::Aside | Is::Hidden) {
        let mut away = VisualTestContext::from_window(scene.handle, cx);
        away.deactivate_window();
        cx.run_until_parked();
    }
}

/// The window as it was before it knew whether it could be seen or had the keyboard: each Terminal is told only whether its tab is in front (a Thread's pane is in front whatever the tab), and
/// none is aside.
fn tab_only(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let (shown, panes) = {
            let ws = workspace.read(cx);
            let shown = ws.tabs.get(ws.active).map(|tab| ws.float.panes(tab)).unwrap_or_default();
            let panes: Vec<(PaneId, Entity<Terminal>, bool)> = ws.panes.iter().map(|(id, pane)| (*id, pane.terminal.clone(), pane.chat.is_some())).collect();
            (shown, panes)
        };
        for (id, terminal, thread) in panes {
            terminal.update(cx, |terminal, cx| {
                terminal.set_in_front(shown.contains(&id) || thread, cx);
                terminal.set_aside(false);
            });
        }
    });
    cx.run_until_parked();
}

/// Which Terminal of the window the window told that it is aside.
fn asides(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> BTreeMap<PaneId, bool> {
    cx.update(|cx| workspace.read(cx).panes.iter().map(|(id, pane)| (*id, pane.terminal.read(cx).is_aside_in_test())).collect())
}

/// What the system says of the window's motion, as `Surroundings` has it but with the window's own word of whether it has the keyboard: a test here puts the window in a state, which is
/// what that word is read from.
struct Real;

impl Real {
    fn set(cx: &mut TestAppContext) -> Real {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
        Real
    }
}

impl Drop for Real {
    fn drop(&mut self) {
        crate::motion_flags::ask_for_less(false);
    }
}

/// The window is said to have the keyboard, or not, by the process and not by the platform's note, for as long as this lives (`notify::pretend_active`).
struct Pretending;

impl Pretending {
    fn the_keyboard_is(has: bool) -> Pretending {
        crate::notify::pretend_active(Some(has));
        Pretending
    }
}

impl Drop for Pretending {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

fn only(front: PaneId) -> BTreeMap<PaneId, bool> {
    PANES.iter().map(|pane| (*pane, *pane == front)).collect()
}

fn nobody() -> BTreeMap<PaneId, bool> {
    PANES.iter().map(|pane| (*pane, false)).collect()
}

/// A window that cannot be seen is drawn by nobody: none of its shells stands in front of it, the tab in front of it included, whether the keyboard is in another window or has stayed in it. A
/// tab that comes to the front of it is as much out of sight, and the window that can be seen again has the shell of the tab that is in front in front.
#[gpui_kit::test]
fn a_window_that_cannot_be_seen_tells_every_shell_that_it_is_out_of_sight_and_the_tab_in_front_when_it_can_be_seen_again(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    assert_eq!(standing(cx, &scene.workspace), only(FRONT), "a window that was told nothing is as it was: the shell of the tab in front is in front");
    for hidden in [Is::Hidden, Is::Asleep] {
        put(cx, &scene, Is::Keys);
        assert_eq!(standing(cx, &scene.workspace), only(FRONT), "the window can be seen and has the keyboard: the tab in front is in front");
        put(cx, &scene, hidden);
        assert_eq!(standing(cx, &scene.workspace), nobody(), "{hidden:?}: no shell of a window that cannot be seen is in front");
        go_to(cx, &scene, 1);
        assert_eq!(standing(cx, &scene.workspace), nobody(), "{hidden:?}: a tab that comes to the front of a window that cannot be seen is as much out of sight");
        put(cx, &scene, Is::Keys);
        assert_eq!(standing(cx, &scene.workspace), only(PANES[1]), "{hidden:?}: the window can be seen again, and the shell of the tab that is in front is in front");
        go_to(cx, &scene, 3);
    }
    close_window(cx, &scene);
}

/// A window that can be seen and has lost the keyboard is looked at from the side, if at all: the shell in front of it is told that it is aside, no other is, and it is still in front. The shell
/// of the tab that comes to the front of it is aside, and a window that has the keyboard again has none.
#[gpui_kit::test]
fn a_window_that_can_be_seen_and_has_lost_the_keyboard_tells_only_the_shell_in_front_that_it_is_aside(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    assert_eq!(asides(cx, &scene.workspace), nobody(), "a window that was told nothing has no shell aside");
    put(cx, &scene, Is::Keys);
    assert_eq!(asides(cx, &scene.workspace), nobody(), "with the keyboard no shell is aside");
    put(cx, &scene, Is::Aside);
    assert_eq!(asides(cx, &scene.workspace), only(FRONT), "the shell in front of a window that has lost the keyboard is aside, and no other");
    assert_eq!(standing(cx, &scene.workspace), only(FRONT), "and it stands in front: the window can be seen");
    go_to(cx, &scene, 0);
    assert_eq!(asides(cx, &scene.workspace), only(PANES[0]), "the shell that came to the front is aside, and the one that left it is not");
    put(cx, &scene, Is::Keys);
    assert_eq!(asides(cx, &scene.workspace), nobody(), "the keyboard came back: no shell is aside");
    assert_eq!(standing(cx, &scene.workspace), only(PANES[0]), "and the shell in front is in front");
    close_window(cx, &scene);
}

/// The window looks at itself as well as hearing the system, since a platform says less than it knows (a window of Windows that others cover is still one that can be seen): what its look finds is
/// what its panes are told at the look of the tick. A window that was never given the keyboard is not one that lost it.
#[gpui_kit::test]
fn the_window_looks_at_itself_and_finds_what_the_system_did_not_say(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    let look = |cx: &mut TestAppContext| {
        cx.update_window(scene.handle, |_, window, cx| {
            scene.workspace.update(cx, |ws, cx| {
                let moved = ws.look_at_window(window);
                ws.tune_history(cx);
                moved
            })
        })
        .expect("the window is open")
    };
    look(cx);
    assert_eq!(asides(cx, &scene.workspace), nobody(), "a window that never had the keyboard has not lost it");
    put(cx, &scene, Is::Keys);
    assert!(!look(cx), "a look that finds what the system said finds nothing new");
    {
        let _pretending = Pretending::the_keyboard_is(false);
        assert_eq!(asides(cx, &scene.workspace), nobody(), "nothing was said, so nothing is told before the window looks");
        assert!(look(cx), "the look finds that the keyboard is in another window");
        assert_eq!(asides(cx, &scene.workspace), only(FRONT), "and the shell in front is told that it is aside");
    }
    let _pretending = Pretending::the_keyboard_is(true);
    assert!(look(cx), "the look finds the keyboard back");
    assert_eq!(asides(cx, &scene.workspace), nobody(), "and no shell is aside");
    assert_eq!(standing(cx, &scene.workspace), only(FRONT), "the shell in front is in front");
    close_window(cx, &scene);
}

/// A pane that shows a Thread is told neither that it is out of sight nor that it is aside, whatever the window is: what its program prints is the conversation, which is told at once, and the
/// Thread has its own rules for being out of sight. The shells beside it are told where they stand, as ever.
#[gpui_kit::test]
fn a_pane_that_shows_a_thread_is_told_neither_that_it_is_out_of_sight_nor_that_it_is_aside(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    make_a_thread(cx, &scene, THREAD);
    for (is, tab) in [(Is::Keys, 1), (Is::Aside, 1), (Is::Hidden, 1), (Is::Hidden, 3), (Is::Asleep, 3), (Is::Aside, 0)] {
        go_to(cx, &scene, tab);
        put(cx, &scene, is);
        let (stands, beside) = (standing(cx, &scene.workspace), asides(cx, &scene.workspace));
        assert!(stands[&THREAD], "{is:?}, tab {tab}: the Thread's pane is not told that it is out of sight: {stands:?}");
        assert!(!beside[&THREAD], "{is:?}, tab {tab}: nor that it is aside: {beside:?}");
        for pane in PANES.into_iter().filter(|pane| *pane != THREAD) {
            let in_front = can_be_seen(is) && PANES[tab] == pane;
            assert_eq!(stands[&pane], in_front, "{is:?}, tab {tab}: the shell {pane} stands in front only in the tab in front of a window that can be seen: {stands:?}");
            assert_eq!(beside[&pane], in_front && is == Is::Aside, "{is:?}, tab {tab}: the shell {pane} is aside only in front of a window without the keyboard: {beside:?}");
        }
    }
    close_window(cx, &scene);
}

/// A row of the table: what the window is, which shell is in front, and whether the window is the one that tells its Terminals (`told`) or the one that tells only whether a tab is in front (`old`).
#[derive(Clone, Copy)]
struct Row {
    title: &'static str,
    is: Is,
    in_front: PaneId,
    told: bool,
}

/// `seconds` of a build in the printer's pane (40 lines in each hundredth of a second) after `warm` of them, in a window that the system says is `row.is`.
fn run_in(cx: &mut TestAppContext, row: Row, warm: u32, seconds: u32) -> Reading {
    let scene = shells(cx, true);
    let ix = PANES.iter().position(|pane| *pane == row.in_front).expect("a pane of the window");
    go_to(cx, &scene, ix);
    let _clock = crate::widgets::step_clock_in_test();
    let _real = Real::set(cx);
    put(cx, &scene, row.is);
    if !row.told {
        tab_only(cx, &scene.workspace);
    }
    let _ = printing_for(cx, &scene.workspace, Some(PRINTER), 40, warm);
    let reading = printing_for(cx, &scene.workspace, Some(PRINTER), 40, seconds);
    eprintln!("{}", reading.line(&format!("{} [{}]", row.title, if row.told { "told" } else { "old" })));
    close_window(cx, &scene);
    reading
}

/// The table prints what the printing costs the window in each state, and takes a few minutes: it prints only where it is asked for (as `hidden_terminals_table_of_printing`).
#[gpui_kit::test]
fn hidden_terminals_table_of_windows(cx: &mut TestAppContext) {
    if !table_is_asked_for() {
        return;
    }
    eprintln!(
        "window_sight: four shells, a build of 40 lines a step in the printer's pane, {SECONDS} s of the window's clock after {WARM} s, stand-in panes (test profile, crate at opt-level 0); a window that cannot \
         be seen is drawn by the test platform all the same, so read its drawn/s as the platform's"
    );
    for told in [false, true] {
        for (title, is, in_front) in [
            ("keys: the printer is in front", Is::Keys, PRINTER),
            ("aside: the printer is in front", Is::Aside, PRINTER),
            ("hidden: the printer is in front", Is::Hidden, PRINTER),
            ("asleep: the printer is in front", Is::Asleep, PRINTER),
            ("aside: the printer is behind", Is::Aside, FRONT),
            ("hidden: the printer is behind", Is::Hidden, FRONT),
        ] {
            let _ = run_in(cx, Row { title, is, in_front, told }, WARM, SECONDS);
        }
    }
}

/// A shell in front of a window that cannot be seen asks the window to draw about once a second for what it prints, as a shell in a tab behind does, and not for each look at it: the window is drawn
/// by nobody. What the old window asked is counted beside it, so that the test says what the mend is for.
#[gpui_kit::test]
fn a_shell_in_front_of_a_window_that_cannot_be_seen_asks_for_a_drawing_about_once_a_second(cx: &mut TestAppContext) {
    for is in [Is::Hidden, Is::Asleep] {
        let row = |told| Row { title: "a build in front", is, in_front: PRINTER, told };
        let old = run_in(cx, row(false), 1, 5);
        let told = run_in(cx, row(true), 1, 5);
        assert!(
            old.told("terminal printer") >= 400 && told.told("terminal printer") <= 8,
            "{is:?}: the shell in front of a window that cannot be seen asked for a drawing {} times in five seconds, and {} times when the window tells it where it stands",
            old.told("terminal printer"),
            told.told("terminal printer")
        );
    }
}

/// A shell in front of a window that can be seen and has not the keyboard asks the window to draw about thirty times a second at most, and not for each look at it; the window draws as often as
/// that and no oftener. The old window asked for each look.
#[gpui_kit::test]
fn a_shell_in_front_of_a_window_without_the_keyboard_asks_for_a_drawing_thirty_times_a_second_at_most(cx: &mut TestAppContext) {
    let row = |told| Row { title: "aside: a build in front", is: Is::Aside, in_front: PRINTER, told };
    let old = run_in(cx, row(false), 1, 5);
    let told = run_in(cx, row(true), 1, 5);
    assert!(old.told("terminal printer") >= 450, "the old window was asked for a drawing for each look: {}", old.told("terminal printer"));
    assert!(
        (100..=175).contains(&told.told("terminal printer")),
        "the shell aside asked for a drawing at most thirty times a second, and for most of its folds: {} in five seconds",
        told.told("terminal printer")
    );
    assert!(
        told.drew("workspace") * 2 <= old.drew("workspace"),
        "the window drew {} frames in five seconds for the shell aside, against {} in the old window",
        told.drew("workspace"),
        old.drew("workspace")
    );
}

/// The shell in front of a window that has the keyboard is drawn as ever: a pane in front is told for each look at what it prints, in the window that tells its Terminals as in the one that does not.
#[gpui_kit::test]
fn a_shell_in_front_of_a_window_with_the_keyboard_is_drawn_for_each_look_as_ever(cx: &mut TestAppContext) {
    let row = |told| Row { title: "keys: a build in front", is: Is::Keys, in_front: PRINTER, told };
    let old = run_in(cx, row(false), 1, 3);
    let told = run_in(cx, row(true), 1, 3);
    assert!(told.told("terminal printer") >= 250, "a shell in front of a window with the keyboard is told for each look at what it prints: {}", told.told("terminal printer"));
    assert!(told.told("terminal printer").abs_diff(old.told("terminal printer")) <= 3, "as often as the old window told it: {} against {}", told.told("terminal printer"), old.told("terminal printer"));
    // The frames that a window draws in three seconds differ by a few from one run to the next where the machine is busy: within five in a hundred is as often.
    assert!(told.drew("workspace").abs_diff(old.drew("workspace")) * 20 <= old.drew("workspace"), "and the window draws as often: {} frames against {}", told.drew("workspace"), old.drew("workspace"));
}

/// What a shell printed in front of a window that could not be seen is on its screen when the window can be seen again, and the window is asked to draw it once, at that moment: the window that
/// was not drawn is not left showing what it showed before, and is not asked for each piece that came meanwhile.
#[gpui_kit::test]
fn what_a_shell_printed_in_a_window_that_could_not_be_seen_is_on_its_screen_and_asked_for_once_when_the_window_comes_back(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    go_to(cx, &scene, 0);
    let _clock = crate::widgets::step_clock_in_test();
    let _real = Real::set(cx);
    put(cx, &scene, Is::Keys);
    put(cx, &scene, Is::Hidden);
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    let watch = Watch::of(cx, &scene.workspace);
    for step in 0..30 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 4));
        crate::widgets::advance_clock(STEP);
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
    let asked = |name: &str| watch.read().get(name).copied().unwrap_or(0);
    let (terminal_away, view_away) = (asked("terminal printer"), asked("view printer"));
    assert!(terminal_away <= 2, "the shell asked for a drawing once, and not again within the second: {terminal_away}");
    assert!(cx.update(|cx| printer.read(cx).holds_output_back_in_test()), "and it holds back what it printed after that for the window to ask for when it can be seen");
    let last = format!("compiling crate {:06}", 30 * 4 - 1);
    assert!(cx.update(|cx| printer.read(cx).screen_text()).contains(&last), "what it printed is on its screen all the same");
    put(cx, &scene, Is::Keys);
    let (terminal_back, view_back) = (asked("terminal printer"), asked("view printer"));
    assert!((terminal_away + 1..=terminal_away + 2).contains(&terminal_back), "the window that can be seen again is asked to draw it, at that moment and not for each piece: {terminal_away} then {terminal_back}");
    assert!(view_back > view_away, "and the view of the pane is told: {view_away} then {view_back}");
    assert!(!cx.update(|cx| printer.read(cx).holds_output_back_in_test()), "nothing is held back any longer");
    assert!(cx.update(|cx| printer.read(cx).is_in_front_in_test() && !printer.read(cx).is_aside_in_test()), "and the shell is in front of a window with the keyboard");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(asked("terminal printer"), terminal_back, "and it asks for nothing more while nothing is printed");
    close_window(cx, &scene);
}

/// What a shell aside printed last is on its screen at once and asked for within a fold, with no word from the window: the last frame of a window that has not the keyboard is not left a few
/// looks behind what the program printed.
#[gpui_kit::test]
fn what_a_shell_aside_printed_last_is_on_its_screen_and_asked_for_before_the_keyboard_comes_back(cx: &mut TestAppContext) {
    let scene = shells(cx, true);
    go_to(cx, &scene, 0);
    let _clock = crate::widgets::step_clock_in_test();
    let _real = Real::set(cx);
    put(cx, &scene, Is::Keys);
    put(cx, &scene, Is::Aside);
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    let watch = Watch::of(cx, &scene.workspace);
    let asked = |name: &str| watch.read().get(name).copied().unwrap_or(0);
    for step in 0..120 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 4));
        crate::widgets::advance_clock(STEP);
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
    let before = asked("terminal printer");
    print(cx, &scene.workspace, PRINTER, &lines(1000, 1));
    let last = format!("compiling crate {:06}", 1000 * 1);
    assert!(cx.update(|cx| printer.read(cx).screen_text()).contains(&last), "the last line is on the screen as the program printed it");
    cx.executor().advance_clock(Duration::from_millis(60));
    cx.run_until_parked();
    assert_eq!(asked("terminal printer"), before + 1, "and the window is asked to draw it within a fold, once");
    put(cx, &scene, Is::Keys);
    assert_eq!(asked("terminal printer"), before + 1, "the keyboard coming back has nothing to ask for: nothing was held back");
    close_window(cx, &scene);
}

/// The program of a pane that shows a Thread tells `events`, as the pump of the pane does: the events, and the one `notify` that ends a batch of them.
fn tell_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The program of `pane` speaks a Thread and has said that it is up: the pane shows a Thread, as a pane of a closed session that was told so does.
fn make_a_thread(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    tell_thread(
        cx,
        &scene.workspace,
        pane,
        &[
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("window-sight-{pane}")) },
            Event::User { text: "hello".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Hello.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ],
    );
    cx.update(|cx| assert!(scene.workspace.read(cx).panes[&pane].chat.is_some(), "the stand-in pane shows a Thread"));
}

/// The server says how the agent of the Thread in `pane` is, as it does when the agent's hook or its engine reports: the word is set and the window is told.
fn says_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: AgentState, message: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        let was = terminal.status.as_ref().map(|status| status.state);
        terminal.status = Some(PaneStatus {
            state,
            message: Some(message.to_string()),
            serial: 1,
            task: Some("run the tests".to_string()),
            activity: None,
            agent: Some("Claude".to_string()),
            subagents: Vec::new(),
            session: Some("window-sight-test".to_string()),
            doing: None,
        });
        cx.emit(TerminalEvent::Status { was });
        cx.notify();
    });
    cx.run_until_parked();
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

/// The program of the printer prints `steps` steps of a build, one in each hundredth of a second, from the step that `step` counts.
fn flood(cx: &mut TestAppContext, workspace: &Entity<Workspace>, step: &mut u32, steps: u32) {
    for _ in 0..steps {
        print(cx, workspace, PRINTER, &lines(*step, 40));
        crate::widgets::advance_clock(STEP);
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
        *step += 1;
    }
}

/// What one stretch of a window's life left: what the window did with what the shell said (the banners for the system, the list of notices, the mark and the question), the folder and the screen
/// of the shell, and the answer of the Thread beside it and whether its pane asks for a look. Two windows that were told the same thing leave the same. The end of a command takes the question
/// away, so whether the pane had it as it was asked is read at that moment (`asked_at_once`).
#[derive(Debug, PartialEq)]
struct Left {
    asked_at_once: bool,
    heard: Heard,
    folder: Option<std::path::PathBuf>,
    last_line_on_screen: bool,
    said: String,
    thread_marked: bool,
}

/// How often the shell that prints asked the window to draw it while the window was in its state and after it came back, and whether it held output back when it came back.
#[derive(Debug)]
struct Asks {
    away: u32,
    back: u32,
    held: bool,
}

/// A window of four shells and, behind the printer's tab, a Thread, in the state `is`: the program of the printer prints a build for a second, rings, says a notice, asks a question, changes its
/// folder and ends a command, with printing between the sayings; the Thread behind answers in thirty pieces and ends its turn. Then the window has the keyboard back and can be seen. `told` is the
/// window that tells its Terminals where they stand, as it does now; the other tells only whether a tab is in front, as every window did before it knew whether it could be seen.
fn a_build_in(cx: &mut TestAppContext, is: Is, told: bool) -> (Left, Asks) {
    let scene = shells(cx, true);
    go_to(cx, &scene, 0);
    let _clock = crate::widgets::step_clock_in_test();
    let _real = Real::set(cx);
    make_a_thread(cx, &scene, THREAD);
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
    put(cx, &scene, is);
    if !told {
        tab_only(cx, &scene.workspace);
    }
    let watch = Watch::of(cx, &scene.workspace);
    let ws = &scene.workspace;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let mut step = 0;
    flood(cx, ws, &mut step, 100);
    tell_thread(
        cx,
        ws,
        THREAD,
        &[
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: Some("thinking".into()), secs: 0 },
        ],
    );
    say_to(cx, ws, PRINTER, vec![Incoming::Notice(crate::osc::Notice { title: Some("Build".to_string()), body: "it is over".to_string() })]);
    flood(cx, ws, &mut step, 20);
    tell_thread(cx, ws, THREAD, &[Event::Said { text: "The tests ".into(), fresh: true }]);
    say_to(cx, ws, PRINTER, vec![Incoming::Pty(alacritty_terminal::event::Event::Bell)]);
    flood(cx, ws, &mut step, 20);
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
    say_to(cx, ws, PRINTER, vec![Incoming::TspEvent { line: 0, event: task }, Incoming::TspEvent { line: 0, event: ask }]);
    let asked_at_once = cx.update(|cx| printer.read(cx).ask.is_some());
    for piece in 0..30 {
        tell_thread(cx, ws, THREAD, &[Event::Said { text: format!("pass {piece} "), fresh: false }]);
        flood(cx, ws, &mut step, 3);
    }
    let folder = Incoming::Info { process: "zsh".to_string(), cwd: Some("/work/the-new-folder".to_string()), status: None, ports: Vec::new(), password: false };
    say_to(cx, ws, PRINTER, vec![folder]);
    flood(cx, ws, &mut step, 20);
    say_to(cx, ws, PRINTER, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(1), started: Some(ms.saturating_sub(5_000)), ended: ms })]);
    flood(cx, ws, &mut step, 100);
    tell_thread(cx, ws, THREAD, &[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    says_of(cx, ws, THREAD, AgentState::Done, "all the tests pass");
    flood(cx, ws, &mut step, 20);
    let asked = |name: &str| watch.read().get(name).copied().unwrap_or(0);
    let away = asked("terminal printer");
    let held = cx.update(|cx| printer.read(cx).holds_output_back_in_test());
    // The window comes back: it can be seen and has the keyboard.
    put(cx, &scene, Is::Keys);
    crate::widgets::advance_clock(Duration::from_millis(100));
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    let back = asked("terminal printer");
    let last = format!("compiling crate {:06}", (step - 1) * 40 + 39);
    let said = last_said(cx, ws, THREAD);
    let left = cx.update(|cx| {
        let window = scene.workspace.read(cx);
        Left {
            asked_at_once,
            heard: Heard {
                banners: banners.borrow().clone(),
                notices: window.notices_list.list.newest_first().map(|notice| notice.words.clone()).collect(),
                marked: window.panes[&PRINTER].attention,
                asked: window.panes[&PRINTER].terminal.read(cx).ask.is_some(),
            },
            folder: printer.read(cx).cwd.clone(),
            last_line_on_screen: printer.read(cx).screen_text().contains(&last),
            said,
            thread_marked: window.panes[&THREAD].attention,
        }
    });
    close_window(cx, &scene);
    (left, Asks { away, back, held })
}

/// What a shell and a Thread say while the window cannot be seen, or can be seen and has not the keyboard, reaches the window as it did before the window knew either: the banners for the system,
/// the list of notices, the mark that asks for a look, the question, the folder of the shell, what is on its screen when the window comes back, and the whole answer of the Thread beside it. What
/// changed is how often the shell in front asked the window to draw, and a window that comes back is asked for what it did not draw.
#[gpui_kit::test]
fn what_a_shell_and_a_thread_say_while_the_window_is_out_of_sight_or_aside_reaches_the_window_as_before(cx: &mut TestAppContext) {
    for (is, least_saving) in [(Is::Aside, 2), (Is::Hidden, 4), (Is::Asleep, 4)] {
        let (before, asked_before) = a_build_in(cx, is, false);
        let (after, asked_after) = a_build_in(cx, is, true);
        eprintln!(
            "window_sight: {is:?}: the window was asked for a drawing of the shell {} times in the build as it was, and {} as it is; held back at the end: {}; asked on the way back: {}",
            asked_before.away,
            asked_after.away,
            asked_after.held,
            asked_after.back - asked_after.away
        );
        assert_eq!(before, after, "{is:?}: the window did the same with what the shell and the Thread said, and left the same screen and the same answer");
        assert!(after.asked_at_once, "{is:?}: the question that the shell asked is in its pane as it was asked: {after:?}");
        // A window that has the keyboard is the person's whatever it shows, and what a shell says in front of it is no news to the person (`attention.rs`): its list of notices is empty in the window as
        // it was and as it is, and the equality above is what is held of it. A window that has not the keyboard keeps the end of the command for the person who comes back.
        if is != Is::Asleep {
            assert!(!after.heard.notices.is_empty(), "{is:?}: the end of the command is in the list of notices: {after:?}");
        }
        assert!(after.last_line_on_screen, "{is:?}: the last line that the shell printed is on its screen when the window comes back: {after:?}");
        assert!(after.said.starts_with("The tests pass 0 ") && after.said.ends_with("pass 29 "), "{is:?}: the answer of the Thread is whole: {:?}", after.said);
        assert_eq!(after.folder, Some(std::path::PathBuf::from("/work/the-new-folder")), "{is:?}: the shell's folder is the one it said");
        assert!(
            asked_after.away * least_saving <= asked_before.away,
            "{is:?}: the shell in front asked for a drawing {} times in the window as it is and {} in the window as it was",
            asked_after.away,
            asked_before.away
        );
        assert!(asked_after.back >= asked_after.away + u32::from(asked_after.held), "{is:?}: a window that comes back is asked for what was held back from it: {asked_after:?}");
    }
    // A window with the keyboard is the window as it was: the same sayings, the same asks.
    let (before, asked_before) = a_build_in(cx, Is::Keys, false);
    let (after, asked_after) = a_build_in(cx, Is::Keys, true);
    assert_eq!(before, after, "a window with the keyboard did the same with what was said");
    assert!(asked_after.away.abs_diff(asked_before.away) <= 2, "and asked for as many drawings: {asked_after:?} against {asked_before:?}");
}
