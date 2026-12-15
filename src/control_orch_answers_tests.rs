#[test]
fn wait_timeout_carries_the_pane_current_state_and_message_in_words_and_json() {
    let working = PaneExplain {
        pane: 7,
        name: Some("worker".into()),
        parent_pane: Some(1),
        child_panes: Vec::new(),
        process: "codex".into(),
        pid: 42,
        child_pids: Vec::new(),
        exited: None,
        state: Some(AgentState::Working),
        message: Some("Running cargo test".into()),
        last_hook_event: Some("working".into()),
        last_hook_age_secs: Some(2.0),
        screen_prompt_match: None,
        active_turn: Some("t1".into()),
        active_ask: None,
        silence_secs: 2.0,
        thread_stage: None,
        thread_stage_secs: None,
    };
    let blocked = PaneExplain {
        pane: 8,
        state: Some(AgentState::Waiting),
        message: Some("Waiting for approval".into()),
        active_ask: Some("Allow bash?".into()),
        silence_secs: 5.0,
        ..working.clone()
    };

    assert_eq!(
        wait_timeout_text(&[7], std::slice::from_ref(&working), 120.0),
        "cursio: not in time; it is working: Running cargo test"
    );
    let single_json = wait_timeout_json(&[7], std::slice::from_ref(&working), 120.0);
    assert_eq!(single_json["pane"], 7);
    assert_eq!(single_json["state"], "working");
    assert_eq!(single_json["exit_code"], EXIT_TIMEOUT);
    assert_eq!(single_json["timed_out"], true);
    assert_eq!(single_json["message"], "Running cargo test");

    let pair = [working, blocked];
    assert_eq!(
        wait_timeout_text(&[7, 8], &pair, 120.0),
        "cursio: not in time:\npane 7 working: Running cargo test\npane 8 blocked: Allow bash?"
    );
    let pair_json = wait_timeout_json(&[7, 8], &pair, 120.0);
    assert_eq!(pair_json["panes"], json!([7, 8]));
    assert_eq!(pair_json["timed_out"], true);
    assert_eq!(pair_json["exit_code"], EXIT_TIMEOUT);
    assert_eq!(pair_json["states"][0]["pane"], 7);
    assert_eq!(pair_json["states"][0]["state"], "working");
    assert_eq!(pair_json["states"][1]["pane"], 8);
    assert_eq!(pair_json["states"][1]["state"], "blocked");
    assert_eq!(pair_json["states"][1]["ask"], "Allow bash?");
}

#[test]
fn a_start_that_cannot_work_answers_at_once_closes_the_dead_pane_and_max_children_names_pane_close() {
    use crate::os_socket::Stream as UnixStream;

    for sample in [
        "zsh: command not found: nonexistent\n",
        "zsh:1: command not found: nonexistent\n",
        "bash: nonexistent: command not found\n",
        "sh: 1: nonexistent: not found\n",
        "fish: Unknown command: nonexistent\n",
        "zsh: no such file or directory: /nope/agent\n",
        "zsh: permission denied: ./agent\n",
        "cursio: cannot run nonexistent: No such file or directory (os error 2)\n",
        // What the same failure says since the night of 2026-10-23: the cause in words (`io_words`); the older line is still sent by a Cursio that was not updated.
        "cursio: cannot run nonexistent: it is not there\n",
    ] {
        assert!(shell_start_error(sample).is_some(), "must detect: {sample:?}");
    }
    assert_eq!(shell_start_error("normal prompt %\n"), None);

    // The answer is judged by how soon it comes (the wait that it must not make is 40 s). A process that was not run for a while (held still, or
    // starved, inside the few hundred microseconds of the answer) makes one run late and never early, so the better of two runs is judged, as
    // `catalogue.rs` does; each run has its own server and is judged in full for everything else that it says.
    let bound = crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(40));
    let mut took = Duration::MAX;
    for _ in 0..2 {
        let server = crate::server::Server::new_test_server();
        let _parent_rx = server.add_test_pane(1, None, "cursio", Some("claude"));
        let _child_rx = server.add_test_pane(2, Some(1), "zsh", None);
        server.feed_test_pane(2, "zsh: command not found: nonexistent-agent\r\n");

        let (client_stream, server_stream) = UnixStream::pair().unwrap();
        let s = server.clone();
        std::thread::spawn(move || s.serve(server_stream));
        let mut line = Line::over(client_stream).unwrap();

        let started = Instant::now();
        let err = wait_until_up_from(&mut line, Some(1), 2).unwrap_err();
        took = took.min(started.elapsed());
        assert!(err.contains("command not found: nonexistent-agent"), "unexpected error: {err}");
        let remaining = panes_of(&mut line).unwrap();
        assert!(
            remaining.iter().all(|p| p.id != 2),
            "failed start must close the dead pane so it gives its place back: {remaining:?}"
        );
        if took < bound {
            break;
        }
    }
    assert!(took < bound, "must not wait 40s for a shell that printed command not found: the better of two took {took:?}");

    let relations = [
        crate::server::Relation { id: 1, parent: None, exited: None, is_agent: true, state: None },
        crate::server::Relation { id: 2, parent: Some(1), exited: None, is_agent: true, state: None },
    ];
    let orch = crate::config::OrchestrationConfig {
        enabled: true,
        max_depth: 2,
        max_children: 1,
        max_tab_panes: 8,
        ..Default::default()
    };
    // Mended to the new fact (the count of one takes the one form: `1 agent that is`, not `1 agents that are`).
    // Mended to the new fact (fix92, t1): the cap counts the helpers at work, and its refusal says which kind counts and names the key; it no
    // longer tells the Manager to close a helper, because a finished one takes no place of it. `pane_close` is in the words of the second
    // ceiling, which finished helpers that are kept open fill.
    let refused = crate::server::check_orchestration_caps(&orch, &relations, Some(1)).unwrap_err();
    assert!(
        refused.contains("pane 1 already started 1 agent that is still at work")
            && refused.contains("finished")
            && refused.contains("`orchestration.max_children`"),
        "max_children refusal must say that helpers at work are counted, and name the key: {refused}"
    );
    let mut kept_open = vec![relations[0].clone()];
    kept_open.extend((2..=5).map(|id| crate::server::Relation {
        id,
        parent: Some(1),
        exited: None,
        is_agent: true,
        state: Some(crate::wire::AgentState::Done),
    }));
    let refused = crate::server::check_orchestration_caps(&orch, &kept_open, Some(1)).unwrap_err();
    assert!(
        refused.contains("pane 1 already started 4 agents")
            && refused.contains("pane_close")
            && refused.contains("`orchestration.max_children`"),
        "the refusal for finished helpers that are kept open must explain pane_close and max_children: {refused}"
    );
}

#[test]
fn wait_state_parses_working_and_multi_pane_wait_prints_one_line_per_pane() {
    assert_eq!(WaitState::parse("working"), Some(WaitState::Working));
    assert_eq!(WaitState::parse_list("idle,working").unwrap(), vec![WaitState::Idle, WaitState::Working]);
    assert_eq!(WaitState::Working.word(), "working");
    assert_eq!(WaitState::Working.exit_code(), EXIT_IDLE);

    let p7 = PaneExplain {
        pane: 7,
        name: Some("w1".into()),
        parent_pane: Some(1),
        child_panes: Vec::new(),
        process: "codex".into(),
        pid: 42,
        child_pids: Vec::new(),
        exited: None,
        state: Some(AgentState::Working),
        message: Some("Editing src/main.rs".into()),
        last_hook_event: Some("working".into()),
        last_hook_age_secs: Some(1.0),
        screen_prompt_match: None,
        active_turn: Some("t1".into()),
        active_ask: None,
        silence_secs: 1.0,
        thread_stage: None,
        thread_stage_secs: None,
    };
    let p8 = PaneExplain {
        pane: 8,
        name: Some("w2".into()),
        state: Some(AgentState::Done),
        message: Some("Finished tests".into()),
        active_turn: None,
        ..p7.clone()
    };
    let explained = [p7.clone(), p8.clone()];

    // `for: "working"` matches on one pane and on several (`any: true` and `any: false`).
    let single_work = evaluate_wait_panes(&[7], &explained, &[WaitState::Working], false, 120.0);
    assert_eq!(single_work.as_ref().map(|(id, st, _)| (*id, *st)), Some((7, WaitState::Working)));
    let any_work = evaluate_wait_panes(&[7, 8], &explained, &[WaitState::Working], true, 120.0);
    assert_eq!(any_work.as_ref().map(|(id, st, _)| (*id, *st)), Some((7, WaitState::Working)));
    assert!(evaluate_wait_panes(&[7, 8], &explained, &[WaitState::Working], false, 120.0).is_none());

    // Multi-pane `wait_rich_with` prints one line for each pane it waited on.
    let p7_done = PaneExplain {
        state: Some(AgentState::Done),
        message: Some("Edited src/main.rs".into()),
        active_turn: None,
        ..p7
    };
    let both_done = [p7_done.clone(), p8];
    let (matched_id, matched_st, matched_exp) =
        evaluate_wait_panes(&[7, 8], &both_done, &[WaitState::Idle], false, 120.0).unwrap();
    let text = wait_match_text(&[7, 8], matched_id, matched_st, matched_exp.as_ref(), &both_done, 120.0);
    assert_eq!(
        text,
        "pane 7 idle: Edited src/main.rs\npane 8 idle: Finished tests"
    );
}

#[test]
fn notes_and_agent_done_examples_match_exit_table_and_parser() {
    for expected in [
        "0 done",
        "2 waiting for you or",
        "3 the program in the pane ended",
        "4 stalled",
        "5 refused",
        "124 not in time",
    ] {
        assert!(NOTES.contains(expected), "NOTES missing {expected:?}: {NOTES}");
    }
    assert!(!NOTES.contains("1 not in time"), "NOTES must not say 1 not in time: {NOTES}");
    assert!(
        crate::schedule_cmd::USAGE.contains(r#"on agent_done "NAME/SEAT""#),
        "schedule_cmd USAGE must use NAME/SEAT: {}",
        crate::schedule_cmd::USAGE
    );
    assert!(
        crate::schedule::Spec::parse(r#"on agent_done "NAME/SEAT""#).is_ok(),
        "example in USAGE and config must parse"
    );
}



