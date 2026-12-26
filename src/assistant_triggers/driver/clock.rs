use super::{Spec, event};
use crate::zone::Zone;

/// A stale cursor cannot authorize moments from before the latest switch-on.
/// A newer cursor still wins when the clock went backwards before a resume.
pub(super) fn boundary(since: i64, handled: Option<i64>) -> i64 {
    handled.unwrap_or(since).max(since)
}

pub(super) fn due(spec: &Spec, zone: &Zone, handled: i64, now: i64) -> Option<event::Moment> {
    if now <= handled {
        return None;
    }
    // Check elapsed time before the interval calculator adds a period to the cursor.
    if let Spec::Every(seconds) = spec && now.checked_sub(handled)? < *seconds {
        return None;
    }
    event::moment(spec, zone, handled, now)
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
}
