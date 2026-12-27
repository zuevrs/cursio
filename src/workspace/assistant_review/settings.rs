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

    pub(super) fn set_weekly(&mut self, project: &str, weekly: bool) {
        self.intervals.remove(project);
        if weekly {
            self.weekly.insert(project.to_owned());
        } else {
            self.weekly.remove(project);
        }
        self.scans.remove(project);
    }

    pub(super) fn pending(&self, project: &str, now: u64, revision: u64) -> bool {
        let last = self.scans.get(project).map(|&(time, rev, _)| (time, rev));
        self.setting(project).0 && (super::later::expired(&self.delays, project, now)
            || super::age::needs_scan(last, now, revision, self.interval(project)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::age::DAY;

    #[test]
    fn opt_in_catch_up_cancel_and_reenable_are_project_local() {
        let mut prefs = Preferences {
            intervals: Default::default(), retention: Default::default(), delays: Default::default(), weekly: Default::default(), projects: Default::default(), scans: Default::default(), days: 5, kept: Default::default()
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

    #[test]
    fn different_intervals_sleep_and_edited_versions() {
        let mut prefs = Preferences {
            intervals: Default::default(), retention: Default::default(), delays: Default::default(), weekly: Default::default(), projects: Default::default(), scans: Default::default(), days: 5, kept: Default::default()
        };
        prefs.configure("a", true, 0);
        prefs.configure("b", true, 14);
        prefs.set_weekly("b", true);
        for project in ["a", "b"] {
            prefs.scans.insert(project.into(), (DAY, 3, 0));
        }
        assert!(prefs.pending("a", 2 * DAY, 3));
        assert!(!prefs.pending("b", 8 * DAY - 1, 3));
        assert!(prefs.pending("b", 8 * DAY, 3));
        assert!(prefs.pending("b", DAY, 4));
        prefs.scans.insert("b".into(), (30 * DAY, 4, 1));
        assert!(!prefs.pending("b", 30 * DAY + 1, 4));
        prefs.configure("b", false, 14);
        assert!(!prefs.pending("b", 50 * DAY, 5));
        prefs.set_weekly("b", false);
        assert!(!prefs.pending("b", 50 * DAY, 5));
        assert_eq!(prefs.setting("a"), (true, 0));
    }
}
