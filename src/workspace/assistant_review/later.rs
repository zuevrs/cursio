use super::age::DAY;
use std::collections::BTreeMap;

// The outer key is a Project within one assistant's preferences. Only the
// reviewed revision sleeps. Clock rollback must never hide an offer indefinitely.
pub(super) type Delays = BTreeMap<String, BTreeMap<String, (u64, u64)>>;

pub(super) fn sleeping(delays: &Delays, project: &str, key: &str, made: u64, now: u64) -> bool {
    delays.get(project).and_then(|entries| entries.get(key))
        .is_some_and(|&(birth, start)| birth == made && active(start, now))
}

fn active(start: u64, now: u64) -> bool {
    now >= start && now - start < DAY
}

pub(super) fn expired(delays: &Delays, project: &str, now: u64) -> bool {
    delays.get(project).is_some_and(|entries| entries.values().any(|&(_, start)| !active(start, now)))
}

pub(super) fn collect(delays: &mut Delays, project: &str, now: u64) {
    if let Some(entries) = delays.get_mut(project) {
        entries.retain(|_, &mut (_, start)| active(start, now));
        if entries.is_empty() {
            delays.remove(project);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_expiry_and_clock_correction_are_local() {
        let mut saved = Delays::new();
        saved.entry("east".into()).or_default().insert("key".into(), (17, 91));
        saved.entry("west".into()).or_default().insert("key".into(), (17, 97));
        assert!(sleeping(&saved, "east", "key", 17, 90 + DAY));
        assert!(!sleeping(&saved, "east", "key", 18, 92));
        assert!(!sleeping(&saved, "east", "edited", 17, 92));
        assert!(expired(&saved, "east", 91 + DAY));
        collect(&mut saved, "east", 91 + DAY);
        assert!(!expired(&saved, "east", 91 + DAY));
        assert!(sleeping(&saved, "west", "key", 17, 91 + DAY));
        assert!(expired(&saved, "west", 83));
        assert!(!sleeping(&saved, "west", "key", 17, 83));
    }
}
