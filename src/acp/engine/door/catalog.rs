use std::time::Duration;

type Retry = Option<(Duration, u8)>;

/// Coalesce notices for this door. Each attempt must check ownership again.
/// A successful dispatch only acknowledges the read request.
pub(super) fn refresh(retry: Retry, now: Duration, changed: bool, dispatch: impl FnOnce() -> bool) -> Retry {
    let attempts = match retry {
        _ if changed => 0,
        Some((due, attempts)) if now >= due => attempts,
        _ => return retry,
    };
    if dispatch() || attempts >= 4 {
        return None;
    }
    Some((now + Duration::from_secs(1 << attempts), attempts + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_owner_then_busy_relay_then_current_owner() {
        let mut pending = None;
        let mut sent = Vec::new();
        for (second, owner, accepted) in [(0, None, false), (1, Some(8), false), (2, Some(8), true), (3, Some(9), true)] {
            pending = refresh(pending, Duration::from_secs(second), second == 0, || {
                if let Some(generation) = owner {
                    sent.push(generation);
                    return accepted;
                }
                false
            });
        }
        assert_eq!(sent, [8, 9]);
        assert!(pending.is_none());
        assert_eq!(refresh(pending, Duration::from_secs(9), false, || panic!()), None);
    }

    #[test]
    fn old_relay_expires_and_another_door_has_its_own_schedule() {
        let mut old = refresh(None, Duration::ZERO, true, || false);
        let live = refresh(None, Duration::ZERO, true, || true);
        assert!(live.is_none());
        while let Some((due, attempt)) = old {
            assert!(attempt <= 4);
            old = refresh(old, due, false, || false);
        }
        let waiting = refresh(None, Duration::ZERO, true, || false);
        assert!(refresh(waiting, Duration::ZERO, true, || true).is_none());
    }
}
