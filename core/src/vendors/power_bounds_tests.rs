//! The bounds that a start line is read within (`power.rs`: `DEPTH`, `COMMANDS`, `WORDS`, `LINE`, `PROGRAMS`, and what one reading may spend in all; b2681). The line of a
//! start is written by an agent, so the bounds are what keeps it from making the server spend time, and they are also the places behind which a start could stand unread: sixty-five
//! commands that do nothing, five hundred and thirteen words, a line of 64 KiB and a ninth agent each hid `claude --dangerously-skip-permissions` from the cap, and a hidden start
//! reads as asking for nothing. Padding of a size that nobody writes is read to the start now. A line that is still beyond the bounds is read as far as they go, and a cut line that names
//! an agent asks for full access for what is not read (`power_cut_tests.rs`, which has a case for each bound); one that names none asks for nothing that is known. The last test says what
//! the worst line of each bound costs the reader.
//!
//! Pure: no pane and no process.

use super::power::*;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::slack_for;
use std::time::Duration;

const FULL_START: &str = "claude --dangerously-skip-permissions";

/// What a start line asks for.
fn asks(line: &str) -> Level {
    asked_by(line)
}

/// `inner` as the shell's own single quotes hold it.
fn quoted(inner: &str) -> String {
    format!("'{}'", inner.replace('\'', "'\\''"))
}

/// `FULL_START` wrapped in `levels` shells: each wrapper quotes the line inside it again, so the text grows as it nests.
fn wrapped(levels: usize) -> String {
    (0..levels).fold(FULL_START.to_string(), |inner, _| format!("sh -c {}", quoted(&inner)))
}

#[test]
fn a_start_behind_commands_that_do_nothing_is_read_to_the_start() {
    // Two hundred and fifty of each, where sixty-four were read: a line of a person's has a handful.
    for pad in [":; ", "true && ", "cd /tmp; ", "echo hi\n", "FOO=1 ; ", "(:) ; ", "true | true; "] {
        let line = format!("{}{FULL_START}", pad.repeat(250));
        assert_eq!(asks(&line), Level::Full, "250 times {pad:?}");
    }
    // The same inside a script of a shell, which is a line of its own.
    let inside = format!("sh -c {}", quoted(&format!("{}{FULL_START}", ":; ".repeat(250))));
    assert_eq!(asks(&inside), Level::Full);
}

#[test]
fn a_start_behind_words_is_read_to_the_start() {
    // `env` takes the assignments as its own words, and `nice` its options: the agent stands after seven hundred words, where five hundred and twelve were read.
    assert_eq!(asks(&format!("env {}{FULL_START}", "A=1 ".repeat(700))), Level::Full);
    assert_eq!(asks(&format!("nice {}{FULL_START}", "-n 5 ".repeat(300))), Level::Full);
    assert_eq!(asks(&format!("{}{FULL_START}", "x ".repeat(700))), Level::Full);
    // And the flag that raises the start stands after the agent's own words: the words after the program are read as far.
    assert_eq!(asks(&format!("claude {}--dangerously-skip-permissions", "-v ".repeat(700))), Level::Full);
}

#[test]
fn a_start_in_a_line_of_a_hundred_kilobytes_is_read_to_the_start() {
    // Where 64 KiB were read.
    assert_eq!(asks(&format!("{}{FULL_START}", " ".repeat(100_000))), Level::Full);
    assert_eq!(asks(&format!("{}{FULL_START}", "\n".repeat(100_000))), Level::Full);
    let inside = format!("sh -c {}", quoted(&format!("{}{FULL_START}", " ".repeat(100_000))));
    assert_eq!(asks(&inside), Level::Full);
}

#[test]
fn a_start_wrapped_eight_deep_is_read_and_one_wrapped_deeper_is_not() {
    // The depth that is read went from four wrappers to eight. Each wrapper quotes the line inside it again, so the text grows about threefold with each (eight wrappers are 10 KB, nine are
    // 30 KB and ten are 89 KB), and a line that passes the depth is cut where the depth ends, as it was.
    assert_eq!(asks(&wrapped(4)), Level::Full);
    assert_eq!(asks(&wrapped(8)), Level::Full, "eight wrappers are read");
    // MENDED to the new fact (the cut line): these were `assert_ne!(.., Full)`, for a start that is wrapped past the depth was not read and asked for nothing that is known. It names an agent and
    // it is cut, so it asks for full access now; that it is the cut that asks, and not the start that is read, is `power_cut_tests.rs` (a plain start of Codex at each depth).
    assert_eq!(asks(&wrapped(9)), Level::Full, "a start that is wrapped nine deep is one level past the depth that is read, and it is cut");
    assert_eq!(asks(&wrapped(10)), Level::Full, "a start that is wrapped ten deep is not read to the end, and it is cut");
}

#[test]
fn a_start_behind_many_agents_and_many_scripts_is_read_to_the_start() {
    // The agent that is the thirteenth of its command, where eight were read: the words of the first twelve are not the flag that this one asks for.
    assert_eq!(asks(&format!("{}{FULL_START}", "codex ".repeat(12))), Level::Full);
    // The script that is the eleventh option `-c` of its shell, where eight scripts were read.
    assert_eq!(asks(&format!("sh {}-c {}", "-c : ".repeat(10), quoted(FULL_START))), Level::Full);
    // And a command that names its shell many times still hands on the one script that it has, once.
    assert_eq!(asks(&format!("{}-c {}", "sh ".repeat(100), quoted(FULL_START))), Level::Full);
}

#[test]
fn a_line_that_is_still_beyond_the_bounds_is_read_as_far_as_they_go_and_asks_for_full_access_where_it_names_an_agent() {
    // MENDED to the new fact (the cut line): what stands after the cut is not seen, and these were `Unknown`, for a start that is not seen asked for nothing that is known. The line names
    // an agent and is cut, so it asks for full access now (`power_cut_tests.rs` has the case for each bound and at each bound).
    let beyond = [
        format!("{}{FULL_START}", ":; ".repeat(5_000)),
        format!("{}{FULL_START}", "x ".repeat(5_000)),
        format!("{}{FULL_START}", " ".repeat(300_000)),
    ];
    for line in &beyond {
        assert_eq!(asks(line), Level::Full, "{}", &line[..line.len().min(24)]);
    }
    // And a cut line that names no agent asks for nothing that is known, as it did.
    for line in [format!("{}echo hi", ":; ".repeat(5_000)), format!("{}echo hi", "x ".repeat(5_000)), format!("{}echo hi", " ".repeat(300_000))] {
        assert_eq!(asks(&line), Level::Unknown, "{}", &line[..line.len().min(24)]);
    }
    // MENDED to the new fact (the cut line): the agents before the one that asks are many (a hundred of them), and what is read of them asks for what a plain start of them asks, `Safe`;
    // the seventeenth agent is not read, so the line is cut, and it names agents, so it asks for full access now.
    assert_eq!(asks(&format!("{}{FULL_START}", "codex ".repeat(100))), Level::Full);
    // What is read before the cut is read: the start in front of the padding is a start.
    assert_eq!(asks(&format!("{FULL_START}; {}", ":; ".repeat(5_000))), Level::Full);
}

/// The longest that the reader may take for one of the worst lines, in the thread's CPU time, in the test build (opt-level 0 with overflow checks, which is several times slower than the app's).
/// The worst of them took 114 ms when this was written (`power.rs` says each over its bounds); the reader that was there before took 1.2 s for one of them at the old bounds. A line that a
/// bound cuts is also scanned for the name of an agent (`names_an_agent`), and the scan of a line of a mebibyte of short words, each of which is asked of the cards, is one of the lines.
/// The quickest of `TRIES` readings of a line is the one that is held to the bound. A thread that the system puts on a slow core, or on a core that another thread shares, is charged more CPU time
/// for the same work, and that is the state of the gate's Mac while the fleet works: the `agents` line took 340 to 540 ms there in the same binary at a load of 10 to 25, and the bound of 400 ms
/// that this had failed the gate's tail of 2026-11-20 06:54 (f172), alone and on the binaries of two other trees. Such noise only adds, so the quickest reading is the work itself, and the bound
/// is 600 ms, 1.8 times the quickest reading that was seen (336 ms): a reader that lost a bound costs seconds, not three quarters more.
/// The bound is stretched by the slack of the machine that runs the test (`slack_for`), as every upper bound of a test is.
const WORST: Duration = Duration::from_millis(600);

/// How many times each line is read; the quickest reading counts (see `WORST`).
const TRIES: usize = 5;

#[test]
fn the_worst_line_of_each_bound_is_read_in_a_short_time() {
    // What each is built to hit: the shell names (each is a place to look for the script), the agents (each is read against the words after it), `eval` (which hands the words after
    // it on as a line), commands and words that do nothing, a shell that is handed the same script many times over, and the text itself.
    let fan = (0..7).fold(format!("{}{FULL_START}", " ".repeat(30_000)), |inner, _| format!("sh sh sh sh sh sh sh sh -c {}", quoted(&inner)));
    let lines = [
        ("shell names", format!("{};", "sh ".repeat(900)).repeat(80)),
        ("agents", format!("{};", "claude ".repeat(900)).repeat(30)),
        ("evals", "eval ".repeat(40_000)),
        ("script options", format!("sh {}", "-c eval ".repeat(30_000))),
        ("commands", ":;".repeat(120_000)),
        ("words", "a ".repeat(120_000)),
        ("one long word", "a".repeat(5_000_000)),
        ("a script eight times over", fan),
        ("wrapped ten deep", wrapped(10)),
        ("the scan of a mebibyte", "ab ".repeat((1 << 20) / 3)),
        // The most that the scan reads of a line that is cut: fewer words than it looks at in one scan, and a mark in each that a shell may join the next line with, so that the line is scanned as it is and then
        // as a shell joins it, and the words of the two scans together are what the one bound counts (`names_an_agent`).
        ("the scan of a line that joins", "abcdefghijk\\\nlmnopqrstuv^\nwxyzabcdefg`\n".repeat(10_000)),
    ];
    let mut worst = Duration::ZERO;
    for (what, line) in &lines {
        let took = (0..TRIES)
            .map(|_| {
                let began = thread_cpu_time();
                let _ = asks(line);
                thread_cpu_time().saturating_sub(began)
            })
            .min()
            .unwrap_or_default();
        eprintln!("power reader, {what}: {took:?} (the quickest of {TRIES})");
        assert!(took < slack_for(WORST), "{what} took {took:?} of CPU time to read, the quickest of {TRIES} readings");
        worst = worst.max(took);
    }
    eprintln!("power reader, the worst: {worst:?}");
}
