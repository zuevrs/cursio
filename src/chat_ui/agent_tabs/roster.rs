//! Stable identities for actions that span two snapshots of the roster.

pub(crate) type Target = (String, String, String);

/// Match the visible row and the actual cancellation target. Progress and reordering
/// may change while a confirmation is up, but a different target requires a new press.
pub(crate) fn stop_targets<'a>(rows: impl Iterator<Item = (&'a str, &'a str, &'a str)>) -> Vec<Target> {
    let mut keys: Vec<_> = rows.map(|(key, sub, agent)| (key.to_owned(), sub.to_owned(), agent.to_owned())).collect();
    keys.sort_unstable();
    keys
}

/// Only a live, reported percentage belongs on a working row.
pub(crate) fn progress(working: bool, reported: Option<u8>) -> Option<u8> {
    reported.filter(|value| working && *value <= 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_and_missing_telemetry_do_not_invent_progress() {
        assert_eq!(progress(true, Some(0)), Some(0));
        assert_eq!(progress(true, Some(73)), Some(73));
        assert_eq!(progress(true, Some(100)), Some(100));
        assert_eq!(progress(true, None), None);
        assert_eq!(progress(true, Some(101)), None);
        assert_eq!(progress(false, Some(73)), None);
    }

    #[test]
    fn updates_cannot_extend_a_confirmation_to_different_workers() {
        let a = ("card", "a", "engine");
        let b = ("second", "b", "engine");
        let before = stop_targets([a, b].into_iter());
        assert_eq!(before, stop_targets([b, a].into_iter()));
        assert_ne!(before, stop_targets([a].into_iter()));
        assert_ne!(before, stop_targets([a, b, ("third", "c", "engine")].into_iter()));
        assert_ne!(before, stop_targets([("card", "replacement", "engine"), b].into_iter()));
    }
}
