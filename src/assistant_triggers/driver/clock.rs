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

/// Only a tick strictly after reactivation may use the scheduler's normal grace period.
pub(super) fn may_launch(moment: &event::Moment, active_since: Option<i64>) -> bool {
    moment.on_time() && active_since.is_none_or(|since| moment.due > since)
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
            assert!(may_launch(&wake, None));
            assert!(!may_launch(&wake, Some(at)));
            assert!(due(&spec, &zone, wake.due, at + 3600).is_none());
            let missed = due(&spec, &zone, at - 3600, at + event::ON_TIME + 1).unwrap();
            assert!(!may_launch(&missed, None));
        }
    }

    #[test]
    fn reactivation_inside_the_grace_window_still_requires_a_choice() {
        let zone = Zone::utc();
        let spec = Spec::Every(1373);
        let cursor = 1_744_022_103;
        let wake = due(&spec, &zone, cursor, cursor + 1407).unwrap();
        for since in [None, Some(cursor), Some(wake.due - 1)] {
            assert!(may_launch(&wake, since));
        }
        for since in [wake.due, wake.due + 29, i64::MAX] {
            assert!(!may_launch(&wake, Some(since)));
        }
        let late = due(&spec, &zone, cursor, wake.due + event::ON_TIME + 1).unwrap();
        assert!(!may_launch(&late, None));
    }
}
