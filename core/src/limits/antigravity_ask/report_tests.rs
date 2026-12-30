use super::*;
use crate::limits::{self, OWN_LOGIN};

const NOW: i64 = 1_790_000_000;
const IDLE: &str = "Flash\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z";

#[test]
fn named_windows_do_not_shrink_as_the_reset_approaches() {
    let report = "Gemini 2.5 Pro  5-hour limit: 84% remaining, resets in 2h\n\
        Gemini 3 / Neon Weekly Limit Remaining: 60% (resets in 1h)\n\
        Claude Ultra Monthly: 29% used, refreshes in 13 minutes";
    let told = read_report(report, NOW).unwrap();
    assert_eq!(told.five_hour, Some(Window { used: 16.0, resets_at: NOW + 7200 }));
    assert_eq!(told.week, Some(Window { used: 40.0, resets_at: NOW + 3600 }));
    assert_eq!(told.month, Some(Window { used: 29.0, resets_at: NOW + 780 }));
    let head = |at| limits::said(&told, at, 0).and_then(|s| s.pressing().map(|p| (p.period, p.part.percent)));
    assert_eq!(head(NOW), Some((Period::Week, 40)));
    assert_eq!(head(NOW + 3600), Some((Period::Five, 16)));
    assert_eq!(head(NOW + 7200), None);
    assert_eq!(quota_of("Flash 90% left, resets in 5 hours").unwrap().window, None);
}

#[test]
fn table_directions_and_absolute_times_survive_padding_colour_and_offsets() {
    let report = "| Model | Period | Used | Resets |\n\
        | Gemini 3 / Neon | Five Hour | 15% | 2026-09-21T18:13:20+03:00 |\n\
        | Gemini Flash | Weekly | 84% left | Resets in 3h |\n\
        | Claude | Monthly Limit Remaining | 72% | 2026-09-21T16:13:20.55Z |\n\
        | Ultra | Weekly | 100% | 1970-01-01 |";
    let told = read_report(report, NOW).unwrap();
    assert_eq!(told.five_hour, Some(Window { used: 15.0, resets_at: NOW + 3600 }));
    assert_eq!(told.week, Some(Window { used: 16.0, resets_at: NOW + 10800 }));
    assert_eq!(told.month, Some(Window { used: 28.0, resets_at: NOW + 7200 }));
    for row in [
        "Pro   Weekly Limit Remaining   85%   2026-09-21T15:13:20Z",
        "Pro Weekly 15% used resets at 2026-09-21T15:13:20Z",
        "│ Pro │ Weekly Limit Used │ 15% │ 2026-09-21T15:13:20Z │",
        "Pro\tWeekly Limit Used\t85% remaining\t\x1b[32m2026-09-21T15:13:20Z\x1b[0m",
    ] {
        assert_eq!(read_report(row, NOW).unwrap().week, told.five_hour, "{row}");
    }
}

#[test]
fn live_groups_compete_only_in_their_period_and_expired_groups_never_win() {
    let report = format!("{IDLE}\n\
        Claude\tWeekly Limit Used\t100%\t2026-09-21T14:13:20Z\n\
        Flash\tWeekly Limit Used\t40%\t2026-09-21T18:13:20Z\n\
        Gemini\tWeekly Limit Remaining\t60%\t2026-09-21T15:13:20Z\n\
        Pro\t5-hour Remaining\t100%\t2026-09-21T16:13:20Z\n\
        Ultra\tMonthly Used\t0%\t2026-09-21T16:13:20Z");
    let told = read_report(&report, NOW).unwrap();
    assert_eq!(told.week, Some(Window { used: 40.0, resets_at: NOW + 3600 }));
    assert_eq!(told.five_hour.unwrap().used, 0.0);
    assert_eq!(told.month.unwrap().used, 0.0);
    let full = format!("{report}\nFlash\t5-hour Remaining\t0%\t2026-09-21T17:13:20Z");
    assert_eq!(read_report(&full, NOW).unwrap().five_hour.unwrap().used, 100.0);
}

#[test]
fn idle_replaces_cached_usage_but_a_failed_read_does_not() {
    let previous = read_report("Pro Weekly 40% used resets in 2d", NOW).unwrap();
    settle(Ok(previous.clone()), NOW, OWN_LOGIN);
    settle(answer_of(IDLE, Some(false), NOW + 1), NOW + 1, OWN_LOGIN);
    assert_eq!(asked(NOW + 1), Some(previous.clone()));
    settle(answer_of(IDLE, Some(true), NOW + 2), NOW + 2, OWN_LOGIN);
    assert_eq!(asked(NOW + 2), None);
    assert_eq!(limits::at_hand::outcome_of("Antigravity"), Some(limits::at_hand::Outcome::NothingCounted));
    let old = limits::Shown { antigravity: Some(previous), ..Default::default() };
    let idle = beside(old.clone());
    let merged = limits::fresh::newest(idle, old, NOW + 3);
    assert!(merged.antigravity.and_then(|told| told.live(NOW + 3)).is_none());
    settle(answer_of("Pro 72% left resets in 1h", Some(true), NOW + 4), NOW + 4, OWN_LOGIN);
    assert_eq!(asked(NOW + 4).unwrap().five_hour.unwrap().used, 28.0);
}

#[test]
fn compact_tables_need_a_direction_and_cannot_reuse_an_old_heading() {
    let report = "Period | Remaining | Reset\n\
        Weekly | 85% | 2026-09-21T15:13:20Z\n\
        5 hr | 0% used | Resets in 1h\n\n\
        Monthly | 0% | 2026-09-21T17:13:20Z";
    let told = read_report(report, NOW).unwrap();
    assert_eq!(told.week.unwrap().used, 15.0);
    assert_eq!(told.five_hour.unwrap().used, 0.0);
    assert_eq!(told.month, None);
    assert!(read_report("Pro | Weekly | 0% | 2026-09-21T15:13:20Z", NOW).is_none());
    assert!(matches!(answer_of("Pro 40% used resets in 253402300799s", Some(true), NOW), Err(Failure::NoQuotas(_))));
}
