//! The zone of a Windows computer. Windows keeps no time zone files and has no `/etc/localtime`, so the own zone of a computer on Windows was UTC
//! whatever its clock said, and a schedule of "daily 09:00" ran at 09:00 UTC with nothing to say so (b513). The own zone is now what Windows says that
//! the clock follows (`os_time::system_zone`), as a rule that `Zone::posix` reads, called by the name of the place that the table of the zones of
//! Windows gives. The rules and the table are tried on every machine in `os_time`; these tests ask this computer.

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

#[test]
fn a_place_is_asked_for_by_name_where_there_are_no_files_only_if_it_is_the_zone_of_this_computer_and_else_is_told_in_words() {
    if std::env::var_os("TZ").is_some() {
        return;
    }
    let (at, _) = now();
    let here = Zone::local();
    let named = Zone::named(here.name()).expect("the zone of this computer is asked for by the name that it has");
    assert_eq!(named.name(), here.name());
    assert_eq!(named.offset_at(at), here.offset_at(at));
    // Another place has no file to be read from: the words say why, which zone can be asked for and what to write instead.
    let other = ["Pacific/Fiji", "Atlantic/Azores"].into_iter().find(|name| !name.eq_ignore_ascii_case(here.name())).expect("one of two names");
    let said = Zone::named(other).expect_err("no file of that place is here to be read");
    assert!(said.contains("Windows keeps no time zone files") && said.contains(here.name()) && said.contains("+03:00"), "{said}");
    assert!(!said.contains("tzdata"), "a Windows has no package of that name to install: {said}");
}
