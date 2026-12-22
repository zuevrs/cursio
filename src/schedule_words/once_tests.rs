//! The words of the list for a moment (R13, build145, t3): `Once, 6 Nov 09:00` before it runs, `Ran once, 6 Nov 09:00` after it. They are told with no clock but the year
//! (`when_words_in` and `when_line_in` are given it), so each line is the same whenever the test runs.

use super::*;
use crate::config::Config;

fn entry(more: &str) -> ScheduleConfig {
    Config::parse(&format!("[[schedule]]\nname = \"deploy\"\nwhen = \"at 2026-11-06 09:00\"\ntz = \"UTC\"\ncommand = \"make\"\nproject = \"/tmp\"\n{more}"))
        .unwrap()
        .schedules
        .list
        .remove(0)
}

fn ran(at: i64, why: &str) -> Run {
    Run { id: 1, schedule: "deploy".into(), started: at, finished: Some(at + 5), status: Status::Done, why: why.into(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

#[test]
fn a_moment_is_told_with_its_year_only_when_that_is_not_the_one_it_is() {
    assert_eq!(when_words_in("at 2026-11-06 09:00", 2026), "Once, 6 Nov 09:00");
    assert_eq!(when_words_in("at 2027-01-02 18:30", 2026), "Once, 2 Jan 2027 18:30");
    assert_eq!(when_words_in("at 2026-11-06 09:00", 2025), "Once, 6 Nov 2026 09:00");
    assert_eq!(when_words_in("at 2026-12-31 23:59", 2026), "Once, 31 Dec 23:59");
    // What is not read is given back as it was typed, as for every other when.
    assert_eq!(when_words_in("at 2026-02-30 09:00", 2026), "at 2026-02-30 09:00");
}

#[test]
fn a_moment_that_has_run_is_told_so_by_the_key_or_by_the_history_and_not_by_a_run_by_hand() {
    let ahead = entry("");
    assert_eq!(when_line_in(&ahead, &[], 2026), "Once, 6 Nov 09:00");
    let done = entry("done = \"at 2026-11-06 09:00\"\n");
    assert_eq!(when_line_in(&done, &[], 2026), "Ran once, 6 Nov 09:00");
    let at = crate::schedule::instant_of(&Spec::parse("at 2026-11-06 09:00").unwrap(), &Zone::utc()).unwrap();
    assert_eq!(when_line_in(&ahead, &[ran(at, "schedule")], 2026), "Ran once, 6 Nov 09:00");
    assert_eq!(when_line_in(&ahead, &[ran(at + 3, "catch-up")], 2026), "Ran once, 6 Nov 09:00");
    assert_eq!(when_line_in(&ahead, &[ran(at + 3, "manual")], 2026), "Once, 6 Nov 09:00", "a run by hand does not use it up");
    assert_eq!(when_line_in(&ahead, &[ran(at - 1, "schedule")], 2026), "Once, 6 Nov 09:00", "a run before its time is the run of something else");
    // A key that was written for another moment is not this one's.
    let moved = entry("done = \"at 2026-11-05 09:00\"\n");
    assert_eq!(when_line_in(&moved, &[], 2026), "Once, 6 Nov 09:00");
}

#[test]
fn the_other_automations_are_told_as_they_were() {
    let every = Config::parse("[[schedule]]\nname = \"deploy\"\nwhen = \"every 30m\"\ncommand = \"make\"\nproject = \"/tmp\"\n").unwrap().schedules.list.remove(0);
    assert_eq!(when_line_in(&every, &[], 2026), "Every 30 minutes");
    let daily = Config::parse("[[schedule]]\nname = \"deploy\"\nwhen = \"daily 09:00\"\ncommand = \"make\"\nproject = \"/tmp\"\n").unwrap().schedules.list.remove(0);
    assert_eq!(when_line_in(&daily, &[ran(1, "schedule")], 2026), when_words_in("daily 09:00", 2026));
}

#[test]
fn the_words_have_no_exclamation_mark_and_no_emoji() {
    for words in [
        when_words_in("at 2026-11-06 09:00", 2026),
        when_line_in(&entry("done = \"at 2026-11-06 09:00\"\n"), &[], 2026),
    ] {
        assert!(words.is_ascii() && !words.contains('!'), "{words}");
    }
}
