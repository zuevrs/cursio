//! What the random walk over the window's model (`model_walk_tests`) found, each fault cut down by hand to the steps that make it. A test
//! here is red on the code that had the fault and green on the code that mends it, and it names the seed and the step where the walk first
//! met the fault. The window is a stand-in (`quiet_workspace`, `tab_of`): nothing is spawned, and the checks are the walk's own (`sound`).

use super::door_tests::{quiet_workspace, tab_of};
use super::model_walk_tests::{FOREIGN_SERVER, Step, replay, replay_and_close, restored_workspace, saved_float, saved_tab, sound};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The faults of the walk's checks, said as one text, for an `assert!` that shows them.
fn said(faults: &[String]) -> String {
    faults.join("\n")
}

/// A window with one tab of the stand-in panes `ids` in a row, the keyboard in the first, drawn once.
fn a_tab_of(cx: &mut TestAppContext, ids: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "walk", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    opened
}

/// Runs `f` on the window, then draws a frame (a carried pane is dropped on what the last frame drew).
fn does(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| f(ws, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_walk_that_is_given_runs_and_finds_a_sound_window_sound(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let faults = replay(cx, 9000, &[Step::Command(Command::NewTab), Step::Command(Command::SplitRight), Step::Command(Command::ClosePane)]);
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// A tab [1, 2, 3] in which pane 3 floats, a tile that the float does NOT float over is zoomed, and the float has the keyboard (the zoomed tab
/// draws that tile and the floats, and a person gets to the float with the key that steps through the panes). Returns the tab after that, sound.
fn a_zoomed_tab_with_a_float_that_has_the_keyboard(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    use crate::palette::Command;
    let (guard, handle, view) = a_tab_of(cx, &[1, 2, 3]);
    does(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 3;
        ws.run_command(Command::PopOutPane, window, cx);
    });
    does(cx, handle, &view, |ws, window, cx| {
        let tab = &ws.tabs[0];
        let float = *ws.float.get(tab.id, 3).expect("pane 3 pops out");
        let owner = ws.float.owner(tab, &float);
        let other = tab.root.leaves().into_iter().find(|pane| *pane != owner).expect("two tiles are left");
        ws.toggle_zoom(other, window, cx);
        ws.focus_pane(3, window, cx);
    });
    let before = view.read_with(cx, |ws, _| sound(ws));
    assert!(before.is_empty(), "the tab was sound before the step that is looked at: {}", said(&before));
    (guard, handle, view)
}

/// Seed 4, step 1419, and seed 6, step 1420: a zoomed tab with a float over another pane than the zoomed one, the float has the keyboard,
/// and it is closed. The keyboard went back to the pane that the float floated over, which the zoom does not draw: what was typed went to a
/// pane nobody could see. It goes to the zoomed pane now.
#[gpui_kit::test]
fn closing_the_float_that_has_the_keyboard_in_a_zoomed_tab_puts_the_keyboard_in_the_zoomed_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = a_zoomed_tab_with_a_float_that_has_the_keyboard(cx);
    does(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(3, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// The same for the float that is sent to the pile (`float_left` is the one place that both ways out of the float use).
#[gpui_kit::test]
fn parking_the_float_that_has_the_keyboard_in_a_zoomed_tab_puts_the_keyboard_in_the_zoomed_pane(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, handle, view) = a_zoomed_tab_with_a_float_that_has_the_keyboard(cx);
    does(cx, handle, &view, |ws, window, cx| ws.run_command(Command::ParkPane, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// Seed 2 from its step 33, and seeds 3, 11 and 17 at their ends: the Files panel drew its tree and the window was closed, and the window
/// (with every pane in it) stayed alive for good. The tree keeps the closure that draws its rows, and the closure of a click and the one of
/// the menu held the window itself, so the window, the tree and the closures were a ring that nothing broke. They hold it weakly now.
#[gpui_kit::test]
fn a_window_whose_files_were_drawn_is_let_go_of_when_it_closes(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let steps = [Step::Command(Command::SplitRight), Step::Cd { pane: 0, folder: 0 }, Step::Command(Command::Files), Step::Wait(1_000)];
    let left = replay_and_close(cx, 9100, &steps);
    assert!(left.is_empty(), "{left}");
}

/// The hostile layouts of the walk (`a_layout_that_a_hand_or_a_bug_wrote_restores_into_a_sound_window`): a saved tab that names six floats, as a
/// file written by hand does, or by a version that let a tab keep more, came back with six floats over the tab, and a tab keeps three
/// (`MAX_FLOATS`: the pop-out refuses the fourth). The first three stay over the tab now and the panes of the others are put in the pile.
#[gpui_kit::test]
fn a_saved_tab_that_names_more_floats_than_a_tab_keeps_gets_the_most_it_keeps_and_the_rest_go_to_the_pile(cx: &mut TestAppContext) {
    use crate::config::{AxisState, NodeState, TabState};
    let leaf = |pane: u32| NodeState::Leaf { pane, cwd: None };
    let root = NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: Box::new(leaf(1)), second: Box::new(leaf(2)) };
    let floats = (10..16).map(|pane| saved_float(pane, "top-left")).collect();
    let state = crate::config::State { server_id: FOREIGN_SERVER, tabs: vec![TabState { floats, ..saved_tab(root, 1) }], ..Default::default() };
    let (_guard, handle, _view) = window(cx, |window, cx| quiet_workspace(window, cx));
    let (floating, parked, faults) = cx
        .update_window(handle, |_, window, cx| {
            let restored = cx.new(|cx| restored_workspace(&state, window, cx));
            let ws = restored.read(cx);
            (ws.float.of(ws.tabs[0].id).len(), ws.parked_panes.len(), sound(ws))
        })
        .expect("the window is open");
    assert_eq!((floating, parked), (float::MAX_FLOATS, 3), "the floats over the tab and the panes in the pile");
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// Seed 4, step 3058 of the walk of 5,000 steps: the panel at the left, at its least, went away over a rounding while the panel at the right,
/// just made as narrow as the room needed, was drawn. The widths are not whole points, as a window at a scale of 110% and a panel that was
/// dragged have them. The right panel is the one to give way, and when it has done so the left one stays.
#[test]
fn the_panel_at_the_left_at_its_least_stays_when_the_right_one_is_made_narrower() {
    let avail = 816.2902_f32;
    let (left, right) = files_panel::fit_docks(avail, Some(files_panel::Side::Left.least()), Some(328.08218));
    assert_eq!(left, files_panel::Side::Left.least(), "the left panel went, and the right one is drawn {right} wide");
    let panes = avail - 2.0 * INSET - (left + GAP) - (right + GAP);
    assert!((panes - PANES_LEAST).abs() < 0.01, "the panes keep {panes}");
}

/// The same for any window: whatever fractions the widths have, the panel at the left is away only when the one at the right is.
#[test]
fn the_panel_at_the_left_is_away_only_when_the_right_one_is_at_any_width() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1_u64 << 24) as f32
    };
    for _ in 0..200_000 {
        let avail = 560.0 + next() * 2_440.0;
        let left = if next() < 0.5 { files_panel::Side::Left.least() } else { 180.0 + next() * 400.0 };
        let right = files_panel::Side::Right.least() + next() * 600.0;
        let (l, r) = files_panel::fit_docks(avail, Some(left), Some(right));
        assert!(l > 0.0 || r == 0.0, "at {avail} wide, with {left} and {right} wanted, the left is away and the right is drawn {r} wide");
    }
}
