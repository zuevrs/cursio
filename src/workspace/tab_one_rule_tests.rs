//! One rule for the colour of a tab, in the strip, the vertical list and the overview alike (`build201_tabs_calm` t1, his A666 of 2026-11-09 after the pictures of his r215
//! window): the colour comes from `Workspace::tab_in_colour` and from nowhere else, the first line of a row is the tab's own title whichever way the eye is, and the group
//! `Earlier` has no eye in it. The pile's own count is `stack_count_tests`; what the grey of his pictures was is in the report (the look of his window, `agent_icons = "plain"`).

use super::stack_count_tests::open_pair;
use crate::config::AgentIcons;
use gpui_kit::TestAppContext;

/// The code of a source file with its comment lines taken out: what a lint on the use of a name reads.
fn code_of(source: &str) -> String {
    source.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_strip_the_list_and_the_overview_ask_one_rule_for_the_colour_of_a_tab_and_none_asks_the_config_itself() {
    // Mended to the new fact (m2 of A681): the strip's marks are the stack of `tab_stack.rs` in every look and `bar.rs` draws no tile of its own any more, so only the stack's file must ask
    // `tab_in_colour`; `bar.rs` is still held to the part of the rule that says what it must not do.
    // Mended again to the new fact (b1457): the Board's card draws the same stack and asks the colour of each card by its own pane, which is `stack_colours` of `tab_stack.rs` (the one
    // place that asks `tab_in_colour` for a stack), so `overview.rs` must ask that and no longer calls `tab_in_colour` itself; the rule that it never reads the config is as it was.
    let places = [
        ("the strip", code_of(crate::testkit::tree::read("src/workspace/bar.rs")), None),
        ("the strip's stack", code_of(crate::testkit::tree::read("src/workspace/tab_stack.rs")), Some("tab_in_colour(")),
        ("the list", code_of(crate::testkit::tree::read("src/workspace/sidebar.rs")), Some("tab_in_colour(")),
        ("the list's fan", code_of(crate::testkit::tree::read("src/workspace/tab_fan.rs")), None),
        ("the overview", code_of(crate::testkit::tree::read("src/workspace/overview.rs")), Some("self.stack_colours(")),
    ];
    for (place, code, asks) in &places {
        assert!(!code.contains("colour_shows("), "{place} asks `mark::colour_shows` itself: it asks `tab_in_colour`, the one place that does");
        assert!(!code.contains("tab_icon_colour"), "{place} reads the config's `tab_icon_colour` itself: it asks `tab_in_colour`");
        if let Some(call) = asks {
            assert!(code.contains(call), "{place} draws the tiles of tabs and takes whether their colour shows from `{call}`, which asks `tab_in_colour`");
        }
    }
}

/// b1457: a stack of cards asks the rule of each card by its own pane (`stack_colours`), never by its place: the card in front is the pane that names the tab, which is not the pane
/// with the keyboard where a page beside a Thread has it. The strip's stack and the Board's card draw a stack; the list draws a card for each pane and asks by that pane (`badge.pane == tab.focused`), and the fan that draws them takes the answer from the row.
#[test]
fn the_strip_and_the_boards_card_ask_the_colour_of_each_card_by_its_own_pane_and_not_by_its_place_in_the_stack() {
    for (place, code) in [("the strip's stack", code_of(crate::testkit::tree::read("src/workspace/tab_stack.rs"))), ("the overview", code_of(crate::testkit::tree::read("src/workspace/overview.rs")))] {
        assert!(code.contains("self.stack_colours("), "{place} draws a stack and asks `stack_colours` whether each card shows its colour");
        assert!(!code.contains("tab_in_colour(ix, true)"), "{place} says that the card in front is the pane with the keyboard: it asks `stack_colours`, which asks by the card's own pane");
        assert!(!code.contains("tab_in_colour(ix, false)"), "{place} says that a card behind has no keyboard: it asks `stack_colours`, which asks by the card's own pane");
    }
}

// Mended to the new fact (his A1089a, rule 8): the group `Earlier` and its file are gone, and the same is true of the past rows that stand where it stood.
#[test]
fn the_past_rows_are_drawn_from_the_sessions_alone_and_no_eye_is_asked_in_them() {
    let code = code_of(crate::testkit::tree::read("src/workspace/card/past_rows.rs"));
    assert!(!code.contains("activity"), "`past_rows.rs` reads the eye's mode: the past rows are the same in both modes of the list");
}

#[gpui_kit::test]
fn the_row_says_the_title_and_the_colour_the_strip_says_in_both_modes_of_the_eye(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open_pair(cx, AgentIcons::Plain);
    // The first line and whether the tile has its colour, as the list has them; and what the strip names the tab and says of its colour.
    let said = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let ws = workspace.read(cx);
            let row = ws.sidebar_rows(cx).remove(0);
            (row.title, row.colour, ws.tab_label(0, cx).0, ws.tab_in_colour(0, true))
        })
    };
    let every_tab = said(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.sidebar.activity = true));
    let what_agents_do = said(cx);
    assert_eq!(every_tab, what_agents_do, "the eye adds a second line and the age to a row and changes nothing of what the row says first");
    assert_eq!(every_tab.0, every_tab.2, "the first line is the tab's own title, the label the strip draws");
    assert!(every_tab.1 && every_tab.3, "with the config as it comes (`always`) the tile has its colour in the list and in the strip");
}
