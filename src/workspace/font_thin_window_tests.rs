//! The text of a pane at `font.thin`: a pane is drawn at the weight the file says, takes a lighter one when the setting moves while the window is open (`apply_config` dresses every pane again with no
//! restart), a stronger word is a lighter weight than a light one, and it is the weight it was when the setting goes back to `off`. A window of GPUI's test platform with a stand-in pane.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::{FontConfig, Thin};
use gpui_kit::TestAppContext;

// A number that no other test gives a pane.
const PANE: PaneId = 9631;

fn weight_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> u16 {
    cx.update(|cx| workspace.read(cx).panes[&PANE].view.read(cx).look.weight.number())
}

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, thin: Thin) {
    let config = Config { font: FontConfig { thin, ..FontConfig::default() }, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn a_pane_is_drawn_lighter_when_the_setting_moves_and_at_its_own_weight_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws
    });
    let own = weight_of(cx, &workspace);
    follow(cx, &workspace, Thin::Light);
    let light = weight_of(cx, &workspace);
    assert!(light < own, "a pane is drawn lighter at `light` ({light}) than at `off` ({own})");
    follow(cx, &workspace, Thin::Strong);
    let strong = weight_of(cx, &workspace);
    assert!(strong < light, "and lighter still at `strong` ({strong}) than at `light` ({light})");
    follow(cx, &workspace, Thin::Off);
    assert_eq!(weight_of(cx, &workspace), own, "the weight is back exactly as it was");
}
