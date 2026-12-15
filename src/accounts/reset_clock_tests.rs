//! Claude words the end of some limits as a clock and the zone it is read in (`resets 6:20pm (Asia/Calcutta)`, `resets tomorrow 9am
//! (Europe/Moscow)`, `resets Nov 14, 5am (Asia/Calcutta)`) and some with no time at all (`You've hit your limit`). `parse_reset_at` reads the
//! first as the instant they mean and the second as nothing, and a profile that is stored as exhausted with no time is let back in once a
//! ceiling has passed (`EXHAUSTED_CEILING`), so that the rotation can come back to it. The words are the ones that the test of
//! `is_rate_limit_error` holds, made by hand: no agent was run for them. A zone is a file of this computer's, or on Windows a place of the table that Cursio
//! carries (`zone::names`), and a test that names one says so and stands down where this computer has neither.

use super::*;
use crate::atomic_file::kit;

/// The `now` of the test that holds these words as limits: 2025-10-09 08:53:20 UTC, which is 14:23 in Calcutta and 11:53 in Moscow.
const NOW: i64 = 1_760_000_000;

/// A moment as UTC says it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600 + minute * 60
}

/// Whether this computer can say the time zones of these places (it has their files, or on Windows the table that Cursio carries): a test that names a place says so and stands down where it cannot.
fn has_zones(names: &[&str]) -> bool {
    let missing = names.iter().find(|name| crate::zone::Zone::named(name).is_err());
    if let Some(name) = missing {
        println!("SKIPPED: {name} is not in this computer's time zone files");
    }
    missing.is_none()
}

#[test]
fn a_clock_and_a_zone_in_a_limits_words_are_read_as_the_instant_they_mean() {
    if !has_zones(&["Asia/Calcutta", "Europe/Moscow"]) {
        return;
    }
    // A clock alone is the next time that the zone's clock shows it: 18:20 in Calcutta is later today, at 12:50 UTC.
    assert_eq!(parse_reset_at("You've hit your Opus limit \u{b7} resets 6:20pm (Asia/Calcutta)", NOW), Some(utc(2025, 10, 9, 12, 50)));
    // `tomorrow` is the zone's next day: the 10th in Moscow, 9am there is 06:00 UTC.
    assert_eq!(parse_reset_at("You've reached your Fable limit. Resets tomorrow 9am (Europe/Moscow)", NOW), Some(utc(2025, 10, 10, 6, 0)));
    // A date is that day, in the first year that has it still ahead: 5am on 14 November in Calcutta is 23:30 UTC the day before.
    assert_eq!(parse_reset_at("You're out of extra usage \u{b7} resets Nov 14, 5am (Asia/Calcutta)", NOW), Some(utc(2025, 11, 13, 23, 30)));
    // A clock that has passed today is the next day's, and `at` and the case of the letters change nothing.
    assert_eq!(parse_reset_at("You've hit your limit \u{b7} Resets at 6AM (Europe/Moscow)", NOW), Some(utc(2025, 10, 10, 3, 0)));
    // The reset that these words give is what `from_error_message` stores for the profile that said them. (Mended to the new fact: the sentence here was `You've hit your Opus limit`,
    // which is one model's limit and stores nothing for the account now; the clock is the same, and so is what it is read as.)
    assert_eq!(
        QuotaStatus::from_error_message("You've hit your limit \u{b7} resets 6:20pm (Asia/Calcutta)", NOW),
        Some(QuotaStatus::Exhausted { reset_at: Some(utc(2025, 10, 9, 12, 50)) })
    );
}

#[test]
fn a_clock_with_no_zone_or_a_zone_that_is_not_known_or_a_time_that_is_not_a_clock_gives_no_reset() {
    for words in [
        // No zone, a zone that is none, a zone that is not named.
        "You've hit your limit \u{b7} resets 6:20pm",
        "You've hit your limit \u{b7} resets 6:20pm ()",
        "You've hit your limit \u{b7} resets 6:20pm (Nowhere/Land)",
        "You've hit your limit \u{b7} resets 6:20pm (soon)",
        "You've hit your limit \u{b7} resets 6:20pm (../../etc/passwd)",
        // No am or pm, an hour that is not one, minutes that are not.
        "You've hit your limit \u{b7} resets 18:20 (UTC)",
        "You've hit your limit \u{b7} resets 13pm (UTC)",
        "You've hit your limit \u{b7} resets 3:75pm (UTC)",
        "You've hit your limit \u{b7} resets 5amazing (UTC)",
        // A date that is not one, a month that is not named, a word that only ends in `resets`.
        "You've hit your limit \u{b7} resets Nov 31, 5am (UTC)",
        "You've hit your limit \u{b7} resets Foo 14, 5am (UTC)",
        "You've hit your limit \u{b7} unresets 5am (UTC)",
        // No time at all.
        "You've hit your limit",
        "You've hit your spend limit",
    ] {
        assert_eq!(parse_reset_at(words, NOW), None, "{words:?}");
    }
}

#[test]
fn a_span_or_a_stamp_in_the_same_words_is_read_before_a_clock() {
    assert_eq!(parse_reset_at("5-hour limit reached \u{b7} resets in 2h \u{b7} resets 9pm (UTC)", NOW), Some(NOW + 7200));
    assert_eq!(parse_reset_at("rate limit \u{b7} reset_at=1760003600 \u{b7} resets 9pm (UTC)", NOW), Some(1_760_003_600));
    // A zone that needs no file is read on any computer; 12am is midnight, the next one, and 12pm is noon.
    assert_eq!(parse_reset_at("You've hit your limit \u{b7} resets 12pm (UTC)", NOW), Some(utc(2025, 10, 9, 12, 0)));
    assert_eq!(parse_reset_at("You've hit your limit \u{b7} resets 12am (UTC)", NOW), Some(utc(2025, 10, 10, 0, 0)));
    assert_eq!(parse_reset_at("You've hit your limit \u{b7} resets 6:20pm (UTC)", NOW), Some(utc(2025, 10, 9, 18, 20)));
}

#[test]
fn a_limit_worded_with_a_clock_is_stored_with_the_instant_it_means_and_heals_at_that_instant() {
    let base = kit::folder("accounts-clock");
    add_in(&base, Product::Claude, "work", NOW).unwrap();
    add_in(&base, Product::Claude, "team", NOW).unwrap();
    let said = "You've hit your Opus limit \u{b7} resets 6:20pm (UTC)";
    let next = rotate_on_limit_with_error_in(&base, Product::Claude, "work", Some(said), NOW).unwrap();
    assert_eq!(next.map(|profile| profile.profile).as_deref(), Some("team"));
    let reset = utc(2025, 10, 9, 18, 20);
    let work = |at: i64| list_in(&base, Some(Product::Claude), at).into_iter().find(|info| info.profile == "work").unwrap().status;
    assert_eq!(work(NOW), QuotaStatus::Exhausted { reset_at: Some(reset) });
    // Not before the clock says it, and not later than it does, however long the ceiling for words with no time is.
    assert_eq!(work(reset - 1), QuotaStatus::Exhausted { reset_at: Some(reset) });
    assert_eq!(work(reset), QuotaStatus::Ok);
    let _ = std::fs::remove_dir_all(&base);
}

/// Six hours, as the ceiling is said in these tests: written out, so that a test does not lean on the constant that it checks.
const SIX_HOURS: i64 = 6 * 3600;

#[test]
fn a_profile_that_hit_a_limit_with_no_time_in_the_words_is_let_back_in_after_six_hours_and_not_before() {
    let base = kit::folder("accounts-ceiling");
    add_in(&base, Product::Claude, "work", NOW).unwrap();
    add_in(&base, Product::Claude, "team", NOW).unwrap();
    // The words of this limit have no time: `work` is stored as exhausted with none, and the rotation goes to `team`.
    let next = rotate_on_limit_with_error_in(&base, Product::Claude, "work", Some("You've hit your limit"), NOW).unwrap();
    assert_eq!(next.map(|profile| profile.profile).as_deref(), Some("team"));
    let status_of = |name: &str, at: i64| list_in(&base, Some(Product::Claude), at).into_iter().find(|info| info.profile == name).unwrap().status;
    assert_eq!(status_of("work", NOW), QuotaStatus::Exhausted { reset_at: None });
    assert_eq!(status_of("work", NOW + SIX_HOURS - 1), QuotaStatus::Exhausted { reset_at: None }, "not before the ceiling");
    assert_eq!(status_of("work", NOW + SIX_HOURS), QuotaStatus::Ok, "nothing else would ever let it back in");
    // The rotation comes back to it: when `team` hits its limit an hour into the wait there is no profile to go to, and after the ceiling there is.
    let early = rotate_on_limit_with_error_in(&base, Product::Claude, "team", Some("You've hit your limit"), NOW + 3600).unwrap();
    assert_eq!(early.map(|profile| profile.profile), None, "work was still out of the rotation an hour in");
    let late = rotate_on_limit_with_error_in(&base, Product::Claude, "team", Some("You've hit your limit"), NOW + SIX_HOURS + 60).unwrap();
    assert_eq!(late.map(|profile| profile.profile).as_deref(), Some("work"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_status_with_a_time_is_healed_by_its_time_and_never_by_the_ceiling() {
    let base = kit::folder("accounts-ceiling-time");
    add_in(&base, Product::Claude, "work", NOW).unwrap();
    let three_days = 3 * 86_400;
    set_status_in(&base, Product::Claude, "work", QuotaStatus::Exhausted { reset_at: Some(NOW + three_days) }, NOW).unwrap();
    let status = |at: i64| list_in(&base, Some(Product::Claude), at).into_iter().next().unwrap().status;
    assert_eq!(status(NOW + SIX_HOURS + 1), QuotaStatus::Exhausted { reset_at: Some(NOW + three_days) }, "a week's limit says its own time");
    assert_eq!(status(NOW + three_days), QuotaStatus::Ok);
    // A store with no stamp at all (a hand-made one) has nothing to count the ceiling from: it is let back in, and not kept out for good.
    set_status_in(&base, Product::Claude, "work", QuotaStatus::Exhausted { reset_at: None }, NOW).unwrap();
    let mut store = load_store(&base);
    for entry in store.products.get_mut("claude").unwrap().profiles.values_mut() {
        entry.exhausted_at = None;
        entry.updated_at = None;
    }
    save_store(&base, &store).unwrap();
    assert_eq!(status(NOW), QuotaStatus::Ok);
    let _ = std::fs::remove_dir_all(&base);
}
