//! What the Thread of a session that dsh's superagent started shows of what the superagent gave it (the mandate), and the title that the Sessions panel takes from the log (b2571).
//!
//! The logs here are plain lines of JSON, which `decode_bytes_within` reads as they are; the places are the ones dsh makes (`<sessions>/<project>/<id>/session.v3.jsonl`).

use super::*;

/// The text of the one mandate that most of these logs start with.
const MANDATE: &str = "Fix the parser for ticket 12: the failing case is `a,,b`, and do not touch the lexer.";

fn record(kind: &str, seq: u32, data: Value) -> String {
    format!("{}\n", json!({ "type": kind, "seq": seq, "data": data }))
}

fn header() -> String {
    "{\"type\":\"session\",\"version\":3,\"id\":\"s-1\",\"createdAt\":1,\"cwd\":\"/work/app-wt\"}\n".to_string()
}

/// What the superagent puts into the session, marked with its own source as it does (`form` is `relay` on the mandate as on the rest).
fn delivery(seq: u32, text: &str) -> String {
    record("user/message", seq, json!({ "id": format!("d{seq}"), "source": { "kind": "dsh-superagent", "form": "relay" }, "content": [{ "type": "text", "text": text }] }))
}

/// What a person typed into the session.
fn typed(seq: u32, text: &str) -> String {
    record("user/message", seq, json!({ "id": format!("u{seq}"), "source": { "kind": "user" }, "content": [{ "type": "text", "text": text }] }))
}

/// What dsh's own plugins put into the session as context.
fn context(seq: u32, text: &str) -> String {
    record("user/message", seq, json!({ "id": format!("p{seq}"), "source": { "kind": "plugin", "plugin": "@deepseek-ai/dsh-system-prompt" }, "content": [{ "type": "text", "text": text }] }))
}

fn answered(seq: u32, text: &str) -> String {
    record("assistant/message", seq, json!({ "message": { "id": format!("a{seq}"), "content": [{ "type": "text", "text": text }] } }))
}

fn titled(seq: u32, title: &str) -> String {
    record("session/title", seq, json!({ "title": title }))
}

fn kinds(history: &History) -> Vec<&str> {
    history.updates.iter().filter_map(|update| update.get("sessionUpdate").and_then(Value::as_str)).collect()
}

/// The sessions folder of a test, empty and its own.
fn own_sessions(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-dsh-mandate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes the log of session `id` in `cwd` where dsh keeps it, and says where.
fn write_log(sessions: &Path, cwd: &str, id: &str, lines: &[String]) -> PathBuf {
    let folder = sessions.join(crate::asked::dsh_project_key(cwd)).join(crate::asked::dsh_segment(id));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("session.v3.jsonl");
    std::fs::write(&file, lines.concat()).unwrap();
    file
}

#[test]
fn the_first_thing_a_superagent_delivers_is_the_first_message_of_the_workers_thread_and_what_it_delivers_after_stays_out() {
    let log = [
        header(),
        delivery(1, MANDATE),
        context(2, "INTERNAL SYSTEM PROMPT"),
        answered(3, "On it."),
        typed(4, "How far are you?"),
        delivery(5, "Also run the formatter."),
        answered(6, "Done."),
    ]
    .concat();
    let history = parse_jsonl(&log, MAX_REPLAY_MESSAGES).expect("a log with a header");
    assert_eq!(kinds(&history), ["user_message_chunk", "agent_message_chunk", "user_message_chunk", "agent_message_chunk"]);
    assert_eq!(history.updates[0]["content"]["text"], MANDATE);
    assert_eq!(history.updates[0]["messageId"], "d1");
    assert_eq!(history.updates[1]["content"]["text"], "On it.");
    assert_eq!(history.updates[2]["content"]["text"], "How far are you?");
    assert_eq!(history.updates[3]["content"]["text"], "Done.");
    let all: String = history.updates.iter().map(|update| update.to_string()).collect();
    assert!(!all.contains("INTERNAL SYSTEM PROMPT"), "dsh's own context is still not shown");
    assert!(!all.contains("Also run the formatter."), "what the superagent delivers after the mandate is left out, as it was");
    assert_eq!(history.omitted, 0);
}

#[test]
fn a_delivery_with_no_words_is_no_mandate_and_the_next_one_is() {
    let blank = record("user/message", 2, json!({ "source": { "kind": "dsh-superagent" } }));
    let log = [header(), delivery(1, "   "), blank, delivery(3, MANDATE), answered(4, "Hello.")].concat();
    let history = parse_jsonl(&log, MAX_REPLAY_MESSAGES).unwrap();
    assert_eq!(kinds(&history), ["user_message_chunk", "agent_message_chunk"]);
    assert_eq!(history.updates[0]["content"]["text"], MANDATE);
}

#[test]
fn a_log_that_holds_only_what_the_superagent_gave_is_still_a_session_that_nothing_was_said_in() {
    let only = [header(), delivery(1, MANDATE)].concat();
    let history = parse_jsonl(&only, MAX_REPLAY_MESSAGES).expect("a log with a header is a session");
    assert!(history.updates.is_empty(), "nothing to go back to: {:?}", kinds(&history));
    assert!(crate::vendors::dsh::dsh_log_has_no_turn(&only), "the list leaves it out as it did when the mandate was not shown");
    let relayed = [only.clone(), delivery(2, "And this too.")].concat();
    assert!(crate::vendors::dsh::dsh_log_has_no_turn(&relayed), "so does a log of two deliveries and no word of the worker's");
    let said = [only, answered(2, "On it.")].concat();
    assert!(!crate::vendors::dsh::dsh_log_has_no_turn(&said), "a session where the worker answered is listed");
}

#[test]
fn the_mandate_stays_first_when_a_long_log_is_cut_to_its_newest_items() {
    let mut lines = vec![header(), delivery(1, MANDATE)];
    for at in 0..20 {
        lines.push(answered(2 + at, &format!("A{at}")));
    }
    // 21 items and room for 6: the mandate, the line that says how many of the rest were left out, and the newest six.
    let history = parse_jsonl(&lines.concat(), 6).unwrap();
    assert_eq!(history.omitted, 14);
    assert_eq!(history.updates.len(), 8);
    assert_eq!(kinds(&history)[..2], ["user_message_chunk", "agent_thought_chunk"]);
    assert_eq!(history.updates[0]["content"]["text"], MANDATE);
    assert!(history.updates[1]["content"]["text"].as_str().is_some_and(|note| note.contains("14")), "the note says how many were left out");
    assert_eq!(history.updates[2]["content"]["text"], "A14");
    assert_eq!(history.updates[7]["content"]["text"], "A19");
}

#[test]
fn a_cut_that_takes_only_the_mandate_says_nothing_was_left_out() {
    let mut lines = vec![header(), delivery(1, MANDATE)];
    for at in 0..19 {
        lines.push(answered(2 + at, &format!("A{at}")));
    }
    // 20 items and room for 19: only the mandate is before the cut, and it is the one that is put back.
    let history = parse_jsonl(&lines.concat(), 19).unwrap();
    assert_eq!(history.omitted, 0);
    assert_eq!(history.updates.len(), 20);
    assert_eq!(history.updates[0]["content"]["text"], MANDATE);
    assert!(!kinds(&history).contains(&"agent_thought_chunk"), "no note of what was left out: {:?}", kinds(&history));
}

#[test]
fn a_log_with_no_mandate_is_cut_as_it_always_was() {
    let mut lines = vec![header()];
    for at in 0..20 {
        lines.push(answered(1 + at, &format!("A{at}")));
    }
    let history = parse_jsonl(&lines.concat(), 6).unwrap();
    assert_eq!(history.omitted, 14);
    assert_eq!(history.updates.len(), 7);
    assert_eq!(kinds(&history)[0], "agent_thought_chunk");
    assert!(history.updates[0]["content"]["text"].as_str().is_some_and(|note| note.contains("14")), "the note says how many were left out");
    assert_eq!(history.updates[1]["content"]["text"], "A14");
}

#[test]
fn a_mandate_of_a_page_is_cut_at_a_whole_letter_with_an_ellipsis() {
    let long = "\u{e9}".repeat(MOST_MANDATE + 500);
    let log = [header(), delivery(1, &long), answered(2, "On it.")].concat();
    let history = parse_jsonl(&log, MAX_REPLAY_MESSAGES).unwrap();
    let shown = history.updates[0]["content"]["text"].as_str().unwrap();
    assert_eq!(shown.chars().count(), MOST_MANDATE + 1);
    assert!(shown.ends_with('\u{2026}') && shown.starts_with('\u{e9}'));
    let fits = "x".repeat(MOST_MANDATE);
    let log = [header(), delivery(1, &fits), answered(2, "On it.")].concat();
    assert_eq!(parse_jsonl(&log, MAX_REPLAY_MESSAGES).unwrap().updates[0]["content"]["text"], fits.as_str(), "a mandate that fits is not cut and has no ellipsis");
}

#[test]
fn the_title_is_the_last_one_that_the_head_of_the_log_says() {
    let sessions = own_sessions("title");
    let cwd = "/work/app-wt";
    write_log(&sessions, cwd, "named", &[header(), titled(1, "Ticket 12: the parser"), delivery(2, MANDATE), answered(3, "On it.")]);
    write_log(&sessions, cwd, "renamed", &[header(), titled(1, "First name"), answered(2, "Hi."), titled(3, "  Second name  ")]);
    write_log(&sessions, cwd, "unnamed", &[header(), delivery(1, MANDATE), answered(2, "On it.")]);
    write_log(&sessions, cwd, "blank", &[header(), titled(1, "   "), answered(2, "On it.")]);
    assert_eq!(title_of(&sessions, "named", Path::new(cwd)).as_deref(), Some("Ticket 12: the parser"));
    assert_eq!(title_of(&sessions, "renamed", Path::new(cwd)).as_deref(), Some("Second name"), "a rename that came later wins, and the spaces round it go");
    assert_eq!(title_of(&sessions, "unnamed", Path::new(cwd)), None);
    assert_eq!(title_of(&sessions, "blank", Path::new(cwd)), None, "a title of spaces is none");
    assert_eq!(title_of(&sessions, "nothing-of-that-name", Path::new(cwd)), None, "no log is no title");
    let _ = std::fs::remove_dir_all(&sessions);
}

#[test]
fn a_title_is_looked_for_in_the_head_of_the_log_only_and_is_cut_to_a_line() {
    let sessions = own_sessions("head");
    let cwd = "/work/app-wt";
    let mut late = vec![header()];
    for at in 0..TITLE_RECORDS as u32 {
        late.push(answered(at + 1, "Working."));
    }
    late.push(titled(TITLE_RECORDS as u32 + 1, "Far too late"));
    write_log(&sessions, cwd, "late", &late);
    assert_eq!(title_of(&sessions, "late", Path::new(cwd)), None, "a log is not read to its end for a name");
    write_log(&sessions, cwd, "wordy", &[header(), titled(1, &"w".repeat(MOST_TITLE + 100)), answered(2, "Hi.")]);
    assert_eq!(title_of(&sessions, "wordy", Path::new(cwd)).unwrap().chars().count(), MOST_TITLE);
    let _ = std::fs::remove_dir_all(&sessions);
}

#[test]
fn the_mandate_carries_the_mark_that_makes_it_a_note_and_the_words_of_a_person_do_not() {
    let log = [header(), delivery(1, MANDATE), answered(2, "On it."), typed(3, "How far are you?"), answered(4, "Done.")].concat();
    let history = parse_jsonl(&log, MAX_REPLAY_MESSAGES).unwrap();
    assert_eq!(history.updates[0]["mandate"], true, "the first thing that the superagent gave is the mandate");
    assert!(history.updates[1..].iter().all(|update| update.get("mandate").is_none()), "nothing else is marked: {:?}", history.updates);
    // A log that is cut to its newest items keeps the mandate and its mark.
    let mut lines = vec![header(), delivery(1, MANDATE)];
    for at in 0..20 {
        lines.push(answered(2 + at, &format!("A{at}")));
    }
    let cut = parse_jsonl(&lines.concat(), 6).unwrap();
    assert_eq!(cut.updates[0]["mandate"], true);
    assert!(cut.updates[1..].iter().all(|update| update.get("mandate").is_none()));
}

/// The window's side of it: the Thread that goes back into a session that a superagent began is told the mandate in the replay, and the log that the window keeps of it opens with it, as one
/// quiet note that stays when the agent is up. MENDED to the NEW fact (b3851): this said that the Thread opens with the mandate as a MESSAGE, because a plain note that was told before the
/// agent was up was taken away then; the mandate is not the person's own words, so it is a note, and the log keeps the note of the mandate when the agent comes up (`ChatLog::mandate`).
#[test]
fn the_thread_that_goes_back_into_such_a_session_opens_with_the_mandate() {
    use crate::acp::{Approve, Engine, Ev, Message, Options, Out};
    use crate::chat;
    use std::time::Duration;

    let tmp = own_sessions("thread");
    let project = tmp.join("workspace");
    std::fs::create_dir_all(&project).unwrap();
    let cwd = project.to_string_lossy().into_owned();
    let session = "session-wt-77";
    write_log(&tmp.join(".dsh").join("sessions"), &cwd, session, &[header(), titled(1, "Ticket 12"), delivery(2, MANDATE), answered(3, "On it.")]);

    let mut engine = Engine::new(Options {
        command: vec!["dsh".into(), "--profile".into(), "acp".into()],
        cwd: project.clone(),
        approve: Approve::Ask,
        prompt: None,
        once: false,
        auth: None,
        name: None,
        thoughts: true,
        interactive: true,
        color: false,
        width: 80,
        chat: true,
        resume: Some(session.to_string()),
        fork: None,
        fork_at: None,
        side: None,
        client_terminal: false,
        start_factor: 1,
        unspoken: false,
        list: false,
        tools: crate::config::ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
    });
    let mut log = chat::ChatLog::default();
    let mut told = Vec::new();
    let mut take = |outs: Vec<Out>| {
        for out in outs {
            if let Out::Chat(event) = out {
                told.push(event.clone());
                log.apply(event);
            }
        }
    };
    take(engine.on(Ev::Start, Duration::from_millis(10)));
    take(engine.on(
        Ev::Agent(Message::Response {
            id: json!(1),
            result: Ok(json!({
                "protocolVersion": 1,
                "agentInfo": { "name": "@deepseek-ai/dsh-acp", "title": "DSH ACP Agent", "version": "0.0.1" },
                "agentCapabilities": { "sessionCapabilities": { "close": {}, "list": {}, "resume": {} } }
            })),
        }),
        Duration::from_millis(20),
    ));
    take(engine.on(Ev::Agent(Message::Response { id: json!(2), result: Ok(json!({ "configOptions": [] })) }), Duration::from_millis(30)));

    let first = told.iter().position(|event| matches!(event, chat::Event::Mandate { text } if text == MANDATE));
    let answer = told.iter().position(|event| *event == chat::Event::Said { text: "On it.".into(), fresh: true });
    assert!(first.is_some() && first < answer && answer.is_some(), "the mandate is told, before what the worker said: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "and as no message of the person's: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the agent is up");
    assert_eq!(
        log.items.first(),
        Some(&chat::Item::Note { text: MANDATE.into(), bad: false }),
        "and once the agent is up the Thread still opens with it, as a quiet note: {:?}",
        log.items
    );
    assert_eq!(log.items.get(1), Some(&chat::Item::Said("On it.".into())));
    let _ = std::fs::remove_dir_all(&tmp);
}
