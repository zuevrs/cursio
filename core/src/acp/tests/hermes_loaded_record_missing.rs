//! What a Thread of Hermes Agent says of the writes and the patches of a session that it loads, on a computer that cannot read the database in which Hermes keeps what they put in.
//!
//! The replay of a write or a patch is the words of its end and none of the text (`hermes_written`), and the text is read from Hermes's own database by `sqlite3`: where either is not on the computer (Windows has no
//! `sqlite3`) the rows stay a file's name and no lines. The Thread says that once, in one note, when the session is up; the note stays (a quiet note told while the rows are loading is taken back by the `Hello`, so
//! the log is read here and not only the events). What the computer has is said to the card by `HereInTest`, so these tests give the same answers on every computer; the frames of the write and the patch are those of the
//! real run that `hermes_loaded_patch` has, and the loaded sessions of the recordings (`traces/hermes/hermes_resume.jsonl`, `traces/devin/devin_resume.jsonl`) are played with their own lines. The words of the note are
//! the card's and are not pinned: what is held is that they are said, once, with the session up, and that the card gives none where the record can be read or where nothing is bare.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::{HereInTest, VendorId};

const SESSION: &str = "local-2cecc65b633124384fba5de3678602537d7d3c7f4719b7ffb099c06c072bf6b0";
const WRITE: &str = "call_7b6df83e4ef54946a9c0d27a";
const PATCH: &str = "call_9f726ebf6fb54030a1a5e81c";
const FILE: &str = "/tmp/work/notes.txt";

/// The call as a loaded session tells it: the first words, then the end with a tick line, as the wire had them (the frames of `hermes_loaded_patch`).
fn replayed(id: &str, tool: &str, did: &str) -> [Value; 2] {
    [
        json!({
            "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("{tool}: {FILE}"), "kind": "edit", "locations": [{"path": FILE}],
            "content": [{"type": "content", "content": {"type": "text", "text": format!("Preparing {did} for {FILE}. Approval prompt shows the diff.")}}],
        }),
        json!({
            "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "kind": "edit",
            "content": [{"type": "content", "content": {"type": "text", "text": format!("\u{2705} {tool} completed for `{FILE}`\nFiles: `{FILE}`")}}],
        }),
    ]
}

/// A command that a loaded session tells again, with what it printed: a row that is no write, and not bare.
fn command() -> [Value; 2] {
    [
        json!({"sessionUpdate": "tool_call", "toolCallId": "call_ec1", "title": "terminal: ls", "kind": "execute", "content": []}),
        json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "call_ec1", "status": "completed", "kind": "execute",
            "content": [{"type": "content", "content": {"type": "text", "text": "notes.txt\n"}}],
        }),
    ]
}

/// The frames of a session of a write, a command and a patch, in the order that it told them.
fn writes_and_a_command() -> Vec<Value> {
    replayed(WRITE, "write_file", "write").into_iter().chain(command()).chain(replayed(PATCH, "patch", "replace edit")).collect()
}

/// The `n`th command of a long session that a loaded Thread tells again, with what it printed: like `command`, with a call of its own.
fn command_number(n: usize) -> [Value; 2] {
    let id = format!("call_ec{n}");
    [
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "terminal: ls", "kind": "execute", "content": []}),
        json!({
            "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "kind": "execute",
            "content": [{"type": "content", "content": {"type": "text", "text": "notes.txt\n"}}],
        }),
    ]
}

/// A Thread of the agent whose card is `vendor` that goes back to `session`: the session is asked for and nothing is told of it yet.
fn loading(vendor: VendorId, session: &str) -> Talk {
    let mut talk = Talk::new(Options { resume: Some(session.into()), ..thread_of(vendor) });
    up_with(&mut talk, json!({"loadSession": true}));
    assert!(talk.sent.iter().any(|sent| sent["method"] == "session/load"), "{vendor:?}: {:?}", talk.sent_methods());
    talk.heard();
    talk
}

/// The agent says that the session is loaded, and the window is told what it was told since the load was asked for.
fn loaded(talk: &mut Talk, result: Value) -> Vec<chat::Event> {
    let id = talk.sent.iter().rev().find(|sent| sent["method"] == "session/load").map(|sent| sent["id"].clone()).expect("the load was asked for");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    talk.heard()
}

/// What a window that was told all of this holds.
fn window_of(told: &[chat::Event]) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event.clone());
    }
    log
}

/// The words that the card of Hermes gives for a bare end of a write when the computer has `sqlite3` or none and the database or none.
fn card_says(sqlite3: bool, database: bool) -> Option<&'static str> {
    let _here = HereInTest::has(sqlite3, database);
    VendorId::Hermes.spec().acp_quirks.replayed_record_missing(&replayed(WRITE, "write_file", "write")[1])
}

/// How many notes of what the window was told say why the writes are a file's name, in either of the two wordings of the card.
fn said_why(told: &[chat::Event]) -> usize {
    let wordings = [card_says(false, true), card_says(true, false)];
    told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: false } if wordings.iter().flatten().copied().any(|words| text == crate::i18n::text(words)))).count()
}

/// The lines of a recording of a loaded session between the answer to `initialize` and the answer to `session/load`, and that answer's result: what the agent said of the session, as it said it.
fn recorded(name: &str) -> (Vec<Value>, Value) {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces").join(name);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the recording {}: {why}", path.display()));
    let mut lines = raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str::<Value>(line).expect("a line of JSON"));
    assert_eq!(lines.next().expect("the answer to initialize")["id"], 1, "{name}");
    let mut replay = Vec::new();
    for line in lines {
        if line.get("method").is_none() && line["id"] == 2 {
            return (replay, line["result"].clone());
        }
        replay.push(line);
    }
    panic!("the recording {name} has no answer to session/load")
}

/// The Thread of `vendor` that loads the session of the recording `name`, told its own lines with the session put to the Thread's, and then the frames `more`, and what its window was told.
fn played(vendor: VendorId, name: &str, more: Vec<Value>) -> Vec<chat::Event> {
    let (replay, result) = recorded(name);
    let mut talk = loading(vendor, SESSION);
    for mut line in replay {
        if line["params"]["sessionId"].is_string() {
            line["params"]["sessionId"] = json!(SESSION);
        }
        talk.hears(line);
    }
    for frame in more {
        in_session(&mut talk, SESSION, frame);
    }
    loaded(&mut talk, result)
}

/// The Thread of Hermes that loads a session of two writes and a command (the write, the command that listed the folder, the patch), and what its window was told.
fn told_of_a_session_with_writes() -> Vec<chat::Event> {
    let mut talk = loading(VendorId::Hermes, SESSION);
    in_session(&mut talk, SESSION, user_said("m1", "write notes.txt, then list the folder, then patch it"));
    for frame in writes_and_a_command() {
        in_session(&mut talk, SESSION, frame);
    }
    in_session(&mut talk, SESSION, said("Done."));
    loaded(&mut talk, json!({}))
}

#[test]
fn the_card_says_why_a_bare_write_stays_bare_only_where_the_database_cannot_be_read() {
    let no_program = card_says(false, true).expect("words where sqlite3 is not here");
    let no_database = card_says(true, false).expect("words where the database is not here");
    assert_eq!(card_says(false, false), Some(no_program), "the program that reads is what is missing first");
    assert_ne!(no_program, no_database, "each says what is missing");
    assert_eq!(card_says(true, true), None, "a database that can be read says nothing: a row that is bare then is bare for another reason");
}

#[test]
fn the_card_says_nothing_of_an_end_that_is_not_the_bare_end_of_a_write() {
    let _here = HereInTest::has(false, false);
    let card = VendorId::Hermes.spec().acp_quirks;
    let [began, ended] = replayed(WRITE, "write_file", "write");
    let [ran, printed] = command();
    let mut failed = ended.clone();
    failed["status"] = json!("failed");
    let mut with_a_diff = ended.clone();
    with_a_diff["content"] = json!([{"type": "diff", "path": FILE, "newText": "alpha\n"}]);
    assert!(card.replayed_record_missing(&ended).is_some(), "the end of a write that went well");
    for (what, frame) in [("its first words", &began), ("a command's first words", &ran), ("a command's end", &printed), ("a write that failed", &failed), ("an end that holds its diff", &with_a_diff)] {
        assert_eq!(card.replayed_record_missing(frame), None, "{what}");
    }
}

#[test]
fn a_loaded_session_says_once_that_its_writes_show_only_their_names_and_the_note_stays() {
    let _here = HereInTest::has(false, false);
    let words = card_says(false, false).expect("words");
    let told = told_of_a_session_with_writes();
    let at: Vec<usize> = told.iter().enumerate().filter(|(_, event)| matches!(event, chat::Event::Note { text, bad: false } if text == crate::i18n::text(words))).map(|(at, _)| at).collect();
    assert_eq!(at.len(), 1, "one note for two writes: {told:?}");
    // It is told with the session up: after the rows that are loaded and after the `Hello`, which takes back a quiet note told before it.
    let ready = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("the session is up");
    let last_row = told.iter().rposition(|event| matches!(event, chat::Event::ToolEnded { .. })).expect("the rows were told");
    assert!(last_row < at[0] && ready < at[0], "rows end at {last_row}, the session is up at {ready}, the note is at {}: {told:?}", at[0]);
    let log = window_of(&told);
    let stands = log.items.iter().filter(|item| matches!(item, chat::Item::Note { text, bad: false } if text == crate::i18n::text(words))).count();
    assert_eq!(stands, 1, "the note is in what the window holds: {:?}", log.describe());
}

#[test]
fn a_loaded_session_that_can_be_read_says_nothing_of_its_writes() {
    let _here = HereInTest::has(true, true);
    let told = told_of_a_session_with_writes();
    assert_eq!(said_why(&told), 0, "{told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { .. })).count(), 3, "the rows are told all the same: {told:?}");
}

#[test]
fn a_loaded_session_with_no_write_in_it_says_nothing_of_the_record_whatever_the_computer_has() {
    for (sqlite3, database) in [(false, false), (false, true), (true, false), (true, true)] {
        let _here = HereInTest::has(sqlite3, database);
        let mut talk = loading(VendorId::Hermes, SESSION);
        in_session(&mut talk, SESSION, user_said("m1", "list the folder"));
        for frame in command() {
            in_session(&mut talk, SESSION, frame);
        }
        in_session(&mut talk, SESSION, said("Done."));
        let told = loaded(&mut talk, json!({}));
        assert_eq!(said_why(&told), 0, "sqlite3 {sqlite3}, database {database}: {told:?}");
    }
}

#[test]
fn the_recorded_sessions_of_hermes_and_devin_say_nothing_of_a_record_that_cannot_be_read() {
    // Neither recording has a row that is bare for the want of the record (the calls of Hermes's are not writes, and Devin's replay is messages and settings), so there is no row for such a line to be about.
    let _here = HereInTest::has(false, false);
    for (vendor, name) in [(VendorId::Hermes, "hermes/hermes_resume.jsonl"), (VendorId::Devin, "devin/devin_resume.jsonl")] {
        let told = played(vendor, name, Vec::new());
        assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{name}: the session is up: {told:?}");
        assert_eq!(said_why(&told), 0, "{name}: {told:?}");
    }
}

#[test]
fn the_recorded_session_of_hermes_with_a_write_in_it_says_it_once_and_when_it_can_be_read_says_nothing() {
    for (sqlite3, database, said) in [(false, true, 1), (true, false, 1), (false, false, 1), (true, true, 0)] {
        let _here = HereInTest::has(sqlite3, database);
        let told = played(VendorId::Hermes, "hermes/hermes_resume.jsonl", writes_and_a_command());
        assert_eq!(said_why(&told), said, "sqlite3 {sqlite3}, database {database}: {told:?}");
    }
}

#[test]
fn the_replay_of_devin_says_nothing_of_a_record_whatever_its_rows_are() {
    // What Devin's database gives a Thread is the words of the last exchanges for a preview (`devin_tail`) and no call of any row, so a row of its replay that is bare is not bare for the want of that database,
    // and its card has no words for it: whatever frames come, the Thread says nothing of a record.
    let _here = HereInTest::has(false, false);
    let told = played(VendorId::Devin, "devin/devin_resume.jsonl", writes_and_a_command());
    assert_eq!(said_why(&told), 0, "{told:?}");
}

#[test]
fn a_loaded_session_asks_what_the_computer_has_for_the_end_of_a_write_and_for_no_other_end() {
    // What the computer has is found by a walk of every folder of the PATH for `sqlite3` (about 8 ms on a Windows PC with 16 folders, and as long as a share that is gone holds a folder for), and a loaded
    // session tells every end of every call: a hundred commands must not be a hundred walks, for no row of them is a write that the record could be about.
    let here = HereInTest::has(false, false);
    let mut talk = loading(VendorId::Hermes, SESSION);
    in_session(&mut talk, SESSION, user_said("m1", "list the folder, again and again"));
    for n in 0..100 {
        for frame in command_number(n) {
            in_session(&mut talk, SESSION, frame);
        }
    }
    in_session(&mut talk, SESSION, said("Done."));
    let told = loaded(&mut talk, json!({}));
    let asked = here.asked();
    let ended = told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { .. })).count();
    assert!(ended >= 100, "the rows are told all the same, so that each end of a command went by the card ({ended} ends told)");
    assert_eq!(asked, 0, "the computer was asked for the end of a command, which is no write");
    // The end of a write is one that asks, so the count above is of a path that asks at all (`said_why` asks the card too, and is read after the count).
    let told = told_of_a_session_with_writes();
    let asked = here.asked();
    assert!(asked >= 1, "the end of a write asks what the computer has");
    assert_eq!(said_why(&told), 1, "{told:?}");
}
