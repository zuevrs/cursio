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
