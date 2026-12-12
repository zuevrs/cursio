//! A session of pi's forked at an answer of the agent (`_meta.jetbrains.air.fork` of `session/fork`, `acp::ForkPoint`). pi's `fork` goes BEFORE a message of the person, and the Thread names the
//! answer that the fork keeps up to, so the bridge finds that answer in what was said on the branch (`get_messages`), takes the message of the person that follows it from the list that pi gives
//! (`get_fork_messages`) and asks `fork` at its `entryId`. A stand-in of pi answers (`stand_in`); no real pi runs.

use super::stand_in::*;
use super::*;
use crate::chat;
use crate::chat_restart::fork_at;
use crate::sessions::Product;

const SOURCE: &str = "aaaaaaaa-1111-2222-3333-444444444444";
/// A session of pi's that the stand-in goes to: its file (a path, so that the folder of the person's sessions is never looked in).
const SOURCE_FILE: &str = "/pi/sessions/--work--/2026-12-10T10-00-00_aaaaaaaa-1111-2222-3333-444444444444.jsonl";

fn person(words: &str) -> Value {
    json!({"role": "user", "content": words})
}

fn agent(words: &str) -> Value {
    json!({"role": "assistant", "content": [{"type": "text", "text": words}]})
}

/// Four turns, the words of the person and the agent's answer to each; the second and the fourth answer are the very same words.
fn four_turns() -> Vec<Value> {
    vec![person("one"), agent("First."), person("two"), agent("Done."), person("three"), agent("Third."), person("four"), agent("Done.")]
}

/// The request to fork the session that pi is in at the answer `words`, the `occurrence`-th that has them, as the engine words it.
fn fork_at_answer(words: &str, occurrence: u64) -> Value {
    let hash = fork_at::fingerprint(words);
    json!({
        "sessionId": SOURCE,
        "cwd": "/work",
        "mcpServers": [],
        "_meta": {"jetbrains": {"air": {"fork": {"version": 1, "messageId": format!("text:{}", &hash[..16]), "messageFingerprint": format!("sha256:{hash}"), "messageOccurrence": occurrence}}}}
    })
}

/// A bridge whose program was started in the session, which holds the four turns.
fn in_the_session(history: Vec<Value>) -> Wire {
    let mut wire = Wire::started_in(SOURCE);
    wire.pi.history = history;
    wire
}

fn has(kinds: &[String], kind: &str) -> bool {
    kinds.iter().any(|one| one == kind)
}

#[test]
fn a_fork_at_an_answer_is_pis_fork_before_the_message_of_the_person_that_follows_it() {
    let mut wire = in_the_session(four_turns());
    wire.asks(2, "session/fork", fork_at_answer("First.", 1));
    let kinds = wire.kinds();
    assert!(has(&kinds, "get_messages") && has(&kinds, "get_fork_messages"), "pi is asked what was said and which messages it lists: {kinds:?}");
    assert!(!has(&kinds, "clone"), "the whole branch is not what is made: {kinds:?}");
    let forks = wire.commands_of("fork");
    assert_eq!(forks.len(), 1, "{kinds:?}");
    assert_eq!(forks[0]["entryId"], entry_of(1), "the message that follows the first answer is the second of the person");
    let at = kinds.iter().position(|kind| kind == "fork").expect("a fork");
    let mut rest = kinds[at + 1..].to_vec();
    rest.sort();
    assert_eq!(
        rest,
        ["get_available_models", "get_available_thinking_levels", "get_commands", "get_session_stats", "get_state"],
        "what opens a session, once each, and no messages: what was said is in the window already"
    );
    let opened = wire.answer(2).expect("an answer").expect("a session");
    assert_eq!(opened["sessionId"], FORKED, "the Thread goes on in the session that pi went to, not in the one it was asked to fork");
    assert_eq!(wire.pi.session, FORKED);
    assert_eq!(wire.pi.history, vec![person("one"), agent("First.")], "the session holds what came before that message and nothing after it");
}

#[test]
fn answers_with_the_same_words_are_told_apart_by_which_of_them_is_named() {
    // The first `Done.` is followed by the person's third message.
    let mut first = in_the_session(four_turns());
    first.asks(2, "session/fork", fork_at_answer("Done.", 1));
    assert_eq!(first.commands_of("fork")[0]["entryId"], entry_of(2));
    assert_eq!(first.pi.history.len(), 4, "{:?}", first.pi.history);
    // The second is the last answer of the branch: no message of the person follows, so the branch ends there and all of it is the fork.
    let mut second = in_the_session(four_turns());
    second.asks(2, "session/fork", fork_at_answer("Done.", 2));
    assert!(second.commands_of("fork").is_empty(), "{:?}", second.kinds());
    assert_eq!(second.commands_of("clone").len(), 1, "{:?}", second.kinds());
    assert_eq!(second.answer(2).expect("an answer").expect("a session")["sessionId"], CLONED);
    assert_eq!(second.pi.history.len(), 8, "nothing is cut away");
    // Which of them is counted from the first: a third answer with those words is none.
    let mut third = in_the_session(four_turns());
    third.asks(2, "session/fork", fork_at_answer("Done.", 3));
    assert_eq!(third.answer(2).expect("an answer").expect_err("refused").message, NO_SUCH_MESSAGE);
}

#[test]
fn messages_of_the_person_with_the_same_words_are_told_apart_by_their_place() {
    let mut wire = in_the_session(vec![person("go on"), agent("A."), person("go on"), agent("B."), person("go on"), agent("C.")]);
    wire.asks(2, "session/fork", fork_at_answer("B.", 1));
    assert_eq!(wire.commands_of("fork")[0]["entryId"], entry_of(2), "the third `go on` follows `B.`");
    assert_eq!(wire.pi.history.len(), 4);
}

#[test]
fn a_branch_that_pi_compacted_is_read_from_its_end() {
    // pi lists a message of the person that it no longer has in what was said: the same words stand before the ones that are told, and the place of the message is counted from the end of both.
    let mut wire = in_the_session(vec![person("go on"), agent("A."), person("go on"), agent("B.")]);
    wire.pi.compacted_away = vec!["go on".to_string()];
    wire.asks(2, "session/fork", fork_at_answer("A.", 1));
    assert_eq!(wire.commands_of("fork")[0]["entryId"], entry_of(2), "the second `go on` that is told, which is the third that pi lists");
    assert_eq!(wire.pi.history, vec![person("go on"), agent("A.")]);
}

#[test]
fn the_text_blocks_of_one_message_of_the_agent_are_one_answer_and_a_call_after_them_is_kept() {
    let said = json!({"role": "assistant", "content": [{"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "Let me "}, {"type": "text", "text": "look."}, {"type": "toolCall", "id": "t1", "name": "ls", "arguments": {}}]});
    let result = json!({"role": "toolResult", "toolCallId": "t1", "toolName": "ls", "content": [{"type": "text", "text": "a b"}], "isError": false});
    let mut wire = in_the_session(vec![person("list"), said, result, agent("Two files."), person("next"), agent("Fine.")]);
    wire.asks(2, "session/fork", fork_at_answer("Let me look.", 1));
    assert_eq!(wire.commands_of("fork")[0]["entryId"], entry_of(1), "the answer is the joined text, and the next message of the person is the one before which pi forks");
    assert_eq!(wire.pi.history.len(), 4, "the call, its result and the rest of the turn are kept: pi can only fork between turns");
}

#[test]
fn a_fork_of_another_session_goes_to_it_first_and_is_placed_there() {
    let mut wire = Wire::new();
    wire.pi.history = four_turns();
    wire.asks(2, "session/fork", json!({"sessionId": SOURCE_FILE, "cwd": "/work", "mcpServers": [], "_meta": fork_at_answer("First.", 1)["_meta"]}));
    let kinds = wire.kinds();
    assert_eq!(kinds[0], "switch_session", "pi goes to the session first: {kinds:?}");
    assert_eq!(wire.wrote[0]["sessionPath"], SOURCE_FILE);
    assert!(has(&kinds, "get_fork_messages") && has(&kinds, "fork") && !has(&kinds, "clone"), "{kinds:?}");
    assert_eq!(wire.answer(2).expect("an answer").expect("a session")["sessionId"], FORKED);
}

#[test]
fn an_answer_that_is_not_on_the_branch_is_refused_in_words_and_nothing_is_forked() {
    let mut wire = in_the_session(four_turns());
    let there = wire.pi.session.clone();
    wire.asks(2, "session/fork", fork_at_answer("Said by nobody.", 1));
    let refused = wire.answer(2).expect("an answer").expect_err("refused");
    assert_eq!((refused.code, refused.message.as_str()), (-32602, NO_SUCH_MESSAGE));
    let kinds = wire.kinds();
    assert!(!has(&kinds, "fork") && !has(&kinds, "clone"), "{kinds:?}");
    assert_eq!(wire.pi.session, there, "pi is in the session it was in, and the Thread with it");
    assert_eq!(wire.pi.history.len(), 8);
    assert_eq!(wire.answers(2), 1, "the request is answered once");
}

#[test]
fn a_message_that_pi_does_not_list_is_no_place_to_fork_and_an_older_pi_is_refused_in_its_words() {
    let said = four_turns();
    let listed = |texts: &[&str]| -> Vec<Value> { texts.iter().enumerate().map(|(at, text)| json!({"entryId": entry_of(at), "text": text})).collect() };
    let hash = fork_at::fingerprint("First.");
    // The list has the message that follows the answer, and it is the one before which pi forks.
    assert_eq!(place(&said, &listed(&["one", "two", "three", "four"]), &hash, 1), Placed::Before(entry_of(1)));
    // The list lacks it (a pi that lists less than it was told), or lists other words: nothing is forked, where the wrong message would keep more or less than the person cut.
    assert_eq!(place(&said, &listed(&["one", "three", "four"]), &hash, 1), Placed::Nowhere);
    assert_eq!(place(&said, &listed(&[]), &hash, 1), Placed::Nowhere);
    // The words are compared as pi lists them, without the blanks round them.
    assert_eq!(place(&said, &listed(&["one", "  two\n", "three", "four"]), &hash, 1), Placed::Before(entry_of(1)));
    // An answer that is on no branch is nowhere, whatever the list says, and an occurrence of none is no answer.
    assert_eq!(place(&said, &listed(&["one", "two"]), &fork_at::fingerprint("Never."), 1), Placed::Nowhere);
    assert_eq!(place(&said, &listed(&["one", "two"]), &hash, 0), Placed::Nowhere);
    // A pi that does not know the command says so in its own words, and that is what the Thread is told.
    let mut older = in_the_session(four_turns());
    older.pi.refuses.insert("get_fork_messages".into(), "Unknown command: get_fork_messages".into());
    older.asks(2, "session/fork", fork_at_answer("First.", 1));
    assert_eq!(older.answer(2).expect("an answer").expect_err("refused").message, "Unknown command: get_fork_messages");
    assert!(!has(&older.kinds(), "fork") && !has(&older.kinds(), "clone"), "{:?}", older.kinds());
}

#[test]
fn a_fork_that_pi_refuses_or_an_extension_cancels_is_refused_in_words_and_the_thread_stays_where_it_was() {
    let mut refused = in_the_session(four_turns());
    let there = refused.pi.session.clone();
    refused.pi.refuses.insert("fork".into(), "Invalid entry ID for forking".into());
    refused.asks(2, "session/fork", fork_at_answer("First.", 1));
    assert_eq!(refused.answer(2).expect("an answer").expect_err("refused").message, "Invalid entry ID for forking");
    assert_eq!(refused.pi.session, there);
    // An extension that cancels the fork.
    let mut cancelled = in_the_session(four_turns());
    cancelled.pi.cancels.insert("fork".into());
    cancelled.asks(2, "session/fork", fork_at_answer("First.", 1));
    assert_eq!(cancelled.answer(2).expect("an answer").expect_err("refused").message, "pi did not fork at that message");
    assert_eq!(cancelled.pi.session, there);
    assert_eq!(cancelled.pi.history.len(), 8);
    assert!(!has(&cancelled.kinds(), "get_state"), "no session is opened over a fork that was cancelled: {:?}", cancelled.kinds());
    // A failure of what is asked to place the fork ends it too, in pi's words.
    let mut failing = in_the_session(four_turns());
    failing.pi.refuses.insert("get_messages".into(), "Cannot read the session".into());
    failing.asks(2, "session/fork", fork_at_answer("First.", 1));
    assert_eq!(failing.answer(2).expect("an answer").expect_err("refused").message, "Cannot read the session");
    assert_eq!(failing.answers(2), 1, "and once, though the other answer comes after it");
}

#[test]
fn a_point_that_cannot_be_read_is_refused_and_is_never_a_fork_of_the_whole_branch() {
    let hash = "a".repeat(64);
    for fork in [
        json!({"version": 1, "messageId": "text:x"}),
        json!({"version": 1, "messageFingerprint": "sha256:abc", "messageOccurrence": 1}),
        json!({"version": 1, "messageFingerprint": format!("sha256:{hash}"), "messageOccurrence": 0}),
        json!({"version": 1, "messageFingerprint": format!("sha256:{}", "g".repeat(64)), "messageOccurrence": 1}),
        json!({"version": 1, "messageFingerprint": format!("sha256:{hash}")}),
    ] {
        let mut wire = in_the_session(four_turns());
        wire.asks(2, "session/fork", json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": [], "_meta": {"jetbrains": {"air": {"fork": fork}}}}));
        assert!(wire.answer(2).expect("an answer").is_err(), "{fork}");
        assert!(wire.kinds().is_empty(), "nothing is asked of pi for a message that cannot be named: {:?}", wire.kinds());
    }
}

#[test]
fn a_fork_with_no_point_is_still_the_clone_of_the_whole_branch() {
    for params in [
        json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": []}),
        json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": [], "_meta": {"jetbrains": {"air": {}}}}),
        json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": [], "_meta": {"jetbrains": {"air": {"fork": null}}}}),
    ] {
        let mut wire = in_the_session(four_turns());
        wire.asks(2, "session/fork", params.clone());
        let kinds = wire.kinds();
        assert_eq!(kinds[0], "clone", "{params}: {kinds:?}");
        assert!(!has(&kinds, "get_fork_messages") && !has(&kinds, "fork"), "{kinds:?}");
        assert_eq!(wire.answer(2).expect("an answer").expect("a session")["sessionId"], CLONED);
        assert_eq!(wire.pi.history.len(), 8, "the whole branch");
    }
}

#[test]
fn the_engine_names_the_answer_in_words_that_the_bridge_reads_and_the_thread_goes_on_in_the_session_pi_went_to() {
    let point = ForkPoint { fingerprint: fork_at::fingerprint("First."), occurrence: 1 };
    let mut rig = Rig::forking_at(SOURCE_FILE, point);
    rig.pi.history = four_turns();
    rig.up();
    let kinds = rig.kinds();
    assert_eq!(kinds[0], "switch_session", "{kinds:?}");
    let forks = rig.commands_of("fork");
    assert_eq!(forks.len(), 1, "the point of the request is what the engine writes: {kinds:?}");
    assert_eq!(forks[0]["entryId"], entry_of(1));
    assert_eq!(kinds.iter().filter(|kind| *kind == "get_messages").count(), 1, "the session that was made is not read back for what was said in it: the rows are in the window already ({kinds:?})");
    let told = rig.talk.heard();
    let hello = told.iter().find_map(|event| match event {
        chat::Event::Hello { session, .. } => session.clone(),
        _ => None,
    });
    assert_eq!(hello.as_deref(), Some(FORKED), "{told:?}");
}

#[test]
fn the_card_says_that_pi_forks_at_an_answer_since_its_bridge_does() {
    assert!(Product::Pi.spec().session.fork_at_a_message);
}
