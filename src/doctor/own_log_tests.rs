//! What `cursio doctor --session` says of an agent's own log (`fix192_real_sweep_faults`, t1, b813): counts and one plain line, and the one line
//! that matters, a log that has lines and none of a shape the card knows. OpenCode 1.19.0 wrote its log another way than the card said, no turn
//! ended for a refused provider, and nothing showed that the card had rotted; the canary that runs this command on a real machine is how the
//! next change of that kind is seen at once. Each test writes its log into a folder of its own, never the person's.

use super::cards::{own_log_state, session_counts};
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use crate::vendors::own_log::OwnLog;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A line of OpenCode 1.19.0's own file, copied from the one the sweep of 2026-11-04 read (an INFO line: no secret in it).
const KEYED: &str = r#"timestamp=2026-11-04T05:13:43.094Z level=INFO run=031ae05a message="llm runtime selected" llm.runtime=ai-sdk llm.provider=opencode llm.model=big-pickle"#;

/// A line of the older shape (OpenCode 1.2.20's, the head of one of a Mac mini's own files), its words changed.
const BARE: &str = "INFO  2026-11-03T14:17:05 +12ms service=default version=1.2.20 args=[] opencode started";

fn facts() -> &'static OwnLog {
    VendorId::OpenCode.spec().acp_quirks.own_log().expect("OpenCode's card names its log")
}

fn made(scratch: &Scratch) -> PathBuf {
    scratch.create().to_path_buf()
}

fn put(folder: &Path, name: &str, lines: &[&str], age_secs: u64) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    let at = SystemTime::now() - Duration::from_secs(age_secs);
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
    path
}

#[test]
fn a_log_of_the_shapes_the_card_knows_is_counted_and_no_word_of_it_is_told() {
    let scratch = Scratch::new("doctor-own-log-known");
    let folder = made(&scratch);
    let secret = r#"timestamp=2026-11-04T05:13:44.000Z level=ERROR message="stream error" session.id=s1 error.error="Bearer sk-live-0123456789abcdefghijklmnop was refused""#;
    put(&folder, "opencode.log", &[KEYED, BARE, secret], 5);
    let (state, said) = own_log_state(facts(), "opencode", &[folder]);
    assert_eq!(state, serde_json::json!({"file": true, "lines": 3, "known": 3}));
    assert_eq!(said, "opencode: its newest log is read, 3 of its 3 lines are of a shape the card knows");
    for told in [state.to_string(), said] {
        assert!(!told.contains("sk-live") && !told.contains("refused") && !told.contains("llm runtime"), "counts, not words: {told}");
    }
}

#[test]
fn a_log_that_has_lines_and_none_of_a_shape_the_card_knows_is_said_so_in_one_plain_line() {
    let scratch = Scratch::new("doctor-own-log-rotted");
    let folder = made(&scratch);
    // What an update could write instead: one JSON object a line, with a level and a time of its own words.
    let lines = [
        r#"{"time":"2026-11-04T05:13:43Z","severity":"info","event":"runtime selected"}"#,
        r#"{"time":"2026-11-04T05:13:44Z","severity":"error","event":"stream error","session":"s1"}"#,
        r#"{"time":"2026-11-04T05:13:45Z","severity":"info","event":"done"}"#,
    ];
    put(&folder, "opencode.log", &lines, 5);
    let (state, said) = own_log_state(facts(), "opencode", &[folder]);
    assert_eq!(state, serde_json::json!({"file": true, "lines": 3, "known": 0}));
    assert!(!said.contains('\n'), "one line: {said:?}");
    assert!(said.starts_with("opencode: its newest log has 3 lines and none is of a shape the card knows"), "{said}");
    assert!(said.contains("OpenCode 1.19.0 and 1.2.20"), "it names the versions that the card was made from: {said}");
    assert!(said.contains("a failure of its provider is not told"), "it says what that costs: {said}");
    assert!(!said.contains("stream error"), "no word of the log: {said}");
}

#[test]
fn a_line_of_the_old_shape_or_the_new_among_lines_of_neither_is_known_and_the_rest_are_not() {
    let scratch = Scratch::new("doctor-own-log-mixed");
    let folder = made(&scratch);
    put(&folder, "opencode.log", &[KEYED, "a line that is no shape", BARE, "", "   ", r#"{"json": true}"#], 5);
    let (state, _) = own_log_state(facts(), "opencode", &[folder]);
    assert_eq!(state, serde_json::json!({"file": true, "lines": 4, "known": 2}), "empty lines are not counted, the others are");
}

#[test]
fn no_log_and_an_empty_log_are_said_plainly_and_neither_is_the_alarm() {
    let scratch = Scratch::new("doctor-own-log-none");
    let folder = made(&scratch);
    let (state, said) = own_log_state(facts(), "opencode", std::slice::from_ref(&folder));
    assert_eq!(state, serde_json::json!({"file": false, "lines": 0, "known": 0}));
    assert_eq!(said, "opencode: no log of its own was found, so a failure of its provider cannot be read from it");
    let (state, said) = own_log_state(facts(), "opencode", &[scratch_missing(&scratch)]);
    assert_eq!(state["file"], false, "a folder that is not there is no log: {said}");
    std::fs::write(folder.join("opencode.log"), "").unwrap();
    let (state, said) = own_log_state(facts(), "opencode", &[folder]);
    assert_eq!(state, serde_json::json!({"file": true, "lines": 0, "known": 0}));
    assert_eq!(said, "opencode: its newest log has no lines yet", "a log that is new has not rotted");
}

fn scratch_missing(scratch: &Scratch) -> PathBuf {
    scratch.path().join("not-there")
}

#[test]
fn only_the_newest_log_is_read_and_a_file_that_is_no_log_or_is_a_link_is_not() {
    let scratch = Scratch::new("doctor-own-log-newest");
    let folder = made(&scratch);
    put(&folder, "opencode-old.log", &[r#"{"old": true}"#, r#"{"old": true}"#], 3_600);
    put(&folder, "opencode.log", &[KEYED, BARE], 60);
    // Newer than both and not a log by its name: not looked at.
    put(&folder, "notes.txt", &[r#"{"notes": true}"#], 1);
    let (state, _) = own_log_state(facts(), "opencode", std::slice::from_ref(&folder));
    assert_eq!(state, serde_json::json!({"file": true, "lines": 2, "known": 2}), "the newest log, whatever its neighbours");
    // A link that is named like a log and points at a real one is left alone, as the engine leaves it (a Windows account that may not make a
    // link to a file has none to leave).
    let other = Scratch::new("doctor-own-log-target");
    let target = put(&made(&other), "target.log", &[KEYED], 1);
    let only_link = Scratch::new("doctor-own-log-link");
    let linked = made(&only_link);
    if crate::os_fs::symlink(&target, linked.join("opencode.log")).is_ok() {
        let (state, _) = own_log_state(facts(), "opencode", &[linked]);
        assert_eq!(state["file"], false, "a link is no log of the agent's own");
    }
}

#[test]
fn the_counts_of_a_session_name_the_log_for_the_agent_that_has_one_and_for_no_other() {
    let scratch = Scratch::new("doctor-own-log-session");
    let folder = made(&scratch);
    put(&folder, "opencode.log", &[KEYED, BARE], 5);
    let (counts, said) = session_counts(Product::OpenCode, &[], |_| vec![folder.clone()]);
    assert_eq!(counts["own_log"], serde_json::json!({"file": true, "lines": 2, "known": 2}));
    assert_eq!(said.as_deref(), Some("opencode: its newest log is read, 2 of its 2 lines are of a shape the card knows"));
    // The preview's own keys are what they were: the log is one more key, and a script that reads `rows`, `user` and `agent` reads the same.
    for key in ["schema", "product", "reader", "exchanges", "rows", "user", "agent", "runs"] {
        assert!(counts.get(key).is_some(), "{key}");
    }
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor] {
        let (counts, said) = session_counts(product, &[], |_| vec![folder.clone()]);
        assert!(counts.get("own_log").is_none(), "{}: no card of it reads a log of its own", product.spec().key);
        assert_eq!(said, None, "{}", product.spec().key);
    }
}

#[test]
fn the_command_still_ends_well_for_an_agent_that_has_a_log_whatever_this_computer_has_of_it() {
    let args: Vec<String> = ["--session", "opencode", "--file", "/nonexistent/cursio-canary/s.jsonl", "--json"].iter().map(|word| word.to_string()).collect();
    assert_eq!(super::command(&args), 0);
}
