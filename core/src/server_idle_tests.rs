//! What an idle server asks of its panes. The watch of the panes calls `Server::flush_parent_inbox` for every pane every 0.7 s, and what a pane
//! waits for is read off its whole screen (`Pane::menu_on_screen`): with thirty idle panes that was most of the CPU a server used while nobody
//! used it (the speed study `research8_speed`, cost 2). A pane is asked only when something waits for it: a report of a helper to tell it, or
//! an input held for it (`--when idle`). The panes are the server's test panes (no program, no terminal); `SCREEN_READS` counts the screens read.

use super::*;

/// How many screens were read on this thread since the last `reset_reads`.
fn reads() -> usize {
    SCREEN_READS.with(std::cell::Cell::get)
}

fn reset_reads() {
    SCREEN_READS.with(|reads| reads.set(0));
}

/// A screen of an agent that asks its person to choose (`menu::find` reads it as a list).
const A_QUESTION: &str = " Run it?\r\n \u{2192} Yes\r\n   No\r\n\r\n \u{2191}\u{2193} navigate \u{b7} enter select \u{b7} esc cancel\r\n";

/// Thirty panes as an idle server finds them, each with some text on its screen: pane `n` is an agent that is done for `n % 5 == 1`, one that works
/// for 2, one that waits for its person for 3, and a plain shell for 4 and 0. Nothing was typed into any of them when this returns.
fn thirty_panes(server: &Server) -> Vec<mpsc::Receiver<Vec<u8>>> {
    (1..=30u32)
        .map(|id| {
            let process = if id % 5 == 4 || id % 5 == 0 { "zsh" } else { "claude" };
            let inputs = server.add_test_pane(id, None, process, None);
            server.feed_test_pane(id, "me@host project % ls\r\nCargo.toml  src\r\nme@host project % ");
            match id % 5 {
                1 => server.say_test_pane(id, AgentState::Done, Some("claude"), None),
                2 => server.say_test_pane(id, AgentState::Working, Some("claude"), None),
                3 => server.say_test_pane(id, AgentState::Waiting, Some("claude"), Some("Run the tests?")),
                _ => {}
            }
            inputs
        })
        .collect()
}

fn hold(server: &Server, pane: u32, text: &str) {
    lock(&server.held_inputs)
        .entry(pane)
        .or_default()
        .push_back(HeldInput::Say { text: text.into(), enter: false });
}

fn report(detail: &str) -> ChildReport {
    ChildReport {
        background: 0,
        child_pane: 99,
        child_name: "codex".into(),
        state: AgentState::Done,
        duration: Duration::from_secs(3),
        detail: detail.into(),
        at: Instant::now(),
        folder: None,
        said: None,
        wait: None,
    }
}

fn tell_later(server: &Server, pane: u32, detail: &str) {
    lock(&server.parent_reports).entry(pane).or_default().enqueue(report(detail));
}

#[test]
fn a_pass_over_thirty_idle_panes_reads_no_screen_and_types_nothing() {
    let server = Server::new_test_server();
    let inputs = thirty_panes(&server);
    // The counter is alive: asking a pane what it waits for does read its screen, and it sees that.
    reset_reads();
    let shell = server.pane(4).expect("pane 4");
    assert_eq!(shell.target_input_state(&lock(&shell.inner)), TargetInputState::Idle);
    assert_eq!(reads(), 1, "a read of a screen is counted");

    reset_reads();
    let now = Instant::now();
    for _pass in 0..3 {
        for id in 1..=30 {
            server.flush_parent_inbox(id, now);
            server.flush_held_inputs(id, now);
        }
    }
    assert_eq!(reads(), 0, "no pane is asked what it waits for while nothing waits for it");
    assert!(inputs.iter().all(|rx| rx.try_recv().is_err()), "and nothing is typed into any of them");
}

#[test]
fn an_input_held_for_a_pane_is_typed_once_it_is_idle_and_no_other_pane_is_asked() {
    let server = Server::new_test_server();
    let inputs = thirty_panes(&server);
    hold(&server, 4, "first");
    hold(&server, 4, "second");
    assert!(server.inputs_wait(4) && !server.inputs_wait(5));

    reset_reads();
    let now = Instant::now();
    for id in 1..=30 {
        server.flush_parent_inbox(id, now);
    }
    assert_eq!(reads(), 1, "only the pane that an input is held for is asked, and once");
    assert_eq!(inputs[3].try_recv(), Ok(b"first".to_vec()), "typed in the order they were held");
    assert_eq!(inputs[3].try_recv(), Ok(b"second".to_vec()));
    assert!(!server.inputs_wait(4), "what was typed is no longer held");
    for (at, rx) in inputs.iter().enumerate().filter(|(at, _)| *at != 3) {
        assert!(rx.try_recv().is_err(), "nothing was held for pane {}", at + 1);
    }
}

#[test]
fn an_input_held_for_a_pane_that_works_waits_or_shows_a_question_is_kept_and_not_typed() {
    let server = Server::new_test_server();
    let inputs = thirty_panes(&server);
    server.feed_test_pane(5, &format!("\x1b[2J\x1b[H{A_QUESTION}"));
    assert!(Pane::menu_on_screen(&lock(&server.pane(5).expect("pane 5").inner)), "the screen of pane 5 is a question");
    // 2 works, 3 waits for its person, 5 is a shell that shows a question, and the person of 9 (a shell) typed a moment ago.
    for id in [2, 3, 5, 9] {
        hold(&server, id, "later");
    }
    let now = Instant::now();
    lock(&server.pane(9).expect("pane 9").inner).last_human_key_at = Some(now);

    for id in [2, 3, 5, 9] {
        server.flush_held_inputs(id, now);
        assert!(server.inputs_wait(id), "the input held for pane {id} is still held");
        assert!(inputs[id as usize - 1].try_recv().is_err(), "and was not typed into pane {id}");
    }

    // Pane 2 finishes its turn: what was held for it is typed at once, as it was.
    server.say_test_pane(2, AgentState::Done, Some("claude"), None);
    assert_eq!(inputs[1].try_recv(), Ok(b"later".to_vec()));
    assert!(!server.inputs_wait(2));
    // Pane 9's person stopped typing for the cooldown: the next pass types it.
    server.flush_held_inputs(9, now + HUMAN_TYPING_COOLDOWN + Duration::from_secs(1));
    assert_eq!(inputs[8].try_recv(), Ok(b"later".to_vec()));
}

#[test]
fn a_report_that_waits_is_told_to_an_agent_that_is_done_and_only_that_agent_is_asked() {
    let server = Server::new_test_server();
    let inputs = thirty_panes(&server);
    tell_later(&server, 1, "the tests pass");
    assert!(server.reports_wait(1) && !server.reports_wait(6));

    reset_reads();
    let now = Instant::now() + Duration::from_secs(1);
    for id in 1..=30 {
        server.flush_parent_inbox(id, now);
    }
    assert_eq!(reads(), 1, "only the agent that a report waits for is asked, and once");
    let text = String::from_utf8_lossy(&inputs[0].try_recv().expect("the report is typed into pane 1")).into_owned();
    assert!(text.starts_with("[cursio] pane 99 (codex)") && text.contains("the tests pass"), "unexpected report: {text:?}");
    assert!(!server.reports_wait(1), "what was told is no longer waiting");
    for (at, rx) in inputs.iter().enumerate().skip(1) {
        assert!(rx.try_recv().is_err(), "no report waited for pane {}", at + 1);
    }
}

#[test]
fn a_report_for_an_agent_that_works_is_kept_and_told_when_it_is_done() {
    let server = Server::new_test_server();
    let inputs = thirty_panes(&server);
    tell_later(&server, 2, "found the bug");

    let now = Instant::now() + Duration::from_secs(1);
    for _pass in 0..3 {
        server.flush_parent_inbox(2, now);
    }
    assert!(server.reports_wait(2), "kept while its agent works");
    assert!(inputs[1].try_recv().is_err(), "and not typed into it");

    server.say_test_pane(2, AgentState::Done, Some("claude"), None);
    let text = String::from_utf8_lossy(&inputs[1].try_recv().expect("told as it is done")).into_owned();
    assert!(text.contains("found the bug"), "unexpected report: {text:?}");
    assert!(!server.reports_wait(2));
}

#[test]
fn a_pane_that_is_gone_or_has_nothing_waiting_is_let_be() {
    let server = Server::new_test_server();
    reset_reads();
    server.flush_parent_inbox(7, Instant::now());
    server.flush_held_inputs(7, Instant::now());
    assert_eq!(reads(), 0);
    // Something waits for a pane that is no longer there: it is not found, and nothing breaks.
    hold(&server, 7, "nobody");
    tell_later(&server, 7, "nobody");
    server.flush_parent_inbox(7, Instant::now());
    server.flush_held_inputs(7, Instant::now());
    assert_eq!(reads(), 0);
}
