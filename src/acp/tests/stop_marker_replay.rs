//! b725: a stop that Claude Code wrote into its session file is no message of the person. Where the person stopped it, Claude Code keeps
//! `[Request interrupted by user]` (or `... for tool use`) as a message of the role `user`, and the adapter tells it again with the rest when the
//! session is loaded: the Thread, gone back to after the agent's own screen, showed it as the person's words, and a session that began with a stop
//! was named by it. The replay leaves it out, as it leaves out the wake report of a helper. Stand-in lines only, no real agent.

use super::*;

/// What a window reads when the adapter loads a session of these messages, in order: `("user", words)` for a message of the person and
/// `("agent", words)` for an answer.
fn loaded(lines: &[(&str, &str)]) -> chat::ChatLog {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for (at, (who, words)) in lines.iter().enumerate() {
        let update = if *who == "user" { user_said(&format!("m{at}"), words) } else { said(words) };
        in_session(&mut talk, "sess-9", update);
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    log
}

/// The words of the messages of the person in the Thread, in order.
fn the_person_said(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_stop_that_claude_wrote_into_its_session_is_not_shown_as_a_message_of_the_person() {
    let log = loaded(&[
        ("user", "fix the parser"),
        ("agent", "Looking at it."),
        ("user", "[Request interrupted by user]"),
        ("user", "now the tests"),
        ("agent", "Running them."),
        ("user", "[Request interrupted by user for tool use]"),
    ]);
    assert_eq!(the_person_said(&log), ["fix the parser", "now the tests"], "{:?}", log.describe());
    assert!(!log.describe().iter().any(|line| line.contains("interrupted")), "the stop is nowhere in the Thread: {:?}", log.describe());
    // What the agent said is where it was.
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Said(_))).count(), 2);
}

#[test]
fn a_session_that_begins_with_a_stop_has_no_stop_for_its_first_message() {
    let log = loaded(&[("user", "[Request interrupted by user]"), ("user", "what does it do?"), ("agent", "It parses.")]);
    assert_eq!(the_person_said(&log), ["what does it do?"], "the first message of the Thread is the first one that the person typed");
}

#[test]
fn words_that_only_mention_a_stop_are_a_message_and_stay() {
    let mention = "the line [Request interrupted by user] is what Claude Code writes where I press Escape";
    let more = "[Request interrupted by user] and then please go on";
    let other = "[Request interrupted by the weather]";
    let log = loaded(&[("user", mention), ("agent", "Yes."), ("user", more), ("user", other), ("user", "[Request interrupted by user]  \n")]);
    assert_eq!(the_person_said(&log), [mention, more, other], "only the whole line is the stop");
}

#[test]
fn only_the_whole_text_of_a_stop_is_one() {
    for marker in ["[Request interrupted by user]", "[Request interrupted by user for tool use]", "  [Request interrupted by user]\n"] {
        assert!(crate::sessions::is_stop_marker(marker), "{marker:?}");
    }
    for words in [
        "",
        "Request interrupted by user",
        "[Request interrupted]",
        "[Request interrupted by user] please go on",
        "I wrote [Request interrupted by user] myself",
        "[request interrupted by user]",
        "[Request interrupted by user]\n[Request interrupted by user]",
    ] {
        assert!(!crate::sessions::is_stop_marker(words), "{words:?}");
    }
    // The card of the sessions does not title a session by it either (it never did).
    assert_eq!(crate::sessions::title_of("[Request interrupted by user]"), None);
}
