//! The cap on a Manager's helpers (`[orchestration] max_children`, `check_orchestration_caps`) counts the helpers that WORK (`fix92`, t1: his
//! answer A of 2026-10-26 22:00 to the first question of `research17_orchestration_gap`): one is counted while its agent is Starting (it has
//! said nothing yet), Working or Waiting for a person, and is not counted once it is Done or Failed, when its agent has left its shell in
//! front, or when it is no agent at all. A SECOND, larger ceiling keeps a Manager that never closes its finished helpers from making panes
//! without end: all the helpers it has open, finished ones too, at most four times `max_children` and never more than 64.
//!
//! The panes are the server's test panes (no program, no terminal), so a start that the caps let through is only judged here, never made.

use super::*;

/// A Manager's number, and the first of its helpers' (a pane's number is the key of stores that every test of the binary shares, so these
/// are unusual).
const MANAGER: u32 = 4200;
const FIRST_HELPER: u32 = 4201;

fn orch(max_children: u32) -> config::OrchestrationConfig {
    config::OrchestrationConfig { enabled: true, max_depth: 1, max_children, max_tab_panes: 8, ..Default::default() }
}

/// What a helper of a Manager is, for a test that builds the family.
#[derive(Clone, Copy, Debug)]
enum Helper {
    /// An agent that has said nothing yet: it is still starting.
    Starting,
    /// An agent that said this.
    Says(AgentState),
    /// An agent that said it was working and has left its shell in front: `watch_panes` forgot its status, kept the time of its last word and
    /// stamped the look that found the shell in front (`shell_in_front_at`).
    LeftTheShell,
    /// A plain shell that the Manager opened: no agent is in it.
    Shell,
    /// An agent that was at work when its pane ended.
    Ended,
}

const WORKING: Helper = Helper::Says(AgentState::Working);
const WAITING: Helper = Helper::Says(AgentState::Waiting);
const DONE: Helper = Helper::Says(AgentState::Done);
const FAILED: Helper = Helper::Says(AgentState::Error);

/// A Manager with the helpers `kinds` names, in order. The receivers are the panes' keyboards: they are kept so that nothing the server types
/// into a pane (a helper's report to its Manager) goes nowhere.
fn family(kinds: &[Helper]) -> (Arc<Server>, Vec<mpsc::Receiver<Vec<u8>>>) {
    let server = Server::new_test_server();
    let mut keyboards = vec![server.add_test_pane(MANAGER, None, "claude", None)];
    for (at, kind) in kinds.iter().enumerate() {
        let helper = FIRST_HELPER + at as u32;
        match kind {
            Helper::Shell => keyboards.push(server.add_test_pane_as(helper, Some(MANAGER), "zsh", None, false)),
            _ => keyboards.push(server.add_test_pane(helper, Some(MANAGER), "claude", None)),
        }
        match kind {
            Helper::Starting | Helper::Shell => {}
            Helper::Says(state) => server.say_test_pane(helper, *state, Some("claude"), None),
            Helper::LeftTheShell | Helper::Ended => server.say_test_pane(helper, AgentState::Working, Some("claude"), None),
        }
        let pane = server.pane(helper).expect("the helper that was just seated");
        let mut inner = lock(&pane.inner);
        match kind {
            // What `watch_panes` does when the shell is back in the foreground: the status goes, the time of the last word stays, and the look
            // that found the shell in front is stamped. Mended in fix96 (p2): `agent_state` reads Done from that look, no longer from the time of
            // the last word alone (a program in front again, a second agent that has not spoken, is at work), so the fixture must say it.
            Helper::LeftTheShell => {
                inner.status = None;
                inner.own_state = None;
                inner.shell_in_front_at = Some(Instant::now());
            }
            Helper::Ended => inner.exited = Some(0),
            _ => {}
        }
    }
    (server, keyboards)
}

/// `n` helpers of one kind.
fn all(n: usize, kind: Helper) -> Vec<Helper> {
    vec![kind; n]
}

fn judged(server: &Server, orch: &config::OrchestrationConfig) -> Result<(), String> {
    check_orchestration_caps(orch, &server.relations(&config::Config::default()), Some(MANAGER))
}

#[test]
fn six_helpers_that_have_finished_do_not_stop_the_seventh_start() {
    let (server, _keyboards) = family(&all(6, DONE));
    assert_eq!(judged(&server, &orch(6)), Ok(()), "six helpers that are done take no place");
}

#[test]
fn six_helpers_at_work_stop_the_seventh_start_whether_they_are_starting_working_or_waiting() {
    for kind in [Helper::Starting, WORKING, WAITING] {
        let (server, _keyboards) = family(&all(6, kind));
        let refused = judged(&server, &orch(6)).expect_err(&format!("six helpers that are {kind:?} fill the cap"));
        assert!(
            refused.starts_with("refused:")
                && refused.contains("pane 4200 already started 6 agents that are still at work")
                && refused.contains("(starting, working or waiting for you)")
                && refused.contains("finished do not count")
                && refused.contains("`orchestration.max_children`"),
            "{kind:?}: {refused}"
        );
        // One place less is one place left.
        let (server, _keyboards) = family(&all(5, kind));
        assert_eq!(judged(&server, &orch(6)), Ok(()), "{kind:?}: five of six");
    }
}

#[test]
fn a_helper_that_is_done_or_failed_a_shell_an_agent_that_left_its_shell_and_a_pane_that_ended_take_no_place() {
    for kind in [DONE, FAILED, Helper::Shell, Helper::LeftTheShell, Helper::Ended] {
        let (server, _keyboards) = family(&all(6, kind));
        assert_eq!(judged(&server, &orch(6)), Ok(()), "six that are {kind:?} take no place");
        // And they do not make room for more than the ones at work: five at work and a sixth of this kind leave one place, not none.
        let mut mixed = all(5, WORKING);
        mixed.push(kind);
        let (server, _keyboards) = family(&mixed);
        assert_eq!(judged(&server, &orch(6)), Ok(()), "five at work and one that is {kind:?}");
        // Six at work and a seventh of this kind: refused, and the number in the words is the ones at work.
        let mut full = all(6, WORKING);
        full.push(kind);
        let (server, _keyboards) = family(&full);
        let refused = judged(&server, &orch(6)).unwrap_err();
        assert!(refused.contains("pane 4200 already started 6 agents that are still at work"), "{kind:?}: {refused}");
    }
}

#[test]
fn an_agent_that_spoke_and_left_the_shell_in_front_reads_done_and_one_that_never_spoke_is_still_starting() {
    let (server, _keyboards) = family(&[Helper::Starting, Helper::LeftTheShell, WORKING]);
    let states: Vec<Option<AgentState>> = server.relations(&config::Config::default()).iter().filter(|rel| rel.parent == Some(MANAGER)).map(|rel| rel.state).collect();
    assert_eq!(states, [None, Some(AgentState::Done), Some(AgentState::Working)]);
}

#[test]
fn the_second_ceiling_is_four_times_max_children_and_never_more_than_64() {
    assert_eq!(open_ceiling(0), 0);
    assert_eq!(open_ceiling(1), 4);
    assert_eq!(open_ceiling(6), 24);
    assert_eq!(open_ceiling(12), 48, "the most the Settings page lets a person ask for");
    assert_eq!(open_ceiling(16), 64);
    assert_eq!(open_ceiling(17), 64, "four times 17 is over the most");
    assert_eq!(open_ceiling(u32::MAX), 64, "a number that would overflow is the most");
}

#[test]
fn finished_helpers_that_are_kept_open_fill_the_second_ceiling_and_the_words_say_to_close_them() {
    // 23 finished helpers are let through (six at work would be), the 24th is not: 24 are open and 24 is the ceiling of six.
    let (server, _keyboards) = family(&all(23, DONE));
    assert_eq!(judged(&server, &orch(6)), Ok(()), "23 that are done");
    for open in [24, 25] {
        let (server, _keyboards) = family(&all(open, DONE));
        let refused = judged(&server, &orch(6)).expect_err(&format!("{open} that are done are over the second ceiling"));
        assert_eq!(
            refused,
            format!(
                "refused: pane 4200 already started {open} agents and keeps all of them open ({open} finished or idle); at most 24 may stay open (four times `orchestration.max_children`, up to 64), so close the finished ones with `pane_close` (`cursio close`), do the work yourself, or tell the person. The limit (`orchestration.max_children`) is the person's: Cursio's own settings and config.toml are not yours to change"
            )
        );
    }
    // Five at work and the rest done: the first ceiling has a place left, the second has none, and it is the second that speaks.
    let mut mixed = all(5, WORKING);
    mixed.extend(all(19, DONE));
    let (server, _keyboards) = family(&mixed);
    let refused = judged(&server, &orch(6)).unwrap_err();
    assert!(refused.contains("already started 24 agents and keeps all of them open (19 finished or idle)") && refused.contains("`pane_close`"), "{refused}");
    // A shell that was opened is kept open as well, and one that ended is not.
    let (server, _keyboards) = family(&all(24, Helper::Shell));
    assert!(judged(&server, &orch(6)).unwrap_err().contains("(24 finished or idle)"));
    let mut one_ended = all(23, DONE);
    one_ended.push(Helper::Ended);
    let (server, _keyboards) = family(&one_ended);
    assert_eq!(judged(&server, &orch(6)), Ok(()), "a pane that ended is no longer open");
}

#[test]
fn the_second_ceiling_never_tells_the_agent_to_raise_max_children_whether_that_could_help_or_not() {
    // Mended to the NEW fact (fix132 r1): the refusal went to an agent, and a real omp Manager took "or raise `orchestration.max_children` in
    // config.toml or Settings" for an instruction to itself and wrote the person's own file. It no longer names that way at ANY ceiling.
    // 16 helpers at a time is the most that four times it keeps under 64: from there the number is the most, and raising would do nothing.
    let (server, _keyboards) = family(&all(64, DONE));
    let refused = judged(&server, &orch(16)).unwrap_err();
    assert!(refused.contains("at most 64 may stay open") && refused.contains("`pane_close`") && !refused.contains("raise"), "{refused}");
    let refused = judged(&server, &orch(15)).unwrap_err();
    assert!(refused.contains("at most 60 may stay open") && refused.contains("`pane_close`") && !refused.contains("raise"), "{refused}");
    assert!(refused.contains("is the person's: Cursio's own settings and config.toml are not yours to change"), "{refused}");
    // When nothing is finished, closing is no advice: they are all at work, and the words say to wait.
    let (server, _keyboards) = family(&all(64, WORKING));
    let refused = judged(&server, &orch(100)).unwrap_err();
    assert!(refused.contains("(all at work)") && refused.contains("wait for one to finish") && !refused.contains("pane_close"), "{refused}");
}

/// A Manager and the helpers `kinds` names, as the plain list of the family that the caps are judged on.
fn relations_of_family(kinds: &[Helper]) -> Vec<Relation> {
    let mut out = vec![Relation { id: MANAGER, parent: None, is_agent: true, state: Some(AgentState::Working), exited: None }];
    for (at, kind) in kinds.iter().enumerate() {
        let (is_agent, state, exited) = match kind {
            Helper::Starting => (true, None, None),
            Helper::Says(state) => (true, Some(*state), None),
            Helper::LeftTheShell => (true, Some(AgentState::Done), None),
            Helper::Shell => (false, None, None),
            Helper::Ended => (true, Some(AgentState::Working), Some(0)),
        };
        out.push(Relation { id: FIRST_HELPER + at as u32, parent: Some(MANAGER), is_agent, state, exited });
    }
    out
}

#[test]
fn a_start_is_refused_exactly_when_no_room_is_left_and_the_room_is_how_many_more_can_start() {
    let kinds = [Helper::Starting, WORKING, WAITING, DONE, FAILED, Helper::LeftTheShell, Helper::Shell, Helper::Ended];
    for max_children in [1, 2, 3, 6, 12, 16, 20, 100] {
        let orch = orch(max_children);
        let ceiling = open_ceiling(max_children) as usize;
        for at_work in [0, 1, max_children as usize - 1, max_children as usize, max_children as usize + 1] {
            for finished in [0, 1, 3, ceiling.saturating_sub(at_work).saturating_sub(1), ceiling.saturating_sub(at_work), ceiling] {
                for other in [Helper::Shell, Helper::Ended, DONE] {
                    let mut family = Vec::new();
                    family.extend(all(at_work, kinds[at_work % 3]));
                    family.extend(all(finished, kinds[3 + finished % 3]));
                    family.extend(all(2, other));
                    let relations = relations_of_family(&family);
                    let room = children_room(&orch, &relations, MANAGER);
                    let verdict = check_orchestration_caps(&orch, &relations, Some(MANAGER));
                    assert_eq!(verdict.is_ok(), room > 0, "{max_children}: {at_work} at work, {finished} finished, {other:?}: {room} {verdict:?}");
                    assert!(room <= max_children, "{room} is more than {max_children}");
                    // The room is how many more helpers at work can be started: that many go in, and the next is refused.
                    let mut relations = relations;
                    let mut started = 0;
                    while check_orchestration_caps(&orch, &relations, Some(MANAGER)).is_ok() {
                        relations.push(Relation { id: 9000 + started, parent: Some(MANAGER), is_agent: true, state: None, exited: None });
                        started += 1;
                        assert!(started <= 100, "a start is never refused");
                    }
                    assert_eq!(started, room, "{max_children}: {at_work} at work, {finished} finished, {other:?}");
                }
            }
        }
    }
}

#[test]
fn a_start_by_launch_is_refused_in_words_for_six_working_helpers_and_let_through_for_six_finished_ones() {
    let config = config::Config::load().0;
    if config.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let max = config.orchestration.max_children as usize;
    // A start that the caps let through goes on to open a terminal. It is given the name of a pane that is there, so that it ends on that
    // instead (`a pane is already called ...` is said after the caps are asked).
    let start = |name: &str| Launch { cwd: None, name: Some(name.into()), input: Some("claude\r".into()), parent_pane: Some(MANAGER), idem: None, tab: false };
    let first = format!("pane-{FIRST_HELPER}");

    let (server, _keyboards) = family(&all(max, WORKING));
    let refused = server.launch(start(&first)).unwrap_err();
    assert!(refused.starts_with("refused:") && refused.contains(&format!("pane {MANAGER} already started {max} agents that are still at work")), "{refused}");

    let (server, _keyboards) = family(&all(max, DONE));
    let said = server.launch(start(&first)).unwrap_err();
    assert!(!said.starts_with("refused:") && said.contains(&format!("a pane is already called {first}")), "the caps let it through: {said}");

    // A Manager with a full set of finished helpers is refused by the second ceiling, in the words that say to close them.
    let (server, _keyboards) = family(&all(max * 4, DONE));
    let refused = server.launch(start(&first)).unwrap_err();
    assert!(refused.starts_with("refused:") && refused.contains("`pane_close`") && refused.contains("at most 24 may stay open"), "{refused}");
}

/// The rail is the window's (`family` is not built in the headless server), so this one is not either: the Linux job builds the tests without it.
#[cfg(feature = "gui")]
#[test]
fn the_rail_reads_the_number_in_both_refusals_as_it_read_it_before() {
    let at_work = check_orchestration_caps(&orch(6), &relations_of_family(&all(6, WORKING)), Some(MANAGER)).unwrap_err();
    assert_eq!(crate::refusal_words::refusal_note(&at_work), "refused: 6 agents already; Settings, Agents");
    let kept_open = check_orchestration_caps(&orch(6), &relations_of_family(&all(24, DONE)), Some(MANAGER)).unwrap_err();
    assert_eq!(crate::refusal_words::refusal_note(&kept_open), "refused: 24 agents already; Settings, Agents");
    let one = check_orchestration_caps(&orch(1), &relations_of_family(&all(1, WORKING)), Some(MANAGER)).unwrap_err();
    assert_eq!(crate::refusal_words::refusal_note(&one), "refused: 1 agent already; Settings, Agents");
}

#[test]
fn a_pane_put_under_a_manager_is_counted_as_a_start_counts_it() {
    const ADOPTED: u32 = 8000;
    const SHELL: u32 = 8001;
    let with_outsiders = |kinds: &[Helper]| {
        let mut relations = relations_of_family(kinds);
        relations.push(Relation { id: ADOPTED, parent: None, is_agent: true, state: Some(AgentState::Working), exited: None });
        relations.push(Relation { id: SHELL, parent: None, is_agent: false, state: None, exited: None });
        relations
    };
    let adopt = |relations: &[Relation], pane: u32| check_adoption(&orch(6), relations, pane, MANAGER);

    // Six that are done take no place: an agent at work goes in, as the seventh start would.
    let relations = with_outsiders(&all(6, DONE));
    assert_eq!(adopt(&relations, ADOPTED), Ok(()));
    // Six at work are all the cap lets it have: an agent at work is refused with the sentence that a start is given, and a shell goes in.
    let relations = with_outsiders(&all(6, WORKING));
    let refused = adopt(&relations, ADOPTED).unwrap_err();
    assert_eq!(Err(refused.clone()), check_orchestration_caps(&orch(6), &relations, Some(MANAGER)));
    assert!(refused.contains("already started 6 agents that are still at work"), "{refused}");
    assert_eq!(adopt(&relations, SHELL), Ok(()), "a shell takes no place of max_children");
    // The second ceiling counts every pane that is kept open: a shell is refused by it, with the same sentence as a start.
    let relations = with_outsiders(&all(24, DONE));
    let refused = adopt(&relations, SHELL).unwrap_err();
    assert_eq!(Err(refused.clone()), check_orchestration_caps(&orch(6), &relations, Some(MANAGER)));
    assert!(refused.contains("keeps all of them open (24 finished or idle)") && refused.contains("`pane_close`"), "{refused}");
    // A pane that has ended takes no room of either, and one that is under the Manager already is no change.
    let mut ended = with_outsiders(&all(24, DONE));
    ended.iter_mut().find(|rel| rel.id == ADOPTED).unwrap().exited = Some(0);
    assert_eq!(adopt(&ended, ADOPTED), Ok(()));
    assert_eq!(adopt(&relations, FIRST_HELPER), Ok(()));
}

/// What the command line is told of the family of the test server (the list of its panes, as `cursio whoami` reads it).
fn whoami(server: &Server, orch: &config::OrchestrationConfig) -> serde_json::Value {
    let config = config::Config { orchestration: orch.clone(), ..config::Config::default() };
    crate::control::whoami_value(&server.infos(), Some(MANAGER), &config)
}

#[test]
fn whoami_tells_the_room_that_a_start_would_find_and_the_two_ceilings() {
    // Six finished helpers and two at work: four places of six are left, and the whole of the second ceiling but the eight that are open.
    let mut kinds = all(6, DONE);
    kinds.extend(all(2, WORKING));
    let (server, _keyboards) = family(&kinds);
    let told = whoami(&server, &orch(6));
    assert_eq!(told["caps"]["max_children"], 6);
    assert_eq!(told["caps"]["max_open_children"], 24);
    assert_eq!(told["caps"]["remaining_children"], 4);
    assert_eq!(told["caps"]["can_spawn"], true);
    assert_eq!(told["live_children"].as_array().map(Vec::len), Some(8));
    assert_eq!(told["working_children"], serde_json::json!([FIRST_HELPER + 6, FIRST_HELPER + 7]));
    assert_eq!(judged(&server, &orch(6)), Ok(()), "what it says is what a start finds");
    let text = crate::control::whoami_text(&told);
    assert!(
        text.contains("max_children=6 (4 remaining; helpers at work count, finished ones do not, and at most 24 may stay open)"),
        "{text}"
    );

    // Six at work: none left, and it cannot start. Six finished ones were no reason for that.
    let (server, _keyboards) = family(&all(6, WORKING));
    let told = whoami(&server, &orch(6));
    assert_eq!((told["caps"]["remaining_children"].as_u64(), told["caps"]["can_spawn"].as_bool()), (Some(0), Some(false)));
    assert!(judged(&server, &orch(6)).is_err());
    let (server, _keyboards) = family(&all(6, DONE));
    let told = whoami(&server, &orch(6));
    assert_eq!((told["caps"]["remaining_children"].as_u64(), told["caps"]["can_spawn"].as_bool()), (Some(6), Some(true)));

    // 24 finished ones that are kept open: the second ceiling has none left, though the first has all six.
    let (server, _keyboards) = family(&all(24, DONE));
    let told = whoami(&server, &orch(6));
    assert_eq!((told["caps"]["remaining_children"].as_u64(), told["caps"]["can_spawn"].as_bool()), (Some(0), Some(false)));
    assert!(judged(&server, &orch(6)).is_err());
}

#[test]
fn the_command_line_does_not_count_an_agent_that_left_its_shell_nor_a_shell() {
    // As the list of panes tells it of an agent that ended: the shell is in front and the status is gone.
    let (server, _keyboards) = family(&all(6, WORKING));
    let config = config::Config { orchestration: orch(6), ..config::Config::default() };
    let mut panes = server.infos();
    for info in panes.iter_mut().filter(|info| info.parent == Some(MANAGER)) {
        info.process = "zsh".into();
        info.status = None;
    }
    let relations = crate::control::relations_of(&panes, &config);
    assert_eq!(working_children_of(&relations, MANAGER), Vec::<u32>::new(), "six shells are no helpers at work");
    assert_eq!(live_children_of(&relations, MANAGER).len(), 6, "though they are still open, for the second ceiling");
    assert_eq!(check_orchestration_caps(&config.orchestration, &relations, Some(MANAGER)), Ok(()));
    // The ones that say they are done take no place either, whatever their program.
    let mut panes = server.infos();
    for info in panes.iter_mut().filter(|info| info.parent == Some(MANAGER)) {
        if let Some(status) = info.status.as_mut() {
            status.state = AgentState::Done;
        }
    }
    let relations = crate::control::relations_of(&panes, &config);
    assert_eq!(check_orchestration_caps(&config.orchestration, &relations, Some(MANAGER)), Ok(()));
}
