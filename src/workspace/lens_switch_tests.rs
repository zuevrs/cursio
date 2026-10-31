//! The switch of the lens that folds a long output (`terminal.lens_long`) in the window: the palette lists `Fold or unfold long output` while the
//! switch is on and does not while it is off, and a change of the settings reaches the doors of every pane that is open, with no restart, and the
//! panes that open later.

use super::door_tests::{pane_info, quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::LensDoors;
use gpui_kit::TestAppContext;

fn lists_the_fold(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    let listed = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    listed.iter().any(|entry| matches!(entry.choice, Choice::Command(Command::FoldLongOutput)))
}

/// What the settings say, as the window takes them up.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, lens_long: bool, lens_json: bool) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.terminal.lens_long = lens_long;
            config.terminal.lens_json = lens_json;
            ws.apply_config(&config, cx);
        })
    });
}

#[gpui_kit::test]
fn the_palette_lists_the_fold_of_a_long_output_while_its_switch_is_on_and_not_while_it_is_off(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    });
    assert!(lists_the_fold(cx, handle, &workspace), "the switch is on at the start, as it always was");
    say(cx, &workspace, false, true);
    assert!(!lists_the_fold(cx, handle, &workspace), "with the switch off the palette has no command for it");
    say(cx, &workspace, true, true);
    assert!(lists_the_fold(cx, handle, &workspace), "and on again it has");
}

#[gpui_kit::test]
fn a_change_of_the_switches_reaches_every_open_pane_and_each_door_is_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91, 92], "main", window, cx);
        ws
    });
    let doors = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| workspace.read(cx).panes[&pane].view.read(cx).lenses);
    assert_eq!(doors(cx, 91), LensDoors::default());
    say(cx, &workspace, false, false);
    for pane in [91, 92] {
        assert_eq!(doors(cx, pane), LensDoors { json: false, stacktrace: true, long: false }, "pane {pane}");
    }
    say(cx, &workspace, true, false);
    assert_eq!(doors(cx, 92), LensDoors { json: false, stacktrace: true, long: true });
    // A pane that opens after the switches were said has them from its first frame.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let attached = ws.attach_pane(&pane_info(93), window, cx);
            ws.session.unregister(attached);
        })
    })
    .expect("the window is open");
    assert_eq!(doors(cx, 93), LensDoors { json: false, stacktrace: true, long: true }, "a pane made later");
}
