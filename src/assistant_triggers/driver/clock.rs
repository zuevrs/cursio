use super::{Spec, event};
use crate::zone::Zone;

/// A stale cursor cannot authorize moments from before the latest switch-on.
/// A newer cursor still wins when the clock went backwards before a resume.
pub(in crate::assistant_triggers) fn boundary(since: i64, handled: Option<i64>) -> i64 {
    handled.unwrap_or(since).max(since)
}

pub(super) fn due(spec: &Spec, zone: &Zone, handled: i64, now: i64) -> Option<event::Moment> {
    if now <= handled {
        return None;
    }
    event::moment(spec, zone, handled, now)
}

/// The ordinary grace window is unchanged. Only the latest outstanding
/// occurrence can extend it, and only within the same local calendar day.
pub(super) fn launch_at(moment: &event::Moment, active_since: Option<i64>, zone: &Zone, now: i64, check_in: bool) -> bool {
    if active_since.is_some_and(|since| moment.due <= since) {
        return false;
    }
    moment.on_time() || (check_in
        && zone.local_of(moment.due).div_euclid(crate::zone::DAY) == zone.local_of(now).div_euclid(crate::zone::DAY))
}

/// A clock correction can leave an orphan claim dated days in the future.
/// Keep its observed age separate from the running task's timeout budget.
#[derive(Default)]
pub(super) struct Observed {
    claim: Option<i64>,
    running: i64,
}

impl Observed {
    pub(super) fn sample(&mut self, claiming: bool, gap: i64) -> i64 {
        if claiming {
            let age = self.claim.map_or(0, |age| age.saturating_add(gap));
            self.claim = Some(age);
            age
        } else {
            self.claim = None;
            self.running = self.running.saturating_add(gap);
            self.running
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_local_check_in_is_recoverable_once() {
        let spec = Spec::Every(4 * 3600);
        let zone = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        for month in [1, 7, 11] {
            let noon = crate::zone::days_from_civil(2026, month, 17) * crate::zone::DAY + 12 * 3600;
            let midnight = noon - zone.local_of(noon).rem_euclid(crate::zone::DAY);
            let start = midnight - 3 * crate::zone::DAY;
            let now = midnight + 2 * 3600;
            let wake = due(&spec, &zone, start, now).unwrap();
            assert_eq!(wake.due, midnight);
            assert!(wake.passed > 0);
            assert!(launch_at(&wake, None, &zone, now, true));
            assert!(!launch_at(&wake, None, &zone, now, false));
            assert!(!launch_at(&wake, Some(midnight), &zone, now, true));
            assert!(launch_at(&wake, Some(midnight - 1), &zone, now, true));
            // Failed preflight leaves the same slot. A claim advances the
            // durable boundary even when the next window starts immediately.
            assert_eq!(due(&spec, &zone, start, now + 1).unwrap().due, wake.due);
            let handled = boundary(start, Some(wake.due));
            assert!(due(&spec, &zone, handled, now + 1).is_none());
            assert!(due(&spec, &zone, handled, midnight - 1).is_none());
            let next = due(&spec, &zone, handled, midnight + 4 * 3600).unwrap();
            assert!(launch_at(&next, None, &zone, next.due, false));
            let yesterday = due(&spec, &zone, start - 3600, midnight).unwrap();
            assert!(!launch_at(&yesterday, None, &zone, midnight, true));
        }
    }

    #[test]
    fn a_restart_never_borrows_a_tick_from_before_activation_or_rollback() {
        let spec = Spec::parse("every 17m").unwrap();
        let zone = Zone::utc();
        let interval = 17 * 60;
        let since = 1_798_002_713;
        for old in [None, Some(since - 53), Some(i64::MIN)] {
            let from = boundary(since, old);
            assert!(due(&spec, &zone, from, since + interval - 1).is_none());
            let wake = due(&spec, &zone, from, since + 731 * interval + 23).unwrap();
            assert_eq!(wake.due, since + 731 * interval);
            assert!(wake.on_time());
            let resumed = boundary(since, Some(wake.due));
            assert!(due(&spec, &zone, resumed, since).is_none());
            assert!(due(&spec, &zone, resumed, wake.due).is_none());
        }
        assert!(due(&spec, &zone, i64::MAX - 1, i64::MAX).is_none());
    }

    #[test]
    fn waking_after_a_gap_or_fold_consumes_only_one_local_occurrence() {
        let zone = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        // The skipped minute maps to the spring jump. The repeated minute
        // belongs to the first occurrence of the autumn hour.
        for (month, day, hour, rule) in [(3, 8, 7, "daily 02:27"), (11, 1, 5, "daily 01:00")] {
            let at = crate::zone::days_from_civil(2026, month, day) * crate::zone::DAY + hour * 3600;
            let event::Source::Time(spec) = event::Source::parse(rule).unwrap() else { panic!() };
            let wake = due(&spec, &zone, at - 3600, at + 19).unwrap();
            assert_eq!(wake.due, at);
            assert!(launch_at(&wake, None, &zone, wake.due, false));
            assert!(!launch_at(&wake, Some(at), &zone, wake.due, false));
            assert!(due(&spec, &zone, wake.due, at + 3600).is_none());
            let missed = due(&spec, &zone, at - 3600, at + event::ON_TIME + 1).unwrap();
            assert!(!launch_at(&missed, None, &zone, missed.due, false));
        }
    }

    #[test]
    fn reactivation_inside_the_grace_window_still_requires_a_choice() {
        let zone = Zone::utc();
        let spec = Spec::Every(1373);
        let cursor = 1_744_022_103;
        let wake = due(&spec, &zone, cursor, cursor + 1407).unwrap();
        for since in [None, Some(cursor), Some(wake.due - 1)] {
            assert!(launch_at(&wake, since, &zone, wake.due, false));
        }
        for since in [wake.due, wake.due + 29, i64::MAX] {
            assert!(!launch_at(&wake, Some(since), &zone, wake.due, false));
        }
        let late = due(&spec, &zone, cursor, wake.due + event::ON_TIME + 1).unwrap();
        assert!(!launch_at(&late, None, &zone, late.due, false));
    }
}
