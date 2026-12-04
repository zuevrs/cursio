//! The list of agents fits the window (`build80_thread_first_seams`, u2). The window's catalogue is thirty agents and more, and the list has only the ones that are here
//! (`build162_agent_list_plain`; before it the rest stood behind a fold, with the line that installs each): it is as tall as the window lets it be and scrolls inside
//! that, and a row ends in its card instead of standing out of it. No agent runs: the Thread is a stand-in whose session is closed, and what is asked of the machine is
//! where the programs of the catalogue are (nothing is started).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 82;

#[gpui_kit::test]
fn the_list_of_agents_has_only_the_agents_that_are_here_and_is_no_taller_than_the_window_and_no_row_stands_out_of_its_card(cx: &mut TestAppContext) {
    // MENDED to the new fact (`build162_agent_list_plain`). It pinned that the list with its fold open held the whole catalogue (twenty rows and more, the fold's row at
    // its end, the rows of the lacks line 40 points tall) and fitted the window; the list has no fold and no such rows now, so the catalogue is as long as it was and the
    // list is the few that are here, whatever this computer has installed.
    let home = TestHome::new("agent-list-fit");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    // The catalogue of the window as it is when a person has not turned anything off, with a name of its own whose second line is long.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.builtin_agents = Some(true);
            ws.config.own_acp = vec![crate::config::AcpAgentConfig {
                name: "Alpha".to_string(),
                command: crate::testkit::PROGRAM_HERE.to_string(),
                ..Default::default()
            }];
        })
    });
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let list = cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx)).expect("the Thread has the list");
    let known = cx.update(|cx| crate::catalogue::merged(&ws.read(cx).config).entries.iter().filter(|entry| entry.kind == crate::catalogue::Kind::Acp).count());
    assert!(known >= 20, "the catalogue is long enough to be taller than the window ({known} agents)");
    assert!(list.rows.len() < known / 2, "and the list is not the catalogue: {} rows of {known}", list.rows.len());
    assert!(
        list.rows.iter().all(|row| row.in_use || row.name == "Alpha" || crate::vendors::by_name(&row.name).is_some()),
        "every row is the one in use, the person's own or an agent that a card knows: {:?}",
        list.rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>()
    );
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_door(THREAD, at, window, cx))).unwrap();
    cx.run_until_parked();
    let rows = spots(cx, handle, "agent-list-");
    let probe_of = |row: &crate::chat_ui::agent_list::AgentRow| format!("agent-list-{}", crate::probe::slug(&row.name, || "agent".to_string()));
    assert!(list.rows.iter().all(|row| rows.contains_key(&probe_of(row))), "every agent that is here is a row: {:?}", rows.keys().collect::<Vec<_>>());
    let seen = spots(cx, handle, "pane-menu");
    let window_height = cx.update_window(handle, |_, window, _| f32::from(window.viewport_size().height)).unwrap();
    let card = seen.get("pane-menu").copied().expect("the list is drawn in the layer of the pane's menu");
    assert!(card[1] + card[3] <= window_height, "the list ends inside the window: its box is {card:?} in a window {window_height} tall");
    assert!(card[3] <= 460.0, "the list is as tall as the other lists of the window are at most: {card:?}");
    for (name, row) in &rows {
        assert!(row[0] + row[2] <= card[0] + card[2] + 0.5, "{name} ends at {} and its card at {}: the row stands out of the card", row[0] + row[2], card[0] + card[2]);
    }
}

// The last line of the list, its foot and its width at three sizes of the window: a file of their own (`build126_menus_and_cards_plain`), nested here because
// the list of the modules is `workspace.rs`'s, which a pack that is not its owner does not edit.
#[path = "agent_fold_tests.rs"]
mod agent_fold_tests;

// What the rows say an agent lacks (`fix186` t6): a file of its own, nested here for the same reason.
#[path = "agent_lacks_tests.rs"]
mod agent_lacks_tests;

// The list opened from the name in the head of a Thread and from the row over the field of an empty one, in a pane of 200 to 400 points (`build162_agent_list_plain`
// item 5): a file of its own, nested here for the same reason.
#[path = "agent_ways_in_tests.rs"]
mod agent_ways_in_tests;
