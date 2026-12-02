//! Signing out of an agent over a connection of its own: what `Talk` says and refuses, as data, and the same through programs that stand in for an agent (scripts that read a line and
//! say a line: no real agent, no login, no network, no terminal).

use super::*;
use crate::testkit::scratch::Scratch;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

fn initialized(capabilities: Value) -> Message {
    heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": capabilities}}))
}

/// A talk that said `initialize`, was told the agent's capabilities and is waiting for the answer to what it said next.
fn signing_out() -> Talk {
    let mut talk = Talk::new();
    assert_eq!(said(vec![talk.begin()])[0]["method"], "initialize");
    let next = said(talk.hear(initialized(json!({"auth": {"logout": {}}}))));
    assert_eq!(next[0]["method"], "logout");
    talk
}

// ---- as data ---------------------------------------------------------------------------------

#[test]
fn the_talk_begins_with_an_initialize_that_gives_nothing_of_the_person_and_names_cursio() {
    let mut talk = Talk::new();
    let hello = said(vec![talk.begin()]);
    assert_eq!(hello[0]["method"], "initialize");
    assert_eq!(hello[0]["params"]["clientCapabilities"], json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}), "nothing is there to be asked of this");
    assert_eq!(hello[0]["params"]["clientInfo"]["name"], "cursio", "it names itself truthfully");
}

#[test]
fn an_agent_that_says_it_can_sign_out_is_asked_to_and_its_answer_is_the_sign_out() {
    let mut talk = Talk::new();
    talk.begin();
    let next = said(talk.hear(initialized(json!({"auth": {"logout": {}}}))));
    assert_eq!(next.len(), 1);
    assert_eq!((next[0]["method"].as_str(), &next[0]["params"]), (Some("logout"), &json!({})), "`logout` takes no word of ours");
    assert!(!talk.over());
    assert!(talk.hear(heard(json!({"jsonrpc": "2.0", "id": next[0]["id"], "result": {}}))).is_empty());
    assert!(talk.over());
    assert_eq!(talk.finish(), SignedOut::Done);
}

#[test]
fn an_agent_that_did_not_say_it_can_sign_out_is_not_asked() {
    for (what, capabilities) in [
        ("nothing", json!({})),
        ("an auth that has no logout", json!({"auth": {}})),
        ("null is not a yes", json!({"auth": {"logout": null}})),
        ("a logout that is not under auth", json!({"logout": {}})),
    ] {
        let mut talk = Talk::new();
        talk.begin();
        assert!(talk.hear(initialized(capabilities)).is_empty(), "{what}: nothing is said to it");
        assert!(talk.over(), "{what}");
        assert_eq!(talk.finish(), SignedOut::NotOffered, "{what}");
    }
}

#[test]
fn an_agent_that_refuses_to_sign_out_says_why_in_a_line() {
    let mut talk = signing_out();
    talk.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "claude auth logout failed", "data": {"details": "no such\nfolder"}}})));
    assert_eq!(talk.finish(), SignedOut::Failed("claude auth logout failed (no such folder)".to_string()));
}

#[test]
fn an_agent_that_would_not_start_is_a_failed_sign_out_that_says_so() {
    let mut talk = Talk::new();
    talk.begin();
    talk.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "boom"}})));
    assert_eq!(talk.finish(), SignedOut::Failed("it would not start: boom".to_string()));
}

#[test]
fn what_the_agent_asks_of_the_host_is_told_no_and_the_talk_goes_on() {
    let mut talk = signing_out();
    let told = said(talk.hear(heard(json!({"jsonrpc": "2.0", "id": 77, "method": "fs/read_text_file", "params": {"sessionId": "s", "path": "/etc/hosts"}}))));
    assert_eq!((told[0]["id"].as_u64(), told[0]["error"]["code"].as_i64()), (Some(77), Some(NO_SUCH_METHOD)), "{told:?}");
    assert!(!talk.over(), "a refusal of what it asked is not the end of the sign-out");
    assert!(talk.hear(heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {}}))).is_empty(), "a notice is not answered");
    assert!(!talk.over());
}

#[test]
fn an_answer_to_nothing_that_was_asked_is_not_the_answer() {
    let mut talk = signing_out();
    assert!(talk.hear(heard(json!({"jsonrpc": "2.0", "id": 9, "result": {}}))).is_empty());
    assert!(!talk.over(), "only the answer to `logout` ends it");
}

#[test]
fn an_agent_that_ends_or_is_silent_is_a_failed_sign_out_with_what_it_said_last() {
    let mut talk = signing_out();
    talk.gone(Some(1), "not signed in\n");
    assert_eq!(talk.finish(), SignedOut::Failed("the agent ended (exit code 1) before it signed out: not signed in".to_string()));
    let mut talk = signing_out();
    talk.gone(None, "");
    assert_eq!(talk.finish(), SignedOut::Failed("the agent ended before it signed out".to_string()));
    let mut talk = signing_out();
    talk.timed_out(Duration::from_secs(30));
    assert_eq!(talk.finish(), SignedOut::Failed("the agent did not answer in 30s".to_string()));
    assert_eq!(Talk::new().finish(), SignedOut::Failed("the agent did not answer".to_string()), "a talk that never began has no answer");
}

#[test]
fn an_end_after_the_sign_out_was_answered_changes_nothing() {
    let mut talk = signing_out();
    talk.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
    talk.gone(Some(0), "");
    talk.timed_out(Duration::from_secs(30));
    assert_eq!(talk.finish(), SignedOut::Done);
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: the lines of a script, which `sh` runs on a Unix and PowerShell on Windows, which has none (`testkit::agent_program`).
fn agent(dir: &Path, name: &str, body: &str) -> Launch {
    let command = crate::testkit::agent_program::staged(dir, name, body);
    Launch { program: PathBuf::from(&command[0]), args: command[1..].to_vec(), cwd: dir.to_path_buf(), launcher: None, card_within: None }
}

fn methods_told(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_string))
        .collect()
}

const OFFERS: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"auth":{"logout":{}}}}}"#;
const OFFERS_NOTHING: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;

fn begins(log: &Path, initialized: &str) -> String {
    format!("read -r init\nprintf '%s\\n' \"$init\" >> '{log}'\nprintf '%s\\n' '{initialized}'\n", log = log.display())
}

#[test]
fn a_program_that_offers_logout_is_asked_once_and_ended() {
    let scratch = Scratch::new("sign-out-answers");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!("{}read -r out\nprintf '%s\\n' \"$out\" >> '{log}'\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{}}}}'\nsleep 60\n", begins(&log, OFFERS), log = log.display());
    let launch = agent(dir, "agent.sh", &body);
    let then = Instant::now();
    let done = sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(20));
    assert_eq!(done, SignedOut::Done);
    assert_eq!(methods_told(&log), ["initialize", "logout"], "no session, no prompt: the one request");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(15)), "it does not wait for a program that is still there: {:?}", then.elapsed());
}

#[cfg(unix)]
#[test]
fn the_account_is_the_folder_in_the_environment_of_that_one_program() {
    let scratch = Scratch::new("sign-out-folder");
    let dir = scratch.create();
    let (log, seen) = (dir.join("told.log"), dir.join("folder"));
    let body = format!("printf '%s\\n' \"$CODEX_HOME\" > '{seen}'\n{}read -r out\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{}}}}'\n", begins(&log, OFFERS), seen = seen.display());
    let launch = agent(dir, "agent.sh", &body);
    let folder = dir.join("accounts").join("work");
    assert_eq!(sign_out_with(&launch, ("CODEX_HOME", &folder), None, Duration::from_secs(20)), SignedOut::Done);
    assert_eq!(std::fs::read_to_string(&seen).unwrap().trim(), folder.to_string_lossy());
    assert!(std::env::var_os("CODEX_HOME").is_none_or(|own| own != folder.as_os_str()), "nothing of this program's own environment was changed");
}

#[test]
fn a_program_that_does_not_offer_logout_is_not_sent_it() {
    let scratch = Scratch::new("sign-out-not-offered");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let launch = agent(dir, "agent.sh", &format!("{}sleep 60\n", begins(&log, OFFERS_NOTHING)));
    assert_eq!(sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(20)), SignedOut::NotOffered);
    assert_eq!(methods_told(&log), ["initialize"], "`logout` is sent to an agent that said it can, and to no other");
}

#[test]
fn a_program_that_refuses_the_sign_out_gives_its_reason() {
    let scratch = Scratch::new("sign-out-refused");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!("{}read -r out\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{{\"code\":-32603,\"message\":\"the keychain is locked\"}}}}'\n", begins(&log, OFFERS));
    let launch = agent(dir, "agent.sh", &body);
    assert_eq!(sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(20)), SignedOut::Failed("the keychain is locked".to_string()));
}

#[cfg(unix)]
#[test]
fn a_program_that_never_answers_is_ended_at_the_limit_and_says_so() {
    let scratch = Scratch::new("sign-out-silent");
    let dir = scratch.create();
    let pids = dir.join("pid");
    let body = format!("echo $$ > '{}'\nread -r init\nprintf '%s\\n' '{OFFERS}'\nread -r out\nsleep 60\n", pids.display());
    let launch = agent(dir, "agent.sh", &body);
    let then = Instant::now();
    let done = sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(2));
    let SignedOut::Failed(why) = done else { panic!("it did not answer: {done:?}") };
    assert!(why.contains("did not answer"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "{:?}", then.elapsed());
    let pid: i32 = std::fs::read_to_string(&pids).unwrap().trim().parse().unwrap();
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    // SAFETY: signal 0 only asks whether the process is there.
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the program is ended with the sign-out");
}

#[test]
fn a_program_that_ends_before_it_answers_gives_what_it_said_on_its_error_output() {
    let scratch = Scratch::new("sign-out-ends");
    let dir = scratch.create();
    let launch = agent(dir, "agent.sh", "read -r init\necho 'not signed in' >&2\nexit 1\n");
    let SignedOut::Failed(why) = sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(20)) else { panic!("it ended") };
    assert!(why.contains("before it signed out") && why.contains("not signed in"), "{why}");
}

#[test]
fn a_program_that_is_not_there_is_a_failed_sign_out_that_says_so() {
    let scratch = Scratch::new("sign-out-missing");
    let dir = scratch.create();
    let launch = Launch { program: dir.join("no-such-agent"), args: Vec::new(), cwd: dir.to_path_buf(), launcher: None, card_within: None };
    let SignedOut::Failed(why) = sign_out_with(&launch, ("CLAUDE_CONFIG_DIR", dir), None, Duration::from_secs(5)) else { panic!("it is not there") };
    assert!(why.starts_with("it could not be run"), "{why}");
}
