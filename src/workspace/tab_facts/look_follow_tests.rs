//! The card of a tab is made when the pointer comes to rest on the tab and stays while the pointer rests there. A look that the person chooses in that
//! time (the palette, a key) is the window's from then on, so the card is drawn in it as well: a picture of the Light look with a card in it
//! (`golden_tabs_vertical_hover-light`) showed the card of the Dark look, because the card kept the look that the window had when it was made (b508).

use super::*;
use crate::theme::Appearance;
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::{AppContext as _, TestAppContext};

#[gpui_kit::test]
fn a_card_that_stays_while_the_window_changes_its_look_is_drawn_in_the_look_the_window_has_now(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let made_in = workspace.read_with(cx, |workspace, _| workspace.theme);
    assert_eq!(made_in.appearance, Appearance::Dark, "the window of the test begins in the Dark look");
    let weak = workspace.downgrade();
    let card = cx
        .update_window(handle, |_, _, cx| {
            cx.new(|_| FactsCard {
                label: "claude".into(),
                hint: None,
                rows: Vec::new(),
                panes: Vec::new(),
                local: true,
                tab: 0,
                theme: made_in,
                workspace: weak,
                asks: false,
                gone: false,
                _tick: None,
                programs: Vec::new(),
                more: 0,
                procs: Vec::new(),
                answer: None,
                entries: Vec::new(),
                head_mark: None,
                head_status: None,
                author: None,
                details: false,
            })
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |workspace, cx| workspace.apply_theme(Appearance::Light, window, cx))).unwrap();
    assert_eq!(workspace.read_with(cx, |workspace, _| workspace.theme.appearance), Appearance::Light, "the window is in the Light look now");
    // What the window does at its next frame with a card that is still open.
    cx.update_window(handle, |_, window, cx| {
        card.update(cx, |card, cx| {
            let _ = card.render(window, cx);
        })
    })
    .unwrap();
    assert_eq!(card.read_with(cx, |card, _| card.theme.appearance), Appearance::Light, "the card that was made in the Dark look is drawn in the Light one");
}
