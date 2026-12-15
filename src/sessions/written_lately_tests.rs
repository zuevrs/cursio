//! When a file of a session is read as written to just now: the clock is read before the folders are walked, so a file that its agent writes to
//! meanwhile stands a hair ahead of it, and that file is the most going of all.

use super::*;

/// An instant of the tests' own, so that nothing here reads the clock of the machine.
fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// The time of a file that is `secs` seconds from `now()`: before it when negative, ahead of it when positive.
fn at(secs: i64) -> SystemTime {
    if secs < 0 { now() - Duration::from_secs(secs.unsigned_abs()) } else { now() + Duration::from_secs(secs.unsigned_abs()) }
}

fn live() -> i64 {
    i64::try_from(LIVE.as_secs()).unwrap()
}

fn skew() -> i64 {
    i64::try_from(SKEW.as_secs()).unwrap()
}

#[test]
fn a_file_is_written_lately_when_it_is_less_than_the_going_time_old_or_a_hair_ahead_of_the_clock() {
    let table = [
        (-86_400, false),
        (-live() - 1, false),
        // The edge is where the lists of earlier sessions take a session back.
        (-live(), false),
        (-live() + 1, true),
        (-1, true),
        (0, true),
        // Written after the clock was read.
        (1, true),
        (skew(), true),
        (skew() + 1, false),
        // A clock that was set back, or a file that came from another computer.
        (3_600, false),
        (86_400 * 365, false),
    ];
    for (secs, going) in table {
        assert_eq!(written_lately(at(secs), now()), going, "a file at {secs} s from the clock");
    }
}

#[test]
fn a_session_written_to_after_the_clock_was_read_is_still_one_that_runs() {
    let past = |id: &str, secs: i64| Past { product: Product::Codex, id: id.into(), title: String::new(), cwd: PathBuf::from("/work"), at: at(secs), file: None, archived: false, named: false };
    let pasts = [past("before", -1), past("after", 1), past("edge", skew()), past("far", skew() + 1), past("old", -live())];
    let found: Vec<String> = running::by_write(&pasts, now()).into_iter().map(|running| running.id).collect();
    assert_eq!(found, ["before", "after", "edge"]);
}
