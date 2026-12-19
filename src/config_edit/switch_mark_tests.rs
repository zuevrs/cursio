//! A write of the config file that switches an Automation on after it was off leaves its mark (`scheduler::save_mark`), whoever writes it: the switch of the Settings, `cursio schedule enable` and an
//! Automation that an agent asked for all write with `save_in`. A server that is not running now, and the list of every program, then go on from the switch and not from the last run before it was off.

use super::*;
use crate::testkit::scratch::fresh;

const OFF: &str = "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nenabled = false\n\n[[schedule]]\nname = \"weekly\"\nwhen = \"every 7d\"\ncommand = \"make\"\n";

/// The marks that the file has, by name.
fn marks_in(file: &Path) -> Vec<(String, i64)> {
    let table: std::collections::BTreeMap<String, i64> = std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    table.into_iter().collect()
}

fn switch(name: &str, on: bool) -> Vec<Change> {
    Pick::ScheduleEnabled(name.into(), on).changes()
}

#[test]
fn a_switch_on_of_an_automation_that_was_off_leaves_its_mark_at_the_time_of_the_write() {
    let dir = fresh("switch-mark-on");
    let (config_file, marks_file) = (dir.join("config.toml"), dir.join("schedule-armed.json"));
    std::fs::write(&config_file, OFF).unwrap();
    let _marks = crate::scheduler::marks_in_test(&marks_file);
    let before = crate::scheduler::unix_now();
    let wrote = save_marking(&config_file, &switch("nightly", true), &config_file).unwrap();
    let after = crate::scheduler::unix_now();
    assert!(matches!(wrote, Wrote::Changed { .. }));
    let marks = marks_in(&marks_file);
    assert_eq!(marks.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["nightly"]);
    assert!((before..=after).contains(&marks[0].1), "{marks:?} is not between {before} and {after}");
}

#[test]
fn nothing_but_a_switch_on_of_one_that_was_off_leaves_a_mark() {
    let dir = fresh("switch-mark-else");
    let (config_file, marks_file) = (dir.join("config.toml"), dir.join("schedule-armed.json"));
    std::fs::write(&config_file, OFF).unwrap();
    let _marks = crate::scheduler::marks_in_test(&marks_file);
    // One that was on all along, one that is switched off again, another setting and a name that nobody has: none of them is a switch on.
    save_marking(&config_file, &switch("weekly", true), &config_file).unwrap();
    save_marking(&config_file, &switch("nightly", false), &config_file).unwrap();
    save_marking(&config_file, &Pick::ShowTips(false).changes(), &config_file).unwrap();
    let _ = save_marking(&config_file, &switch("nobody", true), &config_file);
    assert!(marks_in(&marks_file).is_empty(), "{:?}", marks_in(&marks_file));
    // The one that was off is marked when it is switched on, and a switch off after that leaves the mark as it was.
    save_marking(&config_file, &switch("nightly", true), &config_file).unwrap();
    let marked = marks_in(&marks_file);
    assert_eq!(marked.len(), 1);
    save_marking(&config_file, &switch("nightly", false), &config_file).unwrap();
    assert_eq!(marks_in(&marks_file), marked);
}

#[test]
fn a_switch_on_written_to_a_file_that_is_not_the_one_the_server_reads_leaves_no_mark() {
    let dir = fresh("switch-mark-copy");
    let (config_file, copy, marks_file) = (dir.join("config.toml"), dir.join("copy.toml"), dir.join("schedule-armed.json"));
    std::fs::write(&copy, OFF).unwrap();
    let _marks = crate::scheduler::marks_in_test(&marks_file);
    let wrote = save_marking(&copy, &switch("nightly", true), &config_file).unwrap();
    assert!(matches!(wrote, Wrote::Changed { .. }));
    assert!(Config::parse(&std::fs::read_to_string(&copy).unwrap()).unwrap().schedules.list.iter().all(|one| one.enabled));
    assert!(marks_in(&marks_file).is_empty(), "{:?}", marks_in(&marks_file));
}
