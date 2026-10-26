//! An input held for a busy pane (`cursio say --when idle`, `Server::held_inputs`) is never lost without a word (`fix92`, t2, backlog b232). A pane
//! keeps `INBOX_CAPACITY` (16) of them. The 17th used to be kept all the same, with the OLDEST thrown away and the sender told `Ok`, so a prompt
//! that was sent and thought to be waiting never reached the pane. Now the 17th is refused, in words that say what to do, and the 16 that wait stay
//! as they were, in the order they came.
//!
//! The panes are the server's test panes (no program, no terminal).

use super::*;

/// An agent that sends, and the agent it sends to (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const SENDER: u32 = 4300;
const BUSY: u32 = 4301;

/// A server with an agent at work in `BUSY`, and the keyboards of the two panes (what is typed into a pane arrives there).
fn busy_pane() -> (Arc<Server>, mpsc::Receiver<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
    let server = Server::new_test_server();
    let sender = server.add_test_pane(SENDER, None, "claude", None);
    let busy = server.add_test_pane(BUSY, None, "codex", None);
    server.say_test_pane(BUSY, AgentState::Working, Some("codex"), None);
    (server, sender, busy)
}

fn prompt(n: usize) -> HeldInput {
    HeldInput::Say { text: format!("msg-{n}"), enter: false }
}

/// What waits for `pane`, as the words of the prompts.
fn waiting(server: &Server, pane: u32) -> Vec<String> {
    lock(&server.held_inputs)
        .get(&pane)
        .map(|queue| {
            queue
                .iter()
                .map(|held| match held {
                    HeldInput::Say { text, .. } => text.clone(),
                    HeldInput::Keys { keys } => keys.join(" "),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_seventeenth_held_prompt_is_refused_in_words_and_the_sixteen_that_wait_stay_in_the_order_they_came() {
    let (server, _sender, busy) = busy_pane();
    let now = Instant::now();
    let send = |n: usize| server.gate_input(BUSY, Some(SENDER), true, false, prompt(n), now);

    for n in 1..=INBOX_CAPACITY {
        assert_eq!(send(n), InputDecision::HoldUntilIdle, "prompt {n} is held");
    }
    // The 17th and the 18th: refused, each time, and in words that name the limit and say how to go on.
    for n in [INBOX_CAPACITY + 1, INBOX_CAPACITY + 2] {
        let InputDecision::Refuse(said) = send(n) else { panic!("prompt {n} is more than the pane keeps, and must be refused") };
        assert!(
            said.starts_with("refused:")
                && said.contains(&format!("pane {BUSY}"))
                && said.contains("16")
                && said.contains("wait for it to be idle")
                && said.contains("without `--when idle`"),
            "{said}"
        );
    }
    // None was thrown away: the first 16 are there, in order, and the two that were refused are not.
    let expected: Vec<String> = (1..=INBOX_CAPACITY).map(|n| format!("msg-{n}")).collect();
    assert_eq!(waiting(&server, BUSY), expected);
    assert!(busy.try_recv().is_err(), "none was typed into the busy pane");

    // The pane is idle again: what waited is typed in the order it came, the first of them first.
    server.say_test_pane(BUSY, AgentState::Done, Some("codex"), None);
    for text in &expected {
        assert_eq!(busy.try_recv(), Ok(text.clone().into_bytes()), "typed in order");
    }
    assert!(busy.try_recv().is_err(), "and nothing else");
    assert!(waiting(&server, BUSY).is_empty());
}

#[test]
fn a_full_inbox_touches_no_other_pane_nor_a_send_without_when_idle_and_room_comes_back_when_it_is_emptied() {
    let (server, _sender, busy) = busy_pane();
    let now = Instant::now();
    let send = |n: usize| server.gate_input(BUSY, Some(SENDER), true, false, prompt(n), now);
    for n in 1..=INBOX_CAPACITY {
        assert_eq!(send(n), InputDecision::HoldUntilIdle);
    }
    // Another pane's inbox is its own: the sender may still hold prompts for a pane that is not full.
    let _other_keyboard = server.add_test_pane(4302, None, "codex", None);
    server.say_test_pane(4302, AgentState::Working, Some("codex"), None);
    assert_eq!(server.gate_input(4302, Some(SENDER), true, false, prompt(1), now), InputDecision::HoldUntilIdle);
    assert_eq!(waiting(&server, 4302), ["msg-1"]);
    // Without `--when idle` a full inbox is not asked: a prompt for a busy pane is sent at once, as it always was (and so it is not refused here).
    assert_eq!(server.gate_input(BUSY, Some(SENDER), false, false, prompt(99), now), InputDecision::Send);
    assert_eq!(waiting(&server, BUSY).len(), INBOX_CAPACITY, "the 16 are as they were");
    // The held ones are typed when the pane is idle, and then there is room again.
    server.say_test_pane(BUSY, AgentState::Done, Some("codex"), None);
    while busy.try_recv().is_ok() {}
    server.say_test_pane(BUSY, AgentState::Working, Some("codex"), None);
    assert_eq!(send(17), InputDecision::HoldUntilIdle, "the inbox was emptied, so the next one is held");
}
