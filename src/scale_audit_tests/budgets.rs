//! The budgets that the rows of `scale_audit_tests` are kept to. A row that is a loop (an exponent of 1) and costs what it cost on the day it was
//! measured stays a row that passes; a change that puts a scan of what came before inside a loop, or makes a row cost twice what it did, fails the
//! test and says which row, what it cost and where to read.
//!
//! The table says for each row the CPU of its LARGEST size at opt-level 0: the most that any run of 2026-10-29 showed on the Mac mini, whose load went
//! from 5 to 17 meanwhile (the thread's own CPU clock is robust to a load and not immune to one; each figure is the median of three runs,
//! `testkit::scale`). The bound is twice that, never under `FLOOR` (below a few tens of milliseconds the clock and the allocator are not exact),
//! TIMES how much slower than the Mac mini this machine runs a thread while the row is measured (`scale::slowness_both`, the yardstick of fix134 t2: a
//! fixed piece of work that is no part of the app, read on the thread's CPU clock; a laptop that swaps cost the six rows that failed on it in
//! r123 1.2 to 2 times their bounds, which is 2.4 to 4 times the table's figure, with no change in the code, and a bound that was twice the
//! figure could never be met there). The factor is never under 1,
//! so the bound is never tighter than the Mac mini's; the exponents are ratios and are not scaled. A row that this left too little room for at a load
//! (`COUNTED`, below) is held to the bytes that it asks the allocator for instead, which no load changes.
//! The exponent of time is held to `LINEAR_TIME` for every row; a row that is looser has a REASON written beside it, which
//! is the one way for the table to go up. A row that costs more than a second at its largest size is `#[ignore]`d and is run alone, by hand:
//! none does today. The sizes of the rows are fixed (`scale::fixed`), so that a faster machine does not make a row larger than the one that was measured.
//!
//! The rows that need no window are run here, all of them by one test. The rows of the Thread's list need a window and are run by their own tests
//! in `chat_ui::window_tests::scale_thread_view`, which ask `check` the same question; the table holds their numbers too.

use super::{changes, files, rail, sessions, terminal, text, thread};
use crate::testkit::scale::{Grown, LINEAR_TIME, WATCH_BELOW};
use std::time::Duration;

/// What the table says of one row.
pub(crate) struct Budget {
    /// The row, as it names itself.
    pub row: &'static str,
    /// The first size of the row (it has three: this, four times it and sixteen times it); a row that is given another size is measured again.
    pub n: usize,
    /// The most CPU of the three sizes, in milliseconds, at opt-level 0 on the Mac mini.
    pub ms: u64,
    /// The exponent of time under which the row stays. `LINEAR_TIME` unless there is a reason.
    pub exponent: f64,
    /// Why the exponent is looser: empty for a row that is a loop.
    pub reason: &'static str,
    /// What the row pins, for the message of a failure: the defect that was mended, or where the work is.
    pub reads: &'static str,
    /// The row itself, for a row that needs no window.
    pub run: Option<fn() -> Grown>,
}

/// A bound is never under this: below it, noise decides.
pub(crate) const FLOOR: Duration = Duration::from_millis(20);

/// The CPU that a row may cost at its largest size on a machine that runs a thread `slowness` times slower than the Mac mini does (`scale::slowness_both`):
/// twice the table's figure, never under `FLOOR`, times `slowness`, which counts as 1 when it is less, so that the bound is never tighter than
/// the Mac mini's.
pub(crate) fn bound_of(budget: &Budget, slowness: f64) -> Duration {
    Duration::from_millis(budget.ms.saturating_mul(2)).max(FLOOR).mul_f64(slowness.max(1.0))
}

/// The rows that read a file, and so say `reads_files()`: their bound is scaled by the yardstick of files as well (`scale::yardstick_files`, fix139 i5).
/// The test of every row that needs no window checks that a row says it exactly when it is here.
pub(crate) const READS_FILES: [&str; 3] = ["sessions/tail_preview", "sessions/read_messages", "text/runs_load"];

pub(crate) const BUDGETS: &[Budget] = &[
    // The log of a conversation: what `ChatLog::apply` does for each event.
    Budget { row: "thread/log_one_long_turn", n: 4000, ms: 234, exponent: LINEAR_TIME, reason: "", reads: "`ChatLog::turn_start` and `tool_at`: each result found its call by reading the whole turn (1.95 before `Scans::users_to` and `tool_places`)", run: Some(thread::log_one_long_turn) },
    Budget { row: "thread/log_asks_in_a_turn", n: 1500, ms: 171, exponent: LINEAR_TIME, reason: "", reads: "`ChatLog::apply` for `Event::Ask`: the pairing of an ask with its call and `ask_mut` (1.94 before `Scans::ask_ids` and `ask_calls`)", run: Some(thread::log_asks_in_a_turn) },
    Budget { row: "thread/log_many_turns", n: 3200, ms: 330, exponent: LINEAR_TIME, reason: "", reads: "`Event::Started` looked for the message that waits from the top of the Thread at every turn (1.90 before `ChatLog::tail`)", run: Some(thread::log_many_turns) },
    Budget { row: "thread/log_replay_swap", n: 2000, ms: 326, exponent: LINEAR_TIME, reason: "", reads: "`ChatLog::end_preview`, `align_rows` and the replay's `apply`", run: Some(thread::log_replay_swap) },
    // The list of the Thread, as the window draws it (their own tests, under a window).
    Budget { row: "thread_view/swap", n: 300, ms: 91, exponent: LINEAR_TIME, reason: "", reads: "`ChatView::rebuild_after_swap` (view_swap.rs): one pass over all the items for each thing the list keeps of them", run: None },
    Budget { row: "thread_view/stream_chunks", n: 300, ms: 337, exponent: LINEAR_TIME, reason: "", reads: "`ChatView::sync` for one more chunk of an answer: what it reads must be the last row and not the Thread", run: None },
    Budget { row: "thread_view/tool_events", n: 200, ms: 950, exponent: LINEAR_TIME, reason: "", reads: "`ChatView::sync` for the next call of a turn: a tail with a tool in it is no tail that `RenderSummary::compute_from` can add to, so each event reads all the items (+1.4 us for each item at opt-level 0)", run: None },
    Budget { row: "thread_view/find_refresh", n: 400, ms: 560, exponent: LINEAR_TIME, reason: "", reads: "`Find::refresh` (find.rs): a chunk reads the one item whose signature changed and takes the signature of each of the others (`item_sig`: its length and a few hundred bytes at each end), so the rest is a look at each item and no reading of it", run: None },
    // The sessions that an agent keeps in a file.
    Budget { row: "sessions/tail_preview", n: 10, ms: 29, exponent: LINEAR_TIME, reason: "", reads: "`sessions::tail::last_exchanges`: the last 8 MiB of the file and no more, whatever its size", run: Some(sessions::tail_preview) },
    Budget { row: "sessions/read_messages", n: 4, ms: 61, exponent: LINEAR_TIME, reason: "", reads: "`session_index::read_messages`: one pass over the file, the big lines skipped", run: Some(sessions::read_messages) },
    Budget { row: "sessions/index_build", n: 96, ms: 916, exponent: LINEAR_TIME, reason: "", reads: "`session_index::Index::build`", run: Some(sessions::index_build) },
    Budget { row: "sessions/index_search", n: 960, ms: 65, exponent: LINEAR_TIME, reason: "", reads: "`session_index::Index::search`", run: Some(sessions::index_search) },
    // The terminal.
    Budget { row: "terminal/feed_output", n: 256, ms: 243, exponent: LINEAR_TIME, reason: "", reads: "`osc::advance`: the scanner of marks and notices and the emulator, a piece at a time", run: Some(terminal::feed_output) },
    Budget { row: "terminal/feed_prompts", n: 480, ms: 306, exponent: LINEAR_TIME, reason: "", reads: "`marks::{tag, command_started, command_ended}`: the end of a command looks back for its prompt", run: Some(terminal::feed_prompts) },
    Budget { row: "terminal/find_history", n: 4000, ms: 504, exponent: LINEAR_TIME, reason: "", reads: "`search::find_all`", run: Some(terminal::find_history) },
    Budget { row: "terminal/resize_reflow", n: 16000, ms: 161, exponent: LINEAR_TIME, reason: "", reads: "`Term::resize` of the emulator over the whole scrollback", run: Some(terminal::resize_reflow) },
    // The Changes panel and the diff.
    Budget { row: "changes/parse_status", n: 20000, ms: 515, exponent: LINEAR_TIME, reason: "", reads: "`gitops::parse_status`", run: Some(changes::parse_status) },
    Budget { row: "changes/diff_parse", n: 250, ms: 62, exponent: LINEAR_TIME, reason: "", reads: "`diff::parse`", run: Some(changes::diff_parse) },
    // Text and the scheduler's history.
    Budget { row: "text/highlight_spans", n: 360, ms: 4, exponent: LINEAR_TIME, reason: "", reads: "`highlight::spans` under its limits", run: Some(text::highlight_spans) },
    Budget {
        row: "text/highlight_growing",
        n: 360,
        ms: 168,
        exponent: 2.1,
        reason: "`Growing::update` is given the WHOLE text at each call and checks that what it had is still its beginning (one compare of all that was finished); the block is a quadratic of memcmp up to `MAX_BYTES` (300 KiB), which is at most ~100 ms over a block that takes minutes to come. Linear needs an `append` that is told what is new: a change of interface",
        reads: "`Growing::update` (highlight.rs)",
        run: Some(text::highlight_growing),
    },
    Budget { row: "text/runs_load", n: 1200, ms: 170, exponent: LINEAR_TIME, reason: "", reads: "`runs::load`: a run found its older line by reading all the runs before it (1.71 before its `places`)", run: Some(text::runs_load) },
    // The Files panel.
    Budget { row: "files/watch_burst", n: 20000, ms: 300, exponent: LINEAR_TIME, reason: "", reads: "`watch::relevant`", run: Some(files::watch_burst) },
    Budget { row: "files/tree_lines", n: 640, ms: 278, exponent: LINEAR_TIME, reason: "", reads: "`files::Tree::rows`, `mark_of`, `changed_under`", run: Some(files::tree_lines) },
    // The rail and the sidebar.
    Budget { row: "rail/sidebar_sections", n: 1280, ms: 33, exponent: LINEAR_TIME, reason: "", reads: "`sidebar::sections`: a row found its group by reading all the groups (2.06 before its `places`)", run: Some(rail::sidebar_sections) },
];

/// The rows that are held to the bytes that they ask the allocator for and not to the CPU that they cost: each with the most that its sizes asked, in KiB, on the
/// day it was measured (`Grown::asked`, the last column of the line of the row; it is the same from one run to the next to a tenth of a percent). A bound of
/// twice that is the bound, on any machine and at any load. A row of a window is one of these when its CPU was red at a load: forty frames of the Thread allocate
/// all the time, and a machine that is short of memory makes such a row cost 5 to 8 times its table in page faults and cache misses, which the thread's own CPU
/// clock counts as its own, where the yardstick (a walk over a table that fits in the cache, and fresh pages) said 3.2: 2350 ms against a bound of 2157 ms in one
/// run of twenty at a load of 13 to 75, with the exponent at 0.17 (b2671, 2026-11-19). The exponents of time and of memory are ratios of the runs of one row, and
/// stay for these rows as for every other.
pub(crate) const COUNTED: &[(&str, u64)] = &[("thread_view/stream_chunks", 213_300)];

/// Whether the row is within its budget: `Err` says which row, what it cost, and where to read.
pub(crate) fn check(grown: &Grown) -> Result<(), String> {
    let Some(budget) = BUDGETS.iter().find(|budget| budget.row == grown.row) else {
        return Err(format!("{}\n  the row has no line in `scale_audit_tests/budgets.rs`: add one with the CPU that it costs", grown.line()));
    };
    let bound = bound_of(budget, grown.slowness);
    let counted = COUNTED.iter().find(|(row, _)| *row == grown.row).map(|(_, kib)| *kib);
    let mut said = Vec::new();
    if grown.n[0] != budget.n {
        said.push(format!("the row ran at {} and the table says {}: a row that is given another size is measured again on the Mac mini, and the table is made new (with a reason in the commit)", grown.n[0], budget.n));
    }
    if grown.skipped {
        said.push(format!("the largest size was not run (it was projected over the guard of a few seconds): the row is a loop in a loop now, read {}", budget.reads));
    }
    if let Some(kib) = counted {
        let most = grown.asked.iter().copied().max().unwrap_or_default() >> 10;
        if most > kib.saturating_mul(2) {
            said.push(format!(
                "it asks the allocator for {most} KiB at its largest size ({} units) and the bound is {} KiB (twice the {kib} KiB that it asked on the day it was measured, whatever the load): read {}",
                grown.n[2],
                kib.saturating_mul(2),
                budget.reads
            ));
        }
    } else if grown.largest() > bound {
        said.push(format!(
            "it costs {:.0} ms of CPU at its largest size ({} units) and the bound is {} ms (twice the {} ms that it cost on the Mac mini{}): read {}",
            grown.largest().as_secs_f64() * 1000.0,
            grown.n[2],
            bound.as_millis(),
            budget.ms,
            if grown.slowness > 1.0 { format!(", times {:.2}, which is how many times slower than the Mac mini this machine ran the yardstick meanwhile", grown.slowness) } else { String::new() },
            budget.reads
        ));
    }
    if grown.time >= budget.exponent {
        said.push(format!(
            "its exponent of time is {:.2}, which is above {:.2} (a loop is 1, a loop in a loop is 2): something is read again for each new thing; read {}",
            grown.time, budget.exponent, budget.reads
        ));
    }
    if grown.memory >= WATCH_BELOW {
        said.push(format!("its exponent of memory is {:.2}: what is held grows with the square of the size; read {}", grown.memory, budget.reads));
    }
    if said.is_empty() { Ok(()) } else { Err(format!("{}\n  {}", grown.line(), said.join("\n  "))) }
}

/// The row whose inputs are the largest of the table (15,360 sessions of forty messages), which a test of its own runs: it was more than half of the time of
/// the one test that ran every row (50 of 88 s), and a shard of the gate cannot be shorter than its longest test.
const INDEX_ROW: &str = "sessions/index_search";

/// Which of the four tests that run the table runs a row: the index search (0), the Thread's logs (1) and the terminal's (2), the next rows that cost seconds
/// (13 and 10 s alone), and every other row (3). One function says it for all four tests, so that no row is in none of them.
fn group_of(row: &str) -> usize {
    if row == INDEX_ROW {
        0
    } else if row.starts_with("thread/") {
        1
    } else if row.starts_with("terminal/") {
        2
    } else {
        3
    }
}

/// The rows that `keep` says, that need no window, one after the other: the lines are the table (`--nocapture`), and the test fails with all the rows
/// that went over, and not with the first.
fn the_rows_stay_within_their_budgets(keep: impl Fn(&str) -> bool) {
    let mut over = Vec::new();
    for budget in BUDGETS {
        let Some(run) = budget.run else { continue };
        if !keep(budget.row) {
            continue;
        }
        let grown = run();
        assert_eq!(grown.row, budget.row, "the table names the row as the row does");
        assert_eq!(grown.files.is_some(), READS_FILES.contains(&budget.row), "{}: a row says `reads_files()` exactly when the table says that it reads files", budget.row);
        if let Err(why) = check(&grown) {
            over.push(why);
        }
    }
    assert!(over.is_empty(), "{} row(s) over their budget:\n{}", over.len(), over.join("\n"));
}

/// The rows that need no window and are neither the index search nor a log's. This test and the three after it run every row of the table, each once.
#[test]
fn the_rows_that_need_no_window_stay_within_their_budgets() {
    the_rows_stay_within_their_budgets(|row| group_of(row) == 3);
}

#[test]
fn the_rows_of_the_logs_of_the_thread_stay_within_their_budgets() {
    the_rows_stay_within_their_budgets(|row| group_of(row) == 1);
}

#[test]
fn the_rows_of_the_logs_of_the_terminal_stay_within_their_budgets() {
    the_rows_stay_within_their_budgets(|row| group_of(row) == 2);
}

#[test]
fn the_row_of_the_search_of_the_index_of_the_sessions_stays_within_its_budget() {
    the_rows_stay_within_their_budgets(|row| group_of(row) == 0);
}

/// The rows that read files, and no other (fix139 i5): what the proof of the yardstick of files runs on the slow cores, beside sixteen burners, in
/// place of the whole table (which takes an hour there). Each row prints its line with both readings of the machine; the test fails with the
/// rows that are over their bounds, as the test above does.
#[test]
#[ignore = "the proof of the yardstick of files on the slow cores: by name, `--ignored --nocapture`, beside sixteen burners under `taskpolicy -b` (fix139 i5)"]
fn the_rows_that_read_files_alone() {
    let mut over = Vec::new();
    for budget in BUDGETS.iter().filter(|budget| READS_FILES.contains(&budget.row)) {
        let run = budget.run.expect("a row that reads files needs no window");
        let grown = run();
        assert!(grown.files.is_some(), "{}: a row that the table says reads files says `reads_files()`", budget.row);
        if let Err(why) = check(&grown) {
            over.push(why);
        }
    }
    assert!(over.is_empty(), "{} row(s) over their budget:\n{}", over.len(), over.join("\n"));
}

#[test]
fn the_table_names_each_row_once_and_a_row_that_is_looser_than_the_rule_says_why() {
    let mut names: Vec<&str> = BUDGETS.iter().map(|budget| budget.row).collect();
    names.sort();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "a row has one line");
    assert!((14..=24).contains(&before), "the audit keeps between 14 and 24 rows, there are {before}");
    for budget in BUDGETS {
        assert!(budget.ms > 0, "{}: a row with no measure is not a budget", budget.row);
        assert_eq!(budget.exponent > LINEAR_TIME, !budget.reason.is_empty(), "{}: only a row that is looser than a loop has a reason, and it must", budget.row);
    }
}

fn budget_of(row: &str) -> &'static Budget {
    BUDGETS.iter().find(|budget| budget.row == row).expect("the row is in the table")
}

/// A row as the audit would have measured it: a loop of `largest` ms at its largest size on a machine that runs the yardstick `slowness` times as
/// slowly as the Mac mini.
fn measured(row: &str, largest: u64, slowness: f64) -> Grown {
    let budget = budget_of(row);
    let ms = Duration::from_millis;
    Grown {
        row: row.to_string(),
        n: [budget.n, budget.n * 4, budget.n * 16],
        cpu: [ms(largest) / 16, ms(largest) / 4, ms(largest)],
        peak: [1 << 20, 4 << 20, 16 << 20],
        asked: [1 << 20, 4 << 20, 16 << 20],
        time: 1.0,
        memory: 1.0,
        legs: [1.0, 1.0],
        skipped: false,
        verdict: crate::testkit::scale::Verdict::Linear,
        slowness,
        files: None,
    }
}

#[test]
fn the_bound_is_the_minis_on_the_mini_and_grows_with_the_machines_slowness_and_never_goes_under_the_minis() {
    let sidebar = budget_of("rail/sidebar_sections");
    assert_eq!(bound_of(sidebar, 1.0), Duration::from_millis(66), "twice the 33 ms of the table on a machine that is the Mac mini");
    assert_eq!(bound_of(sidebar, 0.4), Duration::from_millis(66), "a quicker machine is held to the Mac mini's bound, and to no tighter one");
    assert_eq!(bound_of(sidebar, 2.0), Duration::from_millis(132));
    let tiny = budget_of("text/highlight_spans");
    assert_eq!(bound_of(tiny, 1.0), FLOOR, "a row of 4 ms is held to the floor");
    assert_eq!(bound_of(tiny, 1.5), FLOOR.mul_f64(1.5), "and the floor goes with the machine too");
}

#[test]
fn the_cpu_that_is_over_the_bound_of_the_mini_is_told_on_the_mini_and_passes_on_a_machine_that_runs_that_much_slower() {
    // 100 ms at the largest size of a row whose bound is 66 ms.
    let on_the_mini = check(&measured("rail/sidebar_sections", 100, 1.0)).expect_err("100 ms is over 66 ms on the Mac mini");
    assert!(on_the_mini.contains("the bound is 66 ms"), "{on_the_mini}");
    assert!(!on_the_mini.contains("yardstick"), "a machine that is the Mac mini has no factor to say: {on_the_mini}");
    check(&measured("rail/sidebar_sections", 100, 1.6)).expect("the same CPU where the yardstick says 1.6 times is within 106 ms");
    let still_over = check(&measured("rail/sidebar_sections", 110, 1.6)).expect_err("and 110 ms is over even that");
    assert!(still_over.contains("the bound is 105 ms") && still_over.contains("times 1.60"), "{still_over}");
}

#[test]
fn a_machine_that_is_slow_does_not_make_a_loop_in_a_loop_a_loop() {
    let mut grown = measured("rail/sidebar_sections", 50, 3.0);
    grown.time = 1.9;
    let said = check(&grown).expect_err("an exponent is a ratio and is not scaled by the machine");
    assert!(said.contains("its exponent of time is 1.90"), "{said}");
}

/// The rows that the table holds to the bytes that they ask the allocator for (b2671): a load that makes the row cost eight times its table's CPU, with a yardstick
/// that did not see it, changes nothing for them, and twice the bytes of their day is the edge.
#[test]
fn a_counted_row_is_held_to_the_bytes_that_it_asks_for_and_not_to_the_cpu_that_it_costs() {
    for &(row, kib) in COUNTED {
        let budget = budget_of(row);
        assert!(budget.run.is_none() && kib > 0, "{row}: a counted row is a row of a window and has the figure of its day");
        let sized = |asked_kib: u64, cpu_ms: u64| {
            let mut grown = measured(row, cpu_ms, 1.0);
            grown.asked = [asked_kib << 8, asked_kib << 9, asked_kib << 10];
            grown
        };
        check(&sized(kib, budget.ms * 8)).unwrap_or_else(|why| panic!("{row}: the bytes of the day are within their bound, whatever the CPU: {why}"));
        check(&sized(kib * 2, 1)).unwrap_or_else(|why| panic!("{row}: twice the bytes of the day is the edge and is within it: {why}"));
        let said = check(&sized(kib * 2 + 4, 1)).expect_err("more than twice the bytes of the day is over");
        assert!(said.contains("asks the allocator for") && !said.contains("of CPU at its largest size"), "{row}: {said}");
        let mut grown = sized(kib, 1);
        grown.time = 1.9;
        let said = check(&grown).expect_err("the exponent of time of a counted row is held as that of every row");
        assert!(said.contains("its exponent of time is 1.90"), "{row}: {said}");
    }
}

/// CPU burnt on this thread's own clock until `target` of it has gone, which no machine does faster or slower: it is the cost that a row would
/// have if its code did that much more work, on any machine.
fn burn(target: Duration) {
    let began = crate::testkit::mutate::thread_cpu_time();
    let mut word = 1_u64;
    while crate::testkit::mutate::thread_cpu_time().saturating_sub(began) < target {
        for _ in 0..1000 {
            word = std::hint::black_box(word.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1));
        }
    }
    std::hint::black_box(word);
}

/// How far the bound may move between the readings of the yardstick that size the work of a proof below and the readings that `grow` takes while it
/// measures that work (it keeps the largest), and the proof still hold: the work is three times the bound or a third of it, so a bound that moved
/// by three times is the work itself, and two times is as far as the work still stands half as far again from the bound as it was sized to (heavy work
/// is then 1.5 times the bound, light work 0.67 of it), which is more than a CPU clock's overshoot of a burn can eat; a bound that moved by more is no
/// longer the one that the work was sized by, and the verdict is no longer the audit's to give.
/// A load that moves a thread between a quick core and a slow one makes the yardstick read several times more on the slow one (0.5 ms on a quick
/// core of the Mac mini and 1.3 to 4.4 ms on a slow one, fix134 t2), and one reading is no steadier than that against the next (b425: the proof failed
/// in the gate of r127 and passed alone).
const STEADY: f64 = 2.0;

/// How many readings of the yardstick `Row::grow` takes of a row and keeps the largest of (at the start, before the largest size and at the end): the
/// proof sizes its work by the largest of as many, so that the two are the same kind of number.
const GROW_READS: usize = 3;

/// How many times a proof is made again, with the work sized anew, when the yardstick moved by `STEADY` or more between its readings, before it
/// says so and fails: a machine that does it ten times in a row is not one that this proof can be made on.
const TRIES: usize = 10;

/// What one try of the proof saw: how far the bound moved from the one that sized the work, for each half, and the two rows as `grow` measured them.
struct Try {
    moved: [f64; 2],
    heavy: Grown,
    light: Grown,
}

impl Try {
    /// Whether the bound that `grow` used is within `STEADY` times of the one that sized the work, either way, for both halves.
    fn is_steady(&self) -> bool {
        self.moved.iter().all(|ratio| 1.0 / STEADY < *ratio && *ratio < STEADY)
    }
}

/// One try of the proof: a row of the table (its name and its first size, with CPU burnt in place of the work of the app, in proportion to the size so
/// that it is a loop) is measured for real at three times the bound of THIS machine, the bound that one reading of the yardstick (`reading`) has just
/// scaled, and at a third of it. A `thread::sleep` would cost nothing on a CPU clock. `grow` reads the yardstick again, and `check` holds the rows to what
/// it kept.
fn try_the_burn(row: &str, reads_files: bool, reading: fn() -> Duration) -> Try {
    use crate::testkit::scale::{fixed, slowness_both, yardstick_files};
    let budget = budget_of(row);
    let measured_with = |largest: Duration| {
        let sized = fixed(row, budget.n).reading_from(reading);
        let sized = if reads_files { sized.reads_files() } else { sized };
        sized.grow(move |n| move || burn(largest.mul_f64(n as f64 / (16 * budget.n) as f64)))
    };
    let largest_of = |read: fn() -> Duration| (0..GROW_READS).map(|_| read()).max().expect("some readings");
    let now = bound_of(budget, slowness_both(largest_of(reading), reads_files.then(|| largest_of(yardstick_files))));
    let heavy = measured_with(now * 3);
    let light = measured_with(now / 3);
    let moved = [&heavy, &light].map(|grown| bound_of(budget, grown.slowness).as_secs_f64() / now.as_secs_f64());
    eprintln!("burn proof of {row}: the bound was {moved:.2?} times the one that sized the work (the try counts between {:.2} and {STEADY})", 1.0 / STEADY);
    Try { moved, heavy, light }
}

/// The proof that the yardstick has not loosened the audit: the work of `try_the_burn` fails at three times the bound of this machine and passes at a
/// third of it. The work is sized by one reading of the yardstick and measured under the largest of the ones that `grow` takes, so a try in which the two
/// bounds are `STEADY` times apart or more says nothing of the audit and is made again (b425); every other try holds the proof to the letter. Gives the
/// number of the try that did.
fn the_burn_is_held_to_the_bound(row: &str, reads_files: bool, reading: fn() -> Duration, tries: usize) -> usize {
    for attempt in 1..=tries {
        let seen = try_the_burn(row, reads_files, reading);
        if !seen.is_steady() {
            continue;
        }
        let said = check(&seen.heavy).expect_err("three times the bound is over it on any machine");
        assert!(said.contains("of CPU at its largest size"), "{said}");
        check(&seen.light).unwrap_or_else(|why| panic!("a row that costs a third of the bound is within it: {why}"));
        return attempt;
    }
    panic!("the yardstick moved the bound by {STEADY} times or more between its readings in each of {tries} tries of {row}: this machine is too unsteady for the proof");
}

#[test]
fn work_that_burns_three_times_the_scaled_bound_fails_on_this_machine_and_work_that_burns_less_than_half_of_it_passes() {
    the_burn_is_held_to_the_bound("rail/sidebar_sections", false, crate::testkit::scale::yardstick, TRIES);
}

/// The same for a row that reads files (fix139 i5): its bound carries the yardstick of files as well, and that is no way out for a row that has
/// become slower: CPU burnt at three times the bound that BOTH yardsticks have just set fails, and at a third of it passes.
#[test]
fn work_that_burns_three_times_the_bound_of_a_row_that_reads_files_fails_and_work_that_burns_less_than_half_of_it_passes() {
    the_burn_is_held_to_the_bound("sessions/tail_preview", true, crate::testkit::scale::yardstick, TRIES);
}

thread_local! {
    /// What the yardstick of the test below reads, one reading after the other in microseconds; when they are used up the last one is read for ever.
    static PROGRAMMED: std::cell::RefCell<std::collections::VecDeque<u64>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

fn programmed(readings: &[u64]) {
    PROGRAMMED.with_borrow_mut(|left| *left = readings.iter().copied().collect());
}

fn programmed_reading() -> Duration {
    PROGRAMMED.with_borrow_mut(|left| {
        let now = *left.front().expect("a reading was programmed");
        if left.len() > 1 {
            left.pop_front();
        }
        Duration::from_micros(now)
    })
}

/// The hostile case of b425: the machine reads 0.5 ms (a factor of 1, a quick core of the Mac mini) when the work is sized and 4 ms (a factor of 5, the slow
/// cores beside a load) while it is measured. The proof as it was made one try, and that try said that three times the bound is WITHIN the bound of five
/// times it: the proof failed on a machine that had done nothing wrong. Now such a try is not counted and the next one, on a machine that holds still,
/// is.
#[test]
fn a_yardstick_that_moves_while_the_work_is_measured_makes_the_proof_be_made_again_and_never_a_false_verdict() {
    let row = "text/highlight_spans";
    // 9 readings are asked for in a try: `GROW_READS` that size the work, and `GROW_READS` for each half that `grow` measures.
    let sized_then_measured = [500, 500, 500, 4000, 4000, 4000, 4000, 4000, 4000];
    programmed(&[&sized_then_measured[..], &[500]].concat());
    let first = try_the_burn(row, false, programmed_reading);
    assert!(!first.is_steady(), "a bound that moved five times is not the one that sized the work: {:?}", first.moved);
    assert!(
        check(&first.heavy).is_ok(),
        "what the proof as it stood would have asserted fails here: work of three times the bound of the machine as it was sized is within the bound of the machine as it was measured"
    );
    // The same machine, as the proof now meets it: the first try is let go, and the second, with the machine at 0.5 ms all through, counts and holds.
    programmed(&[&sized_then_measured[..], &[500]].concat());
    assert_eq!(the_burn_is_held_to_the_bound(row, false, programmed_reading, TRIES), 2);
    // A machine that never holds still is told so, and no verdict is made of it.
    programmed(&[&sized_then_measured[..], &sized_then_measured[..]].concat());
    let said = std::panic::catch_unwind(|| the_burn_is_held_to_the_bound(row, false, programmed_reading, 2)).expect_err("a machine that moves in each of the tries");
    let said = said.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(said.contains("too unsteady for the proof"), "{said}");
}

#[test]
fn a_try_counts_when_the_bound_is_within_twice_the_one_that_sized_the_work_either_way() {
    let steady = |moved: [f64; 2]| Try { moved, heavy: measured("text/highlight_spans", 1, 1.0), light: measured("text/highlight_spans", 1, 1.0) }.is_steady();
    assert!(steady([1.0, 1.0]));
    assert!(steady([1.9, 0.51]));
    assert!(!steady([2.0, 1.0]), "two times is the edge: heavy work is then 1.5 times the bound and light work 0.67 of it");
    assert!(!steady([1.0, 0.5]));
    assert!(!steady([3.0, 1.0]), "three times is the work itself: the verdict is then the machine's");
    assert!(!steady([5.0, 5.0]));
    assert!(!steady([0.1, 1.0]));
}
