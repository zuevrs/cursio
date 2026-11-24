//! The small lock that says Secure Keyboard Entry is on (`secure_input.rs`): it stands in the right edge of the pane that has the keyboard,
//! where the pane's own padding is and the program never prints, 8 points under the head, and it says so in a tooltip. It is there only while
//! the shell says secure input is on, in the pane in front alone, not in a pane of less than 200 points, and not when the file says
//! `secure_input_indication = false`. The last test is the whole way in the window: the server's word that the pane waits for a password,
//! the pane, the shell's ask of the system (the recording one in a test), and the lock. The window is GPUI's test platform; the panes are
//! stand-ins, as in the other window tests of the workspace.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LOCK: &str = "pane-secure-lock";

/// A window of this width with a tab of these stand-in panes in a row, the first of them the pane in front.
fn lock_window(cx: &mut TestAppContext, ids: &'static [PaneId], width: f32) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "main", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

fn redraw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Where the lock is drawn, as `[x, y, width, height]`, or none while it is not.
fn lock_box(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    spots(cx, handle, "pane-secure").get(LOCK).copied()
}

fn head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) -> [f32; 4] {
    spots(cx, handle, "pane-head-").get(&format!("pane-head-{id}")).copied().unwrap_or_else(|| panic!("the head of pane {id} is not drawn"))
}

#[gpui_kit::test]
fn the_lock_stands_in_the_right_padding_of_the_pane_in_front_under_its_head_and_goes_with_secure_input(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91, 92], 860.0);
    assert_eq!(lock_box(cx, handle), None, "nothing is protected: no lock");
    workspace.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    redraw(cx, handle);
    let lock = lock_box(cx, handle).expect("secure input is on and pane 91 is in front: the lock is drawn");
    let head = head_of(cx, handle, 91);
    assert!((lock[1] - (head[1] + head[3] + 8.0)).abs() <= 1.0, "eight points under the head: {lock:?} under {head:?}");
    // The pane's body keeps room at each side of the program's screen: the lock stands in the right one (what it keeps from the screen is the next test's).
    assert!((lock[0] + lock[2] - (head[0] + head[2])).abs() <= 1.0, "it reaches the pane's right edge: {lock:?} in {head:?}");
    workspace.update(cx, |ws, cx| ws.set_secure_input(false, cx));
    redraw(cx, handle);
    assert_eq!(lock_box(cx, handle), None, "secure input went: so did the lock");
}

#[gpui_kit::test]
fn the_lock_stays_inside_the_room_that_the_pane_leaves_at_its_right_edge_whatever_that_room_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91, 92], 860.0);
    workspace.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    // The usual room, one as wide as the lock's picture, a wider one and a narrower one: the room is what the file says, and the lock is held to it, not to a number that was once the usual.
    for asked in [None, Some(12.0), Some(24.0), Some(6.0)] {
        workspace.update(cx, |ws, cx| {
            ws.config.terminal.padding_x = asked;
            cx.notify();
        });
        redraw(cx, handle);
        let room = workspace.read_with(cx, |ws, _| ws.config.terminal.room_x());
        let lock = lock_box(cx, handle).expect("secure input is on and pane 91 is in front: the lock is drawn");
        let head = head_of(cx, handle, 91);
        assert!(lock[0] >= head[0] + head[2] - room - 0.5, "{room} points of room: the lock's inner edge is inside it, off the screen of the first row: {lock:?} in {head:?}");
        assert!(lock[0] + lock[2] <= head[0] + head[2] + 0.5, "and its outer edge is not beyond the pane's: {lock:?} in {head:?}");
    }
}

#[gpui_kit::test]
fn the_lock_is_in_the_pane_that_has_the_keyboard_and_in_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91, 92], 860.0);
    workspace.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    redraw(cx, handle);
    let (first, second) = (head_of(cx, handle, 91), head_of(cx, handle, 92));
    let at = lock_box(cx, handle).expect("a lock");
    assert!(at[0] < second[0], "pane 91 is in front: the lock is in its edge and not in the second pane's: {at:?} {first:?} {second:?}");
    workspace.update(cx, |ws, cx| {
        ws.tabs[ws.active].focused = 92;
        cx.notify();
    });
    redraw(cx, handle);
    let at = lock_box(cx, handle).expect("a lock");
    assert!(at[0] > second[0], "the keyboard moved to pane 92: so did the lock: {at:?} {second:?}");
}

#[gpui_kit::test]
fn a_pane_of_less_than_two_hundred_points_has_no_lock(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91, 92], 400.0);
    workspace.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    redraw(cx, handle);
    let head = head_of(cx, handle, 91);
    assert!(head[2] < 200.0, "the premise: half of a window of 400 points is under 200 points: {head:?}");
    assert_eq!(lock_box(cx, handle), None, "no room for a lock: none is drawn");
}

#[gpui_kit::test]
fn the_file_can_hide_the_lock_and_secure_input_stays_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91], 860.0);
    workspace.update(cx, |ws, cx| {
        ws.config.secure_input_indication = false;
        ws.set_secure_input(true, cx);
    });
    redraw(cx, handle);
    assert_eq!(lock_box(cx, handle), None, "`secure_input_indication = false` hides it");
    workspace.update(cx, |ws, cx| {
        ws.config.secure_input_indication = true;
        cx.notify();
    });
    redraw(cx, handle);
    assert!(lock_box(cx, handle).is_some(), "and the key is read as the frame is drawn, so it is back at once when the file says yes");
}

/// The pointer, put on this point of the window, and the frame drawn for it.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_lock_has_a_tooltip(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = lock_window(cx, &[91], 860.0);
    workspace.update(cx, |ws, cx| ws.set_secure_input(true, cx));
    redraw(cx, handle);
    let lock = lock_box(cx, handle).expect("a lock");
    point_to(cx, handle, (lock[0] + lock[2] / 2.0, lock[1] + lock[3] / 2.0));
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let card = spots(cx, handle, "tooltip");
    assert!(card.contains_key("tooltip"), "the pointer rests on the lock: a card comes up: {card:?}");
    point_to(cx, handle, (1.0, 1.0));
}

/// The window's shell over a workspace that has one stand-in pane, 91, in front.
fn shell_with_a_pane(cx: &mut TestAppContext, config: Config) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<crate::shell::Shell>) {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let shell = cx.new(|cx| crate::shell::Shell::new(scheme, config, session, State::default(), true, window, cx));
            let local = shell.read(cx).local();
            local.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                tab_of(ws, &[91], "main", window, cx);
            });
            shell
        })
        .expect("a window")
    });
    (guard, handle, shell)
}

fn secure_line(cx: &mut TestAppContext, shell: &Entity<crate::shell::Shell>) -> String {
    shell.read_with(cx, |shell, cx| shell.describe(cx)).lines().find(|line| line.starts_with("secure input:")).unwrap_or("").to_string()
}

fn the_server_says(cx: &mut TestAppContext, shell: &Entity<crate::shell::Shell>, waits: bool) {
    let terminal = shell.read_with(cx, |shell, cx| shell.local().read(cx).panes[&91].terminal.clone());
    terminal.update(cx, |terminal, cx| terminal.hears_password(waits, cx));
    cx.run_until_parked();
}

fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, shell: &Entity<crate::shell::Shell>, yes: bool) {
    crate::notify::pretend_active(Some(yes));
    handle.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.activation_changed(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_pane_that_waits_for_a_password_turns_secure_input_on_and_the_lock_with_it_until_the_line_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, shell) = shell_with_a_pane(cx, Config::default());
    keyboard(cx, handle, &shell, true);
    assert_eq!(secure_line(cx, &shell), "", "the pane prints, nobody asks for a password: nothing is asked of the system");
    the_server_says(cx, &shell, true);
    assert_eq!(secure_line(cx, &shell), "secure input: on (asked 1, let go 0)", "echo went off in the pane in front");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(lock_box(cx, handle).is_some(), "and the pane says so with its lock");
    the_server_says(cx, &shell, true);
    assert_eq!(secure_line(cx, &shell), "secure input: on (asked 1, let go 0)", "the same word again asks for nothing more");
    the_server_says(cx, &shell, false);
    assert_eq!(secure_line(cx, &shell), "secure input: off (asked 1, let go 1)", "the line was read: let go");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(lock_box(cx, handle), None, "and the lock is gone");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_password_of_a_pane_is_not_guarded_while_the_window_has_no_keyboard_or_when_the_file_leaves_the_automatic_part_out(cx: &mut TestAppContext) {
    let (_guard, handle, shell) = shell_with_a_pane(cx, Config::default());
    keyboard(cx, handle, &shell, false);
    the_server_says(cx, &shell, true);
    assert_eq!(secure_line(cx, &shell), "", "another program has the keyboard: Cursio holds nothing");
    keyboard(cx, handle, &shell, true);
    assert_eq!(secure_line(cx, &shell), "secure input: on (asked 1, let go 0)", "and the window that comes back to a prompt that waits is guarded at once");
    keyboard(cx, handle, &shell, false);
    assert_eq!(secure_line(cx, &shell), "secure input: off (asked 1, let go 1)");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn with_the_automatic_part_off_a_password_prompt_asks_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, shell) = shell_with_a_pane(cx, Config { auto_secure_input: false, ..Config::default() });
    keyboard(cx, handle, &shell, true);
    the_server_says(cx, &shell, true);
    assert_eq!(secure_line(cx, &shell), "", "`auto_secure_input = false` and the key off: nothing is asked");
    crate::notify::pretend_active(None);
}
