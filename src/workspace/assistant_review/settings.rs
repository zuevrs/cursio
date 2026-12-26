use super::Preferences;

impl Preferences {
    // Older files have no Project consent. Preserve their age and Keep receipts.
    pub(super) fn setting(&self, project: &str) -> (bool, u32) {
        self.projects.get(project).copied().unwrap_or((false, self.days))
    }

    pub(super) fn configure(&mut self, project: &str, enabled: bool, days: u32) {
        self.projects.insert(project.to_owned(), (enabled, days));
        self.scans.remove(project);
    }

    pub(super) fn pending(&self, project: &str, now: u64, revision: u64) -> bool {
        let last = self.scans.get(project).map(|&(time, rev, _)| (time, rev));
        self.setting(project).0 && super::age::needs_scan(last, now, revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::age::DAY;

    #[test]
    fn opt_in_catch_up_cancel_and_reenable_are_project_local() {
        let mut prefs = Preferences {
            projects: Default::default(), scans: Default::default(), days: 5, kept: Default::default()
        };
        prefs.kept.insert("a/1/1".into(), (1, 2));
        assert!(!prefs.pending("a", DAY, 1));
        prefs.configure("a", true, 14);
        assert!(prefs.pending("a", DAY, 1));
        prefs.scans.insert("a".into(), (DAY, 1, 3));
        assert!(!prefs.pending("a", DAY + 1, 1));
        assert!(prefs.pending("a", DAY * 8, 1));
        assert_eq!(prefs.setting("b"), (false, 5));
        assert!(!prefs.pending("b", DAY * 8, 1));
        prefs.configure("b", true, 0);
        prefs.configure("a", false, 14);
        assert!(!prefs.pending("a", DAY * 8, 2));
        assert!(prefs.pending("b", DAY * 8, 2));
        prefs.configure("a", true, 3);
        assert!(prefs.pending("a", DAY, 1));
        assert_eq!(prefs.setting("b"), (true, 0));
        assert_eq!(prefs.kept["a/1/1"], (1, 2));
    }
}
