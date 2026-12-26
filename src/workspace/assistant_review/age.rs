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
