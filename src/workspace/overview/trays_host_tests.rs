//! The Computer that a tab runs on, said quietly (`t4` of `build97_p3_threads_browser_computers`): the foot of a card of the Board and the line of a row of the List say its
//! name after the project, in the ink of the project, and the card of the grid says it after the folder in the title; a tab of this Mac says nothing. The windows
//! are of GPUI's test platform, with plain panes that say how they stand (no program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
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

/// The names of the host words that the overview drew in `mode`.
fn hosts(cx: &mut TestAppContext, opened: &Opened, mode: ViewMode) -> Vec<String> {
    open(cx, opened, mode);
    popover_kit::drawn(cx, opened.1, "overview-host-")
}

#[gpui_kit::test]
fn a_tab_of_a_computer_says_its_name_in_its_card_and_in_its_row_and_a_tab_of_this_mac_says_none(cx: &mut TestAppContext) {
    let far = window_of(cx, Some("devbox"));
    for mode in [ViewMode::Board, ViewMode::List] {
        assert_eq!(hosts(cx, &far, mode), ["overview-host-0", "overview-host-1"], "{mode:?}: one word of the Computer for each tab");
    }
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
    for mode in [ViewMode::Board, ViewMode::List] {
        assert!(hosts(cx, &here, mode).is_empty(), "{mode:?}: a tab of this Mac has no word of a Computer");
    }
    here.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        assert_eq!(ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx).host, None);
    });
}

#[gpui_kit::test]
fn a_name_of_a_computer_that_is_nothing_but_blanks_is_no_name(cx: &mut TestAppContext) {
    let blank = window_of(cx, Some("   "));
    assert!(hosts(cx, &blank, ViewMode::Board).is_empty());
    blank.2.update(cx, |ws, _| assert_eq!(ws.card_host(), None));
    drop(blank);
    let padded = window_of(cx, Some("  devbox "));
    padded.2.update(cx, |ws, _| assert_eq!(ws.card_host().as_deref(), Some("devbox"), "what is said is the name, trimmed"));
}

#[test]
fn the_card_of_the_grid_has_the_name_after_the_folder_and_alone_where_there_is_no_folder() {
    let label = |name: &str, folder: Option<&str>| (name.to_string(), folder.map(str::to_string));
    assert_eq!(host_label(label("api", Some("cursio")), Some("devbox".into())), label("api", Some("cursio \u{b7} devbox")));
    assert_eq!(host_label(label("api", None), Some("devbox".into())), label("api", Some("devbox")));
    assert_eq!(host_label(label("api", Some("cursio")), None), label("api", Some("cursio")), "this Mac adds nothing");
    assert_eq!(host_label(label("api", None), None), label("api", None));
}
