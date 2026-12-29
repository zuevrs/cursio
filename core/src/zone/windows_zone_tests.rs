//! The zone of a Windows computer. Windows keeps no time zone files and has no `/etc/localtime`, so the own zone of a computer on Windows was UTC
//! whatever its clock said, and a schedule of "daily 09:00" ran at 09:00 UTC with nothing to say so (b513). The own zone is now what Windows says that
//! the clock follows (`os_time::system_zone`), as a rule that `Zone::posix` reads, called by the name of the place that the table of the zones of
//! Windows gives. The rules and the table are tried on every machine in `os_time`; these tests ask this computer.

use super::tests::utc;
use super::*;

/// The instant now, in seconds, and as the `SystemTime` that the C runtime is asked about.
fn now() -> (i64, std::time::SystemTime) {
    let now = std::time::SystemTime::now();
    (now.duration_since(std::time::UNIX_EPOCH).map_or(0, |after| after.as_secs() as i64), now)
}

#[test]
fn the_own_zone_of_a_windows_computer_is_the_zone_of_its_clock_and_not_utc_unasked() {
    if std::env::var_os("TZ").is_some() {
        // A person who set `TZ` asked for that zone, and gets it (`Zone::local` reads it first).
        return;
    }
    let (at, when) = now();
    let here = Zone::local();
    assert_eq!(here.offset_at(at), crate::os_time::utc_offset(when), "the own zone of this computer is {}", here.name());
    assert_ne!(here.name(), "local", "the zone has the name of a place that a person knows it by");
}

/// Mended to the fact that the table of places is there (`names`): this pin said that every place but the zone of this computer was turned away, with the words that
/// named the zone that could be asked for. Every place of the table can be asked for now, so what is turned away, with the words that say what to write instead, is a name
/// that is in no table.
#[test]
fn the_zone_of_this_computer_is_asked_for_by_its_name_and_a_name_that_is_in_no_table_is_told_in_words() {
    if std::env::var_os("TZ").is_some() {
        return;
    }
    let (at, _) = now();
    let here = Zone::local();
    let named = Zone::named(here.name()).expect("the zone of this computer is asked for by the name that it has");
    assert_eq!(named.name(), here.name());
    assert_eq!(named.offset_at(at), here.offset_at(at));
    // A name that no place has has no file to be read from, and is not in the table: the words say why, and what to write instead.
    let said = Zone::named("Mars/Olympus_Mons").expect_err("no place of that name is in any table");
    assert!(said.contains("Windows keeps no time zone files") && said.contains("Mars/Olympus_Mons") && said.contains("+03:00"), "{said}");
    assert!(!said.contains("tzdata"), "a Windows has no package of that name to install: {said}");
}

/// Where there are no files, a place is asked for by name from the table of places that Cursio carries (`names`), whichever zone this computer is in: a schedule of an
/// Automation that says `America/New_York` is run by the clock of New York, and one that says `Europe/Moscow` by the clock of Moscow.
#[test]
fn a_place_is_asked_for_by_name_from_the_table_whichever_zone_this_computer_is_in() {
    for (name, january, july) in [("America/New_York", -5 * 3600, -4 * 3600), ("Europe/Moscow", 3 * 3600, 3 * 3600), ("Asia/Kolkata", 19_800, 19_800)] {
        let zone = Zone::named(name).unwrap_or_else(|said| panic!("{name} was turned away: {said}"));
        assert_eq!(zone.name(), name, "the zone is called as it was asked for");
        assert_eq!(zone.offset_at(utc(2027, 1, 15, 12, 0)), january, "{name} in January");
        assert_eq!(zone.offset_at(utc(2027, 7, 15, 12, 0)), july, "{name} in July");
    }
    // Where the clock changes, it changes on the day of the database and not on the day of this computer's own rule.
    let new_york = Zone::named("America/New_York").unwrap();
    assert_eq!(new_york.offset_at(utc(2027, 3, 14, 6, 59)), -5 * 3600);
    assert_eq!(new_york.offset_at(utc(2027, 3, 14, 7, 0)), -4 * 3600);
}
