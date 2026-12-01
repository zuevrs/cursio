//! The faces of a pane at `font.bold_italic`: a pane is given both faces when the file says nothing, takes the faces that the word names when the setting moves while the window is open
//! (`apply_config` dresses every pane again with no restart), and has both again when the setting goes back. A window of GPUI's test platform with a stand-in pane.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::FontConfig;
use crate::font_cells::BoldItalic;
use gpui_kit::TestAppContext;

// A number that no other test gives a pane.
const PANE: PaneId = 9681;

fn faces_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (bool, bool) {
    cx.update(|cx| {
        let look = &workspace.read(cx).panes[&PANE].view.read(cx).look;
        (look.draws_bold, look.draws_italic)
    })
}

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, bold_italic: BoldItalic) {
    let config = Config { font: FontConfig { bold_italic, ..FontConfig::default() }, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn a_pane_takes_the_faces_the_setting_names_when_it_moves_and_has_both_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws
    });
    assert_eq!(faces_of(cx, &workspace), (true, true), "a pane has both faces to begin with");
    for how in [BoldItalic::Bold, BoldItalic::Italic, BoldItalic::Neither, BoldItalic::Drawn] {
        follow(cx, &workspace, how);
        assert_eq!(faces_of(cx, &workspace), (how.bold(), how.italic()), "{}", how.word());
    }
    follow(cx, &workspace, BoldItalic::Both);
    assert_eq!(faces_of(cx, &workspace), (true, true), "both are back as they were");
}
