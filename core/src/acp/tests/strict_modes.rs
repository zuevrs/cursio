//! What strict mode does when a line is built (`acp::strict`, fix135 `s2`): the four builders of `wire.rs` check what they build, a mode says what a
//! violation does, and none of it is in a build that is shipped.

use super::*;
use crate::acp::strict;
use crate::acp::strict::mode::{Counts, Mode, counts, report_to, with_mode, written};
use crate::acp::strict::table::Verdict;
use std::path::{Path, PathBuf};

fn untyped() -> Value {
    json!({"sessionId": "s1", "configId": "fast_mode", "value": true})
}

fn typed() -> Value {
    json!({"sessionId": "s1", "configId": "fast_mode", "type": "boolean", "value": true})
}

/// The line that the untyped switch is refused with, in the words of the log.
const REFUSED: &str = "acp-strict: session/set_config_option: params: none of the 2 variants fits: the boolean one wants \"type\"";

/// The words that a panic carries.
fn panic_words(run: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let payload = std::panic::catch_unwind(run).expect_err("it should have panicked");
    payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|words| words.to_string())).unwrap_or_default()
}

fn own_file(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-strict-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn the_variable_names_a_mode_and_a_unit_test_fails_by_default() {
    assert_eq!(Mode::named(Some("off"), Mode::Fail), Mode::Off);
    assert_eq!(Mode::named(Some(" warn\n"), Mode::Fail), Mode::Warn);
    assert_eq!(Mode::named(Some("fail"), Mode::Warn), Mode::Fail);
    assert_eq!(Mode::named(None, Mode::Warn), Mode::Warn, "no word: what the build says");
    assert_eq!(Mode::named(Some("loud"), Mode::Warn), Mode::Warn, "a word that is none of the three: what the build says");
    assert_eq!(Mode::from_words(None), Mode::Fail, "a unit test fails at the first violation; the scripted app, which is not a test build, warns");
}

#[test]
fn in_fail_mode_a_line_that_a_real_agent_refuses_is_a_panic_that_names_it() {
    let words = with_mode(Mode::Fail, || panic_words(|| drop(request(5, "session/set_config_option", untyped()))));
    assert_eq!(words, REFUSED);
    // The typed shape that the Thread sends since r124 goes through.
    let line = with_mode(Mode::Fail, || request(5, "session/set_config_option", typed()));
    assert!(line.contains("\"type\":\"boolean\""), "{line}");
}

#[test]
fn in_warn_mode_the_line_is_written_down_once_counted_and_built_all_the_same() {
    let (line, lines, seen) = with_mode(Mode::Warn, || {
        let line = request(5, "session/set_config_option", untyped());
        (line, written(), counts())
    });
    assert!(line.contains("\"method\":\"session/set_config_option\""), "the line is built as it was: {line}");
    assert_eq!(lines, vec![REFUSED.to_string()], "one line, in the words of the pack");
    assert_eq!((seen.invalid, seen.valid), (1, 0), "{seen:?}");
    with_mode(Mode::Warn, || {
        drop(request(6, "session/set_config_option", typed()));
        assert_eq!(counts().valid, 1);
        assert!(written().is_empty(), "a valid line writes nothing");
    });
}

#[test]
fn in_off_mode_nothing_is_checked_or_counted() {
    with_mode(Mode::Off, || {
        drop(request(5, "session/set_config_option", untyped()));
        assert_eq!(counts(), Counts::default());
        assert!(written().is_empty());
    });
}

#[test]
fn a_method_that_no_schema_has_and_that_is_an_agents_own_is_passed_through_and_counted() {
    with_mode(Mode::Fail, || {
        let line = request(9, "cursor/ask_question", json!({"anything": [1, 2]}));
        assert!(line.contains("cursor/ask_question"));
        assert_eq!(counts().extension, 1);
        assert_eq!(counts().invalid, 0);
    });
    // A slip in a name that the protocol owns is no extension.
    let words = with_mode(Mode::Fail, || panic_words(|| drop(request(9, "session/promt", json!({})))));
    assert_eq!(words, "acp-strict: session/promt: no schema has this method, and it is not one of the known extensions");
}

#[test]
fn a_notice_and_a_refusal_are_checked_as_well() {
    let words = with_mode(Mode::Fail, || panic_words(|| drop(notice("session/cancel", json!({})))));
    assert_eq!(words, "acp-strict: session/cancel: params: wants \"sessionId\"");
    with_mode(Mode::Fail, || {
        drop(notice("session/cancel", json!({"sessionId": "s1"})));
        drop(refuse(&json!(3), NO_SUCH_METHOD, "this client does not do that"));
        drop(refuse(&json!("x"), AUTH_REQUIRED, "sign in"));
        assert_eq!(counts().valid, 3);
    });
    let words = with_mode(Mode::Fail, || panic_words(|| drop(refuse(&json!(null), NO_SUCH_METHOD, "x"))));
    assert_eq!(words, "acp-strict: (a refusal): id: wants a number or a string, got null");
}

#[test]
fn an_answer_is_held_to_the_answer_of_the_method_that_the_agent_asked() {
    strict::heard(&json!(41), "session/request_permission");
    let words = with_mode(Mode::Fail, || panic_words(|| drop(reply(&json!(41), json!({"outcome": {"outcome": "selected"}})))));
    assert_eq!(words, "acp-strict: session/request_permission: result.outcome: none of the 2 variants fits: the selected one wants \"optionId\"");
    with_mode(Mode::Fail, || {
        drop(reply(&json!(41), json!({"outcome": {"outcome": "selected", "optionId": "once"}})));
        drop(reply(&json!(41), json!({"outcome": {"outcome": "cancelled"}})));
        assert_eq!(counts().valid, 2);
        // An answer to a request that nobody heard is told by nothing, and counted.
        drop(reply(&json!(4242), json!({"anything": true})));
        assert_eq!(counts().unmatched, 1);
    });
    // The id the agent wrote is the key: a string is not the number with the same digits.
    strict::heard(&json!("7"), "fs/read_text_file");
    with_mode(Mode::Fail, || {
        drop(reply(&json!("7"), json!({"content": "abc"})));
        drop(reply(&json!(7), json!({"anything": true})));
        assert_eq!((counts().valid, counts().unmatched), (1, 1));
    });
}

#[test]
fn the_engine_hears_the_requests_of_the_agent_and_so_its_answers_are_checked() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": 1700, "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": {"toolCallId": "c1"}, "options": []}}));
    assert_eq!(strict::heard_of(&json!(1700)).as_deref(), Some("session/request_permission"));
    talk.hears(json!({"jsonrpc": "2.0", "id": "ask-1", "method": "cursor/no_such_thing", "params": {}}));
    assert_eq!(strict::heard_of(&json!("ask-1")).as_deref(), Some("cursor/no_such_thing"));
    assert_eq!(talk.sent.last().unwrap()["error"]["code"], NO_SUCH_METHOD, "the refusal of a method it does not know, which is valid");
}

#[test]
fn the_files_get_a_line_each_and_the_tally_says_what_was_checked() {
    let (log, tally) = (own_file("log"), own_file("tally"));
    let said = Verdict::Invalid("params: wants \"sessionId\"".to_string());
    // Warn writes the line to the log file; the tally has every message.
    report_to(Mode::Warn, "notice", "session/cancel", &said, Some(&log), Some(&tally));
    report_to(Mode::Warn, "request", "session/prompt", &Verdict::Valid, Some(&log), Some(&tally));
    report_to(Mode::Warn, "answer", "cursor/ask_question", &Verdict::Extension, Some(&log), Some(&tally));
    let log_text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(log_text, "acp-strict: session/cancel: params: wants \"sessionId\"\n", "one line for the one violation");
    assert_eq!(std::fs::read_to_string(&tally).unwrap(), "session/cancel\tnotice\tinvalid\nsession/prompt\trequest\tvalid\ncursor/ask_question\tanswer\textension\n");
    // Off writes no violation and fail does not reach the file: it stops.
    let (log2, tally2) = (own_file("log2"), own_file("tally2"));
    report_to(Mode::Off, "notice", "session/cancel", &said, Some(&log2), Some(&tally2));
    assert!(!log2.exists(), "off writes no line");
    let words = panic_words(|| report_to(Mode::Fail, "notice", "session/cancel", &Verdict::Invalid("params: wants \"sessionId\"".to_string()), None, None));
    assert_eq!(words, "acp-strict: session/cancel: params: wants \"sessionId\"");
    for path in [log, tally, log2, tally2] {
        let _ = std::fs::remove_file(path);
    }
}

// ---- the strict code is for the tests and the scripted app

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

// MENDED to the new fact (the engine asks `host::strict_*` and names nothing of the module): the places that build a line for an agent or hear one no longer name
// strict mode, and only the two places that tell `host` do.
/// Where the code of strict mode is named in what is shipped, and how many times: each of them stands in an item under a line that keeps it out of the app that
/// people run and the headless server. A new place that names strict mode comes here with its reason.
const NAMED_IN: [(&str, usize); 2] = [
    ("core/src/host.rs", 1),     // what a test finds without being told
    ("src/host_gui.rs", 1), // what the scripted app tells at its start
];

// Tests own their checks. The scripted host includes the same implementation separately.
const KEPT_OUT_BY: [&str; 3] = ["#[cfg(test)]", "#[cfg(all(feature = \"offscreen\", not(test)))]", "#[cfg(any(test, test_support))]"];

/// The attribute lines over the function that holds line `n` (every place here is a function at the left edge of its file).
fn attributes_over<'a>(lines: &[&'a str], n: usize) -> Vec<&'a str> {
    let start = (0..=n).rev().find(|&at| lines[at].starts_with("fn ") || lines[at].starts_with("pub fn ")).expect("the place is in a function");
    lines[..start].iter().rev().take_while(|line| line.trim_start().starts_with("#[")).map(|line| line.trim()).collect()
}

#[test]
fn the_strict_code_is_named_in_no_build_but_the_tests_and_the_scripted_app() {
    let root = crate::testkit::tree::root();
    // The module itself.
    let acp = std::fs::read_to_string(root.join("core/src/acp.rs")).unwrap();
    let lines: Vec<&str> = acp.lines().collect();
    let at = lines.iter().position(|line| line.trim() == "pub mod strict;").expect("src/acp.rs declares the module");
    assert_eq!(lines[at - 1].trim(), KEPT_OUT_BY[2], "the module is declared under the line that keeps it out of the app");
    let main = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    let lines: Vec<_> = main.lines().collect();
    let at = lines.iter().position(|line| *line == "mod scripted_strict;").unwrap();
    assert_eq!(lines[at - 2], KEPT_OUT_BY[1]);
    // Each place that names it.
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("core/src"), &mut files);
    let mut found = Vec::new();
    for path in files {
        let relative = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let tests = relative.contains("/tests/") || relative.contains("/window_tests/") || relative.ends_with("tests.rs") || relative.contains("_tests");
        if tests || relative.starts_with("core/src/acp/strict") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut count = 0;
        for (n, line) in lines.iter().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains("acp::strict") || code.contains("super::strict") || code.contains("scripted_strict::") {
                count += 1;
                let kept = attributes_over(&lines, n);
                assert!(kept.iter().any(|attribute| KEPT_OUT_BY.contains(attribute)), "{relative}, line {}: strict mode is named in an item with nothing over it to keep it out of the app: {line}", n + 1);
            }
            assert!(!code.contains("acp-strict"), "{relative}, line {}: the words of a violation belong to strict mode's own files: {line}", n + 1);
        }
        if count > 0 {
            found.push((relative, count));
        }
    }
    found.sort();
    let mut want: Vec<(String, usize)> = NAMED_IN.iter().map(|(file, count)| (file.to_string(), *count)).collect();
    want.sort();
    assert_eq!(found, want, "the places that name strict mode are not the listed ones: add the place to NAMED_IN with its reason, under the line that keeps it out");
}
