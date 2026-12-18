//! A new schedule says the zone and the Computer that it is given (a draft from a message names both); a change of an old one is never told either, and leaves the ones that the entry has.

use super::*;

/// A Computer that an entry may run on: the reader keeps an entry that names one only while the file defines it.
const BOX: &str = "[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n\n";

fn fields(name: &str) -> ScheduleFields {
    ScheduleFields { name: name.into(), when: "daily 09:00".into(), agent: Some("claude".into()), prompt: Some("Check the build".into()), ..Default::default() }
}

#[test]
fn a_new_entry_names_the_zone_and_the_computer_it_was_given_and_says_nothing_of_the_ones_it_was_not() {
    let given = ScheduleFields { tz: Some("Europe/Berlin".into()), machine: Some("box".into()), ..fields("morning") };
    let after = apply(BOX, &[Change::AddSchedule(given)]).expect("a new entry is written");
    let list = Config::parse(&after).expect("the file reads").schedules.list;
    assert_eq!((list[0].tz.as_deref(), list[0].machine.as_deref()), (Some("Europe/Berlin"), Some("box")), "{after}");
    let plain = apply("", &[Change::AddSchedule(fields("plain"))]).expect("a new entry is written");
    assert!(!plain.contains("tz") && !plain.contains("machine"), "an entry that was given neither says neither: {plain}");
    // Blank words are none, as for every other key.
    let blank = ScheduleFields { tz: Some("  ".into()), machine: Some(String::new()), ..fields("blank") };
    let after = apply("", &[Change::AddSchedule(blank)]).expect("a new entry is written");
    assert!(!after.contains("tz") && !after.contains("machine"), "{after}");
}

#[test]
fn a_change_never_writes_over_the_zone_or_the_computer_of_the_entry_it_changes() {
    let had = format!("{BOX}[[schedule]]\nname = \"nightly\"\nwhen = \"daily 02:00\"\nagent = \"claude\"\ntz = \"Asia/Tokyo\"\nmachine = \"box\"\n");
    let wants = ScheduleFields { when: "daily 03:00".into(), tz: Some("UTC".into()), machine: Some("other".into()), ..fields("nightly") };
    let after = apply(&had, &[Change::UpdateSchedule { name: "nightly".into(), fields: wants }]).expect("the entry is changed");
    let list = Config::parse(&after).expect("the file reads").schedules.list;
    assert_eq!(list[0].when, "daily 03:00", "the keys of the form are written");
    assert_eq!((list[0].tz.as_deref(), list[0].machine.as_deref()), (Some("Asia/Tokyo"), Some("box")), "{after}");
}
