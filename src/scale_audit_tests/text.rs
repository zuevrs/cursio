//! The rows of text that is coloured and of the scheduler's history: a file or a block of code of thousands of lines put through the highlighter
//! (up to its own limits, 6,000 lines and 4,000 letters a line: a file of 50,000 lines and a line of 2 MB are left plain, which costs one pass
//! that counts them), a block that an agent writes as it comes, and the history file of the runs.

use super::input;
use crate::highlight::{Growing, Lang, spans};
use crate::runs::{Run, Seat, Status};
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};
use crate::testkit::scratch::Scratch;

/// A block of `lines` lines of code, each with its own words and number.
fn code(rng: &mut Rng, lines: usize) -> String {
    let mut text = String::new();
    for number in 0..lines {
        text.push_str(&input::code_line(rng, number));
        text.push('\n');
    }
    text
}

/// The colours of a whole text of `lines` lines, as a file or a block of code is shown. Its sizes stay under the limit above which a text is left
/// plain (16 times 360 is 5,760 lines of 6,000): above it the cost is a count of the lines and the row would say nothing. Real: 6,000 lines.
fn spans_work(lines: usize) -> impl FnOnce() -> Vec<crate::highlight::Span> {
    let text = code(&mut Rng::new(51), lines);
    move || spans(Lang::Rust, &text)
}

pub(super) fn highlight_spans() -> Grown {
    fixed("text/highlight_spans", 360).grow(spans_work)
}

/// A block that an agent writes as it comes: the text is given again with about a line more at a time, and what is coloured is read once. Each
/// call checks that the text is still the one it had (a compare of all that was finished), which is why a block that grows to the limit costs a
/// little more than a loop: WATCH, and the reason is the interface (`update` is given the whole text each time). Real: 6,000 lines.
fn growing_work(lines: usize) -> impl FnOnce() -> Growing {
    let text = code(&mut Rng::new(52), lines);
    move || {
        let mut growing = Growing::new(Lang::Rust);
        let mut end = 0;
        while end < text.len() {
            end = (end + 48).min(text.len());
            while !text.is_char_boundary(end) {
                end += 1;
            }
            growing.update(&text[..end]);
        }
        growing
    }
}

pub(super) fn highlight_growing() -> Grown {
    fixed("text/highlight_growing", 360).grow(growing_work)
}

/// The lines of the scheduler's history file for `runs` runs: the start of each, the pane it began and how it ended (a run is written again for
/// each thing that changed in it, and the last line of a run is what it is).
fn history(runs: usize) -> String {
    let mut text = String::new();
    for id in 0..runs as u64 {
        let mut run = Run {
            id,
            schedule: format!("nightly-{}", id % 7),
            started: 1_700_000_000 + id as i64 * 600,
            finished: None,
            status: Status::Running,
            why: "on time".to_string(),
            seats: vec![Seat { pane: id as u32 % 40, name: "agent".to_string(), machine: None, watch: true }],
            note: None,
            read: false,
            finding: None,
            spent: None,
        };
        for step in 0..3 {
            match step {
                1 => run.note = Some("the agent asked for nothing".to_string()),
                2 => {
                    run.status = if id % 9 == 0 { Status::Failed } else { Status::Done };
                    run.finished = Some(run.started + 300);
                }
                _ => {}
            }
            text.push_str(&serde_json::to_string(&run).unwrap());
            text.push('\n');
        }
    }
    text
}

/// The history of the scheduler as the server reads it: every line is a run as it was at that moment, and what is kept is each run as its last
/// line says (a file that was not tidied, the way a file that grew past 256 KiB is, can hold many more runs than the 500 that are shown). Real:
/// 10,000 runs.
fn runs_work(runs: usize) -> impl FnOnce() -> (Vec<Run>, Scratch) {
    let dir = Scratch::new("scale-runs");
    let path = dir.create().join("schedule-history.jsonl");
    std::fs::write(&path, history(runs)).unwrap();
    move || (crate::runs::load(&path), dir)
}

pub(super) fn runs_load() -> Grown {
    fixed("text/runs_load", 1_200).reads_files().grow(runs_work)
}

#[test]
fn a_run_that_is_written_again_is_what_its_last_line_says_and_the_runs_stand_in_the_order_of_their_ids() {
    let dir = Scratch::new("scale-runs-order");
    let path = dir.create().join("schedule-history.jsonl");
    let base = |id: u64| Run {
        id,
        schedule: "nightly".to_string(),
        started: 1_700_000_000 + id as i64,
        finished: None,
        status: Status::Running,
        why: "on time".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    };
    let mut text = String::new();
    for (id, note) in [(3, None), (1, None), (2, None), (1, Some("asked")), (3, Some("done")), (1, Some("again"))] {
        let mut run = base(id);
        run.note = note.map(str::to_string);
        text.push_str(&serde_json::to_string(&run).unwrap());
        text.push('\n');
    }
    text.push_str("this line is no run\n");
    std::fs::write(&path, text).unwrap();
    let runs = crate::runs::load(&path);
    let seen: Vec<(u64, Option<String>)> = runs.iter().map(|run| (run.id, run.note.clone())).collect();
    assert_eq!(seen, vec![(1, Some("again".to_string())), (2, None), (3, Some("done".to_string()))]);
}

#[test]
#[ignore = "the sizes of a real file; run it alone on a quiet machine with CURSIO_FULL_OPT=1 (the study `night_scaling_not_quadratic` says how)"]
fn the_text_rows_at_the_sizes_of_a_person() {
    once("text/highlight_spans", 6_000, spans_work);
    once("text/highlight_growing", 6_000, growing_work);
    once("text/runs_load", 10_000, runs_work);
}
