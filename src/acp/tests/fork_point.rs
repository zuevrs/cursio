//! A Thread that is forked at one message of the agent (`--fork-point`, `chat_restart::fork_at`): the request that makes the fork says the message in the words of the AIR bridges
//! (`_meta.jetbrains.air.fork`, read from `session/fork` only), beside what the request carried already; the fork is not replayed, for the window put the rows up to that message in the Thread
//! before the program started; and a bridge that cannot place the message ends the Thread in words, where a fork of the whole session would keep what the person cut away. The adapter is a
//! stand-in: no test here starts a real agent, and the words of the bridge are those of its own page (`air-extensions.md`, "Session fork point").

use super::*;
use crate::chat_restart::fork_at;
use crate::sessions::Product;

const SOURCE: &str = "6f1e0b52-3c1d-4a53-9a57-0c33f4c2f001";
const MADE: &str = "0a1b2c3d-4e5f-4061-8a7b-9c0d1e2f3a4b";

fn the_point() -> ForkPoint {
    ForkPoint { fingerprint: fork_at::fingerprint("TWO"), occurrence: 2 }
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The Thread that the window starts for a fork at a message: the line that `fork_at::line` writes for the agent's chat, cut into words and read as `cursio acp` reads its own, so that what is held
/// here is what the window asks for and not a copy of it.
fn forking(product: Product) -> Options {
    let line = fork_at::line(&product.chat(Some(SOURCE)).expect("a chat line"), SOURCE, &the_point()).expect("a line for a fork at a message");
    let words = crate::library::split_words(&line).expect("a line that reads");
    assert_eq!(&words[..2], ["$CURSIO_BIN", "acp"], "{line}");
    let parsed = parse_args(&words[2..], true, false, 80).expect("the program reads the line that the window writes");
    Options { chat: true, cwd: PathBuf::from("/work/project"), ..parsed }
}

fn forks() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"fork": {}}})
}

fn the_fork_request(talk: &Talk) -> Value {
    talk.sent.iter().find(|line| line["method"] == "session/fork").unwrap_or_else(|| panic!("no session/fork was sent; sent: {:?}", talk.sent_methods())).clone()
}

/// Whether a request carries a fork point, the object that the bridges read: `initialize` has an `_meta.jetbrains.air` of its own (what Cursio can do), which is no point.
fn carries_a_point(line: &Value) -> bool {
    !line["params"]["_meta"]["jetbrains"]["air"]["fork"].is_null()
}

fn bad_notes(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn the_line_of_a_fork_at_a_message_is_read_by_the_program_as_a_fork_with_its_point() {
    let parsed = forking(Product::Claude);
    assert_eq!(parsed.fork.as_deref(), Some(SOURCE));
    assert_eq!(parsed.fork_at, Some(the_point()));
    assert_eq!(parsed.resume, None);
    assert_eq!(parsed.name.as_deref(), Some("Claude Code"));
}

#[test]
fn the_fork_request_names_the_message_in_the_words_of_the_bridge() {
    for product in [Product::Claude, Product::Codex] {
        let mut talk = Talk::new(forking(product));
        up_with(&mut talk, forks());
        let request = the_fork_request(&talk);
        assert_eq!(request["params"]["sessionId"], SOURCE, "{product:?}");
        // The id is one that no message has (the bridge reads the object only when it is not blank, and finds the message by the fingerprint when the id fits none: a real check of both bridges).
        let hash = fork_at::fingerprint("TWO");
        let expected = json!({"version": 1, "messageId": format!("text:{}", &hash[..16]), "messageFingerprint": format!("sha256:{hash}"), "messageOccurrence": 2});
        assert_eq!(request["params"]["_meta"]["jetbrains"]["air"]["fork"], expected, "{product:?}: {request}");
    }
}

#[test]
fn the_point_is_put_beside_what_the_request_carried_already_and_never_in_its_place() {
    let mut talk = Talk::new(Options { name: Some("claude".into()), ..forking(Product::Claude) });
    talk.engine.asks_thinking_summaries_by(|| true);
    talk.engine.delivers_by_argv();
    up_with(&mut talk, forks());
    let meta = the_fork_request(&talk)["params"]["_meta"].clone();
    assert_eq!(
        meta["claudeCode"],
        json!({"options": {"mcpServersDelivery": "argv", "settingsDelivery": "argv", "thinking": {"type": "adaptive", "display": "summarized"}}}),
        "{meta}"
    );
    assert_eq!(meta["jetbrains"]["air"]["fork"]["messageOccurrence"], 2, "{meta}");
}

#[test]
fn no_other_request_carries_the_point_and_a_fork_of_the_whole_session_has_none() {
    // A Thread that goes back to a session, or begins one, is told nothing of a point.
    let mut talk = Talk::new(Options { fork: None, fork_at: None, ..forking(Product::Claude) });
    up_with(&mut talk, forks());
    assert!(talk.sent_methods().iter().all(|method| method != "session/fork"), "{:?}", talk.sent_methods());
    assert!(!talk.sent.iter().any(carries_a_point), "{:?}", talk.sent);
    // A fork with no point is the whole session, as it was.
    let mut whole = Talk::new(Options { fork_at: None, ..forking(Product::Claude) });
    up_with(&mut whole, forks());
    assert!(!carries_a_point(&the_fork_request(&whole)), "{}", the_fork_request(&whole));
    // And a point that was set without a fork to make (a built Options: the line cannot say it) puts nothing in the request that begins a session.
    let mut new = Talk::new(Options { fork: None, ..forking(Product::Claude) });
    up_with(&mut new, forks());
    assert!(!new.sent.iter().any(carries_a_point), "{:?}", new.sent);
}

#[test]
fn a_fork_at_a_message_is_not_replayed_where_the_agent_could_go_back_to_it_and_the_next_words_go_to_it() {
    let mut talk = Talk::new(forking(Product::Claude));
    up_with(&mut talk, forks());
    let fork = the_fork_request(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": {"sessionId": MADE}}));
    // The agent loads sessions, and still no `session/load` is asked of the one that was made: its rows are in the window already.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "{:?}", talk.sent);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == MADE)), "{told:?}");
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    talk.says(chat::Input::Say { text: "go on from there".into(), files: Vec::new() });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!(MADE)));
    // The whole fork, with no point, is gone back to for what was said in it, as before.
    let mut whole = Talk::new(Options { fork_at: None, ..forking(Product::Claude) });
    up_with(&mut whole, forks());
    let fork = the_fork_request(&whole);
    whole.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": {"sessionId": MADE}}));
    assert_eq!(whole.sent_methods(), ["initialize", "session/fork", "session/load"], "{:?}", whole.sent);
}

#[test]
fn a_bridge_that_cannot_place_the_message_ends_the_thread_in_words_and_forks_nothing_else() {
    let mut talk = Talk::new(forking(Product::Codex));
    up_with(&mut talk, forks());
    let fork = the_fork_request(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "error": {"code": -32602, "message": "Invalid params: no message matches the fork point"}}));
    // Not a fork of the whole session, which keeps what the person cut away, and not a new session that knows nothing of it.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "{:?}", talk.sent);
    let told = talk.heard();
    let bad = bad_notes(&told);
    assert_eq!(bad.len(), 1, "the Thread says why it is not up, once: {told:?}");
    assert!(bad[0].contains("could not branch the session at that message") && bad[0].contains("no message matches the fork point"), "{bad:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
}

#[test]
fn the_word_is_read_with_its_rules_and_nothing_else_takes_it() {
    let point = format!("{}:2", "a".repeat(64));
    let parsed = parse_args(&args(&["--fork", SOURCE, "--fork-point", &point, "--", "agent"]), true, false, 80).expect("a fork at a message");
    assert_eq!((parsed.fork.as_deref(), parsed.fork_at.as_ref().map(ForkPoint::flag_word)), (Some(SOURCE), Some(point.clone())));
    // It names the message of a fork: with no fork, with a resume, with a side or with a list it is refused in words.
    for refused in [
        args(&["--fork-point", &point, "--", "agent"]),
        args(&["--resume", SOURCE, "--fork-point", &point, "--", "agent"]),
        args(&["--fork", SOURCE, "--fork-point", &point, "--side", "mode=plan", "--", "agent"]),
        args(&["--fork", SOURCE, "--fork-point", &point, "--list", "--", "agent"]),
    ] {
        let why = parse_args(&refused, true, false, 80).expect_err(&format!("{refused:?}"));
        assert!(why.contains("--fork-point") || why.contains("--fork") || why.contains("--resume") || why.contains("--list"), "{refused:?}: {why}");
    }
    // A word that is not a hash and a number is told what it should be.
    for bad in ["", "abc", "abc:1", &format!("{}:0", "a".repeat(64)), &format!("{}:x", "a".repeat(64)), &format!("{}:2", "g".repeat(64)), &format!("{}:2", "a".repeat(63))] {
        let why = parse_args(&args(&["--fork", SOURCE, "--fork-point", bad, "--", "agent"]), true, false, 80).expect_err(bad);
        assert!(why.contains("is not a message to fork at"), "{bad:?}: {why}");
    }
    assert!(parse_args(&args(&["--fork", SOURCE, "--fork-point"]), true, false, 80).expect_err("a word is wanted").contains("wants a value"));
}

#[test]
fn the_flag_word_and_its_reading_are_one_another_and_a_hash_is_kept_in_lower_case() {
    let point = ForkPoint { fingerprint: "ab".repeat(32), occurrence: 7 };
    assert_eq!(ForkPoint::from_flag_word(&point.flag_word()), Some(point));
    let upper = format!("{}:3", "AB".repeat(32));
    assert_eq!(ForkPoint::from_flag_word(&upper), Some(ForkPoint { fingerprint: "ab".repeat(32), occurrence: 3 }));
    assert_eq!(ForkPoint::from_flag_word("no-colon"), None);
}
