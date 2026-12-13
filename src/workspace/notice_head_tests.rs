//! Where a notice that the person asked to stand at the top of the panes stands over the heads (`notice_card::top_of`, `Workspace::first_row_head_reach`): under the heads of the first row, and not in
//! their row over a pane's name and buttons. With the tabs along the top the cards begin under the strip, where the heads keep their row, and that row is the first one too.

use super::sidebar_hide_tests::{edit, open, settle};
use super::strip_bottom_tests::{frames, panes_span, spot};
use super::*;
use crate::design;
use crate::config::{TabsHide, TabsLayout};
use gpui_kit::TestAppContext;

/// What the line says: any words, the same each time.
const WORDS: &str = "Worktree removed";

#[gpui_kit::test]
fn a_notice_at_the_top_stands_under_the_heads_where_the_tabs_lie_along_the_top(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, TabsHide::Never);
    let said = Config::parse("[notifications]\nposition = \"top_center\"\n").expect("the file is well made");
    edit(cx, &workspace, |ws, cx| {
        let config = Config { notifications: said.notifications.clone(), ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    edit(cx, &workspace, |ws, cx| ws.tell(WORDS.to_string(), cx));
    frames(cx, handle);
    let (card_top, _) = panes_span(cx, &workspace);
    let line = spot(cx, handle, "window-notice");
    let heads_end = card_top + design::pane_head().height;
    assert!(line[1] >= heads_end, "the line {line:?} stands in the row of the heads, which end at {heads_end} (the cards begin at {card_top})");
}

#[gpui_kit::test]
fn a_notice_at_the_top_stands_under_the_heads_where_the_cards_begin_at_the_window_top(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, TabsHide::Never);
    let said = Config::parse("[notifications]\nposition = \"top_center\"\n").expect("the file is well made");
    edit(cx, &workspace, |ws, cx| {
        let config = Config { notifications: said.notifications.clone(), ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    edit(cx, &workspace, |ws, cx| ws.tell(WORDS.to_string(), cx));
    frames(cx, handle);
    let (card_top, _) = panes_span(cx, &workspace);
    let line = spot(cx, handle, "window-notice");
    let heads_end = card_top + design::pane_head().height;
    assert!(line[1] >= heads_end, "the line {line:?} stands in the row of the heads, which end at {heads_end} (the cards begin at {card_top})");
}
