//! The record of an agent's lines (build154, B3): its shape, who may read the file, what is taken out of it, how long a line and the file may be, and that
//! the three pipes of an agent that was started are written. A stand-in program, never a real agent.

use super::*;
use crate::acp::traffic::{Traffic, Way};
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use crate::testkit::small::mode_of;

/// A file of this run's own for a record.
fn record_path(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name).join("traffic.jsonl")
}

/// The lines of a record, each as the JSON that it is.
fn lines_of(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path).unwrap().lines().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

#[test]
fn each_line_is_one_json_object_in_the_shape_of_the_tap_and_in_the_order_it_went() {
    let path = record_path("traffic-shape");
    let traffic = Traffic::open(&path).unwrap();
    traffic.line(Way::To, r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);
    traffic.line(Way::From, r#"{"jsonrpc":"2.0","id":1,"result":{}}"#);
    traffic.line(Way::Error, "a word of the agent's own");
    let lines = lines_of(&path);
    assert_eq!(lines.len(), 3, "{lines:?}");
    for (line, sign) in lines.iter().zip([">", "<", "!"]) {
        // The keys of `tools/wires/tap.py`, so that its scrub and replay read this as they read that.
        let mut keys: Vec<&str> = line.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["d", "line", "t"], "{line}");
        assert_eq!(line["d"], sign, "{line}");
        assert!(line["t"].as_f64().is_some_and(|seconds| seconds >= 0.0), "{line}");
    }
    assert_eq!(lines[0]["line"], r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#, "the text is as it went");
    assert_eq!(lines[2]["line"], "a word of the agent's own");
    assert!(lines[1]["t"].as_f64() >= lines[0]["t"].as_f64() && lines[2]["t"].as_f64() >= lines[1]["t"].as_f64(), "{lines:?}");
}

#[cfg(unix)]
#[test]
fn the_file_is_private_to_its_owner_and_so_is_one_that_was_there_before_and_what_it_held_stays() {
    let fresh = record_path("traffic-private");
    Traffic::open(&fresh).unwrap();
    assert_eq!(mode_of(&fresh), 0o600);
    let old = record_path("traffic-private-old");
    std::fs::write(&old, "an old line\n").unwrap();
    crate::os_fs::set_mode(&old, 0o644).unwrap();
    let traffic = Traffic::open(&old).unwrap();
    traffic.line(Way::To, "a new one");
    assert_eq!(mode_of(&old), 0o600, "it was open to others, and what is written into it is not");
    let text = std::fs::read_to_string(&old).unwrap();
    assert!(text.starts_with("an old line\n") && text.contains("a new one"), "{text}");
}

#[test]
fn keys_tokens_and_the_home_folder_are_taken_out_of_each_line_and_the_words_round_them_stay() {
    // The home of the record is the program's (`traffic::clean`): what `HOME` says on a Unix and `USERPROFILE` on Windows, which has no `HOME`.
    let home = crate::config::home_of(crate::procinfo::home().map(std::path::PathBuf::into_os_string)).to_string_lossy().into_owned();
    let secrets = ["sk-ant-api03-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789", "ghp_AbCdEfGhIjKlMnOpQrStUvWxYz0123456789", "hunter2isthepassword"];
    let path = record_path("traffic-secrets");
    let traffic = Traffic::open(&path).unwrap();
    traffic.line(
        Way::To,
        &format!(
            r#"{{"method":"session/new","params":{{"cwd":"{home}/project","mcpServers":[{{"name":"x","env":[{{"name":"KEY","value":"{}"}}],"headers":[{{"name":"Authorization","value":"Bearer {}"}}]}}]}}}}"#,
            secrets[0], secrets[1]
        ),
    );
    traffic.line(Way::Error, &format!("password={}", secrets[2]));
    let text = std::fs::read_to_string(&path).unwrap();
    for secret in secrets {
        assert!(!text.contains(secret), "a secret is in the record");
    }
    assert!(text.contains("session/new") && text.contains("mcpServers") && text.contains("project"), "the words round them stay: {text}");
    if home.len() > 1 {
        assert!(!text.contains(&format!("{home}/")), "the home folder is in the record");
        assert!(text.contains("~/project"), "{text}");
    }
}

#[test]
fn a_line_of_json_that_lost_a_value_with_no_quotes_to_the_scrub_is_json_still_with_null_in_its_place() {
    let path = record_path("traffic-null");
    let traffic = Traffic::open(&path).unwrap();
    // Names that look like a secret's over an object (`auth`, as an agent words its first answer), `null` and a list lose the value; a number and a quoted word are kept or are a string still.
    traffic.line(
        Way::From,
        r#"{"jsonrpc":"2.0","id":0,"result":{"agentCapabilities":{"auth":{"logout":{}},"loadSession":true},"_meta":{"quota":{"token_count":null,"cookies":["a","b"],"max_tokens":4096,"api_key":"abc123"}}}}"#,
    );
    // A line that was no JSON keeps what the scrub made of it, and so does a line whose words only say `<removed>` inside a string.
    traffic.line(Way::Error, "ANTHROPIC_API_KEY=abc123 was set");
    traffic.line(Way::To, r#"{"text":"the word <removed> in a sentence of the person's","after":"a \"quoted\" word and <removed>"}"#);
    let lines = lines_of(&path);
    let wire: Value = serde_json::from_str(lines[0]["line"].as_str().unwrap()).expect("the line of the wire is JSON still");
    let (capabilities, quota) = (&wire["result"]["agentCapabilities"], &wire["result"]["_meta"]["quota"]);
    assert!(capabilities["auth"].is_null() && capabilities["loadSession"] == true, "{wire}");
    assert!(quota["token_count"].is_null() && quota["cookies"].is_null(), "{wire}");
    assert_eq!((quota["max_tokens"].as_u64(), quota["api_key"].as_str()), (Some(4096), Some("<removed>")), "{wire}");
    assert_eq!(lines[1]["line"], "ANTHROPIC_API_KEY=<removed> was set");
    assert_eq!(lines[2]["line"], r#"{"text":"the word <removed> in a sentence of the person's","after":"a \"quoted\" word and <removed>"}"#);
}

#[test]
fn a_long_line_is_cut_and_says_how_long_it_was_and_a_short_one_is_whole() {
    let path = record_path("traffic-long");
    let traffic = Traffic::open(&path).unwrap();
    let long = "a quiet word ".repeat(10_000);
    traffic.line(Way::From, &long);
    traffic.line(Way::From, "short");
    let lines = lines_of(&path);
    let said = lines[0]["line"].as_str().unwrap();
    assert!(said.len() < (16 << 10) + 64, "{} bytes", said.len());
    assert!(said.starts_with("a quiet word a quiet word"), "{said}");
    assert!(said.ends_with(&format!("[cut: the line is {} bytes]", long.len())), "{said}");
    assert_eq!(lines[1]["line"], "short");
}

#[test]
fn the_file_stops_at_its_limit_with_one_line_that_says_so_and_what_comes_after_is_not_written() {
    let path = record_path("traffic-full");
    let traffic = Traffic::open_within(&path, 600).unwrap();
    for at in 0..40 {
        traffic.line(Way::To, &format!("line number {at} of the run, with a few words to fill it"));
    }
    let lines = lines_of(&path);
    let last = lines.last().unwrap();
    assert_eq!((last["d"].as_str(), last["line"].as_str().is_some_and(|words| words.contains("the record is full"))), (Some("!"), true), "{last}");
    assert!(lines.len() < 15, "{} lines: it stopped", lines.len());
    let size = std::fs::metadata(&path).unwrap().len();
    traffic.line(Way::To, "after it was full");
    assert_eq!(std::fs::metadata(&path).unwrap().len(), size, "nothing is written after the note");
    // A file that was over the limit before is as full as one that filled up: its first line writes the note, and stops.
    let again = Traffic::open_within(&path, 600).unwrap();
    again.line(Way::To, "a later run");
    assert!(!std::fs::read_to_string(&path).unwrap().contains("a later run"));
}

#[test]
fn a_file_that_cannot_be_opened_is_an_error_the_agent_never_hears_of() {
    assert!(Traffic::open(Path::new("/nonexistent-folder-of-the-traffic-test/record.jsonl")).is_err());
}

#[cfg(unix)]
#[test]
fn the_three_pipes_of_a_started_agent_are_recorded_and_it_is_heard_as_before() {
    let path = record_path("traffic-pipes");
    let traffic: &'static Traffic = Box::leak(Box::new(Traffic::open(&path).unwrap()));
    // It reads one line, answers it, and says a word on its error output.
    let script = r#"read line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{}}'; echo oops >&2"#;
    let command = vec!["sh".to_string(), "-c".to_string(), script.to_string()];
    let cwd = std::env::temp_dir();
    let accounts = crate::testkit::scratch::fresh("traffic-pipes-accounts");
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let own = |_: &str| false;
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false };
    let agent = cli::start_agent_logged(&start, &tx, &backlog, Some(traffic)).unwrap();
    agent.to.send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#.to_string()).unwrap();
    // Each line is written to the record before the engine is told it, so what has been heard is in the file.
    let (mut answered, mut warned) = (false, false);
    while !(answered && warned) {
        match rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("the stand-in agent speaks") {
            Ev::Agent(_) => answered = true,
            Ev::Log(text) if text == "oops" => warned = true,
            _ => {}
        }
    }
    drop(agent);
    let lines: Vec<(String, String)> = lines_of(&path).iter().map(|line| (line["d"].as_str().unwrap().to_string(), line["line"].as_str().unwrap().to_string())).collect();
    assert!(lines.contains(&(">".into(), r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#.into())), "{lines:?}");
    assert!(lines.contains(&("<".into(), r#"{"jsonrpc":"2.0","id":1,"result":{}}"#.into())), "{lines:?}");
    assert!(lines.contains(&("!".into(), "oops".into())), "{lines:?}");
}
