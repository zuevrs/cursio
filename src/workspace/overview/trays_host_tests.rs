//! The Computer that a tab runs on, said quietly (`t4` of `build97_p3_threads_browser_computers`): the foot of a card of the Board says its
//! name after the project, in the ink of the project; a tab of this Mac says nothing. The windows are of GPUI's test platform, with plain panes that
//! say how they stand (no program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A window of two tabs that each have an agent at work, of the Computer `machine`, or of this Mac when there is none.
fn window_of(cx: &mut TestAppContext, machine: Option<&str>) -> Opened {
    let machine = machine.map(str::to_string);
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = machine;
        for n in 0..2u32 {
            let info = pane_info(n + 1, "claude", Some(status_of(AgentState::Working, "Working", &format!("task {n}"), 1)));
            attach_tab(&mut ws, &info, Some(&format!("Tab {n}")), window, cx);
        }
        ws.active = 0;
        ws
    })
}

/// The names of the host words that the Board drew.
fn hosts(cx: &mut TestAppContext, opened: &Opened) -> Vec<String> {
    open(cx, opened);
    popover_kit::drawn(cx, opened.1, "overview-host-")
}

#[gpui_kit::test]
fn a_tab_of_a_computer_says_its_name_in_its_card_and_a_tab_of_this_mac_says_none(cx: &mut TestAppContext) {
    let far = window_of(cx, Some("devbox"));
    assert_eq!(hosts(cx, &far), ["overview-host-0", "overview-host-1"], "one word of the Computer for each tab");
    far.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        for ix in 0..2 {
            assert_eq!(ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx).host.as_deref(), Some("devbox"), "the face of tab {ix}");
        }
    });
    drop(far);
    let here = window_of(cx, None);
    assert!(hosts(cx, &here).is_empty(), "a tab of this Mac has no word of a Computer");
    here.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        assert_eq!(ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx).host, None);
    });
}

/// Two Computers, each with the window that the shell holds for it (the cards that a Board lays are its own window's, and the tabs of the other Computers reach only the sidebar's list): each Board has its own
/// Computer to say and none to choose between, so the list of the view does not offer the kind in either, and the choice of the other Computer that a kept view carries is let go of and does not empty the Board.
/// What is not tested here is a Board that lays the cards of both: there is none, and the choice between two Computers is `view_filter_tests`'.
#[gpui_kit::test]
fn the_board_of_each_of_two_computers_has_the_cards_of_that_computer_only_and_no_choice_between_them(cx: &mut TestAppContext) {
    use super::super::view_filter::{Facet, View};
    use super::super::view_menu::{Row, rows};
    for (machine, expected) in [(Some("devbox"), vec![("devbox", 2)]), (Some("laptop"), vec![("laptop", 2)]), (None, Vec::new())] {
        let opened = window_of(cx, machine);
        open(cx, &opened);
        opened.2.update(cx, |ws, cx| {
            // What the Board has seen of its cards is written when it is laid out, which a drawing does and an opening alone does not.
            let agents = ws.agents(cx);
            let laid = ws.board_layout(&agents, cx);
            assert_eq!(laid.cards(), 2, "{machine:?}: the two cards of this window");
            let overview = ws.overview.as_ref().expect("the overview is open");
            let seen = overview.seen.borrow();
            let named: Vec<(&str, usize)> = seen.known.computers.iter().map(|value| (value.name.as_str(), value.cards)).collect();
            assert_eq!(named, expected, "{machine:?}: the Computers that the cards of this Board name");
            let listed = rows(&seen.known, &View::default(), &[]);
            assert!(!listed.iter().any(|row| matches!(row, Row::Pick { facet: Facet::Computer, .. })), "{machine:?}: one Computer is nothing to choose between");
            let other = View { computers: vec!["elsewhere".into()], ..View::default() };
            assert!(other.effective(&seen.known).is_empty(), "{machine:?}: a Computer that is not on the Board is let go of, so the Board is not emptied by it");
        });
    }
}

#[gpui_kit::test]
fn a_name_of_a_computer_that_is_nothing_but_blanks_is_no_name(cx: &mut TestAppContext) {
    let blank = window_of(cx, Some("   "));
    assert!(hosts(cx, &blank).is_empty());
    blank.2.update(cx, |ws, _| assert_eq!(ws.card_host(), None));
    drop(blank);
    let padded = window_of(cx, Some("  devbox "));
    padded.2.update(cx, |ws, _| assert_eq!(ws.card_host().as_deref(), Some("devbox"), "what is said is the name, trimmed"));
}
