//! The file of Cursio's own: that it is bounded, holds no secret and no line typed after a space, and is written only for the
//! folder and the outcome that are known; and `Sent`, which says how a command ended.

use super::fixture::{DAY, NOW};
use crate::typeahead::{Log, Run, Sent, FILE};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static FOLDERS: AtomicU32 = AtomicU32::new(0);

/// An empty folder of its own for one test, and the file in it.
fn scratch() -> (PathBuf, PathBuf) {
    let folder = std::env::temp_dir().join(format!("cursio-typeahead-log-{}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(FILE);
    (folder, file)
}

fn rows(file: &PathBuf) -> Vec<String> {
    std::fs::read_to_string(file).unwrap_or_default().lines().map(str::to_string).collect()
}

#[test]
fn a_run_is_kept_in_memory_and_in_a_file_that_reads_back_the_same() {
    let (folder, file) = scratch();
    let log = Log::open(file.clone(), NOW);
    assert!(log.runs().is_empty());
    assert!(!log.note(NOW - 5, "/work/app", "  cargo test", Some(101)), "a line with a space before it is not kept");
    assert!(log.note(NOW - 4, "/work/app", "cargo test  ", Some(101)), "blanks after it are not part of it");
    assert!(log.note(NOW - 3, "/work/app", "git status", Some(0)));
    assert!(log.note(NOW - 2, "/work/app", "make", None));
    let expected = vec![
        Run { at: NOW - 4, folder: "/work/app".into(), line: "cargo test".into(), exit: Some(101) },
        Run { at: NOW - 3, folder: "/work/app".into(), line: "git status".into(), exit: Some(0) },
        Run { at: NOW - 2, folder: "/work/app".into(), line: "make".into(), exit: None },
    ];
    assert_eq!(*log.runs(), expected);
    let again = Log::open(file.clone(), NOW);
    assert_eq!(*again.runs(), expected);
    // An outcome that was not heard is written as none, and never as a zero.
    let text = std::fs::read_to_string(&file).unwrap();
    let last = text.lines().last().unwrap();
    assert!(!last.contains("exit"), "{last}");
    assert!(text.lines().next().unwrap().contains("\"exit\":101"));
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_only_for_its_owner() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let (folder, file) = scratch();
    let log = Log::open(file.clone(), NOW);
    assert!(log.note(NOW, "/work/app", "ls", Some(0)));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn nothing_secret_nothing_typed_after_a_space_and_nothing_that_is_not_a_command_is_written() {
    let (folder, file) = scratch();
    let log = Log::open(file.clone(), NOW);
    let refused = [
        " ls",
        "\tls",
        "  export TOKEN=abc",
        "export OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
        "curl -H \"Authorization: Bearer abc123\" https://api.example.com",
        "mysql -u root --password=hunter2",
        "git clone https://me:hunter2@github.com/x/y.git",
        "",
        "   ",
        "exit",
        "logout",
        "clear",
        "echo a\u{7}b",
        "echo a\nb",
    ];
    for line in refused {
        assert!(!log.note(NOW, "/work/app", line, Some(0)), "{line:?} was kept");
    }
    let long = format!("echo {}", "x".repeat(500));
    assert!(!log.note(NOW, "/work/app", &long, Some(0)));
    assert!(log.runs().is_empty());
    assert!(!file.exists() || rows(&file).is_empty(), "nothing was written: {:?}", rows(&file));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_run_is_written_only_for_a_folder_that_is_known() {
    let (folder, file) = scratch();
    let log = Log::open(file.clone(), NOW);
    for unknown in ["", "relative/dir", "~/proj", "/with\ncontrol", &format!("/{}", "d".repeat(500))] {
        assert!(!log.note(NOW, unknown, "ls", Some(0)), "{unknown:?} was taken for a folder");
    }
    assert!(rows(&file).is_empty());
    assert!(log.note(NOW, "/work/app", "ls", Some(0)));
    assert_eq!(rows(&file).len(), 1);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn what_is_read_back_is_asked_the_same_questions() {
    let (folder, file) = scratch();
    let keep = |at: u64, line: &str| format!("{{\"at\":{at},\"folder\":\"/work/app\",\"line\":{line:?},\"exit\":0}}");
    let text = [
        keep(NOW - 10, "ls"),
        // A secret, a control character, a line that only leaves, a folder that is not a path, a time that is too old, junk.
        keep(NOW - 9, "export TOKEN=abc"),
        keep(NOW - 8, "echo a\u{7}b"),
        keep(NOW - 7, "exit"),
        "{\"at\":1,\"folder\":\"relative\",\"line\":\"ls -l\"}".to_string(),
        keep(NOW - 200 * DAY, "echo old"),
        "this is not a row".to_string(),
        "{\"at\":".to_string(),
        keep(NOW - 6, "git status"),
    ]
    .join("\n");
    std::fs::write(&file, text).unwrap();
    let log = Log::open(file, NOW);
    let lines: Vec<String> = log.runs().iter().map(|run| run.line.clone()).collect();
    assert_eq!(lines, ["ls", "git status"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_file_is_bounded_at_what_is_kept_and_is_made_smaller_when_it_passes_it() {
    use crate::typeahead::log::{KEEP_DAYS, MAX_RUNS};
    let (folder, file) = scratch();
    let log = Log::open(file.clone(), NOW);
    for number in 0..MAX_RUNS + 25 {
        assert!(log.note(NOW + number as u64, "/work/app", &format!("echo {number}"), Some(0)));
    }
    let runs = log.runs();
    assert_eq!(runs.len(), MAX_RUNS);
    assert_eq!(runs.first().unwrap().line, "echo 25");
    assert_eq!(runs.last().unwrap().line, format!("echo {}", MAX_RUNS + 24));
    // The file was made smaller on the way, never more than a record and a bit.
    assert!(rows(&file).len() <= MAX_RUNS + 25, "{} rows", rows(&file).len());
    drop(log);
    // A new start reads the last of it and makes it as small as the record.
    let again = Log::open(file.clone(), NOW + MAX_RUNS as u64 + 30);
    assert_eq!(again.runs().len(), MAX_RUNS);
    assert_eq!(rows(&file).len(), MAX_RUNS);
    assert!(std::fs::metadata(&file).unwrap().len() < 1 << 20);
    // Only so many days are believed.
    const { assert!(KEEP_DAYS >= 90, "the ranking looks back 90 days, and the file has to hold at least that") };
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn only_the_end_of_a_large_file_is_read_and_a_cut_row_is_not_trusted() {
    let (folder, file) = scratch();
    let row = |number: usize| format!("{{\"at\":{NOW},\"folder\":\"/work/app\",\"line\":\"echo {number}\",\"exit\":0}}\n");
    let mut text = String::new();
    let mut number = 0;
    while text.len() < (3 << 20) {
        text.push_str(&row(number));
        number += 1;
    }
    std::fs::write(&file, &text).unwrap();
    let log = Log::open(file.clone(), NOW);
    let runs = log.runs();
    assert_eq!(runs.len(), crate::typeahead::log::MAX_RUNS);
    assert_eq!(runs.last().unwrap().line, format!("echo {}", number - 1));
    assert!(rows(&file).len() == crate::typeahead::log::MAX_RUNS);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_record_in_memory_writes_nothing_and_a_missing_file_is_an_empty_record() {
    let log = Log::in_memory();
    assert!(log.note(NOW, "/work/app", "ls", Some(0)));
    assert_eq!(log.runs().len(), 1);
    let (folder, file) = scratch();
    let missing = Log::open(folder.join("not-there").join(FILE), NOW);
    assert!(missing.runs().is_empty());
    // A note makes the folder it needs, and a file that cannot be written leaves the record as it was.
    assert!(missing.note(NOW, "/work/app", "ls", Some(0)));
    assert_eq!(Log::open(folder.join("not-there").join(FILE), NOW).runs().len(), 1);
    let _ = file;
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_command_that_was_sent_has_the_outcome_of_the_command_that_ended_after_it() {
    let sent = Sent { at: NOW, folder: "/work/app".into(), line: "cargo test".into(), ended_before: 2 };
    // Two had ended when it was sent; one more has: that is its.
    assert_eq!(sent.outcome(&[Some(0), Some(0), Some(101)]), Some(101));
    // Nothing more has ended: the shell says nothing of its commands' ends, or this one has not ended.
    assert_eq!(sent.outcome(&[Some(0), Some(0)]), None);
    assert_eq!(sent.outcome(&[]), None);
    // It ended and the shell did not say with what: unknown, not a zero.
    assert_eq!(sent.outcome(&[Some(0), Some(0), None]), None);
    // Marks that scrolled away are fewer than were counted: not a guess.
    assert_eq!(sent.outcome(&[Some(7)]), None);
    // More than one had ended since (this cannot be told apart): the last is the one that is nearest to the next prompt.
    assert_eq!(sent.outcome(&[Some(0), Some(0), Some(1), Some(0)]), Some(0));
}
