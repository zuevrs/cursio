//! The style of the head of a pane (`pane_style`, `build104` t7) in a window: the comfortable head is 36 high with 14 before the tile and 8 after the
//! last button, as it always was; the compact one is 32 with 10 and 6; the buttons and the name keep their size; every pane of the window and a window
//! that opens later draw the one style; what hangs under the head (the door of a hand-off) hangs under the head that is drawn; the palette's command
//! goes to the other style and says so; and the head's arithmetic of widths has the room that the style gives it. The window is GPUI's test platform;
//! the pane is a stand-in, as in the other window tests of the workspace.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::pane_view::{ChipFit, HeaderChips, header_fit};
use super::*;
use crate::config::PaneStyle;
use crate::design::{PANE_HEAD_COMFORTABLE, PANE_HEAD_COMPACT};
use crate::palette::{Command, Show};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

/// Puts the style back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        crate::design::set_pane_style(PaneStyle::Comfortable);
    }
}

fn quiet_window(cx: &mut TestAppContext, width: f32, panes: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let panes = panes.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &panes, "quiet", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// The file's word is taken up by the window, as the shell does when it has written the key, and the window is drawn again.
fn style(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, to: PaneStyle) {
    workspace.update(cx, |ws, cx| ws.apply_config(&Config { pane_style: to, ..Config::default() }, cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the head of a pane is as it is drawn: how tall it is, what stands before its tile and what stands after its last button.
fn head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) -> (f32, f32, f32) {
    let boxes = spots(cx, handle, "pane-");
    let of = |name: String| boxes.get(&name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    let (head, tile, close) = (of(format!("pane-head-{id}")), of(format!("pane-head-tile-{id}")), of(format!("pane-close-{id}")));
    (head[3], tile[0] - head[0], head[0] + head[2] - (close[0] + close[2]))
}

#[gpui_kit::test]
fn the_comfortable_head_is_as_it_always_was_and_the_compact_head_is_one_step_lower_with_narrower_padding(cx: &mut TestAppContext) {
    let _restore = Restore;
    let (_guard, handle, workspace) = quiet_window(cx, 900.0, &[1]);
    let (roomy, tight) = (PANE_HEAD_COMFORTABLE, PANE_HEAD_COMPACT);
    assert_eq!(head_of(cx, handle, 1), (36.0, 14.0, 8.0), "the head at rest is the head of every release before this setting");
    let sizes = |boxes: &std::collections::BTreeMap<String, [f32; 4]>| ["pane-drag-1", "pane-close-1", "pane-head-tile-1"].map(|name| (boxes[name][2], boxes[name][3]));
    let before = sizes(&spots(cx, handle, "pane-"));
    style(cx, handle, &workspace, PaneStyle::Compact);
    assert_eq!(head_of(cx, handle, 1), (tight.height, tight.left, tight.right));
    // What stands in the head keeps its size: the name's hit area, the close button and the tile.
    let boxes = spots(cx, handle, "pane-");
    assert_eq!(sizes(&boxes), before, "the pieces are the size they were; only the room round them changed");
    assert_eq!(boxes["pane-close-1"][3], 24.0);
    // They stand in the middle of the lower head.
    let head = boxes["pane-head-1"];
    for name in ["pane-close-1", "pane-head-tile-1", "pane-drag-1"] {
        let spot = boxes[name];
        assert!(((spot[1] + spot[3] / 2.0) - (head[1] + head[3] / 2.0)).abs() <= 0.5, "{name} stands in the middle of the head: {spot:?} in {head:?}");
    }
    style(cx, handle, &workspace, PaneStyle::Comfortable);
    assert_eq!(head_of(cx, handle, 1), (roomy.height, roomy.left, roomy.right), "and back to what it was");
}

#[gpui_kit::test]
fn every_pane_of_a_window_of_two_and_of_four_draws_the_style_and_so_does_a_narrow_pane(cx: &mut TestAppContext) {
    let _restore = Restore;
    for (width, panes) in [(1000.0, vec![1, 2]), (1200.0, vec![1, 2, 3, 4]), (410.0, vec![1])] {
        let (_guard, handle, workspace) = quiet_window(cx, width, &panes);
        for to in [PaneStyle::Compact, PaneStyle::Comfortable] {
            style(cx, handle, &workspace, to);
            let want = if to == PaneStyle::Compact { PANE_HEAD_COMPACT } else { PANE_HEAD_COMFORTABLE };
            for id in &panes {
                assert_eq!(head_of(cx, handle, *id), (want.height, want.left, want.right), "pane {id} of {} at {width}: {to:?}", panes.len());
            }
        }
    }
}

#[gpui_kit::test]
fn a_window_that_opens_after_the_style_was_set_draws_it_too_because_the_style_is_the_programs_and_not_a_windows(cx: &mut TestAppContext) {
    let _restore = Restore;
    {
        let (_guard, handle, workspace) = quiet_window(cx, 900.0, &[1]);
        style(cx, handle, &workspace, PaneStyle::Compact);
        assert_eq!(head_of(cx, handle, 1).0, 32.0);
    }
    // The second window is told nothing: it draws the style that is in force for every window, as the rows of the lists follow the density.
    let (_guard, handle, _workspace) = quiet_window(cx, 900.0, &[11]);
    assert_eq!(head_of(cx, handle, 11), (32.0, 10.0, 6.0));
}

#[gpui_kit::test]
fn the_door_of_a_hand_off_hangs_under_the_head_that_is_drawn(cx: &mut TestAppContext) {
    let _restore = Restore;
    let (_guard, handle, workspace) = quiet_window(cx, 900.0, &[1]);
    let under = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |ws, _| {
            let rect = ws.layout.panes.iter().find(|(id, _)| *id == 1).map(|(_, rect)| *rect).expect("pane 1 has a place");
            let door = ws.head_door_at(1);
            (f32::from(door.x) - rect.x, f32::from(door.y) - rect.y)
        })
    };
    assert_eq!(under(cx, &workspace), (14.0, 38.0), "under the tile, a hair below the comfortable head");
    style(cx, handle, &workspace, PaneStyle::Compact);
    assert_eq!(under(cx, &workspace), (10.0, 34.0), "and under the compact one");
}

#[gpui_kit::test]
fn the_command_goes_to_the_other_style_and_its_row_says_the_style_it_goes_to(cx: &mut TestAppContext) {
    let _restore = Restore;
    let (_guard, handle, workspace) = quiet_window(cx, 900.0, &[1]);
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    let row = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |ws, _| {
            let entry = ws.command_entry(Command::TogglePaneStyle, &[]);
            (entry.title, entry.show)
        })
    };
    assert_eq!(row(cx, &workspace), ("Use compact pane heads".to_string(), Show::Nothing));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::TogglePaneStyle, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [Pick::PaneStyle(PaneStyle::Compact)], "the command asks the shell to write the key, it draws nothing itself");
    assert_eq!(head_of(cx, handle, 1).0, 36.0, "until the file says it");
    style(cx, handle, &workspace, PaneStyle::Compact);
    assert_eq!(row(cx, &workspace), ("Use comfortable pane heads".to_string(), Show::On));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::TogglePaneStyle, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().last(), Some(&Pick::PaneStyle(PaneStyle::Comfortable)));
}

#[gpui_kit::test]
fn describe_says_the_style_that_is_drawn_so_that_a_script_can_wait_for_it(cx: &mut TestAppContext) {
    let _restore = Restore;
    let (_guard, handle, workspace) = quiet_window(cx, 900.0, &[1]);
    let told = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| workspace.read_with(cx, |ws, cx| ws.describe(cx));
    assert!(told(cx, &workspace).contains("\npane style: comfortable\n"), "{}", told(cx, &workspace));
    style(cx, handle, &workspace, PaneStyle::Compact);
    assert!(told(cx, &workspace).contains("\npane style: compact\n"), "{}", told(cx, &workspace));
}

/// Where the sentence of the agent goes from a head of this width, as the width goes down by two points from a wide pane.
fn width_that_loses_the_sentence() -> f32 {
    let head = HeaderChips { heading_chars: 3, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, ..Default::default() };
    let mut width = 860.0;
    while header_fit(width, head).sentence != ChipFit::Hidden {
        width -= 2.0;
        assert!(width > 100.0, "the sentence goes at some width");
    }
    width
}

#[test]
fn the_arithmetic_of_widths_has_the_room_that_the_style_gives_the_head() {
    let _restore = Restore;
    let roomy = width_that_loses_the_sentence();
    crate::design::set_pane_style(PaneStyle::Compact);
    let tight = width_that_loses_the_sentence();
    // The padding is 6 less and each of the four gaps (the name, the line, the buttons and the switch) is 2 less: 14 points that the pieces have.
    assert!((roomy - tight - 14.0).abs() <= 2.0, "comfortable gives the sentence up at {roomy}, compact at {tight}");
    crate::design::set_pane_style(PaneStyle::Comfortable);
    assert_eq!(width_that_loses_the_sentence(), roomy, "back to the head as it was");
}
