//! The switcher of recent agents on Control-Tab and Control-Shift-Tab (b3699), in a window of GPUI's test platform with stand-in panes: the chord opens a list of the agents of the tabs, the one
//! used last first, on the one used before it (Control-Shift-Tab: on the one used longest ago); the chord again moves the highlight, round the end; letting go of Control (or Enter, or a click on a
//! row) takes the agent it is on and puts its tab in front; Escape closes the list and leaves the window where it was. Which agents, in which order, and where the highlight starts are the pure
//! rules of `recent_agents.rs`; these say that the window does what they say.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Capslock, Modifiers, ModifiersChangedEvent, PlatformInput, TestAppContext};
use crate::testkit::small::{at_work as working};

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9810;

/// The window is the one the person works in for the whole test (a test window has no keyboard of the system's): `window_active` is told so.
struct Active;

impl Active {
    fn new() -> Active {
        crate::notify::pretend_active(Some(true));
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

struct Scene {
    _active: Active,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with `agents` tabs that each have an agent in their one pane, then `plain` tabs that each have a shell. The first tab is in front.
fn open(cx: &mut TestAppContext, agents: PaneId, plain: PaneId) -> Scene {
    let active = Active::new();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..agents + plain {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update(|cx| {
        for n in 0..agents {
            let terminal = view.read(cx).panes[&(FIRST + n)].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(working()));
        }
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    Scene { _active: active, _guard: guard, handle, view }
}

/// The person goes to the tab at `ix`, as a click on it does.
fn go(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The keyboard's modifiers become these, as the system says it.
fn mods(cx: &mut TestAppContext, scene: &Scene, modifiers: Modifiers) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers, capslock: Capslock::default() }), cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn control() -> Modifiers {
    Modifiers { control: true, ..Modifiers::none() }
}

fn control_shift() -> Modifiers {
    Modifiers { control: true, shift: true, ..Modifiers::none() }
}

/// A chord typed with its modifiers already down, as a hand does it.
fn chord(cx: &mut TestAppContext, scene: &Scene, held: Modifiers, keys: &str) {
    mods(cx, scene, held);
    cx.simulate_keystrokes(scene.handle, keys);
    cx.run_until_parked();
}

/// The open list: the panes of its rows, in order, and where the highlight is. None when it is shut.
fn list(cx: &mut TestAppContext, scene: &Scene) -> Option<(Vec<PaneId>, usize)> {
    cx.update(|cx| scene.view.read(cx).recent.as_ref().map(|open| (open.rows.iter().map(|row| row.who.pane).collect(), open.at)))
}

/// The tab in front, by its place.
fn front(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.update(|cx| scene.view.read(cx).active)
}

/// Three agents, each in a tab of its own, gone to in the order 0, 1, 2: the last used is 2, then 1, then 0.
fn three_used_in_turn(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, 3, 0);
    go(cx, &scene, 1);
    go(cx, &scene, 2);
    scene
}

#[gpui_kit::test]
fn control_tab_opens_the_list_on_the_agent_used_before_this_one_and_letting_go_of_control_goes_there(cx: &mut TestAppContext) {
    let scene = three_used_in_turn(cx);
    assert!(list(cx, &scene).is_none(), "no list until the chord");
    chord(cx, &scene, control(), "ctrl-tab");
    let (rows, at) = list(cx, &scene).expect("the chord opens the list");
    assert_eq!(rows, [FIRST + 2, FIRST + 1, FIRST], "the agent used last first");
    assert_eq!(at, 1, "and the highlight is on the one used before it");
    assert_eq!(drawn(cx, scene.handle, "recent-agent-"), ["recent-agent-0", "recent-agent-1", "recent-agent-2"], "a row for each agent");
    assert_eq!(front(cx, &scene), 2, "nothing has moved while Control is held");
    mods(cx, &scene, Modifiers::none());
    assert!(list(cx, &scene).is_none(), "Control let go of puts the list away");
    assert_eq!(front(cx, &scene), 1, "and the window is at the agent that the highlight was on");
    // That was a flip between the two used last: the chord again goes back.
    chord(cx, &scene, control(), "ctrl-tab");
    mods(cx, &scene, Modifiers::none());
    assert_eq!(front(cx, &scene), 2);
}

#[gpui_kit::test]
fn the_chord_again_moves_the_highlight_round_the_end_and_shift_goes_the_other_way(cx: &mut TestAppContext) {
    let scene = three_used_in_turn(cx);
    chord(cx, &scene, control(), "ctrl-tab");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(1));
    chord(cx, &scene, control(), "ctrl-tab");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(2));
    chord(cx, &scene, control(), "ctrl-tab");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(0), "round the end of the list");
    chord(cx, &scene, control_shift(), "ctrl-shift-tab");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(2), "Shift goes back, round the start");
    // Shift let go of while Control is held is no letting go of what the chord was pressed with.
    mods(cx, &scene, control());
    assert!(list(cx, &scene).is_some(), "Control is still down");
    mods(cx, &scene, Modifiers::none());
    assert_eq!(front(cx, &scene), 0, "the highlight was on the agent used longest ago");
}

#[gpui_kit::test]
fn home_and_end_light_the_first_and_the_last_agent_and_letting_go_takes_the_one_that_is_lit(cx: &mut TestAppContext) {
    let scene = three_used_in_turn(cx);
    chord(cx, &scene, control(), "ctrl-tab");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(1));
    chord(cx, &scene, control(), "ctrl-end");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(2), "End lights the last agent");
    chord(cx, &scene, control(), "ctrl-home");
    assert_eq!(list(cx, &scene).map(|(_, at)| at), Some(0), "Home lights the first");
    chord(cx, &scene, control(), "ctrl-end");
    mods(cx, &scene, Modifiers::none());
    assert_eq!(front(cx, &scene), 0, "the agent that the light was on, the one used longest ago, is where the window is");
}

#[gpui_kit::test]
fn control_shift_tab_opens_the_list_on_the_agent_used_longest_ago(cx: &mut TestAppContext) {
    let scene = three_used_in_turn(cx);
    chord(cx, &scene, control_shift(), "ctrl-shift-tab");
    let (rows, at) = list(cx, &scene).expect("the chord opens the list");
    assert_eq!((rows.len(), at), (3, 2), "the last row is the one used longest ago");
    mods(cx, &scene, Modifiers::none());
    assert_eq!(front(cx, &scene), 0);
}

#[gpui_kit::test]
fn escape_shuts_the_list_and_leaves_the_window_where_it_was_and_enter_or_a_click_takes_a_row(cx: &mut TestAppContext) {
    let scene = three_used_in_turn(cx);
    chord(cx, &scene, control(), "ctrl-tab");
    cx.simulate_keystrokes(scene.handle, "escape");
    cx.run_until_parked();
    assert!(list(cx, &scene).is_none(), "Escape puts the list away");
    assert_eq!(front(cx, &scene), 2, "and no agent is taken");
    mods(cx, &scene, Modifiers::none());
    assert_eq!(front(cx, &scene), 2, "Control let go of afterwards finds no list");

    // Enter takes the row that the highlight is on, with Control still down.
    chord(cx, &scene, control(), "ctrl-tab");
    cx.simulate_keystrokes(scene.handle, "down");
    cx.simulate_keystrokes(scene.handle, "enter");
    cx.run_until_parked();
    assert!(list(cx, &scene).is_none());
    assert_eq!(front(cx, &scene), 0, "from the highlight on the second row, down one is the third");
    mods(cx, &scene, Modifiers::none());

    // A click on a row takes that row.
    chord(cx, &scene, control(), "ctrl-tab");
    click(cx, scene.handle, "recent-agent-", "recent-agent-2");
    cx.run_until_parked();
    assert!(list(cx, &scene).is_none(), "the click put the list away");
    assert_eq!(front(cx, &scene), 1, "the third row now is the agent used longest ago");
    mods(cx, &scene, Modifiers::none());
}

#[gpui_kit::test]
fn a_tab_with_no_agent_is_not_in_the_list_and_a_window_with_none_says_so(cx: &mut TestAppContext) {
    let scene = open(cx, 2, 1);
    chord(cx, &scene, control(), "ctrl-tab");
    let (rows, _) = list(cx, &scene).expect("the chord opens the list");
    assert_eq!(rows, [FIRST, FIRST + 1], "the shell's tab is no agent");
    mods(cx, &scene, Modifiers::none());
    drop(scene);

    let scene = open(cx, 0, 2);
    chord(cx, &scene, control(), "ctrl-tab");
    let (rows, _) = list(cx, &scene).expect("the chord opens the list that has nothing in it");
    assert!(rows.is_empty() && drawn(cx, scene.handle, "recent-agent-").is_empty(), "no row");
    mods(cx, &scene, Modifiers::none());
    assert!(list(cx, &scene).is_none(), "and Control let go of puts it away, going nowhere");
    assert_eq!(front(cx, &scene), 0);
}
