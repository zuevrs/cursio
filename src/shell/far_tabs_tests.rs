//! The tabs of the computers that are not in front reach the list of the window that is (`build131_tab_list_computers_and_eye`, b754). Every computer
//! that is open has a window of its own that the shell holds live, so this asks nothing of any computer: a window that is not in front says its rows to the
//! shared `Machines` when it changes and once when the front changes hands, and a press on one of them in the list of the front brings its computer to the
//! front and goes to the tab. The shell is GPUI's test platform over sessions that are closed, so nothing is started or reached: a computer is
//! "reached" by handing the shell its connection as ssh would, and its tabs are stand-in panes that no server knows.

use super::*;
use crate::config::{Config, State, TabsLayout};
use crate::layout::PaneId;
use crate::session::{Held, Session};
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const FAR_A: PaneId = 9970;
const FAR_B: PaneId = 9971;
const NEAR: PaneId = 9972;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The shell of a person who keeps the vertical list, with this Mac's window only.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let config = Config { tabs: TabsLayout::Vertical, ..Config::default() };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// A computer is reached as the shell does it: its chip and its slot stand as they do while ssh is asked, and its connection (a session that is
/// closed) comes in as it does when ssh answers.
fn reach(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
                shell.connected(name, Ok(held), window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn workspace_of(cx: &mut TestAppContext, o: &Opened, ix: usize) -> Entity<Workspace> {
    o.shell.read_with(cx, |shell, _| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.clone(),
        _ => panic!("computer {ix} is not open"),
    })
}

fn name_of(cx: &mut TestAppContext, o: &Opened, ix: usize) -> String {
    o.shell.read_with(cx, |shell, _| shell.list[ix].name.clone())
}

/// A tab with a stand-in pane (a Thread that has said nothing) in the window of the computer at `ix`.
fn add_tab(cx: &mut TestAppContext, o: &Opened, ix: usize, pane: PaneId) {
    let workspace = workspace_of(cx, o, ix);
    o.handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.thread_for_test(pane, &[], window, cx);
                cx.notify();
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the list of tabs was told of the computer of this name: the number of each tab.
fn told(cx: &mut TestAppContext, o: &Opened, name: &str) -> Vec<u64> {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.tabs_of(name).iter().map(|row| row.tab).collect())
}

fn front(cx: &mut TestAppContext, o: &Opened, ix: usize) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.select(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn drawn(cx: &mut TestAppContext, o: &Opened, prefix: &str) -> Vec<String> {
    for _ in 0..4 {
        o.handle
            .update(cx, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget_named(prefix);
                window.render_frame(cx);
            })
            .expect("the window is open");
        let names: Vec<String> = crate::probe::all()
            .lines()
            .filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string()))
            .filter(|name| name.starts_with(prefix))
            .collect();
        if !names.is_empty() {
            return names;
        }
    }
    Vec::new()
}

fn press(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    o.handle
        .update(cx, |_, window, cx| {
            use gpui_kit::InputEvent as _;
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_computer_that_is_not_in_front_tells_its_rows_when_it_is_reached_and_each_time_its_tabs_change(cx: &mut TestAppContext) {
    let o = opened(cx);
    let here = name_of(cx, &o, 0);
    reach(cx, &o, "studio");
    // Nothing is said for the one in front: its own list is drawn from its own window.
    assert!(told(cx, &o, &here).is_empty(), "the window in front tells nothing of itself");
    let first = told(cx, &o, "studio").len();
    add_tab(cx, &o, 1, FAR_A);
    let one = told(cx, &o, "studio");
    assert_eq!(one.len(), first + 1, "a tab that the other computer's window made is told as it appears: {one:?}");
    add_tab(cx, &o, 1, FAR_B);
    let two = told(cx, &o, "studio");
    assert_eq!(two.len(), first + 2, "{two:?}");
    assert!(two.starts_with(&one), "the older tabs keep their numbers and their order");
    // A tab of the window in front is not told: the list reads the window's own.
    add_tab(cx, &o, 0, NEAR);
    assert!(told(cx, &o, &here).is_empty());
}

#[gpui_kit::test]
fn when_the_front_changes_hands_each_window_tells_what_it_now_is(cx: &mut TestAppContext) {
    let o = opened(cx);
    let here = name_of(cx, &o, 0);
    reach(cx, &o, "studio");
    add_tab(cx, &o, 1, FAR_A);
    add_tab(cx, &o, 0, NEAR);
    assert!(!told(cx, &o, "studio").is_empty() && told(cx, &o, &here).is_empty());
    // The other computer comes to the front: this Mac is the far one now, and tells its rows; the one in front tells none.
    front(cx, &o, 1);
    assert!(told(cx, &o, "studio").is_empty(), "the computer in front tells nothing of itself");
    assert!(told(cx, &o, &here).len() >= 2, "this Mac's tabs are told now: {:?}", told(cx, &o, &here));
    // And back.
    front(cx, &o, 0);
    assert!(told(cx, &o, &here).is_empty());
    assert!(!told(cx, &o, "studio").is_empty());
}

#[gpui_kit::test]
fn the_list_of_the_front_draws_the_rows_that_were_told_and_a_press_on_one_brings_its_computer_to_the_front_and_goes_to_the_tab(cx: &mut TestAppContext) {
    let o = opened(cx);
    reach(cx, &o, "studio");
    add_tab(cx, &o, 1, FAR_A);
    add_tab(cx, &o, 1, FAR_B);
    let rows = told(cx, &o, "studio");
    let place = rows.len() - 1;
    let names = drawn(cx, &o, "side-far-tab-");
    assert!(names.contains(&format!("side-far-tab-1-{place}")), "the row of the last tab of the other computer is drawn: {names:?}");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.active), 0);
    press(cx, &o, &format!("side-far-tab-1-{place}"));
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.active), 1, "the computer of the row is in front now");
    let workspace = workspace_of(cx, &o, 1);
    assert_eq!(workspace.read_with(cx, |workspace, _| workspace.front_pane_for_test()), Some(FAR_B), "and its window is at the tab of the row, the last one it has");
    // The roles swapped: this Mac's rows are in the list of the computer that is in front.
    let here = name_of(cx, &o, 0);
    assert!(!told(cx, &o, &here).is_empty() && told(cx, &o, "studio").is_empty());
}

#[gpui_kit::test]
fn a_tab_that_was_closed_since_the_row_was_drawn_still_brings_the_computer_to_the_front_and_nothing_more(cx: &mut TestAppContext) {
    let o = opened(cx);
    reach(cx, &o, "studio");
    add_tab(cx, &o, 1, FAR_A);
    let workspace = workspace_of(cx, &o, 1);
    let before = workspace.read_with(cx, |workspace, _| workspace.front_pane_for_test());
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.update(cx, |machines, cx| machines.open_tab(1, 987_654, cx));
    cx.run_until_parked();
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.active), 1, "the computer is in front");
    assert_eq!(workspace.read_with(cx, |workspace, _| workspace.front_pane_for_test()), before, "no tab of that number is there: the window stays where it was");
    // A computer that is not there is asked for nothing.
    machines.update(cx, |machines, cx| machines.open_tab(9, 1, cx));
    cx.run_until_parked();
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.active), 1);
}

#[gpui_kit::test]
fn with_one_computer_nothing_is_told_and_a_computer_that_is_not_open_or_is_closed_has_no_rows(cx: &mut TestAppContext) {
    let o = opened(cx);
    let here = name_of(cx, &o, 0);
    add_tab(cx, &o, 0, NEAR);
    assert!(told(cx, &o, &here).is_empty(), "with one computer there is no other list to draw");
    assert!(drawn(cx, &o, "side-far-").is_empty() && drawn(cx, &o, "side-machine-").is_empty(), "and no heading");
    // A computer whose connection failed has a slot and no window: its rows are none, and the list says one quiet line for it.
    o.shell.update(cx, |shell, cx| {
        shell.machines.update(cx, |machines, cx| {
            machines.push(Chip { name: "attic".to_string().into(), host: Some("attic.example.org".into()), status: Status::Failed, attention: 0 }, cx);
        });
        shell.list.push(Machine { name: "attic".to_string(), spec: None, slot: Slot::Failed("down".to_string()) });
        shell.publish_far_tabs(None, cx);
    });
    cx.run_until_parked();
    assert!(told(cx, &o, "attic").is_empty());
    assert!(drawn(cx, &o, "side-machine-").contains(&"side-machine-empty-1".to_string()), "a computer that is not reached says so in one line");
    // A computer that is reached and then let go of takes what was told of it along.
    reach(cx, &o, "studio");
    add_tab(cx, &o, 2, FAR_A);
    assert!(!told(cx, &o, "studio").is_empty());
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_machine(2, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(told(cx, &o, "studio").is_empty(), "what was told of a closed computer is forgotten");
}
