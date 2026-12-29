//! What a Thread makes of the two answers that Hermes Agent's `session/fork` can give: a session that it made, and an empty id.
//!
//! The card says that its protocol forks (`ForkOnScreen::Acp`: a real Hermes Agent 0.23.2 made another session of one that a protocol run began and of one that its own screen began), so a row of a session that is
//! over offers Fork, and the line that it types is `cursio acp --fork ID -- hermes acp` with no first message of its own (`vendors/hermes_tests/door.rs`). This file holds what the Thread that line starts does with
//! what Hermes answers. The Thread is begun from that line itself, cut into words and read by the program's own `parse_args`, and the words of Hermes are the recording of its handshake (`traces/hermes`, a real Hermes Agent's, as
//! `hermes_wire.rs` says): `loadSession`, and `sessionCapabilities` with `fork`, `list` and `resume`. No Hermes runs.
//!
//! What stood already and is not said again: `sessions.rs` has the empty id for an agent that says only `fork` (`an_empty_id_in_the_answer_to_a_fork_is_no_session_made_and_is_met_as_an_answer_with_no_id_is`) and
//! omp's fork that falls back to a new session (`omp_unstable_fork_session_is_invoked_when_advertised_and_falls_back_to_handoff_replay_on_failure`), and `hermes_wire.rs` has the fork of one session that is gone back to
//! (`a_hermes_session_is_forked_with_the_method_that_its_handshake_names_and_then_gone_back_to`). This file takes only where Hermes's wording differs: its whole handshake, the id of a session that its screen began
//! beside the id of a Thread's, the answer that has the shape of `session/new` with an empty id, and the two ways that answer is met (with no words to begin with, and with some). The words of the notes that the Thread
//! says are not pinned: which note it is, is told by what went to the agent.

use super::*;
use crate::sessions::Product;

/// The id of a session that a protocol run began (a Thread's) and the id of one that Hermes's own screen began (`hermes sessions list --source cli`), in the shape of the real ones, `local-` and 64 hex digits:
/// invented here, never copied from a person's own sessions.
const OF_A_THREAD: &str = "local-d3d2febd34ef7f155497605e8afef3164802f5d1e94905851bfb4769ea6abd96";
const OF_THE_SCREEN: &str = "local-2ccf1706bc18e477613ba9ce404bcbd6b2b505ad3f2dae4f5ed00ad075c7595c";

/// The session that a fork of either is, as Hermes would name it.
const MADE: &str = "local-89edba1ae3aca6f4ce0dfb96ff0fc8fc1f290055be8952cf751a8cc7cb230147";

/// The lines of the capture, one JSON object each: the first is the handshake and the second the answer to `session/new`.
fn capture() -> Vec<Value> {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces/hermes/hermes_read.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the capture {}: {why}", path.display()));
    raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The Thread that a row's Fork starts: the line that the row types (`Route::command`, which `fork_row` presses), cut into words and read as `cursio acp` reads its own, so that what is held here is what the window
/// asks for and not a copy of it. `brief` is a first message that is given with the fork, which the row's own line has none of.
pub(super) fn from_the_row(source: &str, brief: Option<&str>) -> Options {
    let line = crate::handoff::fork_route(Product::Hermes, None, source).and_then(|route| route.command(Product::Hermes, source)).expect("a row of Hermes that is over offers Fork");
    let words = crate::library::split_words(&line).expect("a line that reads");
    assert_eq!(&words[..2], ["$CURSIO_BIN", "acp"], "{line}");
    let parsed = parse_args(&words[2..], true, false, 80).expect("the program reads the line that the row types");
    assert_eq!(parsed.fork.as_deref(), Some(source), "{line}");
    assert_eq!(parsed.command, ["hermes", "acp"], "{line}");
    assert_eq!(parsed.prompt, None, "the line of a row has no first message: {line}");
    Options { chat: true, cwd: PathBuf::from("/work/project"), prompt: brief.map(str::to_string), ..parsed }
}

/// A Thread that a row's Fork started, with the handshake heard: the fork is what it has asked for.
fn forking(source: &str, brief: Option<&str>) -> Talk {
    let mut talk = Talk::new(from_the_row(source, brief));
    talk.ev(Ev::Start);
    talk.hears(capture()[0].clone());
    talk
}

/// What Hermes answers to `session/fork`: the shape of its answer to `session/new` (the options, the modes, the model and the provenance), with the id of the session that it made.
fn answer_with(id: &str) -> Value {
    let mut answer = capture()[1]["result"].clone();
    answer["sessionId"] = json!(id);
    answer
}

/// What a Thread tells its window that went wrong.
pub(super) fn bad_notes(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn a_session_that_hermes_made_of_either_kind_is_gone_back_to_by_its_own_id_and_what_is_said_next_goes_to_it() {
    for (kind, source) in [("a Thread's", OF_A_THREAD), ("the screen's", OF_THE_SCREEN)] {
        let mut talk = forking(source, None);
        // The fork of the session is asked for by its id, as `session/fork` and with nothing begun before it.
        assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "{kind}");
        let fork = talk.sent[1].clone();
        assert_eq!((&fork["params"]["sessionId"], &fork["params"]["cwd"]), (&json!(source), &json!("/work/project")), "{kind}");
        // Hermes answers as it answers `session/new`, with another id, and the handshake says that it goes back to a session: so it is gone back to, by that id, for what was said in it.
        talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": answer_with(MADE)}));
        assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/load"], "{kind}");
        assert_eq!(talk.sent[2]["params"]["sessionId"], MADE, "{kind}");
        in_session(&mut talk, MADE, user_said("m1", "remember the word PELICAN"));
        in_session(&mut talk, MADE, said("I will remember PELICAN."));
        let load = talk.sent[2]["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "remember the word PELICAN")), "{kind}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "I will remember PELICAN.")), "{kind}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == MADE)), "{kind}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{kind}: {told:?}");
        assert!(bad_notes(&told).is_empty(), "{kind}: {told:?}");
        // What is said next goes to the fork, and the session that it was made of is neither stopped nor closed.
        talk.says(chat::Input::Say { text: "go on".into(), files: Vec::new() });
        let prompt = talk.sent.last().unwrap();
        assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!(MADE)), "{kind}");
        assert!(talk.sent_methods().iter().all(|method| method != "session/cancel" && method != "session/close"), "{kind}: {:?}", talk.sent_methods());
    }
}

#[test]
fn an_empty_session_id_in_hermes_answer_is_no_fork_and_a_row_that_gave_no_words_to_begin_with_is_told_so_and_nothing_is_begun_in_its_place() {
    let mut talk = forking(OF_THE_SCREEN, None);
    let fork = talk.sent[1].clone();
    // Hermes answers as it answers `session/new`, with the id emptied: a session that it finds nothing to fork.
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": answer_with("")}));
    // The answer names no session, so none is gone back to (`session/load` of nothing), and none is begun in its place: the row asked for THAT session, and a new one with nothing of it in it is not that.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "{:?}", talk.sent);
    let told = talk.heard();
    assert_eq!(bad_notes(&told).len(), 1, "the Thread says why it is not up, once: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "no chat is up on an id that is none: {told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error), "the pane is told that it failed");
    assert_eq!(talk.exit, None, "the window shows why, and the program stays for the ways out that it offers");
}

#[test]
fn an_empty_session_id_in_hermes_answer_to_a_fork_that_has_words_to_begin_with_begins_a_new_session_with_them_and_the_person_is_told_it_is_no_fork() {
    let brief = "Carry on from the session that was forked: it is about the build";
    let mut talk = forking(OF_A_THREAD, Some(brief));
    let fork = talk.sent[1].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": answer_with("")}));
    // A new session is begun in the fork's place, and nothing is gone back to.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/new"], "{:?}", talk.sent);
    let began = talk.sent[2]["id"].clone();
    let new_session = capture()[1]["result"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": began, "result": new_session}));
    // The words that came with the fork go to that session as its first message.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/new", "session/prompt"], "{:?}", talk.sent);
    assert_eq!(talk.sent[3]["params"]["sessionId"], new_session["sessionId"]);
    assert!(prompts_sent(&talk).iter().any(|text| text.contains(brief)), "{:?}", prompts_sent(&talk));
    // The person is told that no fork was made: one note that is no error, in the conversation and on the terminal's screen alike, and it stays after the Thread is up.
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty(), "it is a Thread that works: {told:?}");
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    let screen = talk.plain();
    let said: Vec<&str> = log.items.iter().filter_map(|item| match item { chat::Item::Note { text, bad: false } if screen.contains(text.as_str()) => Some(text.as_str()), _ => None }).collect();
    assert_eq!(said.len(), 1, "one note says it: {:?}", log.items);
}
