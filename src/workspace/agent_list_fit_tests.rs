//! The list of agents fits the window (`build80_thread_first_seams`, u2). The window's catalogue is thirty agents and more, and the rows of the ones that
//! are not installed say the whole line that installs them: the list is as tall as the window lets it be and scrolls inside that, and a row ends in its
//! card (the second line is cut with an ellipsis) instead of standing out of it. No agent runs: the Thread is a stand-in whose session is closed, and
//! what is asked of the machine is where the programs of the catalogue are (nothing is started).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::popover_dismiss_tests::wheel_at;
use super::popover_kit::{click, spots};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 82;

#[gpui_kit::test]
fn the_list_of_agents_is_no_taller_than_the_window_and_no_row_stands_out_of_its_card(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-list-fit");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    // The catalogue of the window as it is when a person has not turned anything off, with a name of its own whose second line is long.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.builtin_agents = Some(true);
            ws.config.own_acp = vec![crate::config::AcpAgentConfig {
                name: "Alpha".to_string(),
                command: "sh".to_string(),
                ..Default::default()
            }];
        })
    });
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let list = cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx)).expect("the Thread has the list");
    let (here, not_here) = (list.rows.len(), list.more.len());
    // MENDED to the new fact (build126): the agents that are not installed are not rows, they stand behind the fold `More agents (N)`. The catalogue is as long
    // as it was (the fit of the list is about all of it, with the fold open), but the list at rest has only the ones that are here.
    assert!(here + not_here >= 20, "the catalogue is long enough to be taller than the window ({here} here and {not_here} not)");
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_door(THREAD, at, window, cx))).unwrap();
    cx.run_until_parked();
    let rest = spots(cx, handle, "agent-list-");
    let probe_of = |row: &crate::chat_ui::agent_list::AgentRow| format!("agent-list-{}", crate::probe::slug(&row.name, || "agent".to_string()));
    assert!(list.rows.iter().all(|row| rest.contains_key(&probe_of(row))), "at rest every agent that is here is a row: {:?}", rest.keys().collect::<Vec<_>>());
    assert!(!list.more.iter().any(|row| rest.contains_key(&probe_of(row))), "and none of the others is: {:?}", rest.keys().collect::<Vec<_>>());
    // MENDED to the new fact (fix186 t6, b766, met in r175): a row that has a line of what its agent lacks is 40 pt tall (`ROW_MORE`), so where many agents are installed (this Mac
    // has seven) the rows at rest are taller than the card's room, the list scrolls inside it and its last row, the fold, stands below the edge. A press on a box that is clipped lands
    // outside the card and puts the list away (`click` presses the middle of the last drawn box), so the list is brought to its end first, as a hand does with the wheel.
    let at_rest = spots(cx, handle, "pane-menu").get("pane-menu").copied().expect("the list is drawn in the layer of the pane's menu before its fold is pressed");
    for _ in 0..4 {
        wheel_at(cx, handle, at_rest[0] + at_rest[2] / 2.0, at_rest[1] + at_rest[3] / 2.0);
    }
    click(cx, handle, "chat-agent-more", "chat-agent-more");
    cx.run_until_parked();
    let seen = spots(cx, handle, "pane-menu");
    let window_height = cx.update_window(handle, |_, window, _| f32::from(window.viewport_size().height)).unwrap();
    let card = seen.get("pane-menu").copied().expect("the list is drawn in the layer of the pane's menu");
    assert!(card[1] + card[3] <= window_height, "the list ends inside the window: its box is {card:?} in a window {window_height} tall");
    assert!(card[3] <= 460.0, "the list is as tall as the other lists of the window are at most: {card:?}");
    let rows = spots(cx, handle, "agent-list-");
    assert!(rows.len() >= 20, "with the fold open the rows of the agents are drawn, all of them, also the ones that the scroll keeps out of sight: {:?}", rows.keys().collect::<Vec<_>>());
    for (name, row) in &rows {
        assert!(row[0] + row[2] <= card[0] + card[2] + 0.5, "{name} ends at {} and its card at {}: the row stands out of the card", row[0] + row[2], card[0] + card[2]);
    }
}

// The fold of the list, its foot and its width at three sizes of the window: a file of their own (`build126_menus_and_cards_plain`), nested here because
// the list of the modules is `workspace.rs`'s, which a pack that is not its owner does not edit.
#[path = "agent_fold_tests.rs"]
mod agent_fold_tests;

// What the rows say an agent lacks (`fix186` t6): a file of its own, nested here for the same reason.
#[path = "agent_lacks_tests.rs"]
mod agent_lacks_tests;
