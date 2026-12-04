//! An agent that the person asked for as a tab (`cursio agent start --tab`, `Launch::tab`) is no helper of the agent that starts it: the pane is made with no
//! parent, so nothing nests under the starter, nobody is woken and nothing is said of a Manager. The starter still answers for it: the caps (`max_children`,
//! `max_depth`) and the power of the starter judge the start, and go on counting the pane under the starter (`Pane::started_by`), so that a Manager cannot
//! make panes without end by calling each of them a tab. A start without the word is a helper, as it always was.
//!
//! The panes are the server's test panes (no program, no terminal): the start is made by the server's own `launch_with`, whose starter seats a test pane.

use super::light_tests::{heard, window};
use super::power_cap::set_test_words;
use super::*;
use crate::testkit::scratch;

/// The agent that starts, and the first number that is not the server's own for the panes it starts (a pane's number is the key of stores that every test of the
/// binary shares, so these are unusual).
const MANAGER: u32 = 4300;
const NEW_MANAGER: u32 = 4390;
const NEW_TAB: u32 = 4391;

/// The server, with the agent that starts panes at work in pane `MANAGER`. The receivers are the panes' keyboards, kept so that nothing typed into a pane goes nowhere.
fn seat() -> (Arc<Server>, Vec<mpsc::Receiver<Vec<u8>>>) {
    let server = Server::new_test_server();
    let keyboards = vec![server.add_test_pane(MANAGER, None, "claude", None)];
    (server, keyboards)
}

fn launch_of(tab: bool, idem: Option<&str>) -> Launch {
    Launch { cwd: None, name: None, input: Some("claude\r".into()), parent_pane: Some(MANAGER), idem: idem.map(str::to_string), tab }
}

/// A start of an agent from the pane `MANAGER`, as `agent start` sends it: the pane that is made, and the parent that the start gave it (what `start_carrying` reads).
fn start(server: &Arc<Server>, keyboards: &mut Vec<mpsc::Receiver<Vec<u8>>>, launch: Launch) -> Result<(u32, Option<u32>), String> {
    let mut told = None;
    let pane = server.launch_with(launch, |spawn, _name| {
        told = Some(spawn.parent_pane);
        keyboards.push(server.add_test_pane(spawn.pane, spawn.parent_pane, "claude", None));
        Ok(())
    })?;
    Ok((pane, told.expect("the starter was asked to make the pane")))
}

/// The agent in `pane` is at work.
fn working(server: &Server, pane: u32) {
    server.say_test_pane(pane, AgentState::Working, Some("claude"), None);
}

fn orch(max_children: u32, max_depth: u32) -> config::OrchestrationConfig {
    config::OrchestrationConfig { enabled: true, max_depth, max_children, max_tab_panes: 8, ..Default::default() }
}

#[test]
fn an_agent_started_as_a_tab_has_no_parent_and_nests_under_nobody_but_the_caps_count_it_under_its_starter() {
    let (server, mut keyboards) = seat();
    let (told, queue) = window(1);
    lock(&server.clients).push(told);
    let (tab, parent) = start(&server, &mut keyboards, launch_of(true, None)).expect("a tab agent is started");
    assert_eq!(parent, None, "the pane is made with no parent: nothing nests, nobody is woken, no Manager is told of it");
    let pane = server.pane(tab).expect("the pane");
    assert_eq!((pane.parent(), pane.started_by(), pane.counted_under()), (None, Some(MANAGER), Some(MANAGER)));
    let appeared = heard(&queue).into_iter().find_map(|reply| match reply {
        Reply::Appeared(info) if info.id == tab => Some(info),
        _ => None,
    });
    assert_eq!(appeared.expect("the windows are told of the pane").parent, None, "a window sees an ordinary pane, not a helper");
    // What nests: the family of the starter is the starter alone, so closing it with its helpers leaves the tab where it is.
    assert_eq!(server.subtree_ids(MANAGER), [MANAGER]);
    // What counts: the agent that is at work is one of the starter's places, and it is counted as one of its children.
    working(&server, tab);
    let relations = server.relations(&config::Config::default());
    assert_eq!(live_children_of(&relations, MANAGER), [tab]);
    assert_eq!(working_children_of(&relations, MANAGER), [tab]);
}

#[test]
fn an_agent_started_without_the_word_is_a_helper_as_it_always_was() {
    let (server, mut keyboards) = seat();
    let (helper, parent) = start(&server, &mut keyboards, launch_of(false, None)).expect("a helper is started");
    assert_eq!(parent, Some(MANAGER), "the pane is made under the starter");
    let pane = server.pane(helper).expect("the pane");
    assert_eq!((pane.parent(), pane.started_by(), pane.counted_under()), (Some(MANAGER), None, Some(MANAGER)));
    assert_eq!(server.subtree_ids(MANAGER), [MANAGER, helper], "the helper nests under its Manager");
}

#[test]
fn a_tab_that_an_agent_started_fills_the_places_of_that_agent_as_a_helper_does() {
    for as_tab in [false, true] {
        let (server, mut keyboards) = seat();
        for _ in 0..2 {
            let (pane, _) = start(&server, &mut keyboards, launch_of(as_tab, None)).expect("a start under the cap");
            working(&server, pane);
        }
        let refused = check_orchestration_caps(&orch(2, 1), &server.relations(&config::Config::default()), Some(MANAGER)).expect_err(&format!("two at work fill two places (tab: {as_tab})"));
        assert!(refused.contains("pane 4300 already started 2 agents that are still at work"), "tab: {as_tab}: {refused}");
    }
}

#[test]
fn the_door_refuses_the_start_of_a_tab_that_is_past_the_caps_of_its_starter() {
    let most = config::Config::load().0.orchestration.max_children;
    let (server, mut keyboards) = seat();
    for _ in 0..most {
        let (pane, _) = start(&server, &mut keyboards, launch_of(true, None)).expect("a start under the cap");
        working(&server, pane);
    }
    let panes = lock(&server.panes).len();
    let refused = server.launch_with(launch_of(true, None), |_, _| panic!("a start past the cap makes no pane")).expect_err("one more than the cap");
    assert!(refused.starts_with("refused:") && refused.contains("`orchestration.max_children`"), "{refused}");
    assert_eq!(lock(&server.panes).len(), panes, "no pane was made");
}

#[test]
fn an_agent_started_as_a_tab_is_a_level_down_for_what_it_starts_as_a_helper_is() {
    for as_tab in [false, true] {
        let (server, mut keyboards) = seat();
        let (agent, _) = start(&server, &mut keyboards, launch_of(as_tab, None)).expect("a start");
        let relations = server.relations(&config::Config::default());
        assert_eq!(check_orchestration_caps(&orch(6, 2), &relations, Some(agent)), Ok(()), "two levels are allowed (tab: {as_tab})");
        let refused = check_orchestration_caps(&orch(6, 1), &relations, Some(agent)).expect_err(&format!("one level is allowed, and this agent is on it (tab: {as_tab})"));
        assert!(refused.starts_with("refused:"), "tab: {as_tab}: {refused}");
    }
}

#[test]
fn the_power_of_the_starter_is_the_limit_of_a_tab_as_it_is_of_a_helper() {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    set_test_words(MANAGER, &["claude", "--permission-mode", "plan"]);
    for tab in [false, true] {
        let wide = Launch { input: Some("claude --dangerously-skip-permissions\r".into()), ..launch_of(tab, None) };
        let refused = server.check_power(&Request::Launch(wide)).expect_err(&format!("an agent that asks for more than its starter has is refused (tab: {tab})"));
        assert!(refused.starts_with("refused: a helper does not get more power than its Manager"), "tab: {tab}: {refused}");
        let plain = Launch { input: Some("claude --permission-mode plan\r".into()), ..launch_of(tab, None) };
        assert_eq!(server.check_power(&Request::Launch(plain)), Ok(()), "an agent that asks for no more is let through (tab: {tab})");
    }
}

#[test]
fn the_same_key_from_the_same_starter_finds_the_tab_it_made() {
    let (server, mut keyboards) = seat();
    let (first, _) = start(&server, &mut keyboards, launch_of(true, Some("review"))).expect("the first start");
    let panes = lock(&server.panes).len();
    let again = server.launch_with(launch_of(true, Some("review")), |_, _| panic!("the key names a pane that is there: none is made")).expect("the same start said again");
    assert_eq!(again, first, "the key names the pane that it made");
    assert_eq!(lock(&server.panes).len(), panes, "no second pane was made");
}

#[test]
fn a_tab_that_is_switched_to_another_pane_stays_counted_under_its_starter_when_the_new_pane_is_there_and_when_it_comes_later() {
    // The new pane is there already (a window made it before the old one was ended): what the old one had is moved to it at once. The old pane is marked over before it is
    // replaced: ending one whose program runs hangs up the process group that its number stands for, which is not this test's.
    let dir = scratch::fresh("tab-start-replace-now");
    let (server, mut keyboards) = seat();
    server.remember_in(&dir);
    let (tab, _) = start(&server, &mut keyboards, launch_of(true, None)).expect("a tab agent");
    keyboards.push(server.add_test_pane(NEW_TAB, None, "claude", None));
    lock(&server.pane(tab).expect("the tab").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(tab, Some(NEW_TAB)));
    let new = server.pane(NEW_TAB).expect("the new pane");
    assert_eq!((new.parent(), new.started_by()), (None, Some(MANAGER)), "the pane that took its place is a tab of the same starter");
    let _ = std::fs::remove_dir_all(&dir);

    // It comes later (a window starts it after the old one is ended): what it is to carry waits for it.
    let dir = scratch::fresh("tab-start-replace-later");
    let (server, mut keyboards) = seat();
    server.remember_in(&dir);
    let (tab, _) = start(&server, &mut keyboards, launch_of(true, None)).expect("a tab agent");
    lock(&server.pane(tab).expect("the tab").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(tab, Some(NEW_TAB)));
    let waiting = lock(&server.pending_replacements).get(&NEW_TAB).map(|replacement| (replacement.parent_pane, replacement.started_by));
    assert_eq!(waiting, Some((None, Some(MANAGER))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tab_stays_counted_under_its_starter_when_the_starter_is_switched_to_another_pane() {
    let dir = scratch::fresh("tab-start-starter-replaced");
    let (server, mut keyboards) = seat();
    server.remember_in(&dir);
    let (tab, _) = start(&server, &mut keyboards, launch_of(true, None)).expect("a tab agent");
    let (helper, _) = start(&server, &mut keyboards, launch_of(false, None)).expect("a helper");
    keyboards.push(server.add_test_pane(NEW_MANAGER, None, "claude", None));
    lock(&server.pane(MANAGER).expect("the starter").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(MANAGER, Some(NEW_MANAGER)));
    let (tab, helper) = (server.pane(tab).expect("the tab"), server.pane(helper).expect("the helper"));
    assert_eq!((tab.parent(), tab.started_by()), (None, Some(NEW_MANAGER)), "the tab is still no helper, and is counted under the pane that its starter is in now");
    assert_eq!(helper.parent(), Some(NEW_MANAGER), "a helper goes with its Manager as it did");
    let _ = std::fs::remove_dir_all(&dir);
}
