//! What a pane is given for its size being dragged (`terminal.resize_anchors_bottom`, `resize_slides_rows`, `resize_rewrap`): a pane has the look that the file names when it is
//! made, takes another when the setting moves while the window is open (`apply_config` gives every pane the new look with no restart), and has the first again when the setting goes
//! back. A window of GPUI's test platform with a stand-in pane.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TerminalConfig;
use crate::resize_look::{ResizeLook, ResizeRewrap};
use gpui_kit::TestAppContext;

// A number that no other test gives a pane.
const PANE: PaneId = 9682;

fn look_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> ResizeLook {
    cx.update(|cx| workspace.read(cx).panes[&PANE].view.read(cx).resize_look)
}

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, terminal: TerminalConfig) {
    let config = Config { terminal, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn a_pane_takes_the_look_the_settings_name_when_they_move_and_has_the_first_again_when_they_go_back(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws
    });
    let fresh = ResizeLook { anchors: true, slides: false, rewrap: ResizeRewrap::CrossFade };
    assert_eq!(look_of(cx, &workspace), fresh, "a pane has the look that a file with nothing about it gives");
    for look in [
        ResizeLook { anchors: false, slides: false, rewrap: ResizeRewrap::CrossFade },
        ResizeLook { anchors: true, slides: true, rewrap: ResizeRewrap::CrossFade },
        ResizeLook { anchors: true, slides: false, rewrap: ResizeRewrap::Off },
        ResizeLook::OFF,
    ] {
        let terminal = TerminalConfig { resize_anchors_bottom: look.anchors, resize_slides_rows: look.slides, resize_rewrap: look.rewrap, ..TerminalConfig::default() };
        follow(cx, &workspace, terminal);
        assert_eq!(look_of(cx, &workspace), look, "the settings said {look:?}");
    }
    follow(cx, &workspace, TerminalConfig::default());
    assert_eq!(look_of(cx, &workspace), fresh, "and they are back as they were");
}
