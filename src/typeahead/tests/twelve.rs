//! The study: twelve typed beginnings, what the window offered before (A, the latest line that begins with them) and what it
//! offers now (B), in the folder where most of the history was made and in a folder where none of it was. The table is
//! the one in the report; a change of a rule that moves a row has to say so here.

use super::fixture::{Study, ELSEWHERE, HERE};
use crate::typeahead::Why;

/// One row: what is typed, what A gave, and what B gives in the two folders (`None` is nothing).
struct Row {
    typed: &'static str,
    a: &'static str,
    here: Option<(&'static str, Why)>,
    elsewhere: Option<(&'static str, Why)>,
    /// Why B is what it is.
    reason: &'static str,
}

fn folder(times: u32) -> Why {
    Why::Folder { times }
}

fn table() -> Vec<Row> {
    vec![
        Row {
            typed: "o",
            a: "mp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf",
            here: Some(("mp", folder(12))),
            elsewhere: Some(("mp", Why::History)),
            reason: "one letter: only a line that is run often is a guess worth making, and omp is run 35 times, 12 of them here; \
                     the session that was resumed once is not",
        },
        Row {
            typed: "om",
            a: "p --resume 01a164ee-86bf-71c6-93aa-85b4376adadf",
            here: Some(("p", folder(12))),
            elsewhere: Some(("p", Why::History)),
            reason: "two letters are still a few: the same as above",
        },
        Row {
            typed: "omp",
            a: " --resume 01a164ee-86bf-71c6-93aa-85b4376adadf",
            here: Some((" --resume 01a164ee-86bf-71c6-93aa-85b4376adadf", folder(1))),
            elsewhere: None,
            reason: "the screenshot: an id is a one-off, offered only where that same line was run in the last week (here it \
                     was, two days ago, and Ctrl-C is not a failure); anywhere else, nothing",
        },
        Row {
            typed: "g",
            a: "ti status",
            here: Some(("it status", folder(15))),
            elsewhere: Some(("it status", Why::History)),
            reason: "the typo that was typed last is not what is wanted: it failed here (127), and git status is the line that \
                     is run most, 15 times here",
        },
        Row {
            typed: "git c",
            a: "ommit -m \"fix the typo in the readme\"",
            here: Some(("ommit -m \"wip\"", folder(3))),
            elsewhere: Some(("heckout main", Why::History)),
            reason: "a message written for one commit is a one-off; here the commit that is made often, elsewhere the line that \
                     is run most",
        },
        Row {
            typed: "git s",
            a: "how 3f2a9c1",
            here: Some(("tatus", folder(15))),
            elsewhere: Some(("tatus", Why::History)),
            reason: "a hash is a one-off",
        },
        Row {
            typed: "cargo t",
            a: "est --locked --release --features offscreen suggest::",
            here: Some(("est", folder(3))),
            elsewhere: Some(("est", Why::History)),
            reason: "the long test line failed the last time it was run here (101), so the plain one; elsewhere the plain one \
                     is run more (11 against 7)",
        },
        Row {
            typed: "cd ",
            a: "/tmp/scratch-2026-10-02",
            here: Some(("..", folder(5))),
            elsewhere: Some(("..", Why::History)),
            reason: "the folder that was gone to once is not the one that is gone to most",
        },
        Row {
            typed: "ssh ",
            a: "root@192.168.1.5",
            here: Some(("macmini", Why::History)),
            elsewhere: Some(("macmini", Why::History)),
            reason: "the machine that is reached 17 times, not the one that was reached last",
        },
        Row {
            typed: "rm ",
            a: "~/Downloads/old-notes.txt",
            here: Some(("-rf target", folder(2))),
            elsewhere: None,
            reason: "a line that deletes is offered only where it was run: here the build folder that is removed, elsewhere nothing",
        },
        Row {
            typed: "docker ",
            a: "logs 4f3c2b1a9d8e",
            here: Some(("ps", Why::History)),
            elsewhere: Some(("ps", Why::History)),
            reason: "the id of a container is a one-off",
        },
        Row {
            typed: "npm r",
            a: "un build",
            here: Some(("un dev", folder(3))),
            elsewhere: Some(("un dev", Why::History)),
            reason: "15 runs against 5, and a server that was stopped with Ctrl-C (130) did not fail",
        },
    ]
}

#[test]
fn twelve_beginnings_a_against_b_in_a_folder_that_knows_them_and_in_one_that_does_not() {
    let study = Study::new();
    let rows = table();
    assert_eq!(rows.len(), 12);
    for row in rows {
        assert_eq!(study.today(row.typed).as_deref(), Some(row.a), "A for {:?}", row.typed);
        let says = |folder: &str| study.says(row.typed, folder);
        let owned = |hint: &Option<(&'static str, Why)>| hint.clone().map(|(rest, why)| (rest.to_string(), why));
        assert_eq!(says(HERE), owned(&row.here), "B for {:?} in the folder that knows it ({})", row.typed, row.reason);
        assert_eq!(says(ELSEWHERE), owned(&row.elsewhere), "B for {:?} in a folder that does not ({})", row.typed, row.reason);
    }
}

#[test]
fn the_history_is_a_few_hundred_lines_with_what_the_study_says_it_has() {
    let study = Study::new();
    let lines: u32 = study.counts.values().sum();
    assert!((500..=600).contains(&lines), "{lines} lines");
    assert_eq!(study.counts.get("git status"), Some(&80));
    assert_eq!(study.counts.get("gti status"), Some(&2));
    // The latest line is the one that the screenshot showed after `omp`.
    assert_eq!(study.commands[0], "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf");
}

#[test]
fn only_the_shells_file_is_still_a_better_choice_than_the_latest_line() {
    // No pane has run anything yet (a first window, or a computer): the counts and the one-off rule are all there is.
    let study = Study::shell_only();
    let offer = |typed: &str| study.says(typed, HERE).map(|(rest, why)| (rest, why));
    assert_eq!(offer("g"), Some(("it status".to_string(), Why::History)));
    assert_eq!(offer("git s"), Some(("tatus".to_string(), Why::History)));
    assert_eq!(offer("omp"), None);
    assert_eq!(offer("rm "), None);
    // A failure cannot be known without the panes: the typo is still offered once only it is left.
    assert_eq!(offer("gti"), Some((" status".to_string(), Why::History)));
}
