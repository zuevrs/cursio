//! What the field's offer of files costs each update of a long turn (b453, `pack_perf_watch`). An agent on a large task is ONE turn of thousands of
//! calls, and every update of the Thread (the call that began, the call that ended) asks `derive_suggestions` for the files to offer. It looks
//! for them on the disk from the last call back, and it stops at three that are there. Where the files that the calls name are not there (an
//! agent on another computer, a folder that was moved, files taken away since) it never has three, so it went back over ALL the calls of the
//! turn and asked the disk about each: two or three `stat`s a call, a thousand times an update at the hundred-thousandth `stat` (on the real
//! window at 6,000 rows it was half of the main thread, by a measure of the performance watch). The cost of an update must not depend on how
//! many calls the turn already has: the exponent of the row is the one of a flat line (0), where a loop over the turn gives 1.

use super::*;
use crate::testkit::scale::fixed;

/// Where the cost is a flat line. The middle between a flat line (0) and a loop over the turn (1), because the sizes are 16 times apart and
/// the work that does not depend on the size (a `stat` of the folder, the first calls) is not nothing.
const FLAT: f64 = 0.5;

/// A call of an agent that read or edited the file `path`, as the engine tells it: what the call began, what it ended with the file it named.
fn call(log: &mut chat::ChatLog, at: usize, kind: &str, path: &str) {
    let id = format!("toolu_{at}");
    let title = format!("{} {path}", if kind == "edit" { "Edit" } else { "Read" });
    log.apply(chat::Event::ToolBegan { id: id.clone(), title: title.clone(), kind: kind.into(), parent: None, agent: None, args: None });
    let details = vec![Detail::File(path.to_string()), Detail::Added(format!("let line_{at} = {at};"))];
    log.apply(chat::Event::ToolEnded { id, title, ok: true, details, stopped: false });
}

/// The log of a Thread that is in the middle of one turn that has made `calls` edits of 400 files, none of which is in `root`.
fn turn_of(calls: usize, root: &str) -> chat::ChatLog {
    let mut log = chat::ChatLog { cwd: root.to_string(), ..Default::default() };
    for at in 0..calls {
        call(&mut log, at, "edit", &format!("{root}/src/area_{}/module_{}.rs", at % 24, at % 400));
    }
    log
}

#[test]
fn the_files_that_a_long_turn_names_are_looked_for_on_the_disk_a_bounded_number_of_times_for_each_update() {
    let root = crate::testkit::scratch::fresh_project("suggest-cost");
    let root = root.to_string_lossy().into_owned();
    let asked = fixed("thread_view/suggestions_files_gone", 200).grow(|calls| {
        let log = turn_of(calls, &root);
        move || {
            for _ in 0..300 {
                std::hint::black_box(derive_suggestions(&log));
            }
            log
        }
    });
    println!("{}", asked.line());
    assert!(
        asked.time < FLAT,
        "an update of a turn costs more for the files that it offers the longer the turn is (exponent {:.2}, a flat line is 0 and a loop is 1): {}",
        asked.time,
        asked.line()
    );
}

#[test]
fn the_files_that_the_last_calls_name_are_offered_and_one_named_far_back_among_files_that_are_gone_is_not() {
    let dir = crate::testkit::scratch::fresh_project("suggest-bound");
    for name in ["old.rs", "recent.rs", "newest.rs"] {
        std::fs::write(dir.join(name), "pub fn it() {}\n").unwrap();
    }
    let mut log = chat::ChatLog { cwd: dir.to_string_lossy().into_owned(), ..Default::default() };
    call(&mut log, 0, "read", "old.rs");
    for at in 1..=100 {
        call(&mut log, at, "edit", &format!("gone_{at}.rs"));
    }
    call(&mut log, 101, "read", "recent.rs");
    call(&mut log, 102, "read", "newest.rs");
    let (files, _) = derive_suggestions(&log);
    assert_eq!(
        files,
        vec!["newest.rs".to_string(), "recent.rs".to_string()],
        "the files of the last calls are offered, and the one that a hundred calls of files that are gone lie over is not looked for"
    );
}
