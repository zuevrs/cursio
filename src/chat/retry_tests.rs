//! omp waits to ask the provider again when a request failed, and says so as a thought in brackets (`omp_rpc::RetryNotice`): the log keeps no
//! thought of it and holds it as `ChatLog::retry` instead, for the working line of the Thread (`chat_ui::view_strips`). What is read as a
//! notice and the words of the line are in `acp/tests/omp_retry_line.rs`; here is what the log does with one.

use super::*;

/// The chunk of the real wait of 2026-10-23: a limit of requests, 30 s, the first of ten tries.
const REAL: &str = "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests\nRate limit reached for requests (type=1302)]\n";

const LIMITED: &str = "The provider is limiting requests. Trying again in 30 s (1 of 10).";

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

/// A turn that has begun and is at work: his message, and nothing else yet.
fn at_work() -> ChatLog {
    let mut log = ChatLog::default();
    for event in [Event::User { text: "one word".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }] {
        log.apply(event);
    }
    log
}

fn thoughts(log: &ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let Item::Thought(text) = item { Some(text.clone()) } else { None }).collect()
}

fn line_of(log: &ChatLog) -> Option<String> {
    log.retry.as_ref().map(|notice| notice.line())
}

#[test]
fn the_whole_chunk_of_the_notice_is_the_wait_of_the_turn_and_no_thought() {
    let mut log = at_work();
    assert!(!log.describe().iter().any(|line| line.starts_with("retry")), "a turn that waits for nothing says nothing: {:?}", log.describe());
    log.apply(thought(REAL));
    assert_eq!(line_of(&log).as_deref(), Some(LIMITED));
    assert!(thoughts(&log).is_empty(), "{:?}", log.items);
    assert_eq!(log.items.len(), 1, "his message, and nothing else: {:?}", log.items);
    assert!(log.describe().contains(&format!("retry: {LIMITED}")), "a script reads it: {:?}", log.describe());
    assert!(log.working.is_some(), "the turn goes on: it is still at work, and waits");
}

#[test]
fn a_thought_that_speaks_of_a_retry_stays_a_thought() {
    for text in [
        "I think it will be Retrying (1/3) in 5ms: soon, so I wait.",
        "[Retrying (1/3) in 5ms: rate limit] is what it said, and I went on.",
        "Retrying (1/10) in 30000ms: 429 Rate limit",
        "[Retrying soon]",
        "\n[Retry #1 succeeded]\n",
    ] {
        let mut log = at_work();
        log.apply(thought(text));
        assert_eq!(log.retry, None, "{text:?}");
        assert_eq!(thoughts(&log), vec![text.to_string()], "{text:?} is a thought of the agent");
    }
}

#[test]
fn a_reason_that_is_not_429_says_that_the_provider_did_not_answer() {
    let mut log = at_work();
    log.apply(thought("\n[Retrying (3/10) in 8000ms: 529 overloaded_error: Overloaded]\n"));
    assert_eq!(line_of(&log).as_deref(), Some("The provider did not answer. Trying again in 8 s (3 of 10)."));
    assert_eq!(log.retry.as_ref().and_then(|notice| notice.why()).as_deref(), Some("529 overloaded_error: Overloaded"), "the tooltip");
    assert!(thoughts(&log).is_empty());
}

#[test]
fn the_tenth_of_ten_says_ten_of_ten() {
    let mut log = at_work();
    log.apply(thought("\n[Retrying (10/10) in 30000ms: 429 Rate limit reached for requests]\n"));
    assert_eq!(line_of(&log).as_deref(), Some("The provider is limiting requests. Trying again in 30 s (10 of 10)."));
}

#[test]
fn a_later_notice_takes_the_place_of_the_one_before_it_and_adds_no_thought() {
    let mut log = at_work();
    log.apply(thought(REAL));
    log.apply(thought("\n[Retrying (2/10) in 30000ms: 429 Rate limit reached for requests]\n"));
    assert_eq!(line_of(&log).as_deref(), Some("The provider is limiting requests. Trying again in 30 s (2 of 10)."));
    assert!(thoughts(&log).is_empty());
    // Told to a window that came late as the one chunk that they were kept as (`Telling::keep_one`), it is the same wait: the later.
    let mut late = at_work();
    late.apply(thought(&format!("{REAL}{}", "\n[Retrying (2/10) in 30000ms: 429 Rate limit reached for requests]\n")));
    assert_eq!(line_of(&late), line_of(&log));
    assert!(thoughts(&late).is_empty());
}

#[test]
fn the_line_is_gone_when_the_agent_goes_on_by_a_word_a_tool_a_question_or_the_end() {
    let goes_on = [
        ("a word", Event::Said { text: "Hi.".into(), fresh: true }),
        ("a thought of its own", thought("**Planning**\n\nNow it answers.")),
        ("a tool that began", Event::ToolBegan { id: "t1".into(), title: "Read a.rs".into(), kind: "read".into(), parent: None, agent: None, args: None }),
        ("a tool that ended", Event::ToolEnded { id: "t1".into(), title: "Read a.rs".into(), ok: true, details: Vec::new(), stopped: false }),
        ("a plan", Event::Plan { steps: Vec::new() }),
        (
            "a question",
            Event::Ask { id: 1, what: AskKind::Permission, title: "cargo test".into(), details: Vec::new(), offers: vec!["Allow once".into()], shape: Shape::default() },
        ),
        ("the end of the turn", Event::Done { how: How::Fine, words: "done".into(), secs: 31 }),
        ("the end of the conversation", Event::Over),
        ("a note", Event::Note { text: "Retry #1 succeeded".into(), bad: false }),
        ("an error note", Event::Note { text: "Retry #10 failed: 429 Rate limit".into(), bad: true }),
        ("output of a tool", Event::Output { id: "t1".into(), lines: Vec::new() }),
        ("a message that begins the next turn", Event::User { text: "again".into(), queued: false, files: Vec::new() }),
        ("a turn that begins", Event::Started),
        ("a reset", Event::Reset),
    ];
    for (what, event) in goes_on {
        let mut log = at_work();
        log.apply(thought(REAL));
        assert!(log.retry.is_some(), "{what}: the wait was told");
        log.apply(event);
        assert_eq!(log.retry, None, "{what} is the agent going on, and the wait is over");
        assert!(!log.describe().iter().any(|line| line.starts_with("retry")), "{what}: {:?}", log.describe());
    }
}

#[test]
fn what_only_says_how_things_are_does_not_end_the_wait() {
    let quiet = [
        ("the clock of the turn", Event::Working { doing: Some("Reading".into()), secs: 31 }),
        ("the beat of the program", Event::Beat),
        ("the tab's own state", Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }),
        ("a todo list", Event::Todos { phases: Vec::new() }),
        ("the roster of subagents", Event::Subagents { items: Vec::new() }),
        ("a word of the footer", Event::Quiet { key: QuietKey::Undo, quiet: None }),
        ("what it can do", Event::Forkable { can: true }),
        ("what it takes", Event::Takes { image: true }),
        ("a message that waits behind the turn", Event::User { text: "and then".into(), queued: true, files: Vec::new() }),
    ];
    for (what, event) in quiet {
        let mut log = at_work();
        log.apply(thought(REAL));
        log.apply(event);
        assert_eq!(line_of(&log).as_deref(), Some(LIMITED), "{what} says nothing of the provider");
    }
}

#[test]
fn the_note_of_the_bridge_is_read_as_the_thought_is_and_the_note_that_ends_the_retries_stays_a_note() {
    let mut log = at_work();
    log.apply(Event::Note { text: "Retrying (1/3) in 1000ms: rate limit".into(), bad: false });
    assert_eq!(line_of(&log).as_deref(), Some("The provider is limiting requests. Trying again in 1 s (1 of 3)."));
    assert!(!log.items.iter().any(|item| matches!(item, Item::Note { .. })), "no row of notes: {:?}", log.items);
    // How it ended is still said as a note, and the line goes with it.
    log.apply(Event::Note { text: "Retry #1 succeeded".into(), bad: false });
    assert_eq!(log.retry, None);
    assert!(matches!(log.items.last(), Some(Item::Note { text, bad: false }) if text == "Retry #1 succeeded"), "{:?}", log.items);
    // A note that is told as an error is shown as one, whatever it says.
    let mut log = at_work();
    log.apply(Event::Note { text: "Retrying (1/3) in 1000ms: rate limit".into(), bad: true });
    assert_eq!(log.retry, None);
    assert!(matches!(log.items.last(), Some(Item::Note { bad: true, .. })), "{:?}", log.items);
}

#[test]
fn the_thinking_before_and_after_a_notice_is_one_thought_as_if_the_notice_was_never_in_it() {
    let mut log = at_work();
    log.apply(thought("Checking the files. "));
    log.apply(thought(REAL));
    assert_eq!(line_of(&log).as_deref(), Some(LIMITED));
    assert_eq!(thoughts(&log), vec!["Checking the files. ".to_string()], "nothing of the notice is in the fold");
    log.apply(thought("Then the tests."));
    assert_eq!(log.retry, None, "it thinks again, so the provider answered");
    assert_eq!(thoughts(&log), vec!["Checking the files. Then the tests.".to_string()]);
}

#[test]
fn a_notice_that_the_conversation_is_told_again_with_is_forgotten_by_the_reset_that_begins_it() {
    let mut log = at_work();
    log.apply(thought(REAL));
    log.apply(Event::Reset);
    assert_eq!(log.retry, None, "what is told again from the beginning tells its own wait, if there is one");
    assert!(log.items.is_empty());
}
