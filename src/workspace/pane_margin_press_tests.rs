//! A press on the room round a pane's screen or Thread, which no view of the pane covers, makes that pane the one that has the keyboard, as a press on its
//! screen or its head does. A body keeps 12 points of padding at each side (a Terminal's `terminal.padding`), and a press there was nobody's: with two panes
//! in a tab the keyboard stayed in the other one, and the words typed next went to it. A control inside the pane that takes the press itself (a field, a
//! button that says `prevent_default`) is left alone. The window is GPUI's test platform; a press goes through the real input path.
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click_at, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const FIRST: PaneId = 93;
const SECOND: PaneId = 94;

/// What the agent says of a session that is ready: a question and its answer, so that the Thread has rows, blank room under them, and a field.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("margin-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of 1500 by 700 with one tab of two panes side by side (stand-ins: nothing runs in them), the keyboard in the first. A pane of `threads` is a
/// Thread, and the others are plain shells.
fn two_panes(cx: &mut TestAppContext, threads: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, SECOND], "margin", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for pane in threads.iter().copied() {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx));
        });
    }
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    give_the_keyboard_to(cx, handle, &workspace, FIRST);
    (guard, handle, workspace)
}

/// The pane that the tab in front says has the keyboard.
fn focused_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Whether the keyboard is in what that pane takes it with (a Thread's field to write in, a Terminal's screen).
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].focus_handle(cx).is_focused(window)).expect("the window is open")
}

/// The keyboard goes to this pane as a key of the keyboard or the rail sends it, and a frame is drawn.
fn give_the_keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.focus_pane(pane, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The body of a pane (under its head, with the padding at its sides) as the frame drew it.
fn body_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> [f32; 4] {
    spots(cx, handle, "pane-body-").get(&format!("pane-body-{pane}")).copied().expect("the body of the pane is drawn")
}

/// A press at a point of the window, and the frame that it asks for.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    click_at(cx, handle, x, y);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.run_until_parked();
}

/// A press on each side margin of each pane, with the keyboard in the other one, gives that pane the keyboard.
fn the_margins_give_their_pane_the_keyboard(cx: &mut TestAppContext, threads: &[PaneId]) {
    let (_guard, handle, workspace) = two_panes(cx, threads);
    assert_eq!((focused_pane(cx, &workspace), keyboard_in(cx, handle, &workspace, FIRST), keyboard_in(cx, handle, &workspace, SECOND)), (FIRST, true, false), "the start");
    for (pressed, other) in [(SECOND, FIRST), (FIRST, SECOND)] {
        for side in ["left", "right"] {
            give_the_keyboard_to(cx, handle, &workspace, other);
            assert_eq!((focused_pane(cx, &workspace), keyboard_in(cx, handle, &workspace, other)), (other, true), "the keyboard is in the pane beside");
            let body = body_of(cx, handle, pressed);
            let x = if side == "left" { body[0] + 3.0 } else { body[0] + body[2] - 3.0 };
            press(cx, handle, x, body[1] + body[3] / 2.0);
            assert_eq!(focused_pane(cx, &workspace), pressed, "a press on the {side} margin of pane {pressed} makes it the pane in front");
            assert!(keyboard_in(cx, handle, &workspace, pressed), "and it has the keyboard ({side} margin of pane {pressed})");
            assert!(!keyboard_in(cx, handle, &workspace, other), "the pane beside has let go of it ({side} margin of pane {pressed})");
        }
    }
}

#[gpui_kit::test]
fn a_press_on_the_margin_of_a_terminal_beside_a_terminal_gives_it_the_keyboard(cx: &mut TestAppContext) {
    the_margins_give_their_pane_the_keyboard(cx, &[]);
}

#[gpui_kit::test]
fn a_press_on_the_margin_of_a_terminal_beside_a_thread_gives_it_the_keyboard(cx: &mut TestAppContext) {
    the_margins_give_their_pane_the_keyboard(cx, &[SECOND]);
}

#[gpui_kit::test]
fn a_press_on_the_margin_of_a_thread_beside_a_thread_gives_it_the_keyboard(cx: &mut TestAppContext) {
    the_margins_give_their_pane_the_keyboard(cx, &[FIRST, SECOND]);
}

/// What is inside the pane and takes the press itself is left alone: the round button of the field says `prevent_default` and keeps the keyboard where it was, so a press on it
/// in the pane beside moves nothing. (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone.)
#[gpui_kit::test]
fn a_press_on_a_button_inside_a_thread_still_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, &[FIRST, SECOND]);
    let send = spots(cx, handle, "chat-voice");
    assert!(!send.is_empty(), "the Thread draws the round button in Send's place");
    // Two Threads draw the same names and the box that is read is the one painted last: the second.
    let at = send.values().next().copied().expect("a box");
    assert_eq!(focused_pane(cx, &workspace), FIRST);
    press(cx, handle, at[0] + at[2] / 2.0, at[1] + at[3] / 2.0);
    assert_eq!(focused_pane(cx, &workspace), FIRST, "a button that keeps the keyboard does not make its pane the one in front");
    assert!(keyboard_in(cx, handle, &workspace, FIRST) && !keyboard_in(cx, handle, &workspace, SECOND), "and the keyboard stays where it was");
}
