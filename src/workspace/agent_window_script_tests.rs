//! What a script is given to drive the windows of agents (`harness/windows_step.rs`): the open windows of agents, oldest first, each with the pane it holds, and the red button of the newest of
//! them, which gives its agent back and goes. The windows are stand-ins over a session of the test and nothing is spawned.

use super::agent_window::{give_back_newest, newest_handle, open_ones, registered};
use super::agent_window_move_tests::{five_tabs, move_it, press_the_red_button, seat_of, tab_panes, three_tabs};
use super::agent_window_tests::draw;
use super::*;
use gpui_kit::{TestAppContext, WeakEntity};

fn open_panes(cx: &mut TestAppContext) -> Vec<PaneId> {
    cx.update(|cx| open_ones(cx).into_iter().map(|(_, pane)| pane).collect())
}

#[gpui_kit::test]
fn a_script_names_the_windows_of_agents_oldest_first_and_gives_the_newest_back_one_at_a_time(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert_eq!(open_panes(cx), Vec::<PaneId>::new(), "no window of an agent is open");
    assert!(!cx.update(give_back_newest), "no window to give back: it says so");
    assert!(move_it(cx, handle, &first, 4));
    assert!(move_it(cx, handle, &first, 2));
    assert_eq!(open_panes(cx), vec![4, 2], "each window with the pane it holds, in the order that they were opened");
    let (newest, _) = seat_of(cx, &first, 2);
    assert_eq!(cx.update(|cx| newest_handle(cx)), Some(newest), "the newest is the one that the script's steps are for");

    // The red button of the newest: its agent is a tab of the first window again at the place its tab stood, and the other window is as it was.
    assert!(cx.update(give_back_newest), "the newest window gave its agent back");
    cx.run_until_parked();
    assert!(newest.update(cx, |_, _, _| ()).is_err(), "and went");
    assert_eq!(open_panes(cx), vec![4]);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![5]]);
    cx.update(|cx| assert_eq!(first.read(cx).moved.iter().map(|seat| seat.pane).collect::<Vec<_>>(), vec![4], "only the agent that is out has a seat"));

    // The one that is left, and then there is none.
    assert!(cx.update(give_back_newest));
    cx.run_until_parked();
    assert_eq!(open_panes(cx), Vec::<PaneId>::new());
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![4], vec![5]], "both are home, each between the screens it stood between");
    assert!(!cx.update(give_back_newest), "nothing is left to give back");
}

/// What two hundred rounds of taking an agent out and giving it back leave behind, by the red button and by the script's step in turn: the first window is as it was after each (its tabs, its
/// program, no seat, no window of the agent), and when all are done no workspace of a round is held by anything (each is read through a weak handle, which holds nothing) and the list of the
/// windows of agents is empty. This is what the soak of the window of an agent asks of the process, read where the windows are held.
#[gpui_kit::test]
fn two_hundred_rounds_of_a_window_of_an_agent_leave_nothing_behind(cx: &mut TestAppContext) {
    // The rounds are not about the programs of this computer. A window asks where the programs of its agents are when it draws, and a test window keeps no table of them, so each ask looks in every
    // folder of the PATH for the name with each ending of `PATHEXT`: on a PC the 400 draws of this test then ran 600 s of CPU, the bound of a test, against a fourth of it for asks of no folder.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard, handle, first) = three_tabs(cx);
    let (base, program) = cx.update(|cx| (cx.windows().len(), first.read(cx).panes[&2].terminal.entity_id()));
    let mut seen: Vec<WeakEntity<Workspace>> = Vec::new();
    for round in 0..200 {
        assert!(move_it(cx, handle, &first, 2), "round {round}: the agent went out");
        let (agent_handle, agent) = seat_of(cx, &first, 2);
        seen.push(agent.downgrade());
        drop(agent);
        draw(cx, agent_handle);
        if round % 2 == 0 {
            press_the_red_button(cx, agent_handle);
        } else {
            assert!(cx.update(give_back_newest), "round {round}: the step gave the agent back");
            cx.run_until_parked();
        }
        let (windows, seats, same) = cx.update(|cx| {
            let ws = first.read(cx);
            (cx.windows().len(), ws.moved.len(), ws.panes[&2].terminal.entity_id() == program)
        });
        assert_eq!((windows, seats, same), (base, 0, true), "round {round}: the windows that are open, the seats that the first window keeps, and whether the program is the one it was");
        assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "round {round}: the agent is a tab again between the screens it stood between");
    }
    let held = seen.iter().filter(|weak| weak.upgrade().is_some()).count();
    let listed = cx.update(|cx| registered(cx));
    assert_eq!((held, listed), (0, 0), "after 200 rounds {held} of the workspaces of the windows are held by something, and the list of the windows of agents holds {listed}");
}
