//! The Files and Changes panel that fills the window (b3556): Cursor's `enterEditorPanelFullscreen`, on Shift-Command-M in Rex Beta and Cursor alike. The panel is laid
//! over the panes and the panel of the sessions as the card of a crossing is, so the panes stay where they were laid out and no program is told another size; the
//! same key (or the palette's row) puts the panel back, and putting the panel away ends it. GPUI's test platform with the app's keys; the panes are stand-ins.

use super::float_window_tests::{Scene, open, run, settle};
use super::focus_areas::Area;
use super::*;
use crate::palette::Command;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// What the window says of its panels after the last frame (`describe_panels`).
fn panels(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe_panels())
}

/// How the ask stands, for the line of a failed check: whether the panel was asked to fill, whether it is open, and what the pane that has the keyboard last said.
fn how_it_stands(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let said = ws.panes.get(&ws.tabs[ws.active].focused).and_then(|pane| pane.note.as_ref().map(|note| note.bad));
        format!("asked {}, open {}, the pane's last word a trouble: {said:?}", ws.files.fills, ws.files.open)
    })
}

/// Where the panes were laid out in the last frame, as text.
fn laid_out(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).layout.panes.iter().map(|(id, rect)| format!("{id}: {:.1} {:.1} {:.1} {:.1}", rect.x, rect.y, rect.w, rect.h)).collect())
}

/// The palette's row, as a pick of it runs it.
fn the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.run_command(Command::FilesFill, window, cx));
}

/// A window of one tab of two panes, wide enough for the panel beside them, with the panel of files and changes open and drawn, and the keyboard in the first pane as it is in a
/// window that somebody works in: a key reaches what has the keyboard.
fn with_the_panel(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    run(cx, handle, &workspace, |ws, window, cx| {
        ws.toggle_files(window, cx);
        ws.focus_current(window, cx);
    });
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn shift_command_m_makes_the_panel_fill_the_window_and_again_puts_it_back_with_the_panes_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_the_panel(cx);
    let before = panels(cx, &workspace);
    assert!(before.contains("files ") && before.contains(" wide") && !before.contains("filling"), "the panel is drawn beside the panes at first: {before}");
    let panes = laid_out(cx, &workspace);
    assert_eq!(panes.len(), 2, "{panes:?}");
    press(cx, handle, "cmd-shift-m");
    let filled = panels(cx, &workspace);
    assert!(filled.contains("filling"), "the key makes the panel fill the window: {filled} ({})", how_it_stands(cx, &workspace));
    assert_eq!(laid_out(cx, &workspace), panes, "the panes are laid out where they were: the panel is over them, and no program is told another size");
    press(cx, handle, "cmd-shift-m");
    let after = panels(cx, &workspace);
    assert!(!after.contains("filling"), "the same key puts it back: {after} ({})", how_it_stands(cx, &workspace));
    assert_eq!(laid_out(cx, &workspace), panes);
}

#[gpui_kit::test]
fn putting_the_panel_away_ends_the_fill_so_that_it_comes_back_beside_the_panes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_the_panel(cx);
    the_row(cx, handle, &workspace);
    let filled = panels(cx, &workspace);
    assert!(filled.contains("filling"), "the row makes the panel fill the window: {filled} ({})", how_it_stands(cx, &workspace));
    run(cx, handle, &workspace, |ws, window, cx| ws.toggle_files(window, cx));
    let away = panels(cx, &workspace);
    assert!(away.contains("files closed") && !away.contains("filling"), "the panel is away: {away}");
    run(cx, handle, &workspace, |ws, window, cx| ws.toggle_files(window, cx));
    let back = panels(cx, &workspace);
    assert!(back.contains("wide") && !back.contains("filling"), "it is back beside the panes, not filling: {back}");
}

/// Whether the first pane, which is under the panel when it fills the window, has the keyboard.
fn pane_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&1].focus_handle(cx).is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn the_keyboard_stays_with_the_panel_that_fills_the_window_and_f6_does_not_go_to_the_panes_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = with_the_panel(cx);
    // The changes are a panel that holds the keyboard with no folder open (`areas_shown`), which this window has not.
    run(cx, handle, &workspace, |ws, _, cx| {
        ws.files.card.view = card::View::Changes;
        cx.notify();
    });
    // The areas of the window but the list of the tabs, which has nothing to do with the panel.
    let areas = |cx: &mut TestAppContext| {
        let shown = cx.update_window(handle, |_, window, cx| workspace.read(cx).areas_shown(window, cx)).expect("the window is open");
        shown.into_iter().filter(|area| *area != Area::Rail).collect::<Vec<_>>()
    };
    assert_eq!(areas(cx), vec![Area::Panes, Area::Files], "beside the panes both are areas");
    assert!(pane_has_the_keyboard(cx, handle, &workspace), "the keyboard is in the pane at first");
    the_row(cx, handle, &workspace);
    assert_eq!(areas(cx), vec![Area::Files], "the panes are under the panel: F6 does not go there ({})", how_it_stands(cx, &workspace));
    assert!(!pane_has_the_keyboard(cx, handle, &workspace), "the keyboard went with the panel");
    // What gives the keyboard to the pane (a palette that goes away, a tab that is opened) leaves it with the panel.
    run(cx, handle, &workspace, |ws, window, cx| ws.close_palette(window, cx));
    assert!(!pane_has_the_keyboard(cx, handle, &workspace), "the palette went away and the pane under the panel has not got the keyboard");
    the_row(cx, handle, &workspace);
    assert!(pane_has_the_keyboard(cx, handle, &workspace), "the panel is put back, and the pane has the keyboard again");
}
