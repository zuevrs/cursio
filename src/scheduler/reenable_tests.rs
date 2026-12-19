//! An Automation that is switched off and on again, and a server that starts again after it, while another program reads the files. The mark of when it was switched on again (`schedule-armed.json`)
//! is every program's: the server that goes on, the one that starts again, the list (`cursio schedule`, a window) and a program that writes the mark of another Automation all go on from it, so that
//! the time that is next, what is told missed and what a period came to are the same before and after the start. Fake clock, files of the test's own, a host that starts nothing, no real schedule.
//!
//! The marks are kept by name for the whole run of the tests, so each test has names of its own; a program that began after the marks were written holds none of them in memory (`as_a_new_program`).

use super::thread_tests::{Files, Quiet, entry, old_run, utc};
use super::*;
use crate::runs::Spent;
use crate::runs::summary::{Period, Summary};
use crate::testkit::scratch::fresh;
use crate::zone::DAY;

const KNOWN: Spent = Spent { tokens: Some(1_000), cost_nanos: Some(250_000_000) };

/// The marks of a test are kept in a file beside its config, as a program keeps them, for as long as the result is held.
fn marks_beside(files: &Files) -> MarksInTest {
    marks_in_test(&files.config().with_file_name("schedule-armed.json"))
}

/// What a program that began after the marks were written has of them: nothing in memory, and the file.
fn as_a_new_program(name: &str) {
    lock(armed_map()).remove(name);
}

/// A run of an earlier life of the server, with what its agent used.
fn old_run_that_used(id: u64, name: &str, started: Unix) -> Run {
    Run { spent: Some(KNOWN), ..old_run(id, name, started) }
}

/// What a person who reads the files at `now` is told of an Automation: when it is next, and what its week came to.
fn read_by_another(files: &Files, name: &str, now: Unix) -> (Option<Unix>, Summary) {
    as_a_new_program(name);
    (crate::schedule_cmd::next_due(&files.entry(), &files.runs(), now), Summary::of(&files.runs(), name, Period::Week, now))
}

#[test]
fn an_every_that_is_on_again_goes_on_from_that_time_when_the_server_starts_again_and_nothing_is_told_missed() {
    let name = "reenable-every";
    let off = entry(name, "every 1h", "enabled = false");
    let on = entry(name, "every 1h", "");
    let files = Files::new(name, &on);
    let _marks = marks_beside(&files);
    let base = utc(2026, 11, 2, 10, 0);
    // It ran ten minutes before the server began, and is switched off for two days.
    runs::record(&files.history(), &old_run_that_used(1, name, base - 600)).unwrap();
    let mut host = Quiet::default();
    let mut thread = files.begin(base);
    files.put(&off);
    thread.turn(base + 60, &mut host);
    thread.turn(base + 2 * DAY - 1, &mut host);
    let back = base + 2 * DAY;
    files.put(&on);
    thread.turn(back, &mut host);
    // The server that goes on arms it from now, and says so in the file for the programs that read it.
    assert_eq!(thread.engine.slots[0].due, Some(back + 3600));
    assert_eq!(read_armed(&marks_file(&files)).get(name), Some(&back));
    let (next, week) = read_by_another(&files, name, back + 650);
    assert_eq!(next, Some(back + 3600), "the list says the time that the server holds");
    assert!(host.started.is_empty() && files.runs().len() == 1, "a switch on starts and tells nothing: {:?}", files.runs());
    // The server starts again: it goes on from the mark, as the one that went on did, and the time that came while it was off is not told missed.
    drop(thread);
    let mut later = Quiet::default();
    let mut restarted = files.begin(back + 600);
    assert_eq!(restarted.engine.slots[0].due, Some(back + 3600), "a start goes on from when it was switched on again, and not from the run before it was off");
    restarted.turn(back + 601, &mut later);
    restarted.turn(back + 650, &mut later);
    assert!(later.started.is_empty(), "a run was made up for a time that came while it was off");
    assert_eq!(files.runs().len(), 1, "the start wrote a line: {:?}", files.runs());
    assert_eq!(restarted.engine.slots[0].due, Some(back + 3600));
    assert_eq!(read_by_another(&files, name, back + 650), (next, week), "what the list and the week say changed with the start");
    assert_eq!((week.runs, week.skipped.all(), week.skipped.missed, week.usage.tokens.total), (1, 0, 0, Some(1_000)));
    // A second start is the same: the lines of the history are what a restart changes, and it changes none.
    drop(restarted);
    let mut again = files.begin(back + 700);
    again.turn(back + 701, &mut later);
    assert!(later.started.is_empty() && files.runs().len() == 1, "{:?}", files.runs());
    assert_eq!(again.engine.slots[0].due, Some(back + 3600));
}

#[test]
fn a_calendar_time_that_came_while_it_was_off_is_not_made_up_by_a_start_that_follows_the_switch_on() {
    let name = "reenable-calendar";
    let off = entry(name, "daily 09:00", "enabled = false");
    let on = entry(name, "daily 09:00", "");
    let files = Files::new(name, &on);
    let _marks = marks_beside(&files);
    let nine = utc(2026, 11, 2, 9, 0);
    // It ran at nine, and the server goes on. Tomorrow it is off from eight until one in the afternoon: the time of nine came while it was off.
    runs::record(&files.history(), &old_run_that_used(1, name, nine)).unwrap();
    let mut host = Quiet::default();
    let mut thread = files.begin(nine + 3600);
    assert_eq!(thread.engine.slots[0].due, Some(nine + DAY));
    files.put(&off);
    thread.turn(nine + DAY - 3600, &mut host);
    thread.turn(nine + DAY + 300, &mut host);
    let back = nine + DAY + 4 * 3600;
    files.put(&on);
    thread.turn(back, &mut host);
    assert_eq!(thread.engine.slots[0].due, Some(nine + 2 * DAY));
    assert!(host.started.is_empty() && files.runs().len() == 1, "{:?}", files.runs());
    let seen = read_by_another(&files, name, back + 3600);
    assert_eq!(seen.0, Some(nine + 2 * DAY));
    // The server starts again an hour after. It starts nothing now, as the one that went on starts nothing, and the week and its usage are what they were.
    drop(thread);
    let mut later = Quiet::default();
    let mut restarted = files.begin(back + 3600);
    assert_eq!(restarted.engine.slots[0].due, Some(nine + 2 * DAY), "it was due from the run before it was off, and the time of that was not owed");
    restarted.turn(back + 3601, &mut later);
    restarted.turn(back + 3630, &mut later);
    assert!(later.started.is_empty(), "a run was made up for a time that came while it was off: {:?}", files.runs());
    assert_eq!(files.runs().len(), 1, "{:?}", files.runs());
    assert_eq!(read_by_another(&files, name, back + 3600), seen, "what the list and the week say changed with the start");
    assert_eq!((seen.1.runs, seen.1.skipped.all(), seen.1.usage.tokens.total, seen.1.usage.tokens.covered), (1, 0, Some(1_000), 1));
}

#[test]
fn a_mark_that_is_older_than_the_last_run_or_that_the_clock_has_not_reached_changes_nothing_at_a_start() {
    let base = utc(2026, 11, 2, 10, 0);
    // An hourly that last ran twenty minutes ago: a start goes on from that run, and from a mark only where the mark is later and has come.
    let table = [
        (None, base + 2400),
        (Some(base - 3 * DAY), base + 2400),
        (Some(base + 3600), base + 2400),
        (Some(base - 600), base + 3000),
    ];
    for (row, (mark, due)) in table.into_iter().enumerate() {
        let name = format!("reenable-control-{row}");
        let files = Files::new(&name, &entry(&name, "every 1h", ""));
        let _marks = marks_beside(&files);
        runs::record(&files.history(), &old_run(1, &name, base - 1200)).unwrap();
        if let Some(mark) = mark {
            save_armed(&name, mark);
            as_a_new_program(&name);
        }
        let started = files.begin(base);
        assert_eq!(started.engine.slots[0].due, Some(due), "row {row}");
        assert_eq!(crate::schedule_cmd::next_due(&files.entry(), &files.runs(), base), Some(due), "row {row}: the list says what the start arms");
    }
}

#[test]
fn an_automation_that_was_armed_and_never_ran_goes_on_from_that_time_at_a_start_as_the_list_says() {
    let name = "reenable-new";
    let files = Files::new(name, &entry(name, "daily 09:00", ""));
    let _marks = marks_beside(&files);
    let nine = utc(2026, 11, 2, 9, 0);
    // It was made at eight, with the server going, and the server was not there at nine: the list says it is due, and a start makes the time up once, as it does for one that ran before.
    save_armed(name, nine - 3600);
    assert_eq!(read_by_another(&files, name, nine + 3600).0, Some(nine));
    let mut host = Quiet::default();
    let mut started = files.begin(nine + 3600);
    assert_eq!(started.engine.slots[0].due, Some(nine));
    started.turn(nine + 3601, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(files.runs().iter().map(|run| run.why.as_str()).collect::<Vec<_>>(), ["catch-up"]);
    // One that has no mark and no run has nothing to go on from: it is armed from the start, as it was.
    let bare = "reenable-bare";
    let files = Files::new(bare, &entry(bare, "daily 09:00", ""));
    let _bare_marks = marks_beside(&files);
    assert_eq!(files.begin(nine + 3600).engine.slots[0].due, Some(nine + DAY));
}

#[test]
fn a_switch_on_is_an_entry_that_was_off_and_is_on_and_nothing_else_is() {
    let list = |text: &str| Config::parse(text).unwrap().schedules.list;
    let both = |nightly: &str| list(&format!("{}{}", entry("nightly", "daily 03:00", nightly), entry("tests", "every 30m", "")));
    let (off, on) = (both("enabled = false"), both(""));
    // `tests` was on all along, so only `nightly` is one.
    assert_eq!(switched_on(&off, &on), ["nightly"]);
    // None of these is: nothing changed, it was switched off, it is new, it is gone, or the list before it is empty.
    assert!(switched_on(&on, &on).is_empty() && switched_on(&off, &off).is_empty());
    assert!(switched_on(&on, &off).is_empty());
    assert!(switched_on(&off, &list(&entry("tests", "every 30m", ""))).is_empty());
    assert!(switched_on(&[], &on).is_empty());
}

#[test]
fn a_moment_is_behind_a_mark_that_has_come_and_is_not_behind_one_that_is_before_it_or_ahead_of_the_clock() {
    // (the time of the moment, the mark, now, whether it is behind): a mark at the second of the moment is behind it, as a reload in that second arms what is still ahead and the moment is not.
    let table = [
        (100, None, 200, false),
        (100, Some(100), 200, true),
        (100, Some(150), 200, true),
        (100, Some(99), 200, false),
        (100, Some(150), 120, false),
    ];
    for (row, (at, mark, now, behind)) in table.into_iter().enumerate() {
        assert_eq!(behind_the_mark(at, mark, now), behind, "row {row}");
    }
}

#[test]
fn a_moment_that_came_before_it_was_switched_on_again_is_not_run_by_a_start_and_is_not_due_in_the_list() {
    let name = "reenable-moment";
    let when = "at 2026-11-06 09:00";
    let (off, on) = (entry(name, when, "enabled = false"), entry(name, when, ""));
    let files = Files::new(name, &on);
    let _marks = marks_beside(&files);
    let moment = utc(2026, 11, 6, 9, 0);
    // Off from half past eight, its time comes while it is off, and it is on again at half past nine: the server that goes on does not run what is behind it.
    let mut host = Quiet::default();
    let mut thread = files.begin(moment - 3600);
    files.put(&off);
    thread.turn(moment - 1800, &mut host);
    thread.turn(moment + 5, &mut host);
    files.put(&on);
    thread.turn(moment + 1800, &mut host);
    assert_eq!(thread.engine.slots[0].due, None);
    assert!(host.started.is_empty() && files.runs().is_empty());
    assert_eq!(read_by_another(&files, name, moment + 1900).0, None, "the list does not say due now for what no server will run");
    // The server starts again an hour after its time: it is not made up either, and nothing is written for it.
    drop(thread);
    let mut later = Quiet::default();
    let mut restarted = files.begin(moment + 3600);
    assert_eq!(restarted.engine.slots[0].due, None);
    restarted.turn(moment + 3601, &mut later);
    restarted.turn(moment + 3700, &mut later);
    assert!(later.started.is_empty() && files.runs().is_empty(), "{:?}", files.runs());
    assert_eq!(read_by_another(&files, name, moment + 3700).0, None);
}

#[test]
fn a_moment_that_came_after_the_mark_is_made_up_by_a_start_as_before() {
    let name = "reenable-after";
    let when = "at 2026-11-06 09:00";
    let files = Files::new(name, &entry(name, when, ""));
    let _marks = marks_beside(&files);
    let moment = utc(2026, 11, 6, 9, 0);
    // It was switched on an hour before its time and the server was off when the time came: that is what a start makes up, inside twelve hours.
    save_armed(name, moment - 3600);
    as_a_new_program(name);
    assert_eq!(read_by_another(&files, name, moment + 3600).0, Some(moment), "the list says it is due");
    let mut host = Quiet::default();
    let mut restarted = files.begin(moment + 3600);
    assert_eq!(restarted.engine.slots[0].due, Some(moment));
    restarted.turn(moment + 3601, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(files.runs().iter().map(|run| (run.why.as_str(), run.status)).collect::<Vec<_>>(), [("catch-up", Status::Running)]);
}

#[test]
fn the_mark_of_one_automation_is_kept_when_another_program_writes_the_mark_of_another() {
    let dir = fresh("reenable-merge");
    let path = dir.join("schedule-armed.json");
    let _marks = marks_in_test(&path);
    // The server writes the one, and `cursio schedule enable` of another program, which began later and has none of the others in memory, writes the other.
    save_armed("reenable-first", 1_760_000_100);
    as_a_new_program("reenable-first");
    save_armed("reenable-second", 1_760_000_200);
    as_a_new_program("reenable-second");
    assert_eq!(armed_at("reenable-first"), Some(1_760_000_100), "the mark of the first was written away by the second");
    assert_eq!(armed_at("reenable-second"), Some(1_760_000_200));
    assert_eq!(read_armed(&path).len(), 2);
    // The same Automation switched on again later has the later time, and a file that is no table is made one by the next write.
    save_armed("reenable-first", 1_760_000_300);
    as_a_new_program("reenable-first");
    assert_eq!(armed_at("reenable-first"), Some(1_760_000_300));
    std::fs::write(&path, "not a table").unwrap();
    as_a_new_program("reenable-second");
    assert_eq!(armed_at("reenable-second"), None);
    save_armed("reenable-third", 1_760_000_400);
    assert_eq!(read_armed(&path), BTreeMap::from([("reenable-third".to_string(), 1_760_000_400)]));
}

/// The file of marks that `marks_beside` named.
fn marks_file(files: &Files) -> PathBuf {
    files.config().with_file_name("schedule-armed.json")
}
