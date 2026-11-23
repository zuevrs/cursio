//! `pane_head` in a window, and the command `Reveal pane head`: `always` draws the tile and the name of every head while the pointer is elsewhere, `hidden` draws none of a
//! head (not even under the pointer) unless its pane asks the person for something or a hand revealed it, and `hover`, which every window had before, is what
//! `pane_view_rest_tests` pins. What a part looks like is not pinned here: GPUI's own account of whether a part is drawn is what is read, for the setting and the pointer are the
//! only things that decide it. The window is GPUI's test platform.

use super::chrome_window_tests::scene;
use crate::config::PaneHeadShows;
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

/// A pane whose agent has stopped to ask the person something.
fn waits() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The setting as the file would say it, and a frame drawn with it.
fn set(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, mode: PaneHeadShows) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.pane_head = mode;
            cx.notify();
        })
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A point of the body of the pane, well under its head.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

/// A point of the pane's card a little under its top edge, where its head is when it is drawn.
fn on_the_head_place_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + 14.0)
}

/// Whether GPUI draws a part of the head that is a part of its own: it is in the window, not clear, not hidden and with a box. A part that is not in the window is not drawn.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open").unwrap_or(false)
}

/// The tile and the name of the head of `pane`, drawn or not.
fn head(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (bool, bool) {
    (drawn(cx, handle, ("pane-head-tile", pane)), drawn(cx, handle, ("pane-drag", pane)))
}

const WHOLE: (bool, bool) = (true, true);
const GONE: (bool, bool) = (false, false);

#[gpui_kit::test]
fn always_draws_every_head_while_the_pointer_is_elsewhere(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    let away = in_the_body_of(cx, &workspace, 91);
    point_at(cx, handle, away);
    for pane in [91, 92, 93] {
        assert_eq!(head(cx, handle, pane), GONE, "as the window always was: the pointer is in the body of the first pane, and the head of {pane} is clear");
    }
    set(cx, handle, &workspace, PaneHeadShows::Always);
    point_at(cx, handle, away);
    for pane in [91, 92, 93] {
        assert_eq!(head(cx, handle, pane), WHOLE, "`always`: the tile and the name of the head of {pane} are drawn with the pointer in another pane");
    }
    set(cx, handle, &workspace, PaneHeadShows::Hover);
    point_at(cx, handle, away);
    for pane in [91, 92, 93] {
        assert_eq!(head(cx, handle, pane), GONE, "and back to `hover` they are clear again: {pane}");
    }
}

#[gpui_kit::test]
fn hidden_draws_no_head_even_under_the_pointer_unless_the_pane_asks_the_person(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    cx.update(|cx| workspace.read(cx).panes[&92].terminal.clone().update(cx, |terminal, _| terminal.status = Some(waits())));
    set(cx, handle, &workspace, PaneHeadShows::Hidden);
    let away = in_the_body_of(cx, &workspace, 91);
    point_at(cx, handle, away);
    assert_eq!(head(cx, handle, 91), GONE, "the head of a pane that asks nothing is not drawn");
    assert_eq!(head(cx, handle, 93), GONE);
    assert_eq!(head(cx, handle, 92), WHOLE, "but the head of the pane that waits for the person is, as it is at rest with `hover`");
    // The pointer on the place of the first head: nothing comes, for the head is not there to be pointed at.
    let place = on_the_head_place_of(cx, &workspace, 91);
    point_at(cx, handle, place);
    assert_eq!(head(cx, handle, 91), GONE, "with `hidden` the pointer does not bring the head");
}

#[gpui_kit::test]
fn reveal_pane_head_draws_the_head_of_the_pane_that_has_the_keyboard_and_a_second_press_puts_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    set(cx, handle, &workspace, PaneHeadShows::Hidden);
    let away = in_the_body_of(cx, &workspace, 92);
    point_at(cx, handle, away);
    assert_eq!(head(cx, handle, 91), GONE);
    let first = cx.update(|cx| workspace.read(cx).tabs[workspace.read(cx).active].focused);
    let run = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::RevealPaneHead, window, cx))).expect("the window is open");
        point_at(cx, handle, away);
    };
    run(cx);
    for pane in [91, 92, 93] {
        let expected = if pane == first { WHOLE } else { GONE };
        assert_eq!(head(cx, handle, pane), expected, "only the head of the pane that has the keyboard ({first}) is revealed: {pane}");
    }
    run(cx);
    assert_eq!(head(cx, handle, first), GONE, "the same command again puts it back");
}

#[gpui_kit::test]
fn the_command_is_a_row_of_the_palette_with_no_key(cx: &mut TestAppContext) {
    assert!(Command::ALL.contains(&Command::RevealPaneHead), "the palette lists it");
    assert_eq!(Command::RevealPaneHead.title(), "Reveal pane head");
    assert_eq!(Command::RevealPaneHead.shortcut(), None, "it has no key of its own");
    assert!(!Command::RevealPaneHead.opens_a_list());
    let (_guard, _handle, _workspace) = scene(cx, 1500.0, &[91, 92], None, None);
}
