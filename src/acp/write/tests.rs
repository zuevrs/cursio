//! The one question of `write_within`: what `Scribe` says and refuses, as data, and the same through real programs that stand in for an
//! agent (`sh` scripts that read a line and say a line: no real agent, no network, no terminal).

use super::*;
use crate::testkit::scratch::Scratch;
use std::sync::Arc;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said_to_agent(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

fn chunk(session: &str, words: &str) -> Message {
    heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": session,
        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}},
    }}))
}

/// A scribe that has said `initialize` and `session/new` and has been heard in answer, up to the question: the lines it said last.
fn asked(ask: &str) -> (Scribe, Vec<Value>) {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", ask);
    let hello = said_to_agent(vec![scribe.begin()]);
    assert_eq!(hello[0]["method"], "initialize");
    let session = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}}}))));
    assert_eq!(session[0]["method"], "session/new");
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}))));
    (scribe, prompt)
}

#[test]
fn the_question_goes_in_one_session_that_has_no_tools_and_the_answer_is_what_the_agent_said_of_itself() {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "write a subject");
    let hello = said_to_agent(vec![scribe.begin()]);
    assert_eq!(hello[0]["params"]["clientCapabilities"], json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}), "nothing is there to be asked of this");
    let session = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}))));
    assert_eq!(session.len(), 1);
    assert_eq!(session[0]["method"], "session/new");
    assert_eq!(session[0]["params"], json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": []}), "a folder of its own, and none of Cursio's tools");
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}))));
    assert_eq!(prompt[0]["method"], "session/prompt");
    assert_eq!(prompt[0]["params"], json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "write a subject"}]}));
    assert!(!scribe.over());
    assert!(scribe.hear(chunk("s1", "Add the ")).is_empty());
    assert!(scribe.hear(chunk("s1", "thing")).is_empty());
    let id = prompt[0]["id"].as_u64().unwrap();
    assert!(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}))).is_empty());
    assert!(scribe.over());
    assert_eq!(scribe.finish(), Ok("Add the thing".to_string()));
}

#[test]
fn a_permission_is_told_no_with_the_offer_that_says_reject_once_and_never_one_that_says_always() {
    let (mut scribe, _) = asked("q");
    let options = json!([
        {"optionId": "a1", "name": "Always", "kind": "allow_always"},
        {"optionId": "a2", "name": "Allow", "kind": "allow_once"},
        {"optionId": "r1", "name": "Never", "kind": "reject_always"},
        {"optionId": "r2", "name": "No", "kind": "reject_once"},
    ]);
    let told = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {"sessionId": "s1", "options": options}}))));
    assert_eq!(told[0]["id"], 77);
    assert_eq!(told[0]["result"], json!({"outcome": {"outcome": "selected", "optionId": "r2"}}));
    // An agent that offers no way to say no is told that the question is dropped, never that it is allowed.
    let told = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 78, "method": "session/request_permission", "params": {"sessionId": "s1", "options": [
        {"optionId": "a1", "name": "Always", "kind": "allow_always"}, {"optionId": "a2", "name": "Allow", "kind": "allow_once"}]}}))));
    assert_eq!(told[0]["result"], json!({"outcome": {"outcome": "cancelled"}}));
    let told = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 79, "method": "session/request_permission", "params": {"sessionId": "s1"}}))));
    assert_eq!(told[0]["result"], json!({"outcome": {"outcome": "cancelled"}}), "no offers at all");
    assert_eq!(scribe.refused(), 3);
}

#[test]
fn every_other_request_is_a_method_this_client_does_not_have() {
    let (mut scribe, _) = asked("q");
    for (id, method) in [(5, "fs/read_text_file"), (6, "fs/write_text_file"), (7, "terminal/create"), (8, "elicitation/create"), (9, "cursor/ask_question"), (10, "nonsense")] {
        let told = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"path": "/etc/passwd"}}))));
        assert_eq!(told.len(), 1, "{method}");
        assert_eq!(told[0]["id"], id);
        assert_eq!(told[0]["error"]["code"], -32601, "{method} is not a method here");
        assert!(told[0].get("result").is_none(), "{method} is granted nothing");
    }
    assert_eq!(scribe.refused(), 6);
}

#[test]
fn a_thought_a_tool_and_another_sessions_words_are_not_the_answer() {
    let (mut scribe, prompt) = asked("q");
    let said = |kind: &str, session: &str, words: &str| {
        heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": {"sessionUpdate": kind, "content": {"type": "text", "text": words}}}}))
    };
    scribe.hear(said("agent_thought_chunk", "s1", "I think "));
    scribe.hear(said("tool_call", "s1", "ls"));
    scribe.hear(said("agent_message_chunk", "another", "WRONG "));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "x"}}}})));
    scribe.hear(chunk("s1", "Fix the \u{1b}[31mbug\u{7}"));
    let id = prompt[0]["id"].as_u64().unwrap();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}})));
    assert_eq!(scribe.finish(), Ok("Fix the bug".to_string()), "no escape sequence and no bell reaches a field");
}

#[test]
fn words_that_come_before_the_question_are_not_the_answer() {
    let mut scribe = Scribe::new("/tmp/x", "q");
    scribe.begin();
    scribe.hear(chunk("s1", "welcome! "));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}})));
    scribe.hear(chunk("s1", "still no question "));
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}))));
    scribe.hear(chunk("s1", "The answer"));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": "end_turn"}})));
    assert_eq!(scribe.finish(), Ok("The answer".to_string()));
}

#[test]
fn an_answer_of_more_than_is_kept_is_cut_between_characters_and_is_still_an_answer() {
    let (mut scribe, prompt) = asked("q");
    // Three bytes each: the cut falls inside one when the room is not a multiple of three.
    let piece = "\u{20ac}".repeat(MOST_ANSWER / 3 + 10);
    scribe.hear(chunk("s1", &piece));
    scribe.hear(chunk("s1", "more that is not kept"));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": "end_turn"}})));
    let answer = scribe.finish().expect("a cut answer is one");
    assert!(answer.len() <= MOST_ANSWER, "{} bytes", answer.len());
    assert!(answer.chars().all(|ch| ch == '\u{20ac}'), "whole characters only");
    assert!(answer.len() > MOST_ANSWER - 4);
}

#[test]
fn what_the_turn_ends_with_decides_whether_there_is_an_answer() {
    for (stop, why) in [
        ("max_tokens", "the agent ran out of room before the answer was whole"),
        ("max_turn_requests", "the agent ran out of room before the answer was whole"),
        ("cancelled", "the agent stopped before it answered"),
        ("refusal", "the agent refused to answer"),
        ("something_new", "the agent stopped: something_new"),
    ] {
        let (mut scribe, prompt) = asked("q");
        scribe.hear(chunk("s1", "half an answer"));
        scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": stop}})));
        assert!(scribe.over(), "{stop}");
        assert_eq!(scribe.finish(), Err(why.to_string()), "{stop}: words that came before are not the answer");
    }
    // The turn that ended because a tool was told no is said so.
    let (mut scribe, prompt) = asked("q");
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 5, "method": "session/request_permission", "params": {"sessionId": "s1", "options": []}})));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": "cancelled"}})));
    assert_eq!(scribe.finish(), Err("the agent wanted to use a tool, and a tool is not allowed here".to_string()));
}

#[test]
fn an_answer_of_nothing_is_no_answer() {
    for words in ["", "   \n\t "] {
        let (mut scribe, prompt) = asked("q");
        scribe.hear(chunk("s1", words));
        scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": "end_turn"}})));
        assert_eq!(scribe.finish(), Err("the agent answered with nothing".to_string()), "{words:?}");
    }
}

#[test]
fn an_agent_that_will_not_start_or_wants_signing_in_says_so_in_one_line() {
    let mut scribe = Scribe::new("/tmp/x", "q");
    scribe.begin();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "boom\nsecond line"}})));
    assert_eq!(scribe.finish(), Err("it would not start: boom second line".to_string()));

    let mut scribe = Scribe::new("/tmp/x", "q");
    scribe.begin();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 7}})));
    // fix125: the name that a person looks up (`protocol` alone is the code's word), and Cursio for `this`.
    assert_eq!(scribe.finish(), Err("the agent speaks version 7 of the Agent Client Protocol; Cursio speaks 1".to_string()));

    let mut scribe = Scribe::new("/tmp/x", "q");
    scribe.begin();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}})));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}})));
    assert_eq!(scribe.finish(), Err("it wants you signed in: Authentication required".to_string()));

    let mut scribe = Scribe::new("/tmp/x", "q");
    scribe.begin();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}})));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
    assert_eq!(scribe.finish(), Err("the agent did not say which session it made".to_string()));

    let (mut scribe, prompt) = asked("q");
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "error": {"code": -32603, "message": "rate limit reached"}})));
    assert_eq!(scribe.finish(), Err("it could not answer: rate limit reached".to_string()));
}

#[test]
fn an_agent_that_ends_or_is_too_slow_or_is_stopped_gives_no_answer_and_says_why() {
    let (mut scribe, _) = asked("q");
    scribe.gone(Some(3), &["first".to_string(), "its last words".to_string(), String::new()]);
    assert_eq!(scribe.finish(), Err("the agent ended (exit code 3) before it answered: its last words".to_string()));

    let (mut scribe, _) = asked("q");
    scribe.gone(None, &[]);
    assert_eq!(scribe.finish(), Err("the agent ended before it answered".to_string()));

    let (mut scribe, _) = asked("q");
    scribe.timed_out(Duration::from_secs(90));
    assert_eq!(scribe.finish(), Err(format!("the agent did not answer in {}", crate::elapsed::span(90))));

    let (mut scribe, _) = asked("q");
    scribe.stopped();
    assert_eq!(scribe.finish(), Err("it was stopped".to_string()));

    // The end that came first is the one that is told.
    let (mut scribe, _) = asked("q");
    scribe.stopped();
    scribe.timed_out(Duration::from_secs(5));
    scribe.gone(Some(1), &[]);
    assert_eq!(scribe.finish(), Err("it was stopped".to_string()));
}

#[test]
fn an_answer_that_was_whole_is_not_taken_back_by_the_agent_ending_after_it() {
    let (mut scribe, prompt) = asked("q");
    scribe.hear(chunk("s1", "Done"));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": prompt[0]["id"], "result": {"stopReason": "end_turn"}})));
    scribe.gone(Some(0), &[]);
    scribe.timed_out(Duration::from_secs(1));
    assert_eq!(scribe.finish(), Ok("Done".to_string()));
}

#[test]
fn the_last_line_an_agent_printed_before_it_ended_is_cut_between_whole_clusters() {
    crate::testkit::hostile::each_cluster_at_the_cut(200, "tail", |what, line, kept| {
        let (mut scribe, _) = asked("q");
        scribe.gone(Some(1), &[line.to_string()]);
        let want = format!("the agent ended (exit code 1) before it answered: {kept}");
        assert_eq!(scribe.finish(), Err(want), "{what} at the cut");
    });
}

#[test]
fn an_agent_that_speaks_its_own_way_is_asked_in_its_acp_form() {
    let words = |line: &[&str]| line.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    assert_eq!(spoken_form(&words(&["omp", "--mode", "rpc"])), words(&["omp", "acp"]));
    assert_eq!(spoken_form(&words(&["omp"])), words(&["omp", "acp"]));
    assert_eq!(spoken_form(&words(&["npx", "-y", "@agentclientprotocol/claude-agent-acp"])), words(&["npx", "-y", "@agentclientprotocol/claude-agent-acp"]));
    assert_eq!(spoken_form(&words(&["gemini", "--experimental-acp"])), words(&["gemini", "--experimental-acp"]));
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: an `sh` script, staged by a rename (the program that runs it is `sh`, so the file is only read), that
/// says what the script's lines say, and logs what it was told to `log`.
fn stand_in(dir: &Path, name: &str, body: &str) -> Vec<String> {
    let path = dir.join(name);
    let staged = dir.join(format!("{name}.part"));
    std::fs::write(&staged, body).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    vec!["sh".to_string(), path.to_string_lossy().into_owned()]
}

const HELLO: &str = r#"
read -r init
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}'
read -r new
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}'
read -r prompt
"#;

fn never_cancelled() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn a_program_that_answers_is_asked_once_in_a_folder_of_its_own_and_the_folder_is_gone_after() {
    let scratch = Scratch::new("write-answers");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!(
        r#"{HELLO}
pwd >> '{log}'
printf '%s\n' "$new" >> '{log}'
printf '%s\n' "$prompt" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"s1","update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"Add the thing\n\nIt was missing."}}}}}}}}'
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{"stopReason":"end_turn"}}}}'
read -r rest
"#,
        log = log.display()
    );
    let command = stand_in(dir, "agent.sh", &body);
    let answer = write_within(&command, "write it please", Duration::from_secs(20), &never_cancelled());
    assert_eq!(answer, Ok("Add the thing\n\nIt was missing.".to_string()));
    let told = std::fs::read_to_string(&log).unwrap();
    let mut lines = told.lines();
    let its_folder = lines.next().expect("where it ran");
    assert!(its_folder.contains("cursio-write-"), "a folder of its own: {its_folder}");
    assert!(!Path::new(its_folder).exists(), "and it is taken away at the end: {its_folder}");
    let new: Value = serde_json::from_str(lines.next().expect("session/new")).unwrap();
    assert_eq!(new["params"]["mcpServers"], json!([]), "no tools of Cursio's");
    let prompt: Value = serde_json::from_str(lines.next().expect("the question")).unwrap();
    assert_eq!(prompt["params"]["prompt"][0]["text"], "write it please");
}

#[test]
fn a_program_that_asks_for_a_permission_is_told_no_and_what_it_says_after_is_the_answer() {
    let scratch = Scratch::new("write-permission");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!(
        r#"{HELLO}
printf '%s\n' '{{"jsonrpc":"2.0","id":90,"method":"session/request_permission","params":{{"sessionId":"s1","options":[{{"optionId":"yes","name":"Yes","kind":"allow_always"}},{{"optionId":"no","name":"No","kind":"reject_once"}}]}}}}'
read -r told
printf '%s\n' "$told" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"s1","update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"Without the tool"}}}}}}}}'
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{"stopReason":"end_turn"}}}}'
read -r rest
"#,
        log = log.display()
    );
    let command = stand_in(dir, "agent.sh", &body);
    let answer = write_within(&command, "q", Duration::from_secs(20), &never_cancelled());
    assert_eq!(answer, Ok("Without the tool".to_string()));
    let told: Value = serde_json::from_str(std::fs::read_to_string(&log).unwrap().trim()).unwrap();
    assert_eq!(told["id"], 90);
    assert_eq!(told["result"], json!({"outcome": {"outcome": "selected", "optionId": "no"}}));
}

#[cfg(unix)]
#[test]
fn a_program_that_does_not_answer_is_given_up_on_in_the_time_there_is_and_is_ended() {
    let scratch = Scratch::new("write-slow");
    let dir = scratch.create();
    let pid_file = dir.join("pid");
    let body = format!("{HELLO}\necho $$ > '{pid}'\nsleep 60\n", pid = pid_file.display());
    let command = stand_in(dir, "agent.sh", &body);
    let started = Instant::now();
    let answer = write_within(&command, "q", Duration::from_millis(1500), &never_cancelled());
    let answer = answer.expect_err("no answer came");
    assert!(answer.starts_with("the agent did not answer in "), "{answer}");
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(60)), "it was given up on, not waited for: {:?}", started.elapsed());
    assert_gone(&pid_file);
}

#[cfg(unix)]
#[test]
fn a_question_that_is_cancelled_in_the_middle_ends_at_once_and_ends_the_program() {
    let scratch = Scratch::new("write-cancel");
    let dir = scratch.create();
    let pid_file = dir.join("pid");
    let body = format!("{HELLO}\necho $$ > '{pid}'\nsleep 60\n", pid = pid_file.display());
    let command = stand_in(dir, "agent.sh", &body);
    let cancel = Arc::new(AtomicBool::new(false));
    let asker = {
        let cancel = cancel.clone();
        std::thread::spawn(move || write_within(&command, "q", Duration::from_secs(60), &cancel))
    };
    // It is cancelled when the program is in the middle of the question: it has read it and is working at it.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !pid_file.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(pid_file.exists(), "the program never got to the question");
    let cancelled_at = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let answer = asker.join().expect("the asker did not panic");
    assert_eq!(answer, Err("it was stopped".to_string()));
    assert!(cancelled_at.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(60)), "{:?}", cancelled_at.elapsed());
    assert_gone(&pid_file);
}

#[test]
fn a_question_that_is_cancelled_before_it_starts_starts_nothing() {
    let scratch = Scratch::new("write-cancel-first");
    let dir = scratch.create();
    let marker = dir.join("started");
    let command = stand_in(dir, "agent.sh", &format!("echo started > '{}'\nsleep 60\n", marker.display()));
    let cancel = AtomicBool::new(true);
    assert_eq!(write_within(&command, "q", Duration::from_secs(20), &cancel), Err("it was stopped".to_string()));
    assert!(!marker.exists(), "an agent that nobody wants is not started");
}

#[test]
fn a_program_that_ends_at_once_or_cannot_be_run_is_told_in_words() {
    let scratch = Scratch::new("write-ends");
    let dir = scratch.create();
    let command = stand_in(dir, "agent.sh", "echo 'no key for you' >&2\nexit 4\n");
    let answer = write_within(&command, "q", Duration::from_secs(20), &never_cancelled()).expect_err("it ended");
    assert!(answer.starts_with("the agent ended (exit code 4) before it answered"), "{answer}");
    assert!(answer.ends_with("no key for you"), "what it said last is told: {answer}");

    let missing = vec!["/nonexistent/agent-of-nobody".to_string()];
    let answer = write_within(&missing, "q", Duration::from_secs(20), &never_cancelled()).expect_err("it cannot be run");
    assert!(answer.starts_with("cannot run /nonexistent/agent-of-nobody: "), "{answer}");
    assert!(!answer.contains("os error"), "{answer}");

    assert_eq!(write_within(&[], "q", Duration::from_secs(1), &never_cancelled()), Err("missing agent command".to_string()));
}

/// The program whose id is in the file is not there, within a few seconds (its group was ended, and a signal takes a moment).
#[cfg(unix)]
fn assert_gone(pid_file: &Path) {
    let pid: i32 = std::fs::read_to_string(pid_file).unwrap().trim().parse().expect("a process id");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    // SAFETY: signal 0 only asks whether the process is there.
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    // SAFETY: as above.
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the program {pid} is still running");
}
