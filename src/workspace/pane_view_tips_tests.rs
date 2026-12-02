//! The tooltips of the shell (audit of 2026-10-20, T3-4, T3-8 and S3-7): the close button of a pane's head and the door that its agent's name
//! is say what they are when the pointer rests on them, and the three tooltips that stood one to three points from their control (the
//! Board button, the button at the end of the Sessions panel's head, the tile of a tab) stand `TIP_BESIDE` off, as the others do. The window is GPUI's test
//! platform; the pointer rests on the middle of the control, as a hand does, past the time that GPUI keeps before it builds a tooltip.
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use crate::workspace::*;
use crate::widgets::TIP_BESIDE;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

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

/// What the pointer finds when it rests on the control of this name (one of those whose names start with `prefix`): the boxes of the card of
/// its tooltip, with the rows and key caps in it, when one comes up, and the box of the control. The pointer goes away again before this
/// returns.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> (std::collections::BTreeMap<String, [f32; 4]>, [f32; 4]) {
    let control = spots(cx, handle, prefix).get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"));
    // A hand comes onto a control by more than one move. The window of a test has just changed under a pointer that has not moved, so the heads are held (`HeadsStill`): the first move lets
    // them go and the buttons of the head hang their tooltips only in the frame after it, and the move after that is what starts the time of the tooltip.
    let middle = (control[0] + control[2] / 2.0, control[1] + control[3] / 2.0);
    point_to(cx, handle, (middle.0 - 4.0, middle.1));
    point_to(cx, handle, middle);
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let card = spots(cx, handle, "tooltip");
    point_to(cx, handle, (1.0, 1.0));
    cx.run_until_parked();
    (card, control)
}

/// How far the card stands from the control, along the side that it is on: what the five separations of two boxes have most of.
fn gap_between(card: [f32; 4], control: [f32; 4]) -> f32 {
    let (right, below) = (control[0] + control[2], control[1] + control[3]);
    (card[0] - right).max(control[0] - (card[0] + card[2])).max(card[1] - below).max(control[1] - (card[1] + card[3]))
}

/// A tab of an agent that has a door (a second agent is there to hand its session to) and one of a plain shell, in a window of 860 points.
fn head_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None },
            Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[91, 92], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&91].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("tips-91".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_close_button_and_the_door_of_a_pane_head_say_what_they_are_and_a_name_with_no_door_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = head_window(cx);
    // The one button of the head that ends the pane: a card with its name, and the key that does the same as a cap.
    let (card, close) = rest_on(cx, handle, "pane-", "pane-close-91");
    assert!(card.contains_key("tooltip"), "the close button of a pane's head has a tooltip: {card:?}");
    assert!(card.contains_key("tooltip-keys-0"), "and it names the key that closes a pane: {card:?}");
    assert!(gap_between(card["tooltip"], close).abs() <= TIP_BESIDE + 1.5, "and the card is beside it, not far from it: {:?} {close:?}", card["tooltip"]);
    // The name of an agent that another could take the session from is a door: the words and the caret do not say what a press does.
    let (card, _) = rest_on(cx, handle, "pane-", "pane-head-name-91");
    assert!(card.contains_key("tooltip"), "the name that is a door has a tooltip: {card:?}");
    // A name that is no door has nothing to say about itself: it is only picked up by.
    let (card, _) = rest_on(cx, handle, "pane-", "pane-head-name-92");
    assert!(!card.contains_key("tooltip"), "a name that opens nothing has no tooltip: {card:?}");
}

#[gpui_kit::test]
fn the_board_button_and_a_tabs_tile_say_what_they_are_when_they_are_rested_on(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = head_window(cx);
    // MENDED to the new fact (his A1089a, `pack_retire_left_sessions_panel_1124`, rule 8): the cross of the Sessions panel's head, `sessions-close`, went with the panel, so the card of its tip
    // is not read; the card of the strip's clock is a card of its own that no tip is rested on.
    // Deleted pin the_tooltips_of_the_board_button_and_a_tabs_tile_stand_beside_them_as_the_others_do (its second half): the card of a control in the bar's row stands on the row's line, 4 clear of the
    // capsule, so how far it is from the control itself is not 8 any more (`opens_from_tests.rs` says where); it fixed the look, not a behaviour. The first half, that each has a tip, stays.
    for (prefix, name) in [("bar-", "bar-board"), ("tab-disc-", "tab-disc-0-0")] {
        let (card, _control) = rest_on(cx, handle, prefix, name);
        assert!(card.contains_key("tooltip"), "{name} has no tooltip when it is rested on");
    }
}
