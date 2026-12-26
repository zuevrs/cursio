pub(super) const DAY: u64 = 86400;

pub(super) fn due(now: u64, changed: u64, kept: Option<u64>, days: u32, redundant: bool) -> bool {
    if kept.is_some_and(|at| at >= changed) {
        return false;
    }
    redundant || (days != 0 && changed != 0 && now.saturating_sub(changed) >= u64::from(days) * DAY)
}

pub(super) fn wording(key: &str) -> String {
    key.trim_end_matches(['.', '!', '?']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similar_wording_never_merges_different_paths_or_versions() {
        assert_eq!(wording("build here."), wording("build here"));
        assert_ne!(wording("use ./data"), wording("use /data"));
        assert_ne!(wording("use 1.1"), wording("use 11"));
    }

    #[test]
    fn five_full_days_and_clock_skew() {
        assert!(!due(5 * DAY, 1, None, 5, false));
        assert!(due(5 * DAY + 1, 1, None, 5, false));
        assert!(!due(1, 2, None, 5, false));
        assert!(!due(u64::MAX, 0, None, 5, false));
    }

    #[test]
    fn never_disables_age_and_a_new_edit_reopens_a_kept_duplicate() {
        assert!(!due(u64::MAX, 1, None, 0, false));
        assert!(due(5, 2, None, 0, true));
        assert!(!due(5, 2, Some(2), 0, true));
        assert!(due(5, 3, Some(2), 0, true));
    }
}

/// Elapsed time, not midnight. Rebase a future timestamp once after clock correction.
pub(super) fn needs_scan(previous: Option<(u64, u64)>, now: u64, revision: u64, weekly: bool) -> bool {
    let interval = if weekly { 7 * DAY } else { DAY };
    previous.is_none_or(|(time, version)| version != revision || now < time || now - time >= interval)
}

#[test]
fn first_open_restart_edit_and_rollback() {
    assert!(needs_scan(None, 1, 0, false));
    let saved = Some((DAY, 3));
    assert!(!needs_scan(saved, DAY, 3, false));
    assert!(!needs_scan(saved, 2 * DAY - 1, 3, false));
    assert!(needs_scan(saved, 2 * DAY, 3, false));
    assert!(needs_scan(saved, DAY, 4, false));
    assert!(needs_scan(saved, 2, 3, false));
    assert!(!needs_scan(Some((2, 3)), 3, 3, false));
}
