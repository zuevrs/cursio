//! Capture the launch at the press, before the tab opens or Check waits for a slot.
use crate::agents::recovery::login::installation::Profile;
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Clone)]
pub(super) struct LoginCheck {
    pub(super) project: Option<PathBuf>,
    folder: Option<PathBuf>,
    pub(super) identity: Profile,
    cancelled: Arc<AtomicBool>,
}

impl LoginCheck {
    pub(super) fn new(project: Option<PathBuf>, folder: Option<PathBuf>) -> Self {
        Self {
            project,
            identity: Profile::at(folder.as_deref()),
            folder,
            cancelled: Arc::default(),
        }
    }

    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub(super) fn current(&self) -> bool {
        !self.cancelled.load(Ordering::Acquire)
    }

    pub(super) fn selected(&self, profile: Profile) -> bool {
        self.current() && self.identity == profile && self.identity != Profile::Unknown
    }

    pub(super) fn accepts(&self, folder: Option<&Path>) -> bool {
        self.current() && self.folder.as_deref() == folder && self.identity.matches(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delayed_check_cannot_follow_a_switch_or_a_recreated_folder() {
        let root = std::env::temp_dir().join(format!("cursio-check-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let folder = root.join("chosen");
        std::fs::create_dir(&folder).unwrap();
        let check = LoginCheck::new(None, Some(folder.clone()));
        assert!(check.accepts(Some(&folder)));
        assert!(check.selected(Profile::at(Some(&folder))));
        assert!(!check.selected(Profile::default()));
        assert!(!check.accepts(None));
        assert!(!check.accepts(Some(&root)));
        assert!(!LoginCheck::new(None, None).accepts(Some(&folder)));
        std::fs::rename(&folder, root.join("previous")).unwrap();
        assert!(!check.accepts(Some(&folder)));
        std::fs::create_dir(&folder).unwrap();
        assert!(!check.accepts(Some(&folder)));
        assert!(LoginCheck::new(None, Some(folder.clone())).accepts(Some(&folder)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_discarding_an_inflight_reply_does_not_cancel_the_retry_or_a_neighbour() {
        let other = LoginCheck::new(None, None);
        for _ in 0..2 {
            let attempt = LoginCheck::new(None, None);
            let worker = attempt.clone();
            assert!(worker.accepts(None));
            attempt.cancel();
            assert!(!worker.accepts(None));
            assert!(other.accepts(None));
        }
    }
}
