//! The table of places by name (`names`): what it holds is a rule that `Zone::posix` reads, and what it says of the places that people ask for most is what the database
//! of time zones gave them on 12 November 2026 (version 2026e), written here as the offsets in January and July of 2027 and the instants at which a clock changes in 2027.

use super::tests::utc;
use super::*;
use std::collections::HashSet;

const H: i64 = 3600;

/// A place, its seconds east of UTC in January and in July of 2027, and the changes of that year: the instant at which the clock changes and the offset from then.
type Place = (&'static str, i64, i64, Vec<(Unix, i64)>);

fn places() -> Vec<Place> {
    vec![
        ("Europe/Moscow", 3 * H, 3 * H, vec![]),
        ("America/New_York", -5 * H, -4 * H, vec![(utc(2027, 3, 14, 7, 0), -4 * H), (utc(2027, 11, 7, 6, 0), -5 * H)]),
        ("Europe/Berlin", H, 2 * H, vec![(utc(2027, 3, 28, 1, 0), 2 * H), (utc(2027, 10, 31, 1, 0), H)]),
        ("Europe/Dublin", 0, H, vec![(utc(2027, 3, 28, 1, 0), H), (utc(2027, 10, 31, 1, 0), 0)]),
        // The south has its summer over the new year.
        ("Australia/Sydney", 11 * H, 10 * H, vec![(utc(2027, 4, 3, 16, 0), 10 * H), (utc(2027, 10, 2, 16, 0), 11 * H)]),
        ("Pacific/Auckland", 13 * H, 12 * H, vec![(utc(2027, 4, 3, 14, 0), 12 * H), (utc(2027, 9, 25, 14, 0), 13 * H)]),
        ("America/Santiago", -3 * H, -4 * H, vec![(utc(2027, 4, 4, 3, 0), -4 * H), (utc(2027, 9, 5, 4, 0), -3 * H)]),
        // A clock that is a quarter or half of an hour off, and a summer time that is half an hour long.
        ("Pacific/Chatham", 13 * H + 2700, 12 * H + 2700, vec![(utc(2027, 4, 3, 14, 0), 12 * H + 2700), (utc(2027, 9, 25, 14, 0), 13 * H + 2700)]),
        ("Australia/Lord_Howe", 11 * H, 10 * H + 1800, vec![(utc(2027, 4, 3, 15, 0), 10 * H + 1800), (utc(2027, 10, 2, 15, 30), 11 * H)]),
        ("America/St_Johns", -3 * H - 1800, -2 * H - 1800, vec![(utc(2027, 3, 14, 5, 30), -2 * H - 1800), (utc(2027, 11, 7, 4, 30), -3 * H - 1800)]),
        ("Asia/Kolkata", 5 * H + 1800, 5 * H + 1800, vec![]),
        ("Asia/Calcutta", 5 * H + 1800, 5 * H + 1800, vec![]),
        ("Asia/Tehran", 3 * H + 1800, 3 * H + 1800, vec![]),
        // Days that are written with the day before: Egypt ends its summer on the last Thursday at 24:00, Israel begins it on the Thursday before the last Sunday at 26:00.
        ("Africa/Cairo", 2 * H, 3 * H, vec![(utc(2027, 4, 29, 22, 0), 3 * H), (utc(2027, 10, 28, 21, 0), 2 * H)]),
        ("Asia/Jerusalem", 2 * H, 3 * H, vec![(utc(2027, 3, 26, 0, 0), 3 * H), (utc(2027, 10, 30, 23, 0), 2 * H)]),
        ("Asia/Tokyo", 9 * H, 9 * H, vec![]),
        ("America/Sao_Paulo", -3 * H, -3 * H, vec![]),
        // Places that stopped changing their clocks in 2026 have the clock that they keep now.
        ("America/Vancouver", -7 * H, -7 * H, vec![]),
        ("Africa/Casablanca", 0, 0, vec![]),
    ]
}

#[test]
fn the_places_that_people_ask_for_have_the_clock_that_the_database_gives_them() {
    for (name, january, july, changes) in places() {
        let zone = Zone::from_table(name).unwrap_or_else(|| panic!("{name} is not in the table"));
        assert_eq!(zone.name(), name, "the zone is called as it was asked for");
        assert_eq!(zone.offset_at(utc(2027, 1, 15, 12, 0)), january, "{name} in January");
        assert_eq!(zone.offset_at(utc(2027, 7, 15, 12, 0)), july, "{name} in July");
        for (at, offset) in &changes {
            assert_eq!(zone.offset_at(*at), *offset, "{name} from the instant {at}");
            assert_ne!(zone.offset_at(*at - 1), *offset, "{name} a second before the instant {at}");
        }
        // And no change that the list does not have: the clock is read every hour of the year and counted where it is not the one of the hour before.
        let start = utc(2027, 1, 1, 0, 0);
        let mut last = zone.offset_at(start);
        let mut changed = 0;
        for hour in 1..(365 * 24) {
            let now = zone.offset_at(start + hour * H);
            changed += usize::from(now != last);
            last = now;
        }
        assert_eq!(changed, changes.len(), "{name} changes its clock {changed} times in 2027");
    }
}

#[test]
fn every_place_of_the_table_has_a_rule_that_is_read_and_a_name_that_zone_named_lets_through() {
    let all: Vec<(&str, &str)> = names::all().collect();
    assert!(all.len() > 550, "the table holds the places of the database, and has {}", all.len());
    let mut seen = HashSet::new();
    for (place, rule) in &all {
        assert!(Zone::posix(rule).is_ok(), "{place} has the rule {rule}, which is not one");
        assert!(seen.insert(place.to_ascii_lowercase()), "{place} is in the table twice");
        // `Zone::named` turns away what is no name of a zone before it looks in a folder or in the table.
        let plain = place.len() <= 64
            && !place.starts_with('/')
            && !place.split('/').any(|part| part.is_empty() || part == "." || part == "..")
            && place.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '/'));
        assert!(plain, "{place} is not a name that `Zone::named` takes");
    }
    // A rule is shared by the places that keep it, so the table is shorter than the list of the places.
    let rules: HashSet<&str> = all.iter().map(|(_, rule)| *rule).collect();
    assert!(rules.len() < all.len() / 4, "{} rules for {} places", rules.len(), all.len());
}

#[test]
fn a_place_is_found_in_any_case_and_only_by_its_whole_name() {
    assert!(names::rule_of("Europe/Moscow").is_some());
    assert_eq!(names::rule_of("europe/moscow"), names::rule_of("Europe/Moscow"));
    assert_eq!(names::rule_of("AMERICA/NEW_YORK"), names::rule_of("America/New_York"));
    for not_a_place in ["", "Europe", "Europe/", "Moscow", " Europe/Moscow", "Europe/Moscow ", "Europe/Mosco", "Mars/Olympus_Mons", "Europe/Moscow Europe/Berlin"] {
        assert_eq!(names::rule_of(not_a_place), None, "{not_a_place:?}");
    }
}

#[test]
fn the_etc_names_count_the_hours_the_other_way_round_as_the_database_does() {
    // `Etc/GMT+5` is five hours WEST of Greenwich, as the sign of a POSIX rule is, and not east as the sign of an offset is.
    let at = utc(2027, 1, 15, 12, 0);
    assert_eq!(Zone::from_table("Etc/GMT+5").unwrap().offset_at(at), -5 * H);
    assert_eq!(Zone::from_table("Etc/GMT-3").unwrap().offset_at(at), 3 * H);
    assert_eq!(Zone::from_table("Etc/GMT-14").unwrap().offset_at(at), 14 * H);
    assert_eq!(Zone::from_table("Etc/GMT+12").unwrap().offset_at(at), -12 * H);
    assert_eq!(Zone::from_table("Etc/GMT").unwrap().offset_at(at), 0);
}

/// Where a computer has zone files, they say what the table says, for a sample of places whose clocks have not been touched for years.
#[test]
fn the_zone_files_of_this_computer_say_what_the_table_says() {
    if cfg!(windows) {
        // There are no files, and `Zone::named` is this table.
        return;
    }
    let sample = [
        "America/New_York",
        "America/Chicago",
        "America/Denver",
        "America/Los_Angeles",
        "America/Anchorage",
        "Pacific/Honolulu",
        "Europe/London",
        "Europe/Paris",
        "Europe/Berlin",
        "Europe/Moscow",
        "Asia/Tokyo",
        "Asia/Shanghai",
        "Asia/Kolkata",
        "Asia/Dubai",
        "Australia/Sydney",
        "Australia/Perth",
        "Pacific/Auckland",
        "America/Sao_Paulo",
    ];
    for name in sample {
        let Ok(files) = Zone::named(name) else {
            println!("SKIPPED: {name} is not in this computer's time zone files");
            continue;
        };
        let table = Zone::from_table(name).unwrap_or_else(|| panic!("{name} is not in the table"));
        for hours in 0..(2 * 366 * 24) {
            let at = utc(2027, 1, 1, 0, 0) + hours * H;
            assert_eq!(files.offset_at(at), table.offset_at(at), "{name} at hour {hours} of 2027 and 2028");
        }
    }
}
