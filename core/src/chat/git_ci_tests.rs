//! The line of how the checks of a pull request ended, as a row of the log (`b2073`, N18, `git_card.rs`): it stands where what is new goes, once for the same pull
//! request at the same commit with the same outcome, a failure and the pass that came after it are two lines, and the setting that hides the lines changes them in
//! place and moves nothing.

use super::*;

fn line(number: u64, sha: &str, failed: usize) -> CiLine {
    CiLine { root: "/w".into(), number, sha: sha.into(), total: 14, failed, at: 1_000, hidden: false }
}

fn log_with_a_turn() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::User { text: "ship it".into(), queued: false, files: Vec::new() });
    log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    log
}

fn lines(log: &ChatLog) -> Vec<CiLine> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Git(row) => match &**row {
                GitRow::Ci(line) => Some(line.clone()),
                GitRow::Turn(_) | GitRow::Company(_) => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn the_same_checks_at_the_same_commit_are_one_line() {
    let mut log = log_with_a_turn();
    assert!(log.put_ci(line(37, "8d5f74b", 0)));
    let told = log.told;
    assert!(!log.put_ci(CiLine { at: 99_999, ..line(37, "8d5f74b", 0) }), "the time of a second look is no new word");
    assert_eq!(log.told, told, "nothing was said, so nobody is told");
    assert_eq!(lines(&log).len(), 1);
    assert!(log.put_ci(line(37, "1111111", 0)), "a push brings new checks");
    assert!(log.put_ci(line(38, "8d5f74b", 0)), "and another pull request is another line");
    assert!(log.put_ci(line(37, "8d5f74b", 2)), "the same commit that failed after it passed (a run again) is the line of what came of it");
    assert_eq!(lines(&log).len(), 4);
}

#[test]
fn the_line_stands_at_the_end_of_the_log_before_what_waits_for_its_turn() {
    let mut log = log_with_a_turn();
    log.apply(Event::User { text: "and the docs".into(), queued: true, files: Vec::new() });
    assert!(log.put_ci(line(37, "8d5f74b", 0)));
    let kinds: Vec<&str> = log.items.iter().map(|item| match item {
        Item::User { queued: true, .. } => "queued",
        Item::User { .. } => "user",
        Item::Footer { .. } => "footer",
        Item::Git(_) => "git",
        _ => "other",
    }).collect();
    assert_eq!(kinds, ["user", "footer", "git", "queued"], "{kinds:?}");
}

#[test]
fn hiding_the_lines_changes_them_in_place_and_says_whether_it_did() {
    let mut log = log_with_a_turn();
    log.put_ci(line(37, "8d5f74b", 0));
    log.put_ci(line(37, "8d5f74b", 2));
    let before = log.items.len();
    assert!(!log.hide_ci(false), "they are shown already");
    assert!(log.hide_ci(true));
    assert!(lines(&log).iter().all(|line| line.hidden));
    assert_eq!(log.items.len(), before, "a hidden line keeps its place");
    assert!(!log.hide_ci(true), "and hiding them again changes nothing");
    assert!(log.put_ci(line(40, "2222222", 0)), "a line that comes while they are hidden is a line (the window does not make one then, but the log does not know)");
    assert!(log.hide_ci(false));
    assert!(lines(&log).iter().all(|line| !line.hidden));
}

#[test]
fn what_the_dump_says_of_a_line() {
    let mut log = log_with_a_turn();
    log.put_ci(line(37, "8d5f74b", 0));
    log.put_ci(line(37, "8d5f74b", 2));
    log.hide_ci(true);
    let dump = log.describe().join("\n");
    assert!(dump.contains("git ci: #37 green at 8d5f74b, 0 of 14 checks failed [hidden]"), "{dump}");
    assert!(dump.contains("git ci: #37 failing at 8d5f74b, 2 of 14 checks failed [hidden]"), "{dump}");
}
