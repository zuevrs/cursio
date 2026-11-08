// The keys of a Stop for the agent in a pane (`fix21_stop_presses2`): one write for a Thread and for TSP and for every Terminal agent but
// OpenCode, which only arms on its first Escape and stops on a second 0.4 s later, each a write of its own. Included in `tests`.

#[test]
fn a_thread_and_a_tsp_pane_are_stopped_by_one_write_whatever_agent_is_in_them_and_a_terminal_by_its_agents_card() {
    use crate::vendors::TerminalStop;
    let opencode = TerminalStop { presses: 2, gap_ms: 400 };
    for kind in [InterruptKind::Tsp, InterruptKind::Thread] {
        for (process, agent) in [(Some("opencode"), Some("opencode")), (Some("cursio"), Some("OpenCode")), (None, None), (Some("claude"), None)] {
            assert_eq!(kind.stop(process, agent), TerminalStop::ONE, "{kind:?} with {process:?} / {agent:?}");
        }
    }
    assert_eq!(InterruptKind::Terminal.stop(Some("opencode"), None), opencode, "the program in front is OpenCode");
    assert_eq!(InterruptKind::Terminal.stop(Some("node"), Some("opencode")), opencode, "its hooks say it is OpenCode");
    for process in ["claude", "codex", "omp", "pi", "cursor-agent", "gemini", "grok", "dsh", "zsh"] {
        assert_eq!(InterruptKind::Terminal.stop(Some(process), None), TerminalStop::ONE, "{process}");
    }
    assert_eq!(InterruptKind::Terminal.stop(None, None), TerminalStop::ONE);
    // What is written does not change: Escape for a Terminal, whatever its agent, and the frames of the Thread and of TSP.
    assert_eq!(InterruptKind::Terminal.bytes(), b"\x1b".to_vec());
    assert_eq!(InterruptKind::Thread.bytes(), crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes());
}

#[test]
fn agent_stop_on_an_opencode_pane_writes_two_escapes_a_gap_apart_and_answers_as_it_always_did() {
    use crate::os_socket::Stream as UnixStream;
    use std::time::Instant;

    let server = crate::server::Server::new_test_server();
    let _manager_rx = server.add_test_pane(1, None, "cursio", Some("claude"));
    // A pane that runs a stand-in OpenCode: it ignores one Escape (it only arms) and ends its turn at the second, as the real one does.
    let opencode_rx = server.add_test_pane(2, Some(1), "opencode", None);
    // A pane that runs another agent, which ends its turn at one Escape.
    let claude_rx = server.add_test_pane(3, Some(1), "claude", None);
    server.say_test_pane(2, AgentState::Working, Some("opencode"), Some("Running tests"));
    server.say_test_pane(3, AgentState::Working, Some("claude"), Some("Running tests"));

    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();

    // OpenCode: the stand-in reads each write as one press, as a program that reads its keys does. The pause between the presses is the
    // card's own fact (`TerminalStop::gap`), and it is judged from BEFORE Stop was asked for and not from the moment this thread reads
    // the first Escape: that moment is late by however long the thread took to wake, and the second one by another time, so the
    // difference of the two read 379 and 398 ms for a gap of 400 at a load of 35 (b70). The first Escape is written after the ask and
    // the second one a whole gap after the first, so a second Escape can never be read sooner than the gap after the ask, whatever
    // the machine does (a late wake-up only makes it later); two Escapes in one breath are read at once and fail it.
    let gap = InterruptKind::Terminal.stop(Some("opencode"), None).gap();
    let asked = Instant::now();
    let s2 = server.clone();
    let stand_in = std::thread::spawn(move || {
        let first = opencode_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("the first Escape");
        assert_eq!(first, b"\x1b".to_vec());
        // Armed, and still at work: nothing is said yet.
        let second = opencode_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("a second Escape: one only arms OpenCode");
        let since_asked = asked.elapsed();
        assert_eq!(second, b"\x1b".to_vec(), "the second press is an Escape of its own and not a longer write");
        assert!(since_asked >= gap, "the second Escape came {since_asked:?} after Stop was asked for, and the first was written after that: two in one breath are Alt+Esc");
        s2.say_test_pane(2, AgentState::Done, Some("opencode"), Some("Interrupted"));
        assert!(opencode_rx.recv_timeout(Duration::from_millis(600)).is_err(), "and no third press");
    });
    let after = interrupt_pane_and_wait(&mut line, 2, Some(1), Some(Duration::from_secs(4))).unwrap();
    stand_in.join().unwrap();
    assert_eq!(format_stop(&after), "done: Interrupted", "the answer of agent stop is what it was: the agent's state after the stop");

    // Another agent: ONE Escape, and then nothing.
    let s3 = server.clone();
    let one = std::thread::spawn(move || {
        assert_eq!(claude_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("one Escape"), b"\x1b".to_vec());
        s3.say_test_pane(3, AgentState::Done, Some("claude"), Some("Interrupted"));
        assert!(claude_rx.recv_timeout(Duration::from_millis(900)).is_err(), "a second write goes to no agent but OpenCode");
    });
    let after_one = interrupt_pane_and_wait(&mut line, 3, Some(1), Some(Duration::from_secs(2))).unwrap();
    one.join().unwrap();
    assert_eq!(format_stop(&after_one), "done: Interrupted");
}
