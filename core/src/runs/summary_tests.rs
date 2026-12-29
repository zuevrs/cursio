//! What the history comes to over a period (`Summary`), counted from the lines of a file as a crash, a retry, a change of clock or a long night leaves them: a file that was cut, runs that
//! overlap, a run tried again, the hour that comes twice when the clocks go back, a line that is there twice, and no history at all. The files are made here, as bytes, and read the way the
//! history is read (`runs_in`); no schedule runs and no agent starts. No test here pins a word of the window (`schedule_words::summary_tests` has those).

use super::summary::{Failures, Findings, Measure, Period, SkipReason, Skips, Summary, skip_reason};
use super::*;
use crate::zone::{DAY, Zone, days_from_civil};

/// The moment that every summary is made at.
const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3600;

/// A run of `name` that began `ago` seconds before `NOW` and ran for `took` seconds (none: it has no end).
fn run(id: u64, name: &str, status: Status, ago: i64, took: Option<i64>) -> Run {
    Run {
        id,
        schedule: name.to_string(),
        started: NOW - ago,
        finished: took.map(|took| NOW - ago + took),
        status,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: true,
        finding: None,
        spent: None,
    }
}

/// The run, with what started it and what its note says.
fn told(mut run: Run, why: &str, note: &str) -> Run {
    run.why = why.to_string();
    run.note = Some(note.to_string());
    run
}

fn line(run: &Run) -> String {
    serde_json::to_string(run).unwrap()
}

/// The bytes of a file that holds these lines, each ended with a line feed.
fn file(lines: &[String]) -> Vec<u8> {
    lines.iter().flat_map(|line| line.bytes().chain(std::iter::once(b'\n'))).collect()
}

fn week(history: &[Run], name: &str) -> Summary {
    Summary::of(history, name, Period::Week, NOW)
}

fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * DAY + hour * HOUR + minute * 60
}

// ---- a run is counted once --------------------------------------------------------------------------------------------------

#[test]
fn a_run_is_counted_once_however_many_lines_the_file_holds_of_it() {
    // The first run was written as it began, as it waited on the person, and as it ended: the last of its lines is the run.
    let lines = [
        line(&run(1, "night", Status::Running, 3 * HOUR, None)),
        line(&run(1, "night", Status::NeedsYou, 3 * HOUR, None)),
        line(&run(1, "night", Status::Done, 3 * HOUR, Some(600))),
        line(&told(run(2, "night", Status::Failed, 2 * HOUR, Some(5)), "schedule", "agent ended with code 2")),
        line(&run(3, "night", Status::Quiet, HOUR, Some(0))),
    ];
    let history = runs_in(&file(&lines));
    assert_eq!(history.len(), 3);
    let counted = week(&history, "night");
    assert_eq!((counted.runs, counted.said, counted.quiet, counted.going, counted.failed.all()), (3, 1, 1, 0, 1));
}

#[test]
fn a_run_that_is_still_going_is_told_going_and_has_no_time() {
    let history = [run(1, "night", Status::Running, 600, None), run(2, "night", Status::NeedsYou, 300, None)];
    let counted = week(&history, "night");
    assert_eq!((counted.runs, counted.going, counted.said), (2, 2, 0));
    assert_eq!(counted.usage.time, Measure { total: None, covered: 0, of: 2 }, "a run that is not over has no time yet, and none is made up for it");
}

#[test]
fn the_same_line_twice_is_one_run_and_two_runs_of_one_second_are_two() {
    let once = run(1, "night", Status::Done, HOUR, Some(60));
    // As the file holds it, and as a caller that joined two reads gives it.
    let twice = runs_in(&file(&[line(&once), line(&once)]));
    assert_eq!(week(&twice, "night").runs, 1);
    assert_eq!(week(&[once.clone(), once.clone()], "night").runs, 1);
    // Two runs that began in the same second are two: a run is its id, not its time.
    let same_second = [once.clone(), run(2, "night", Status::Done, HOUR, Some(60))];
    assert_eq!(week(&same_second, "night").runs, 2);
}

#[test]
fn what_belongs_to_another_automation_and_the_guards_line_are_no_runs_of_this_one() {
    let guard = told(run(9, "night", Status::Skipped, 60, Some(0)), GUARD, "switched off after 3 failures in a row");
    let history = [run(1, "night", Status::Done, HOUR, Some(60)), run(2, "other", Status::Done, HOUR, Some(60)), run(3, "other", Status::Failed, HOUR, Some(1)), guard];
    let counted = week(&history, "night");
    assert_eq!((counted.runs, counted.said, counted.failed.all(), counted.skipped.all()), (1, 1, 0, 0));
    assert!(!counted.is_empty());
    assert!(Summary::of(&history, "nothing", Period::All, NOW).is_empty());
}

// ---- a file that was cut or damaged ----------------------------------------------------------------------------------------

#[test]
fn a_file_that_was_cut_in_a_line_counts_the_runs_that_it_still_has() {
    let first = line(&run(1, "night", Status::Done, 3 * HOUR, Some(60)));
    let second = line(&run(2, "night", Status::Failed, 2 * HOUR, Some(9)));
    let last = line(&told(run(3, "night", Status::Done, HOUR, Some(60)), "schedule", "caf\u{e9} \u{1f980} done"));
    let letter = last.find('\u{e9}').unwrap();
    // Cut after the first of the two bytes of a letter, after a key, in a number, and just before the closing brace: each leaves what is no line.
    let cuts = [letter + 1, last.find("\"schedule\"").unwrap() + 4, last.find("\"id\":3").unwrap() + 6, last.len() - 1];
    for cut in cuts {
        let mut bytes = file(&[first.clone(), second.clone()]);
        bytes.extend_from_slice(&last.as_bytes()[..cut]);
        let counted = week(&runs_in(&bytes), "night");
        assert_eq!((counted.runs, counted.said, counted.failed.all()), (2, 1, 1), "cut at {cut}: {:?}", String::from_utf8_lossy(&bytes[bytes.len() - 20..]));
    }
}

#[test]
fn a_file_with_a_mark_in_front_lines_that_are_no_json_and_windows_line_ends_is_read_through() {
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend_from_slice(line(&run(1, "night", Status::Done, 3 * HOUR, Some(60))).as_bytes());
    bytes.extend_from_slice(b"\r\nthis is not a line of the history\r\n\r\n");
    bytes.extend_from_slice(line(&run(2, "night", Status::Quiet, 2 * HOUR, Some(0))).as_bytes());
    bytes.extend_from_slice(b"\r\n{\"id\":3}\r\n");
    bytes.extend_from_slice(line(&run(4, "night", Status::Failed, HOUR, Some(3))).as_bytes());
    bytes.extend_from_slice(b"\r\n");
    let counted = week(&runs_in(&bytes), "night");
    assert_eq!((counted.runs, counted.said, counted.quiet, counted.failed.all()), (3, 1, 1, 1));
}

#[test]
fn a_line_whose_time_no_clock_holds_is_passed_over_and_no_run_is_made_of_it() {
    let mut wrapped = run(1, "night", Status::Done, HOUR, Some(60));
    wrapped.started = i64::MAX;
    let history = runs_in(&file(&[line(&wrapped), line(&run(2, "night", Status::Done, HOUR, Some(60)))]));
    assert_eq!(week(&history, "night").runs, 1);
}

// ---- runs that overlap, and runs that are tried again ---------------------------------------------------------------------------

#[test]
fn runs_that_overlap_are_each_counted_and_each_adds_its_own_time() {
    // The second began a half hour into the first and was still going when it ended: an Automation that queues a run behind another does this.
    let history = [run(1, "night", Status::Done, 2 * HOUR, Some(HOUR)), run(2, "night", Status::Done, 2 * HOUR - 1800, Some(HOUR))];
    let counted = week(&history, "night");
    assert_eq!(counted.runs, 2);
    assert_eq!(counted.usage.time, Measure { total: Some(2 * 3600), covered: 2, of: 2 }, "two agents at work each used their hour");
}

#[test]
fn a_run_tried_again_is_a_run_of_its_own_and_what_failed_before_it_is_still_told() {
    let history = [
        told(run(1, "night", Status::Failed, 3 * HOUR, Some(20)), "schedule", "agent ended with code 1"),
        told(run(2, "night", Status::Done, 3 * HOUR - 300, Some(300)), "manual", ""),
    ];
    let counted = week(&history, "night");
    assert_eq!((counted.runs, counted.said, counted.failed), (2, 1, Failures { itself: 1, ..Failures::default() }));
    assert_eq!(counted.usage.time, Measure { total: Some(320), covered: 2, of: 2 });
}

#[test]
fn a_failure_is_told_by_whose_it_was_and_a_run_that_ran_out_of_time_is_its_own() {
    let history = [
        told(run(1, "night", Status::Failed, 6 * HOUR, Some(1)), "schedule", "agent ended with code 1"),
        told(run(2, "night", Status::Failed, 5 * HOUR, Some(1)), "schedule", "overloaded_error: Overloaded"),
        told(run(3, "night", Status::Failed, 4 * HOUR, Some(1)), "schedule", "429 Too Many Requests: rate limit reached"),
        told(run(4, "night", Status::Failed, 3 * HOUR, Some(1)), "schedule", "read ECONNRESET"),
        told(run(5, "night", Status::TimedOut, 2 * HOUR, Some(3600)), "schedule", "still going after 60 minutes"),
        told(run(6, "night", Status::Failed, HOUR, Some(1)), "schedule", "something nobody has a word for"),
    ];
    let counted = week(&history, "night");
    assert_eq!(counted.failed, Failures { itself: 3, provider: 1, limit: 1, network: 1 });
    assert_eq!(counted.runs, 6);
}

// ---- time: a period is a stretch of seconds ---------------------------------------------------------------------------------

#[test]
fn a_run_belongs_to_a_period_by_when_it_began_and_the_edge_is_the_second() {
    let history = [
        run(1, "night", Status::Done, DAY, Some(1)),
        run(2, "night", Status::Done, DAY + 1, Some(1)),
        run(3, "night", Status::Done, 7 * DAY, Some(1)),
        run(4, "night", Status::Done, 7 * DAY + 1, Some(1)),
        run(5, "night", Status::Done, 30 * DAY, Some(1)),
        run(6, "night", Status::Done, 30 * DAY + 1, Some(1)),
        run(7, "night", Status::Done, 400 * DAY, Some(1)),
    ];
    let counted = |period| Summary::of(&history, "night", period, NOW);
    assert_eq!(counted(Period::Day).runs, 1);
    assert_eq!(counted(Period::Week).runs, 3);
    assert_eq!(counted(Period::Month).runs, 5);
    assert_eq!(counted(Period::All).runs, 7);
    assert_eq!(counted(Period::Day).since, Some(NOW - DAY));
    assert_eq!(counted(Period::All).since, None);
}

#[test]
fn a_run_that_began_after_now_by_a_clock_that_was_put_back_is_in_no_period_back_from_now_and_is_in_all_of_it() {
    // MENDED to the new fact: this said that the run is still in the week. A period is the stretch from its beginning to now, so a run that began after now is not in it (a clock that was ahead wrote its line and
    // has been put back), and the history that holds the run still has it.
    let mut ahead = run(1, "night", Status::Done, 0, Some(60));
    ahead.started = NOW + 90;
    ahead.finished = Some(NOW + 150);
    assert_eq!(week(&[ahead.clone()], "night").runs, 0);
    assert_eq!(Summary::of(&[ahead], "night", Period::All, NOW).runs, 1);
}

#[test]
fn a_run_that_began_after_now_adds_nothing_to_a_period_and_nothing_is_made_up_for_the_runs_that_are_in_it() {
    // A clock a year ahead wrote the first three lines before it was put back: as the clock reads, none of those runs has happened in the last day, week or month.
    let mut ahead = run(1, "night", Status::Done, 0, Some(600));
    (ahead.started, ahead.finished) = (NOW + 365 * DAY, Some(NOW + 365 * DAY + 600));
    let mut going = run(2, "night", Status::Running, 0, None);
    going.started = NOW + 3 * HOUR;
    let mut skipped = told(run(3, "night", Status::Skipped, 0, Some(0)), "schedule", "run 2 was still going");
    (skipped.started, skipped.finished) = (NOW + 3 * HOUR, Some(NOW + 3 * HOUR));
    let history = [ahead, going, skipped, run(4, "night", Status::Done, HOUR, Some(60))];
    for period in [Period::Day, Period::Week, Period::Month] {
        let counted = Summary::of(&history, "night", period, NOW);
        assert_eq!((counted.runs, counted.said, counted.going, counted.skipped.all()), (1, 1, 0, 0), "{period:?}");
        assert_eq!(counted.findings, Findings { found: 0, none: 0, unknown: 1 }, "{period:?}");
        // The time of the one run that is in it, told of that run alone, and no tokens and no cost, as for every run.
        assert_eq!(counted.usage.time, Measure { total: Some(60), covered: 1, of: 1 }, "{period:?}");
        for measure in [counted.usage.tokens, counted.usage.cost] {
            assert_eq!(measure, Measure { total: None, covered: 0, of: 1 }, "{period:?}");
        }
    }
    // All of the history is all of it, the runs that began after now as well.
    let all = Summary::of(&history, "night", Period::All, NOW);
    assert_eq!((all.runs, all.said, all.going, all.skipped.all()), (3, 2, 1, 1));
    assert_eq!(all.usage.time, Measure { total: Some(660), covered: 2, of: 3 });
}

#[test]
fn the_second_of_now_is_the_last_second_of_a_period_as_the_second_it_begins_at_is_the_first() {
    let began = |at: i64| {
        let mut one = run(1, "night", Status::Done, 0, Some(1));
        (one.started, one.finished) = (at, Some(at + 1));
        one
    };
    for period in [Period::Day, Period::Week, Period::Month] {
        let counted = |at: i64| Summary::of(&[began(at)], "night", period, NOW).runs;
        let since = NOW - period.seconds().unwrap();
        assert_eq!([counted(since - 1), counted(since), counted(NOW), counted(NOW + 1)], [0, 1, 1, 0], "{period:?}");
    }
    // All of the history has no edge on either side.
    assert_eq!([NOW - 400 * DAY, NOW, NOW + 400 * DAY].map(|at| Summary::of(&[began(at)], "night", Period::All, NOW).runs), [1, 1, 1]);
}

#[test]
fn a_run_is_its_last_line_when_the_clock_was_ahead_and_a_run_that_began_after_now_is_in_the_period_when_now_reaches_it() {
    let at = |started: i64| {
        let mut one = run(1, "night", Status::Done, 0, Some(60));
        (one.started, one.finished) = (started, Some(started + 60));
        one
    };
    // A server that began with a history that it could not read numbers its runs from 1 again, so the run of the clock that was ahead and the run of the clock that was put right have one id, and the last line is the run.
    let (ahead, right) = (at(NOW + 2 * HOUR), at(NOW - HOUR));
    let counted = week(&[ahead.clone(), right.clone()], "night");
    assert_eq!((counted.runs, counted.usage.time), (1, Measure { total: Some(60), covered: 1, of: 1 }));
    // The other way about, the line of the clock that was ahead is the last and is the run: it is not in the week, and the line before it is not counted in its place.
    let history = [right, ahead];
    assert_eq!(week(&history, "night").runs, 0);
    assert_eq!(Summary::of(&history, "night", Period::All, NOW).runs, 1);
    // The clock goes on. When now has reached the run it has begun as the clock reads, and it is in the week with its time, once.
    let later = Summary::of(&history, "night", Period::Week, NOW + 3 * HOUR);
    assert_eq!((later.runs, later.said, later.usage.time), (1, 1, Measure { total: Some(60), covered: 1, of: 1 }));
}

#[test]
fn a_run_that_a_start_of_the_server_ended_before_it_began_by_the_clock_has_no_time_and_no_tokens_in_any_period() {
    // The server stopped with the clock a day ahead and started again with the clock right: it ended the run that was going at that moment, which is before the run began as its line says.
    let mut recovered = told(run(1, "night", Status::Failed, 0, None), "schedule", "Cursio's background server stopped while it ran");
    (recovered.started, recovered.finished) = (NOW + DAY, Some(NOW));
    let none = Measure { total: None, covered: 0, of: 1 };
    let all = Summary::of(&[recovered.clone()], "night", Period::All, NOW);
    assert_eq!((all.runs, all.failed.all(), all.usage.time), (1, 1, none), "no time is made of an end before the beginning");
    // It is in no period back from now, and when the clock reaches it there it is, still with nothing made up.
    assert_eq!(week(&[recovered.clone()], "night").runs, 0);
    let later = Summary::of(&[recovered], "night", Period::Week, NOW + 2 * DAY);
    assert_eq!((later.runs, later.failed.all()), (1, 1));
    assert_eq!((later.usage.time, later.usage.tokens, later.usage.cost), (none, none, none));
}

// ---- both ends of a run against now: the start places it, and an end that is after now is no time that went by ----------------------------------

/// A run of "night" that began at `started` and ended at `finished` (none: it has no end, and is going).
fn between(id: u64, started: i64, finished: Option<i64>) -> Run {
    let mut one = run(id, "night", if finished.is_some() { Status::Done } else { Status::Running }, 0, None);
    (one.started, one.finished) = (started, finished);
    one
}

/// What the time of the runs of `history` comes to over `period` at `now`, and how many runs that is of.
fn time_of(history: &[Run], period: Period, now: i64) -> (usize, Measure) {
    let counted = Summary::of(history, "night", period, now);
    (counted.runs, counted.usage.time)
}

#[test]
fn both_ends_of_a_run_are_told_against_now_the_start_places_it_in_a_period_and_an_end_after_now_gives_no_time() {
    // One history that has every way that the two ends of a run can lie against now (a clock that was ahead wrote what is after it, and has been put back).
    let history = [
        // As any run: it ended long before now.
        between(1, NOW - 2 * HOUR, Some(NOW - 2 * HOUR + 600)),
        // It began before now and its end is after: that end is no time that has gone by, and the part before now is not made into a time.
        between(2, NOW - HOUR, Some(NOW + DAY)),
        // It ended at now itself, the last second that has gone by, and the second after it has not.
        between(3, NOW - 60, Some(NOW)),
        between(4, NOW - 60, Some(NOW + 1)),
        // It began after now, so it is in no period back from now; it began at now itself, so it is in them all, and its end is after.
        between(5, NOW + HOUR, Some(NOW + 2 * HOUR)),
        between(6, NOW, Some(NOW + 10)),
        // No end (it goes on, or its line was cut), an end before its start (a clock that was put back), and an end at its start: no time went by, which is a time.
        between(7, NOW - 600, None),
        between(8, NOW - 600, Some(NOW - 630)),
        between(9, NOW - 600, Some(NOW - 600)),
    ];
    for period in [Period::Day, Period::Week, Period::Month] {
        let counted = Summary::of(&history, "night", period, NOW);
        // Each run is counted where it began, whatever its end says: all but the one that began after now.
        assert_eq!((counted.runs, counted.said, counted.going), (8, 7, 1), "{period:?}");
        // The time is told of the runs 1, 3 and 9 alone, and the others are counted in `of` and not in `covered`; nothing is made up for them.
        assert_eq!(counted.usage.time, Measure { total: Some(600 + 60), covered: 3, of: 8 }, "{period:?}");
        assert!(!counted.usage.time.is_whole(), "{period:?}");
        for measure in [counted.usage.tokens, counted.usage.cost] {
            assert_eq!(measure, Measure { total: None, covered: 0, of: 8 }, "{period:?}");
        }
    }
    // All of the history is told as it is: what it holds, and the end of a run as it was written (an end before the start is still none).
    let all = Summary::of(&history, "night", Period::All, NOW);
    assert_eq!((all.runs, all.said, all.going), (9, 8, 1));
    assert_eq!(all.usage.time, Measure { total: Some(600 + (HOUR + DAY) as u64 + 60 + 61 + HOUR as u64 + 10), covered: 7, of: 9 });
}

#[test]
fn the_time_of_a_run_that_ended_after_now_is_told_when_now_reaches_its_end_and_not_a_second_before() {
    // The clock was three hours ahead when this run ended, and it was put back: the run began an hour before now, and its line says that it ended two hours after.
    let history = [between(1, NOW - HOUR, Some(NOW + 2 * HOUR))];
    let (none, whole) = (Measure { total: None, covered: 0, of: 1 }, Measure { total: Some(3 * 3600), covered: 1, of: 1 });
    for now in [NOW, NOW + HOUR, NOW + 2 * HOUR - 1] {
        assert_eq!(time_of(&history, Period::Day, now), (1, none), "{now}: it is a run of the day by its start, and its time is not told yet");
    }
    // Now has reached the end: the run has the time from its start to its end, the whole of it, and keeps it.
    for now in [NOW + 2 * HOUR, NOW + 2 * HOUR + 1, NOW + 20 * HOUR] {
        assert_eq!(time_of(&history, Period::Day, now), (1, whole), "{now}");
    }
    // It leaves the day as every run does, a day after it began, and not by its end.
    assert_eq!(time_of(&history, Period::Day, NOW - HOUR + DAY).0, 1);
    assert_eq!(time_of(&history, Period::Day, NOW - HOUR + DAY + 1).0, 0);
    // A longer period has it with the time until its own edge, and the first second after the edge is as it was without a run.
    assert_eq!(time_of(&history, Period::Week, NOW + 3 * DAY), (1, whole));
    assert_eq!(time_of(&history, Period::Week, NOW - HOUR + 7 * DAY + 1).0, 0);
}

#[test]
fn a_line_that_comes_again_late_is_the_run_and_the_time_of_a_run_is_told_once_or_not_at_all() {
    let known = Measure { total: Some(600), covered: 1, of: 1 };
    let unknown = Measure { total: None, covered: 0, of: 1 };
    let ended = between(1, NOW - HOUR, Some(NOW - HOUR + 600));
    let ahead = between(1, NOW - HOUR, Some(NOW + DAY));
    let going = between(1, NOW - HOUR, None);
    let week = |history: &[Run]| time_of(history, Period::Week, NOW);
    // The same line twice, as a write that was tried again leaves it: one run, one time.
    assert_eq!(week(&[ended.clone(), ended.clone()]), (1, known));
    assert_eq!(week(&[ahead.clone(), ahead.clone()]), (1, unknown));
    // The last line of an id is the run, whichever it is. A line from the clock that was ahead that comes late takes the time away and is not told in its place; the line that comes after it gives the time back; neither adds to the other.
    assert_eq!(week(&[ended.clone(), ahead.clone()]), (1, unknown));
    assert_eq!(week(&[ahead.clone(), ended.clone()]), (1, known));
    // A line of the run as it was going that comes after the line that ended it is the run: it is going, and has no time.
    assert_eq!(week(&[ended.clone(), going.clone()]), (1, unknown));
    assert_eq!(week(&[going, ahead]), (1, unknown));
}

#[test]
fn the_late_line_of_a_clock_that_was_ahead_is_read_from_the_file_as_the_last_line_of_its_run() {
    // As the file keeps it, a line for each thing that changed: the line that the clock that was ahead wrote, and the line that put the run right.
    let lines = [line(&between(1, NOW - HOUR, Some(NOW + DAY))), line(&between(1, NOW - HOUR, Some(NOW - HOUR + 600)))];
    let history = runs_in(&file(&lines));
    assert_eq!(history.len(), 1);
    assert_eq!(time_of(&history, Period::Week, NOW), (1, Measure { total: Some(600), covered: 1, of: 1 }));
    // The other way about, the run is the one that the clock that was ahead wrote: it has no time to tell until now reaches its end.
    let reversed = runs_in(&file(&[lines[1].clone(), lines[0].clone()]));
    assert_eq!(time_of(&reversed, Period::Week, NOW), (1, Measure { total: None, covered: 0, of: 1 }));
    assert_eq!(time_of(&reversed, Period::Week, NOW + DAY), (1, Measure { total: Some((HOUR + DAY) as u64), covered: 1, of: 1 }));
}

#[test]
fn a_run_that_ended_after_now_is_still_counted_for_how_it_ended_and_nothing_is_made_up_of_its_time_or_its_tokens() {
    let mut failed = told(between(1, NOW - 3 * HOUR, Some(NOW + HOUR)), "schedule", "agent ended with code 1");
    failed.status = Status::Failed;
    let mut timed_out = between(2, NOW - 2 * HOUR, Some(NOW + 2 * HOUR));
    timed_out.status = Status::TimedOut;
    // A check that printed nothing is no run that used a time, whatever its end says.
    let mut quiet = between(3, NOW - HOUR, Some(NOW + 3 * HOUR));
    quiet.status = Status::Quiet;
    let history = [failed, timed_out, quiet, between(4, NOW - HOUR, Some(NOW - HOUR + 60))];
    let counted = Summary::of(&history, "night", Period::Week, NOW);
    assert_eq!((counted.runs, counted.said, counted.quiet, counted.failed.all()), (4, 1, 1, 2));
    assert_eq!(counted.findings, Findings { found: 0, none: 1, unknown: 3 });
    assert_eq!(counted.usage.time, Measure { total: Some(60), covered: 1, of: 3 });
    for measure in [counted.usage.tokens, counted.usage.cost] {
        assert_eq!(measure, Measure { total: None, covered: 0, of: 3 });
    }
}

#[test]
fn a_full_history_that_holds_runs_of_a_clock_that_was_ahead_still_says_that_it_may_hold_less() {
    // The newest 500 runs, a third of which began after now, a third of which ended after it, and a third of which are as any: the file is as full as ever, in every period.
    let full: Vec<Run> = (1..=MOST_RUNS as u64)
        .map(|id| match id % 3 {
            0 => between(id, NOW + id as i64, Some(NOW + id as i64 + 60)),
            1 => between(id, NOW - id as i64 * 60, Some(NOW + HOUR)),
            _ => between(id, NOW - id as i64 * 60, Some(NOW - id as i64 * 60 + 30)),
        })
        .collect();
    for period in Period::CHOICES {
        assert!(Summary::of(&full, "night", period, NOW).may_be_less, "{period:?}");
        assert!(!Summary::of(&full[1..], "night", period, NOW).may_be_less, "{period:?}");
    }
    // All of the history is every run of it, and a period that is back from now has the runs that began by now.
    assert_eq!(Summary::of(&full, "night", Period::All, NOW).runs, MOST_RUNS);
    assert_eq!(Summary::of(&full, "night", Period::Week, NOW).runs, MOST_RUNS - MOST_RUNS / 3);
}

#[test]
fn the_hour_that_comes_twice_when_the_clocks_go_back_is_two_hours_and_two_runs() {
    // Berlin, the night of 25 October 2026: at 03:00 summer time the clock goes back to 02:00, so 02:30 comes twice, an hour apart.
    let berlin = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    let (first, second) = (utc(2026, 10, 25, 0, 30), utc(2026, 10, 25, 1, 30));
    assert_eq!(berlin.local_of(first) % DAY, berlin.local_of(second) % DAY, "the wall clock says the same time twice");
    assert_ne!(berlin.show(first), berlin.show(second));
    let now = utc(2026, 10, 25, 12, 0);
    let mut one = run(1, "night", Status::Done, 0, Some(60));
    one.started = first;
    one.finished = Some(first + 60);
    let mut two = run(2, "night", Status::Done, 0, Some(60));
    two.started = second;
    two.finished = Some(second + 60);
    let history = [one, two];
    for period in Period::CHOICES {
        assert_eq!(Summary::of(&history, "night", period, now).runs, 2, "{period:?}");
    }
}

#[test]
fn a_day_is_twenty_four_hours_on_the_day_of_twenty_five_and_in_every_zone() {
    // A run every hour for 40 hours back from noon UTC on the day the clocks go back: a day of 25 hours on a wall clock holds the 25 runs from 24 hours back and not 24 or 26.
    let now = utc(2026, 10, 25, 12, 0);
    let history: Vec<Run> = (0..40)
        .map(|hours| {
            let mut one = run(hours as u64 + 1, "night", Status::Done, 0, Some(10));
            one.started = now - hours * HOUR;
            one.finished = Some(one.started + 10);
            one
        })
        .collect();
    // On that day the wall clock of Berlin moves 23 hours while 24 go by, and the summary has no zone to ask: its day is the 24 hours.
    let berlin = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    assert_eq!(berlin.local_of(now) - berlin.local_of(now - DAY), DAY - HOUR);
    let (day, all) = (Summary::of(&history, "night", Period::Day, now), Summary::of(&history, "night", Period::All, now));
    assert_eq!((day.runs, all.runs), (25, 40));
}

// ---- nothing recorded ---------------------------------------------------------------------------------------------------------

#[test]
fn no_history_is_no_runs_and_says_none_and_not_zero() {
    for period in Period::CHOICES {
        let counted = Summary::of(&[], "night", period, NOW);
        assert!(counted.is_empty() && !counted.may_be_less, "{period:?}");
        assert_eq!((counted.runs, counted.failed.all(), counted.skipped.all()), (0, 0, 0));
        assert_eq!(counted.findings, Findings::default());
        assert_eq!(counted.usage.time, Measure { total: None, covered: 0, of: 0 }, "no run has no time: it is not a time of nothing");
        assert_eq!((counted.usage.tokens.total, counted.usage.cost.total), (None, None));
    }
}

#[test]
fn runs_that_are_all_before_the_period_leave_it_empty_and_the_longer_period_has_them() {
    let history = [run(1, "night", Status::Done, 3 * DAY, Some(60))];
    assert!(Summary::of(&history, "night", Period::Day, NOW).is_empty());
    assert_eq!(Summary::of(&history, "night", Period::Week, NOW).runs, 1);
}

// ---- a full history -------------------------------------------------------------------------------------------------------

#[test]
fn a_history_that_is_full_may_hold_less_than_happened_and_one_that_is_not_full_does_not() {
    let full: Vec<Run> = (1..=MOST_RUNS as u64).map(|id| run(id, if id % 2 == 0 { "other" } else { "night" }, Status::Done, id as i64 * 60, Some(1))).collect();
    assert!(week(&full, "night").may_be_less);
    assert!(!week(&full[1..], "night").may_be_less);
}

#[test]
fn quiet_runs_go_first_so_a_full_history_that_lost_them_says_it_may_be_less() {
    // 100 quiet runs, the oldest, and 500 that said something: the file keeps the newest 500 and lets the quiet ones go first, and all of them go.
    let mut lines = Vec::new();
    for id in 1..=100u64 {
        lines.push(line(&run(id, "night", Status::Quiet, (700 - id as i64) * 60, Some(0))));
    }
    for id in 101..=600u64 {
        lines.push(line(&run(id, "night", Status::Done, (700 - id as i64) * 60, Some(1))));
    }
    let history = runs_in(&file(&lines));
    assert_eq!(history.len(), MOST_RUNS);
    let counted = week(&history, "night");
    assert_eq!((counted.quiet, counted.said), (0, 500));
    assert!(counted.may_be_less, "100 quiet runs happened that the count does not have");
}

// ---- why a run was not made ---------------------------------------------------------------------------------------------------

#[test]
fn a_skipped_run_is_told_by_the_sentence_that_the_scheduler_wrote() {
    let skipped = |why: &str, note: &str| told(run(1, "night", Status::Skipped, 60, Some(0)), why, note);
    let cases = [
        (skipped("schedule", "run 4 was still going"), SkipReason::StillGoing),
        (skipped("github pr_opened #15", "run 1 was still going"), SkipReason::StillGoing),
        // A catch-up that found the run before still going was not missed.
        (skipped("catch-up", "run 7 was still going"), SkipReason::StillGoing),
        (skipped("catch-up", "it was due 20h ago, while the computer or Cursio's background server was off"), SkipReason::Missed),
        (skipped("agent_done", "it already started 8 times in this chain of Automations that follow one another, and the chain stops here"), SkipReason::Chain),
        (skipped("agent_failed", "it already started 8 times in this chain of Automations that follow one another, and the chain stops here"), SkipReason::Chain),
        (skipped("github", "3 more pull requests came at the same time, and none of them started a run"), SkipReason::Burst),
        (skipped("github", "gh is not signed in"), SkipReason::GithubDown),
        (skipped("schedule", "for a reason of a later version"), SkipReason::Other),
    ];
    for (run, reason) in &cases {
        assert_eq!(skip_reason(run), *reason, "{run:?}");
    }
    let history: Vec<Run> = cases
        .iter()
        .enumerate()
        .map(|(at, (run, _))| {
            let mut run = run.clone();
            run.id = at as u64 + 1;
            run
        })
        .collect();
    let counted = week(&history, "night");
    assert_eq!(counted.skipped, Skips { still_going: 3, missed: 1, chain: 2, burst: 1, github_down: 1, other: 1 });
    assert_eq!((counted.skipped.all(), counted.runs), (9, 0), "a run that was not made is no run");
    assert_eq!(counted.skipped.of(SkipReason::Chain), 2);
}

// ---- findings ---------------------------------------------------------------------------------------------------------------

#[test]
fn only_a_check_that_printed_nothing_is_none_and_what_is_not_told_is_unknown() {
    let history = [
        run(1, "night", Status::Quiet, 5 * HOUR, Some(0)),
        // What an agent says in words is not an outcome: no finding is counted from "no problems" or "found 3 problems", and none is made of the lack of one.
        told(run(2, "night", Status::Done, 4 * HOUR, Some(30)), "schedule", "no problems found"),
        told(run(3, "night", Status::Done, 3 * HOUR, Some(30)), "schedule", "found 3 problems"),
        told(run(4, "night", Status::Failed, 2 * HOUR, Some(30)), "schedule", "agent ended with code 1"),
        run(5, "night", Status::Running, HOUR, None),
        told(run(6, "night", Status::Skipped, 60, Some(0)), "schedule", "run 5 was still going"),
    ];
    let counted = week(&history, "night");
    assert_eq!(counted.findings, Findings { found: 0, none: 1, unknown: 4 });
    // A run that was not made looked at nothing: it is neither.
    assert_eq!(counted.findings.none + counted.findings.unknown, counted.runs);
}

// ---- a run that a start of the server ended ------------------------------------------------------------------------------------

#[test]
fn a_run_that_the_server_stopped_on_with_no_seat_is_counted_by_itself_and_one_with_a_seat_is_a_failure_with_no_time() {
    // The line of each ends twelve hours after it was written: that is when the server was found stopped. The first had its seat written, so it went on and failed; the second was written before its pane was asked for.
    let found = |mut one: Run, note: &str| {
        one.finished = Some(one.started + 12 * HOUR);
        told(one, "schedule", note)
    };
    let went_on = found(run(2, "night", Status::Failed, 30 * HOUR, None), STOPPED_WHILE_RAN);
    let lost = found(run(3, "night", Status::Failed, 20 * HOUR, None), STOPPED_BEFORE_SEAT);
    assert!(!went_on.start_unknown() && lost.start_unknown());
    assert!(went_on.end_unknown() && lost.end_unknown());
    let history = [run(1, "night", Status::Done, 40 * HOUR, Some(600)), went_on, lost.clone()];
    let counted = week(&history, "night");
    // Two runs were made and one of them failed by its own fault; the third is not one of them and is not a failure.
    assert_eq!((counted.runs, counted.said, counted.failed.itself, counted.failed.all(), counted.start_unknown), (2, 1, 1, 1, 1));
    assert_eq!(counted.findings, Findings { found: 0, none: 0, unknown: 2 }, "no finding is counted of a run that is not known to have started");
    // It may have started an agent, so it is one of the runs that what they used is not known for: the twelve hours are no time of either failed run, and no use is a zero.
    assert_eq!(counted.usage.time, Measure { total: Some(600), covered: 1, of: 3 });
    for measure in [counted.usage.tokens, counted.usage.cost] {
        assert_eq!(measure, Measure { total: None, covered: 0, of: 3 });
    }
    // Alone it is something that happened in the period, so the period does not say that nothing did.
    assert!(!week(&[lost.clone()], "night").is_empty());
    // A line that has a seat is a run whose pane was started, whatever its note says.
    let with_seat = Run { seats: vec![Seat { pane: 1, name: "night-3/run".into(), machine: None, watch: true }], ..lost };
    assert!(!with_seat.start_unknown());
    assert_eq!(week(&[with_seat], "night").start_unknown, 0);
}

// ---- usage ------------------------------------------------------------------------------------------------------------------

#[test]
fn time_is_told_of_the_runs_that_have_both_ends_and_says_how_many_that_is() {
    let mut put_back = run(5, "night", Status::Done, 2 * HOUR, Some(0));
    put_back.finished = Some(put_back.started - 30);
    let history = [
        run(1, "night", Status::Done, 6 * HOUR, Some(600)),
        run(2, "night", Status::Failed, 5 * HOUR, Some(30)),
        // Its line was cut before the end was written.
        run(3, "night", Status::Done, 4 * HOUR, None),
        run(4, "night", Status::Running, 3 * HOUR, None),
        put_back,
        // Nothing was started by these, so they have no time to tell and are no part of what it is told of.
        run(6, "night", Status::Quiet, HOUR, Some(0)),
        told(run(7, "night", Status::Skipped, 60, Some(0)), "schedule", "run 4 was still going"),
    ];
    let counted = week(&history, "night");
    assert_eq!(counted.usage.time, Measure { total: Some(630), covered: 2, of: 5 });
    assert!(!counted.usage.time.is_whole());
}

#[test]
fn tokens_and_cost_are_none_of_every_run_and_are_not_made_out_of_a_time() {
    // Ten hours of work: a model of what that costs would say a number, and the history does not know one.
    let history = [run(1, "night", Status::Done, 12 * HOUR, Some(10 * HOUR)), run(2, "night", Status::Done, HOUR, Some(HOUR))];
    let counted = week(&history, "night");
    assert_eq!(counted.usage.time.total, Some(11 * 3600));
    for measure in [counted.usage.tokens, counted.usage.cost] {
        assert_eq!(measure, Measure { total: None, covered: 0, of: 2 });
        assert!(!measure.is_whole());
    }
}
