//! The reader of a clock and the zone that it is read in (`reset_clock`): the day that a clock stands on in its zone, the hours that a zone skips or
//! says twice, a date that goes into the next year, and the zones that the words name, which are asked for once and in few. These tests were the
//! window's own, for the copy of the reader that stood in `workspace/limit_resume.rs`; the window and the accounts (`parse_reset_at`) read the one
//! reader now, and the last test says that it is one.

use super::*;

/// A moment as UTC says it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600 + minute * 60
}

/// What a clock reader says of some words, with no span and no time stamp read before it (those are the window's and `parse_reset_at`'s).
fn said(words: &str, now: i64) -> Option<i64> {
    clock_reset(words, &words.to_ascii_lowercase(), now)
}

#[test]
fn a_clock_that_a_zone_skips_or_says_twice_is_the_instant_of_the_jump_or_the_first_time_that_is_ahead() {
    // Central Europe: the clock goes from 02:00 to 03:00 on 2027-03-28 and from 03:00 back to 02:00 on 2027-10-31, both at 01:00 UTC.
    let zone = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    let half_past_two = 2 * 3600 + 30 * 60;
    // The night that skips 02:00 to 03:00 has no 02:30: the reset is when the clock jumps over it.
    assert_eq!(reset_at(&zone, On::Tomorrow, half_past_two, utc(2027, 3, 27, 21, 0)), Some(utc(2027, 3, 28, 1, 0)));
    // The night that says 02:30 twice (at 00:30 and at 01:30 UTC): the first of them that is still ahead, and the next day's once it is over.
    assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 0, 10)), Some(utc(2027, 10, 31, 0, 30)));
    assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 0, 45)), Some(utc(2027, 10, 31, 1, 30)));
    assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 1, 45)), Some(utc(2027, 11, 1, 1, 30)));
    // An ordinary hour on the day of the change is read with the offset that the clock has then, not the one it has now.
    assert_eq!(reset_at(&zone, On::Date { month: 3, day: 28 }, 9 * 3600, utc(2027, 3, 20, 12, 0)), Some(utc(2027, 3, 28, 7, 0)));
    // A clock that has jumped over the hour already is the next day's.
    assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 3, 28, 1, 30)), Some(utc(2027, 3, 29, 0, 30)));
}

#[test]
fn the_day_of_a_clock_is_the_day_of_its_zone_and_not_of_utc() {
    // At 22:30 UTC it is already the 16th at 04:00 in a zone 5 hours 30 minutes ahead, so its tomorrow is the 17th.
    let ahead = Zone::fixed("ahead", 5 * 3600 + 1800);
    let late = utc(2027, 1, 15, 22, 30);
    assert_eq!(reset_at(&ahead, On::Tomorrow, 9 * 3600, late), Some(utc(2027, 1, 17, 3, 30)));
    assert_eq!(reset_at(&ahead, On::Next, 9 * 3600, late), Some(utc(2027, 1, 16, 3, 30)));
    // At 02:00 UTC it is still the 15th at 18:00 in a zone 8 hours behind: today's 9am has gone, and the next is the 16th's.
    let behind = Zone::fixed("behind", -8 * 3600);
    assert_eq!(reset_at(&behind, On::Next, 9 * 3600, utc(2027, 1, 16, 2, 0)), Some(utc(2027, 1, 16, 17, 0)));
    // `tomorrow` is the zone's next day also when the clock is still ahead today.
    assert_eq!(reset_at(&behind, On::Tomorrow, 20 * 3600, utc(2027, 1, 16, 2, 0)), Some(utc(2027, 1, 17, 4, 0)));
    // The first moment AFTER now: the very second of the clock is today's already gone.
    let here = Zone::utc();
    assert_eq!(reset_at(&here, On::Next, 9 * 3600, utc(2027, 1, 15, 9, 0)), Some(utc(2027, 1, 16, 9, 0)));
}

#[test]
fn a_date_goes_into_the_next_year_when_this_years_is_over_and_skips_a_year_that_has_no_such_day() {
    let zone = Zone::utc();
    let new_year = On::Date { month: 1, day: 1 };
    assert_eq!(reset_at(&zone, new_year, 0, utc(2026, 12, 31, 23, 30)), Some(utc(2027, 1, 1, 0, 0)));
    assert_eq!(reset_at(&zone, new_year, 0, utc(2027, 1, 1, 0, 0)), Some(utc(2028, 1, 1, 0, 0)));
    // The 29th of February is in the next year that has one, and a text that says it in a year that cannot is not read.
    let leap_day = On::Date { month: 2, day: 29 };
    assert_eq!(reset_at(&zone, leap_day, 5 * 3600, utc(2027, 12, 30, 12, 0)), Some(utc(2028, 2, 29, 5, 0)));
    assert_eq!(reset_at(&zone, leap_day, 5 * 3600, utc(2026, 11, 10, 12, 0)), None);
    assert_eq!(reset_at(&zone, On::Date { month: 4, day: 31 }, 0, utc(2026, 11, 10, 12, 0)), None);
}

#[test]
fn the_zones_that_words_name_are_asked_for_as_they_were_written_and_a_text_of_many_asks_for_few() {
    ZONES.with(|zones| zones.borrow_mut().clear());
    let now = utc(2026, 11, 10, 3, 30);
    let kept = || ZONES.with(|zones| zones.borrow().iter().map(|(name, _)| name.clone()).collect::<Vec<_>>());
    // The name is read from the words as they were written (`Asia/Calcutta`, not `asia/calcutta`), whether or not this computer has it.
    said("5-hour limit reached · resets 3pm (Asia/Calcutta)", now);
    assert_eq!(kept(), ["Asia/Calcutta"]);
    // The same words again, at every frame, ask nothing more of the disk: the zone, or that there is none, is kept.
    said("5-hour limit reached · resets 3pm (Asia/Calcutta)", now);
    said("5-hour limit reached · resets 4pm (Asia/Calcutta)", now);
    assert_eq!(kept(), ["Asia/Calcutta"]);
    // A text that names a thousand zones is made to ask after a few, whatever they are, and the list never grows past its bound.
    ZONES.with(|zones| zones.borrow_mut().clear());
    let many: String = (0..1000).map(|n| format!("resets 3pm (Nowhere/Land{n}) ")).collect();
    assert_eq!(said(&many, now), None);
    assert_eq!(kept().len(), MOST_LOOKUPS);
    for n in 0..100 {
        said(&format!("resets 3pm (Nowhere/Place{n})"), now);
    }
    assert_eq!(kept().len(), MOST_ZONES);
}

#[test]
fn a_text_of_nothing_but_the_marker_and_half_a_clock_says_nothing_and_asks_for_no_zone() {
    // The marker alone, a clock with no zone, a bracket that never closes, a day with no clock, a word that only ends in the marker: each is
    // left at the first bracket or word that is wrong, so none asks the disk for a zone.
    ZONES.with(|zones| zones.borrow_mut().clear());
    let now = utc(2026, 11, 10, 3, 30);
    for unit in ["resets ", "resets 3pm ", "resets 3pm (", "resets tomorrow ", "resets Nov 14, 5am (UTC", "unresets 3pm (UTC) "] {
        let text = unit.repeat(200_000 / unit.len());
        assert_eq!(said(&text, now), None, "{unit:?}");
    }
    assert!(ZONES.with(|zones| zones.borrow().is_empty()));
}

/// The source that a name stands in: every `.rs` file of the program but this one, as text.
fn sources(dir: &std::path::Path, into: &mut Vec<(std::path::PathBuf, String)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())).flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("reset_clock/reader_tests.rs")
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            into.push((path, text));
        }
    }
}

/// The reader of a clock is ONE: the window waits for a reset that is worded as a clock and a zone with the same functions that the accounts rotate by,
/// and a second copy (which was verbatim the first, and would have been mended in one of the two) is not there. The bound of how far off a reset may be
/// believed is the window's and stays in `limit_resume::reset_of`; the reader has none.
#[test]
fn the_clock_reader_is_defined_once_and_the_window_reads_that_one() {
    let root = crate::testkit::tree::root().join("src");
    let mut all = Vec::new();
    sources(&root, &mut all);
    let core = crate::testkit::tree::root().join("core/src");
    sources(&core, &mut all);
    assert!(all.len() > 1000, "the source was not read: {} files", all.len());
    let at = |needle: &str| -> Vec<String> {
        all.iter().filter(|(_, text)| text.contains(needle)).map(|(path, _)| path.strip_prefix(&root).or_else(|_| path.strip_prefix(&core)).unwrap_or(path).display().to_string()).collect()
    };
    // A path is shown as the system writes it (`accounts\reset_clock.rs` on Windows, which has a backslash where this has a slash), so the one that it is
    // compared with is written the same way.
    let reader_file = std::path::Path::new("accounts").join("reset_clock.rs").display().to_string();
    for needle in [
        "fn clock_reset(words: &str, lower: &str, now: i64)",
        "fn zone_named(name: &str) -> Option<Rc<Zone>>",
        "fn day_and_clock(text: &str)",
        "fn reset_at(zone: &Zone, on: On",
        "static ZONES: RefCell<",
    ] {
        assert_eq!(at(needle), [reader_file.as_str()], "`{needle}` stands in these files of the source");
    }
    // Account reset and snooze share the same wall clock resolution, including DST folds.
    assert_eq!(at("fn moment_of(zone: &Zone, day: i64"), ["zone.rs"]);
    let window = std::fs::read_to_string(root.join("workspace/limit_resume.rs")).expect("workspace/limit_resume.rs");
    assert!(window.contains("accounts::reset_clock::clock_reset("), "the window does not read the clock reader of the accounts");
    assert!(window.contains("(at > now && at <= now.saturating_add(farthest))"), "the window keeps its bound in `reset_of`");
    let reader = std::fs::read_to_string(core.join("accounts/reset_clock.rs")).expect("accounts/reset_clock.rs");
    assert!(!reader.contains("FARTHEST") && !reader.contains("86_400 *") && !reader.contains("* 86_400"), "the reader has no bound of its own: the window's is `FARTHEST`");
}

#[test]
fn a_cold_reader_resolves_the_same_deadline_across_the_local_new_year() {
    let now = utc(2030, 12, 31, 19, 0);
    let deadline = utc(2031, 1, 1, 18, 45);
    let words = "resets tomorrow at 12:30 AM (UTC+05:45)";
    let saved = said(words, now).unwrap();
    assert_eq!(saved, deadline);
    // A cold reader after local midnight must agree with the first reading.
    ZONES.with(|zones| zones.borrow_mut().clear());
    assert_eq!(said("resets Jan 2, 12:30am (UTC+05:45)", now + 300), Some(saved));
    assert_eq!(said("resets Jan 2, 12:30am (UTC+05:45)", saved - 1), Some(saved));
    assert_eq!(said("resets Jan 21pm (UTC)", now), None);
    assert_eq!(said("resets 12:30 PM (UTC-03:30)", now), Some(utc(2031, 1, 1, 16, 0)));
}
