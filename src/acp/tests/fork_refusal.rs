//! A fork that the agent refuses, or answers with no session: what the Thread does in its place, and what it says (`Engine::fork_may_begin_anew`). With no brief to begin from (`--prompt`) nothing is begun
//! and nothing is said to the agent: no message of Cursio's own stands in for a brief, and the session that was to be forked is left as it was. The person is told, and asking again is theirs. With a brief a
//! new session begins with those words and no others, and says so. A side never begins one. The agents here are stand-ins that answer what each test lets them.

use super::*;
use crate::vendors::session_actions::Action;

const SOURCE: &str = "sess-9";

/// The two words that an agent forks with: the protocol's own, and omp's.
const METHODS: [&str; 2] = ["session/fork", "unstable_forkSession"];

/// What an agent that forks says it can do, in the word that it forks with.
fn forks_with(method: &str) -> Value {
    let word = if method == "session/fork" { "fork" } else { method };
    json!({"loadSession": true, "sessionCapabilities": {word: {}}})
}

/// The answers that a fork is refused with, and what each says: the agent has no such method, it fails in words of its own, and it makes no session (an empty id, and none at all).
fn refusals() -> Vec<(&'static str, Value)> {
    vec![
        ("no such method", json!({"error": {"code": -32601, "message": "Method not found"}})),
        ("words of its own", json!({"error": {"code": -32603, "message": "ACP session cannot be forked before it is persisted: sess-9"}})),
        ("an empty id", json!({"result": {"sessionId": ""}})),
        ("no id", json!({"result": {}})),
    ]
}

/// A Thread that is asked to fork `SOURCE` (with `set` changing what it is started with), whose agent forks with `method` and answers the fork with `refusal`.
fn refused(method: &str, set: impl FnOnce(&mut Options), refusal: &Value) -> Talk {
    let mut options = Options { fork: Some(SOURCE.into()), ..chatty() };
    set(&mut options);
    let mut talk = Talk::new(options);
    up_with(&mut talk, forks_with(method));
    assert_eq!(talk.sent_methods(), ["initialize", method], "the fork is what is asked for first");
    assert_eq!(talk.sent[1]["params"]["sessionId"], SOURCE, "of the session that was named");
    let mut answer = json!({"jsonrpc": "2.0", "id": talk.sent[1]["id"].clone()});
    for (key, value) in refusal.as_object().expect("an answer") {
        answer[key] = value.clone();
    }
    talk.hears(answer);
    talk
}

/// What a Thread tells its window that went wrong.
fn bad(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect()
}

/// How many times the window was told that the agent refused the fork, and what the last word of it says was refused.
fn refusals_told(told: &[chat::Event]) -> (usize, Vec<Action>) {
    let said = |event: &chat::Event| match event {
        chat::Event::Declared { said } => Some(said.clone()),
        _ => None,
    };
    let count = told.iter().filter_map(said).filter(|said| said.refuses(Action::Fork)).count();
    (count, told.iter().rev().find_map(said).map(|said| said.refused).unwrap_or_default())
}

#[test]
fn a_fork_that_the_agent_refuses_with_no_brief_to_begin_from_begins_nothing_and_says_nothing_to_the_agent() {
    for method in METHODS {
        for (how, refusal) in refusals() {
            let mut talk = refused(method, |_| {}, &refusal);
            let told = talk.heard();
            let what = format!("{method}, {how}: {told:?}");
            assert_eq!(talk.sent_methods(), ["initialize", method], "no session is begun in its place and nothing is said to the agent: {what}");
            assert!(bad(&told).iter().any(|words| words.starts_with("no session: ")), "the Thread says that no session was made: {what}");
            if how == "no such method" {
                assert!(bad(&told).iter().any(|words| words.contains("no way to fork a session")), "and what was asked, where the agent's own words name none: {what}");
            }
            assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "no chat is up: {what}");
            assert!(!talk.plain().contains("Continue from session"), "no message of Cursio's own stands in the fork's place: {}", talk.plain());
            assert_eq!(talk.exit, None, "the program stays for the window to say why: {what}");
            // What the person types meanwhile is not said to an agent that has no session of theirs.
            talk.says(chat::Input::Say { text: "carry on".into(), files: vec![] });
            assert_eq!(talk.sent_methods(), ["initialize", method], "{what}");
        }
    }
}

#[test]
fn a_fork_that_the_agent_refuses_with_a_brief_begins_a_new_session_that_is_told_the_brief_and_nothing_else() {
    let brief = "Brief of sess-9";
    for method in METHODS {
        for (how, refusal) in refusals() {
            let mut talk = refused(method, |options| options.prompt = Some(brief.into()), &refusal);
            let what = format!("{method}, {how}");
            assert_eq!(talk.sent_methods(), ["initialize", method, "session/new"], "a new session is begun in its place: {what}");
            let began = talk.sent[2]["id"].clone();
            talk.hears(json!({"jsonrpc": "2.0", "id": began, "result": {"sessionId": "sess-new"}}));
            assert_eq!(prompts_sent(&talk), [brief], "the words that came along are the first and the only: {what}");
            assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-new", "{what}");
            let told = talk.heard();
            assert!(bad(&told).is_empty(), "it is a Thread that works: {what}: {told:?}");
            let says_so = |event: &chat::Event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("starts a new session with what was said before"));
            assert!(told.iter().any(says_so), "the person is told that no fork was made: {what}: {told:?}");
        }
    }
}

#[test]
fn a_fork_that_the_agent_has_no_method_for_is_told_as_refused_once_and_a_fork_that_failed_in_other_words_is_not() {
    for method in METHODS {
        for brief in [None, Some("Brief of sess-9")] {
            let mut talk = refused(method, |options| options.prompt = brief.map(str::to_string), &refusals()[0].1);
            let told = talk.heard();
            assert_eq!(refusals_told(&told), (1, vec![Action::Fork]), "{method}, brief {brief:?}: told once, and not again: {told:?}");
            for (how, refusal) in refusals().into_iter().skip(1) {
                let mut talk = refused(method, |options| options.prompt = brief.map(str::to_string), &refusal);
                let told = talk.heard();
                assert_eq!(refusals_told(&told), (0, Vec::new()), "{method}, {how}: the agent has the method, so nothing is said of the agent: {told:?}");
            }
        }
    }
}

#[test]
fn a_side_whose_fork_the_agent_refuses_begins_no_session_of_its_own_even_with_words_to_begin_with() {
    for method in METHODS {
        for (how, refusal) in refusals() {
            let mut talk = refused(
                method,
                |options| {
                    options.side = Some(("mode".into(), "plan".into()));
                    options.prompt = Some("Brief of sess-9".into());
                },
                &refusal,
            );
            let told = talk.heard();
            let what = format!("{method}, {how}: {told:?}");
            assert_eq!(talk.sent_methods(), ["initialize", method], "a side that is refused is no session of its own: it would not read only: {what}");
            assert!(!bad(&told).is_empty(), "the side says that it could not begin: {what}");
            assert_eq!(talk.exit, None, "{what}");
        }
    }
}
