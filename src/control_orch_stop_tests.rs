#[test]
fn interrupt_kind_and_agent_stop_cancel_thread_tsp_and_terminal_and_refuse_own_pane() {
    use crate::os_socket::Stream as UnixStream;

    // 1. Shared `interrupt_kind` rule and byte encodings for TSP, Thread, and Terminal.
    assert_eq!(interrupt_kind(true, true), InterruptKind::Tsp);
    assert_eq!(interrupt_kind(true, false), InterruptKind::Tsp);
    assert_eq!(interrupt_kind(false, true), InterruptKind::Thread);
    assert_eq!(interrupt_kind(false, false), InterruptKind::Terminal);
    assert_eq!(
        InterruptKind::Tsp.bytes(),
        crate::tsp::Command::Cancel.encode()
    );
    assert_eq!(
        InterruptKind::Thread.bytes(),
        crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes()
    );
    assert_eq!(InterruptKind::Terminal.bytes(), b"\x1b".to_vec());

    // 2. Own-pane refusal on `interrupt_pane_and_wait` (same refusal as `pane_close` and `pane_keys`).
    let server = crate::server::Server::new_test_server();
    let _manager_rx = server.add_test_pane(1, None, "cursio", Some("claude"));
    let thread_rx = server.add_test_pane(2, Some(1), "cursio", Some("codex"));
    let term_rx = server.add_test_pane(3, Some(1), "claude", None);

    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();

    let refused = interrupt_pane_and_wait(&mut line, 1, Some(1), Some(Duration::from_millis(200))).unwrap_err();
    assert!(
        refused.contains("pane 1 is the pane you are running in")
            && refused.contains("pane_spawn or agent_start"),
        "unexpected own-pane refusal: {refused}"
    );

    // 3. Thread pane at work receives `chat::Input::Cancel` (`\x1b]7701;"Cancel"\x07`) and returns `done: Cancelled`.
    server.say_test_pane(2, AgentState::Working, Some("codex"), Some("Running tests"));
    let s2 = server.clone();
    let handle_thread = std::thread::spawn(move || {
        let bytes = thread_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("thread cancel bytes");
        assert_eq!(
            bytes,
            crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes()
        );
        s2.say_test_pane(2, AgentState::Done, Some("codex"), Some("Cancelled"));
    });
    let after_thread = interrupt_pane_and_wait(&mut line, 2, Some(1), Some(Duration::from_secs(2))).unwrap();
    handle_thread.join().unwrap();
    assert_eq!(format_stop(&after_thread), "done: Cancelled");
    let json_thread = stop_json(&after_thread);
    assert_eq!(json_thread["pane"], 2);
    assert_eq!(json_thread["state"], "done");
    assert_eq!(json_thread["message"], "Cancelled");

    // 4. Terminal pane at work receives Escape (`\x1b`) and returns `done: Interrupted`.
    server.say_test_pane(3, AgentState::Working, Some("claude"), Some("Editing file"));
    let s3 = server.clone();
    let handle_term = std::thread::spawn(move || {
        let bytes = term_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("terminal escape bytes");
        assert_eq!(bytes, b"\x1b".to_vec());
        s3.say_test_pane(3, AgentState::Done, Some("claude"), Some("Interrupted"));
    });
    let after_term = interrupt_pane_and_wait(&mut line, 3, Some(1), Some(Duration::from_secs(2))).unwrap();
    handle_term.join().unwrap();
    assert_eq!(format_stop(&after_term), "done: Interrupted");
}

#[test]
fn agent_prompt_with_interrupt_stops_first_then_prompts_and_waits_for_the_new_turn() {
    use crate::os_socket::Stream as UnixStream;

    let server = crate::server::Server::new_test_server();
    let _manager_rx = server.add_test_pane(1, None, "cursio", Some("claude"));
    let child_rx = server.add_test_pane(2, Some(1), "cursio", Some("codex"));

    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();

    // 1. `prompt_agent_with` refuses own pane with `interrupt: true` too.
    let refused = prompt_agent_with((&mut line, Some(1)), 1, "redirect", false, None, false, false, true).unwrap_err();
    assert!(refused.contains("pane 1 is the pane you are running in"), "{refused}");

    // 2. `interrupt: true` with `wait: false`: cancels the running turn first, then sends the new prompt.
    server.say_test_pane(2, AgentState::Working, Some("codex"), Some("Turn 1"));
    let s2 = server.clone();
    let handle = std::thread::spawn(move || {
        let cancel_bytes = child_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("cancel bytes first");
        assert_eq!(
            cancel_bytes,
            crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes()
        );
        s2.say_test_pane(2, AgentState::Done, Some("codex"), Some("Cancelled"));
        // Next comes the new prompt (`say_with` sends the prompt text and then `\r`).
        let mut received = Vec::new();
        while let Ok(chunk) = child_rx.recv_timeout(crate::testkit::slack_for(Duration::from_millis(400))) {
            received.extend_from_slice(&chunk);
            if received.ends_with(b"\r") {
                break;
            }
        }
        let text = String::from_utf8_lossy(&received).to_string();
        assert!(text.contains("Turn 2 redirect"), "expected Turn 2 redirect, got: {text:?}");
        s2.say_test_pane(2, AgentState::Working, Some("codex"), Some("Turn 2"));
    });
    let code = prompt_agent_with((&mut line, Some(1)), 2, "Turn 2 redirect", false, None, false, false, true).unwrap();
    handle.join().unwrap();
    assert_eq!(code, 0);

    // 3. `interrupt: true` with `wait: true`: waits for the new turn (`Turn 3`) and does not return early on the cancelled turn's `Done`.
    let child_rx2 = server.add_test_pane(3, Some(1), "cursio", Some("codex"));
    server.say_test_pane(3, AgentState::Working, Some("codex"), Some("Long turn"));
    let s3 = server.clone();
    let handle_wait = std::thread::spawn(move || {
        let cancel_bytes = child_rx2.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("cancel bytes");
        assert_eq!(
            cancel_bytes,
            crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes()
        );
        s3.say_test_pane(3, AgentState::Done, Some("codex"), Some("Cancelled"));
        let mut received = Vec::new();
        while let Ok(chunk) = child_rx2.recv_timeout(crate::testkit::slack_for(Duration::from_millis(400))) {
            received.extend_from_slice(&chunk);
            if received.ends_with(b"\r") {
                break;
            }
        }
        s3.say_test_pane(3, AgentState::Working, Some("codex"), Some("Turn 3"));
        std::thread::sleep(Duration::from_millis(60));
        s3.say_test_pane(3, AgentState::Done, Some("codex"), Some("Turn 3 finished"));
    });
    let code_wait = prompt_agent_with(
        (&mut line, Some(1)),
        3,
        "Turn 3 work",
        true,
        Some(Duration::from_secs(3)),
        false,
        false,
        true,
    )
    .unwrap();
    handle_wait.join().unwrap();
    assert_eq!(code_wait, 0);
    let after = panes_of(&mut line).unwrap().into_iter().find(|p| p.id == 3).unwrap();
    assert_eq!(
        after.status.as_ref().and_then(|s| s.message.as_deref()),
        Some("Turn 3 finished")
    );

    // 4. `USAGE` and `SKILL_MARKDOWN` explain `cursio agent stop` and `--interrupt` on `cursio agent prompt`.
    assert!(USAGE.contains("cursio agent stop"), "{USAGE}");
    assert!(
        SKILL_MARKDOWN.contains("cursio agent stop") && SKILL_MARKDOWN.contains("--interrupt"),
        "missing stop / --interrupt in SKILL_MARKDOWN: {SKILL_MARKDOWN}"
    );
}
