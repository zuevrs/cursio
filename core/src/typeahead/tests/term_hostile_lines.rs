//! What a program that draws where a person types can make of the record of commands and of the grey rest after them. The line is
//! read out of the screen when Enter is sent, and the screen is whatever a program drew there: so each of these is given lines that
//! no person typed (a control character, a line feed in the middle, a bidi override, a megabyte), and a record that a program could
//! have filled with bytes of its own.

use crate::atomic_file::kit;
use crate::testkit::hostile;
use crate::testkit::mutate::{self, Rng};
use crate::typeahead::log::{MAX_RUNS, worth_keeping};
use crate::typeahead::secret::looks_secret;
use crate::typeahead::tail::one_off_after;
use crate::typeahead::{Evidence, FILE, Log, Run, pick};
use std::collections::HashMap;

const NOW: u64 = 1_800_000_000_000;

/// Lines for the screen to have: the hostile texts, and what a program draws that a person could not type.
fn drawn() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = hostile::texts().into_iter().map(|(name, text)| (name.to_string(), text)).collect();
    let more: Vec<(&str, String)> = vec![
        ("a NUL", "ls\0 -la".into()),
        ("an escape sequence", "ls \x1b[2J\x1b]0;x\x07".into()),
        ("a line feed inside", "ls\nrm -rf x".into()),
        ("a carriage return inside", "ls\rrm x".into()),
        ("a tab", "ls\t-la".into()),
        ("a delete", "ls\x7f".into()),
        ("a C1 control", "ls\u{9b}31m".into()),
        ("a next line", "ls\u{85}x".into()),
        ("a line separator", "ls\u{2028}x".into()),
        ("a bidi override", "ls \u{202e}gpj.txt".into()),
        ("400 letters", "a".repeat(400)),
        ("401 letters", "a".repeat(401)),
        ("400 two-byte letters", "\u{e9}".repeat(400)),
        ("401 two-byte letters", "\u{e9}".repeat(401)),
        ("a megabyte", "a".repeat(1 << 20)),
        ("a megabyte of words", "git status ".repeat(100_000)),
        ("ordinary", "cargo test --locked".into()),
        ("padded", "  cargo test".into()),
        ("padded at the end", "cargo test   ".into()),
    ];
    out.extend(more.into_iter().map(|(name, text)| (name.to_string(), text)));
    out
}

#[test]
fn a_line_that_a_program_drew_is_kept_only_when_a_person_could_have_typed_it() {
    for (name, raw) in drawn() {
        let kept = worth_keeping(&raw);
        if let Some(line) = &kept {
            assert!(!line.chars().any(char::is_control), "{name}: a control character was kept");
            assert!(line.chars().count() <= 400, "{name}: {} letters were kept", line.chars().count());
            assert_eq!(line.as_str(), line.trim(), "{name}: blanks were kept round it");
            assert!(!raw.starts_with(char::is_whitespace), "{name}: a line that begins with a blank is not remembered");
        }
        let log = Log::in_memory();
        assert_eq!(log.note(NOW, "/work", &raw, Some(0)), kept.is_some(), "{name}");
        assert_eq!(log.runs().first().map(|run| run.line.clone()), kept, "{name}");
    }
    // The folder is as much a program's to say as the line is: it has to be one, and one that could be remembered.
    let long = format!("/{}", "a".repeat(400));
    for folder in ["", "work", "/a\nb", "/a\0b", "/a\u{85}b", "/a\x1bb", long.as_str()] {
        assert!(!Log::in_memory().note(NOW, folder, "cargo test", Some(0)), "{folder:?}");
    }
    assert!(Log::in_memory().note(NOW, &format!("/{}", "a".repeat(399)), "cargo test", None));
}

#[test]
fn the_record_in_a_file_is_one_row_to_a_line_and_comes_back_as_it_was_kept() {
    let dir = kit::folder("term-hostile-runs");
    let file = dir.join(FILE);
    let log = Log::open(file.clone(), NOW);
    for (at, (_, raw)) in drawn().into_iter().enumerate() {
        log.note(NOW + at as u64, "/work", &raw, Some(at as i32 - 5));
    }
    let kept = log.runs();
    assert!(!kept.is_empty());
    let text = std::fs::read_to_string(&file).expect("a file of text");
    assert_eq!(text.lines().count(), kept.len(), "a row for each run, each on a line of its own");
    for line in text.lines() {
        serde_json::from_str::<serde_json::Value>(line).expect("a row is JSON");
    }
    assert_eq!(*Log::open(file.clone(), NOW + 1_000_000).runs(), *kept);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_of_bytes_that_a_program_could_have_made_is_read_as_far_as_it_can_be_believed() {
    let dir = kit::folder("term-hostile-runs-file");
    let mut rng = Rng::new(0x7e51_0003);
    let row = |at: &str, folder: &str, line: &str, exit: &str| format!("{{\"at\":{at},\"folder\":\"{folder}\",\"line\":\"{line}\",\"exit\":{exit}}}\n");
    let believed = row(&NOW.to_string(), "/work", "cargo test", "0");
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("random", (0..100_000).map(|_| rng.word() as u8).collect()),
        ("a line of two megabytes", vec![b'a'; 2 << 20]),
        ("braces", b"{".repeat(1 << 20)),
        ("quotes", b"{\"line\":\"".repeat(100_000)),
        (
            "numbers that are too large, and the future",
            [
                row("99999999999999999999999", "/w", "ls", "1"),
                row("18446744073709551615", "/w", "ls -la", "-2147483648"),
                row("-1", "/w", "x", "0"),
                row(&NOW.to_string(), "/w", "ls", "99999999999"),
                believed.clone(),
            ]
            .concat()
            .into_bytes(),
        ),
        (
            "rows that are not to be believed",
            [
                row(&NOW.to_string(), "relative", "ls", "0"),
                row(&NOW.to_string(), "/a\\nb", "ls", "0"),
                row(&NOW.to_string(), "/w", "ls\\u0000x", "0"),
                row(&NOW.to_string(), "/w", "ls\\u001b[2J", "0"),
                row(&NOW.to_string(), "/w", " leading blank", "0"),
                row(&NOW.to_string(), "/w", "", "0"),
                row(&NOW.to_string(), "/w", "export API_KEY=sk-abcdefghijklmnopqrstuvwxyz0123456789", "0"),
                believed.clone(),
            ]
            .concat()
            .into_bytes(),
        ),
        ("more rows than are kept", (0..20_000u64).flat_map(|n| row(&(NOW - n).to_string(), "/work", &format!("cargo test {n}"), "0").into_bytes()).collect()),
    ];
    for (index, (what, bytes)) in files.into_iter().enumerate() {
        let file = dir.join(format!("{index}.jsonl"));
        std::fs::write(&file, &bytes).expect("a file to read");
        let log = mutate::within(what, 2, || Log::open(file.clone(), NOW));
        let runs = log.runs();
        assert!(runs.len() <= MAX_RUNS, "{what}: {} runs are kept", runs.len());
        for run in runs.iter() {
            assert_eq!(worth_keeping(&run.line).as_deref(), Some(run.line.as_str()), "{what}: {:?} is not believed", run.line);
            assert!(run.folder.starts_with('/') && run.folder.len() <= 400 && !run.folder.contains('\n'), "{what}: {:?}", run.folder);
        }
        if what.starts_with("rows that are not") {
            assert_eq!(runs.len(), 1, "{what}: {runs:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hint_after_whatever_was_typed_is_the_rest_of_a_line_and_never_cuts_a_letter() {
    let lines: Vec<String> = drawn().into_iter().map(|(_, text)| text).filter(|text| text.len() < 2000).collect();
    let counts: HashMap<String, u32> = HashMap::new();
    let runs: Vec<Run> = lines.iter().map(|line| Run { at: NOW, folder: "/work".into(), line: line.clone(), exit: Some(0) }).collect();
    let evidence = Evidence { shell: &lines, counts: &counts, runs: &runs, folder: Some("/work"), now: NOW };
    let mut offered = 0;
    hostile::each_cut(0, |typed, _| {
        if let Some(hint) = pick(typed, &evidence) {
            let line = format!("{typed}{}", hint.rest);
            assert!(lines.contains(&line), "{typed:?} was offered the rest {:?}, which is no line there is", hint.rest);
            assert!(!hint.rest.is_empty() && !line.chars().any(char::is_control));
            offered += 1;
        }
    });
    assert!(offered > 0, "the test offered nothing");
}

#[test]
fn the_questions_asked_of_a_line_cost_what_the_line_is_worth() {
    let shapes: Vec<(&str, String)> = vec![
        ("a megabyte of one letter", "a".repeat(1 << 20)),
        ("a megabyte of words", "git status ".repeat(100_000)),
        ("a megabyte of settings", "A=b ".repeat(250_000)),
        ("a megabyte of base64", "QUFB".repeat(262_144)),
        ("a megabyte of equals signs", "=".repeat(1 << 20)),
        ("a megabyte of colons", ":".repeat(1 << 20)),
        ("a megabyte of slashes", "/".repeat(1 << 20)),
        ("a megabyte of options", "--x ".repeat(250_000)),
        ("a megabyte of quotes", "\"".repeat(1 << 20)),
        ("a megabyte of two-byte letters", "\u{44f}".repeat(500_000)),
        ("ten megabytes of words", "ab ".repeat(3_500_000)),
    ];
    for (what, line) in &shapes {
        let first = line.chars().next().map_or(0, char::len_utf8);
        mutate::within(&format!("looks_secret on {what}"), 2, || looks_secret(line));
        mutate::within(&format!("one_off_after on {what}"), 2, || one_off_after(&line[..first], line));
        mutate::within(&format!("worth_keeping on {what}"), 2, || worth_keeping(line));
    }
}
