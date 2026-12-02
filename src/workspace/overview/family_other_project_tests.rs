//! A helper that was started in another project's folder (`cursio spawn --cwd OTHER` from the Manager's pane, b4713) is in the family of the Manager that started it: the
//! family is decided by the pane that began a pane (`Session::parent_pane`), never by the folder that either of them works in. The roster over the Manager's field, the count on
//! its card and the Board's families are read here for a helper in the Manager's own folder and for one in a second project, and say the same; the Sessions panel's rule (a
//! head of the folder lists all its panes, whichever folder they work in) is `family::tests::the_panes_of_a_head_from_another_place_are_listed_only_when_they_are_of_this_one`,
//! and where the start reads the folder and the pane that began it is `control::folder_given_tests`. Real windows of GPUI's test platform, plain panes that say how they stand.

use super::super::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::{AgentState, PaneInfo};
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// What the window says of the family of the Manager `manager`, with every pane number counted from the Manager's: the panes it started, the roster over its field, the count that
/// its card says, where the Board lays each of the two tabs under which and how each says it stands in its family.
#[derive(Debug, PartialEq)]
struct Family {
    started: Vec<u32>,
    roster: Vec<u32>,
    count: String,
    under: Vec<Option<usize>>,
    kin: Vec<String>,
}

/// A window with the Manager's tab in front (its program works in `manager_at`) and a tab behind it for the one helper that it started (in `helper_at`), and what it says of the family.
fn family_of(cx: &mut TestAppContext, manager: PaneId, manager_at: &str, helper_at: &str) -> Family {
    let (manager_at, helper_at) = (manager_at.to_string(), helper_at.to_string());
    let (_guard, _handle, workspace) = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let lead = PaneInfo {
            cwd: Some(manager_at),
            ..pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)))
        };
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        let helper = manager + 1;
        let kid = PaneInfo { cwd: Some(helper_at), ..pane_info(helper, "claude", Some(status_of(AgentState::Working, "Working", "Run the tests", helper as u64))) };
        attach_seen_tab(&mut ws, &kid, Some("helper"), window, cx);
        ws.session.set_parent_pane(helper, manager);
        ws.active = 0;
        ws
    });
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        Family {
            started: ws.started_by(manager).into_iter().map(|pane| pane - manager).collect(),
            roster: ws.chat_family(manager, cx).kids.iter().map(|kin| kin.pane - manager).collect(),
            count: ws.family_count(&[manager], &agents).words(),
            under: laid.under.clone(),
            kin: (0..ws.tabs.len()).map(|ix| ws.kin_words(ix, &laid, &agents)).collect(),
        }
    })
}

#[gpui_kit::test]
fn a_helper_that_works_in_another_projects_folder_is_in_the_family_of_its_manager_as_one_in_its_folder_is(cx: &mut TestAppContext) {
    let beside = family_of(cx, 1600, "/tmp/project", "/tmp/project");
    let apart = family_of(cx, 1610, "/tmp/project", "/tmp/second-project");
    assert_eq!(apart, beside, "the folder of the helper changes nothing of the family");
    assert_eq!(apart.started, [1], "the Manager started it");
    assert_eq!(apart.roster, [1], "the roster over its field lists it");
    assert_eq!(apart.count, "1 working", "the count on its card has it");
    assert_eq!(apart.under, [None, Some(0)], "the Board lays its card under the Manager's");
    assert_eq!(apart.kin, ["head, 1 working", "kid of card 0"]);
}
