//! What `write_within` does about the session that its one question makes in the agent's own list: it is deleted where the agent says it can
//! delete one, and the files that the four agents keep are taken away once the agent has ended. The programs that stand in for an agent are
//! `sh` scripts that read a line and say a line: no real agent, no network, no terminal, and the files are those of a throwaway home.

use super::*;
use crate::sessions::Homes;
use crate::testkit::scratch::Scratch;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// A scribe at its question: the agent said these `capabilities` to `initialize`, made the session `s1`, and was asked as request 3.
fn asked_of(capabilities: Value) -> Scribe {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q");
    let _ = scribe.begin();
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": capabilities}})));
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}})));
    scribe
}

fn says(words: &str) -> Message {
    heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": "s1",
        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}},
    }}))
}

fn stops(reason: &str) -> Message {
    heard(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": reason}}))
}

fn can_delete() -> Value {
    json!({"sessionCapabilities": {"delete": {}}})
}

#[test]
fn an_agent_that_says_it_can_delete_a_session_is_asked_to_once_the_question_is_answered() {
    let mut scribe = asked_of(can_delete());
    assert!(scribe.hear(says("Add the thing")).is_empty());
    let lines = said(scribe.hear(stops("end_turn")));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["method"], "session/delete");
    assert_eq!(lines[0]["params"], json!({"sessionId": "s1"}));
    assert!(!scribe.over(), "what the agent says to the delete is waited for");
    assert!(scribe.deleting());
    assert!(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": lines[0]["id"], "result": {}}))).is_empty());
    assert!(scribe.over());
    assert!(!scribe.deleting());
    assert_eq!(scribe.finish(), Ok("Add the thing".to_string()));
}

#[test]
fn an_agent_that_says_nothing_of_deleting_a_session_is_never_asked_to() {
    // omp and dsh say `close`: that frees a session and keeps it in the list, so it does not do what is wanted.
    for capabilities in [
        json!({}),
        json!({"sessionCapabilities": {}}),
        json!({"sessionCapabilities": {"delete": null}}),
        json!({"sessionCapabilities": {"close": {}, "list": {}, "resume": {}}}),
        json!({"sessionCapabilities": "delete"}),
        json!({"delete": {}}),
    ] {
        let mut scribe = asked_of(capabilities.clone());
        scribe.hear(says("Done"));
        assert!(scribe.hear(stops("end_turn")).is_empty(), "{capabilities}");
        assert!(scribe.over(), "{capabilities}");
        assert_eq!(scribe.finish(), Ok("Done".to_string()), "{capabilities}");
    }
}

#[test]
fn a_delete_that_the_agent_refuses_takes_nothing_from_the_answer() {
    let mut scribe = asked_of(can_delete());
    scribe.hear(says("Done"));
    let lines = said(scribe.hear(stops("end_turn")));
    let refused = heard(json!({"jsonrpc": "2.0", "id": lines[0]["id"], "error": {"code": -32601, "message": "no such method"}}));
    assert!(scribe.hear(refused).is_empty());
    assert!(scribe.over());
    assert_eq!(scribe.finish(), Ok("Done".to_string()));
}

#[test]
fn the_answer_is_kept_when_the_agent_ends_or_the_time_is_out_or_it_is_stopped_while_the_delete_is_waited_for() {
    for end in ["the agent ends", "the time is out", "it is stopped"] {
        let mut scribe = asked_of(can_delete());
        scribe.hear(says("Done"));
        scribe.hear(stops("end_turn"));
        assert!(scribe.deleting(), "{end}");
        match end {
            "the agent ends" => scribe.gone(Some(0), &[]),
            "the time is out" => scribe.timed_out(Duration::from_secs(1)),
            _ => scribe.stopped(),
        }
        assert!(scribe.over(), "{end}");
        assert_eq!(scribe.finish(), Ok("Done".to_string()), "{end}");
    }
}

#[test]
fn a_question_that_ends_in_a_refusal_is_deleted_too_and_still_says_why_there_is_no_answer() {
    let mut scribe = asked_of(can_delete());
    let lines = said(scribe.hear(stops("refusal")));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["method"], "session/delete");
    scribe.hear(heard(json!({"jsonrpc": "2.0", "id": lines[0]["id"], "result": {}})));
    assert!(scribe.over());
    assert_eq!(scribe.finish(), Err("the agent refused to answer".to_string()));
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: the lines of a script, which `sh` runs on a Unix and PowerShell on Windows, which has none (`testkit::agent_program`).
fn agent(dir: &Path, name: &str, body: &str) -> Vec<String> {
    crate::testkit::agent_program::staged(dir, name, body)
}

fn never_cancelled() -> AtomicBool {
    AtomicBool::new(false)
}

/// An agent that says it can delete a session, answers the question and waits to be told what to do next.
const ANSWERS_AND_CAN_DELETE: &str = r#"
read -r init
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"sessionCapabilities":{"delete":{}}}}}'
read -r new
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}'
read -r prompt
printf '%s\n' '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Add the thing"}}}}'
printf '%s\n' '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'
read -r deleting
"#;

#[test]
fn a_program_that_can_delete_a_session_is_asked_to_after_it_has_answered() {
    let scratch = Scratch::new("write-deletes");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!(
        "{ANSWERS_AND_CAN_DELETE}\nprintf '%s\\n' \"$deleting\" >> '{log}'\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{}}}}'\nread -r rest\n",
        log = log.display()
    );
    let command = agent(dir, "agent.sh", &body);
    let answer = write_within_in(&command, "q", Duration::from_secs(20), &never_cancelled(), None);
    assert_eq!(answer, Ok("Add the thing".to_string()));
    let told: Value = serde_json::from_str(std::fs::read_to_string(&log).expect("it was told to delete").trim()).unwrap();
    assert_eq!(told["method"], "session/delete");
    assert_eq!(told["params"], json!({"sessionId": "s1"}));
}

#[cfg(unix)]
#[test]
fn a_program_that_never_answers_the_delete_does_not_hold_the_answer_back_for_the_time_there_is() {
    let scratch = Scratch::new("write-delete-silent");
    let dir = scratch.create();
    let pid_file = dir.join("pid");
    let log = dir.join("told.log");
    let body = format!(
        "{ANSWERS_AND_CAN_DELETE}\necho $$ > '{pid}'\nprintf '%s\\n' \"$deleting\" >> '{log}'\nsleep 60\n",
        pid = pid_file.display(),
        log = log.display()
    );
    let command = agent(dir, "agent.sh", &body);
    let started = Instant::now();
    let answer = write_within_in(&command, "q", Duration::from_secs(60), &never_cancelled(), None);
    assert_eq!(answer, Ok("Add the thing".to_string()));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(60)), "the answer was not waited for a minute: {:?}", started.elapsed());
    assert!(std::fs::read_to_string(&log).is_ok_and(|told| told.contains("session/delete")), "it was asked to delete, and did not say");
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().expect("a process id");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    // SAFETY: signal 0 only asks whether the process is there.
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    // SAFETY: as above.
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the program {pid} is still running");
}

/// An agent of the kind that keeps files: when the question comes it writes, in `claude`, the session of the question and the session of
/// a person who asked something else in the same folder (a stand-in for what Claude Code writes), and then does `then`.
fn keeps_files(claude: &Path, then: &str) -> String {
    r#"
read -r init
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}'
read -r new
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}'
read -r prompt
here="$PWD"
key=$(printf '%s' "$here" | sed 's/[^A-Za-z0-9]/-/g')
mkdir -p "@CLAUDE@/projects/$key"
printf '%s\n' "{\"type\":\"user\",\"cwd\":\"$here\",\"message\":{\"role\":\"user\",\"content\":\"[Cursio one-off] write it please\"}}" > "@CLAUDE@/projects/$key/one-off-1.jsonl"
printf '%s\n' "{\"type\":\"user\",\"cwd\":\"$here\",\"message\":{\"role\":\"user\",\"content\":\"What a person asked in this folder\"}}" > "@CLAUDE@/projects/$key/person-1.jsonl"
@THEN@
"#
    .replace("@CLAUDE@", &claude.to_string_lossy())
    .replace("@THEN@", then)
}

/// A program to run as the agent that `keeps_files` is the script of: `sh` runs the script on a Unix. Windows has none, so what the lines that make the files do is
/// said in PowerShell there, and the rest of the script (what is read and said, and `then`) is said by the lines of `testkit::agent_program`.
fn keeper(dir: &Path, claude: &Path, then: &str) -> Vec<String> {
    use crate::testkit::agent_program::{lines_in_powershell, quoted, staged_powershell};
    if !cfg!(windows) {
        return agent(dir, "agent.sh", &keeps_files(claude, then));
    }
    let handshake = lines_in_powershell(
        "read -r init\n\
         printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}'\n\
         read -r new\n\
         printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"s1\"}}'\n\
         read -r prompt\n",
    );
    // The folder that Claude Code names for the one it was started in has a `-` for each letter that is not a letter or a digit of the ASCII.
    let keeps = format!(
        "$here = [Environment]::CurrentDirectory\n\
         $key = $here -replace '[^A-Za-z0-9]', '-'\n\
         $folder = Join-Path (Join-Path {claude} 'projects') $key\n\
         New-Item -ItemType Directory -Force -Path $folder | Out-Null\n\
         $cwd = ConvertTo-Json $here\n\
         Set-Line (Join-Path $folder 'one-off-1.jsonl') ('{{\"type\":\"user\",\"cwd\":' + $cwd + ',\"message\":{{\"role\":\"user\",\"content\":\"[Cursio one-off] write it please\"}}}}')\n\
         Set-Line (Join-Path $folder 'person-1.jsonl') ('{{\"type\":\"user\",\"cwd\":' + $cwd + ',\"message\":{{\"role\":\"user\",\"content\":\"What a person asked in this folder\"}}}}')\n",
        claude = quoted(&claude.to_string_lossy())
    );
    staged_powershell(dir, "agent", &format!("{handshake}{keeps}{}", lines_in_powershell(then)))
}

/// The names of the files that the agent has left in its folder, whatever the folder of each is called.
fn left_in(claude: &Path) -> Vec<String> {
    let mut left = Vec::new();
    for folder in std::fs::read_dir(claude.join("projects")).into_iter().flatten().flatten() {
        for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            left.push(file.file_name().to_string_lossy().into_owned());
        }
    }
    left.sort();
    left
}

const ANSWERS: &str = r#"printf '%s\n' '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Add the thing"}}}}'
printf '%s\n' '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'
read -r rest"#;

fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

#[test]
fn the_file_an_agent_kept_of_the_question_is_taken_away_when_it_has_ended_and_a_persons_own_stays() {
    let scratch = Scratch::new("write-sweeps");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let command = keeper(dir, &homes.claude, ANSWERS);
    let answer = write_within_in(&command, "[Cursio one-off] write it please", Duration::from_secs(20), &never_cancelled(), Some(&homes));
    assert_eq!(answer, Ok("Add the thing".to_string()));
    assert_eq!(left_in(&homes.claude), ["person-1.jsonl"], "the file of the question is gone, the one beside it is not");
}

#[test]
fn a_question_that_fails_takes_away_what_the_agent_kept_of_it_all_the_same() {
    let scratch = Scratch::new("write-sweeps-failed");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let command = keeper(dir, &homes.claude, "exit 3");
    let answer = write_within_in(&command, "[Cursio one-off] write it please", Duration::from_secs(20), &never_cancelled(), Some(&homes));
    assert!(answer.expect_err("the agent ended").starts_with("the agent ended (exit code 3)"));
    assert_eq!(left_in(&homes.claude), ["person-1.jsonl"]);
}

#[test]
fn where_no_one_says_where_the_agents_keep_their_sessions_nothing_is_swept_and_the_answer_is_the_same() {
    let scratch = Scratch::new("write-sweeps-none");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let command = keeper(dir, &homes.claude, ANSWERS);
    let answer = write_within_in(&command, "q", Duration::from_secs(20), &never_cancelled(), None);
    assert_eq!(answer, Ok("Add the thing".to_string()));
    assert_eq!(left_in(&homes.claude), ["one-off-1.jsonl", "person-1.jsonl"]);
}

#[test]
fn the_folder_a_question_is_asked_in_is_one_that_the_lists_know_as_a_throwaway_folder() {
    let folder = Folder::new().expect("a folder to ask in");
    assert!(crate::sessions::one_off::throwaway(&folder.0), "{:?}", folder.0);
    let path = folder.0.clone();
    drop(folder);
    assert!(!path.exists(), "and it is taken away at the end");
}
