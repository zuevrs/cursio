use std::path::{Path, PathBuf};
use crate::agents::recovery::login::installation::Profile;

/// The queue can outlive a profile with the same name. Pin the directory
/// before waiting for a turn or launching the replacement process.
#[derive(Clone)]
pub(super) struct Destination {
    pub(super) path: PathBuf,
    pub(super) profile: Profile,
}

impl Destination {
    pub(super) fn capture(path: &Path) -> Self {
        Self { path: path.to_owned(), profile: Profile::at(Some(path)) }
    }

    pub(super) fn accepts(&self, started: Option<&Path>) -> bool {
        started == Some(self.path.as_path()) && self.profile.matches(started)
    }
}

/// A bridge read can block while another pane changes the project selection.
/// Check the original launch identity on both sides of that boundary.
pub(super) fn read_current<T>(
    profile: Profile, folder: Option<&Path>, selected: impl Fn() -> bool, read: impl FnOnce() -> Option<T>,
) -> Option<T> {
    let current = || selected() && profile.matches(folder);
    if !current() {
        return None;
    }
    let reply = read()?;
    current().then_some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, fs};

    #[test]
    fn missing_target_requires_a_new_handover_even_when_the_path_recovers() {
        let scratch = crate::testkit::scratch::Scratch::new("destination-retry");
        let base = scratch.create();
        let path = base.join("managed");
        let missing = Destination::capture(&path);
        fs::create_dir(&path).unwrap();
        assert!(!missing.accepts(Some(&path)));
        let retry = Destination::capture(&path);
        assert!(retry.accepts(Some(&path)));
        assert!(!retry.accepts(None));
        assert!(!retry.accepts(Some(&base.join("other"))));
        fs::rename(&path, base.join("prior")).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(!retry.accepts(Some(&path)));
        assert!(Destination::capture(&path).accepts(Some(&path)));
    }

    #[test]
    fn concurrent_reads_recheck_their_own_launch_even_if_the_selection_returns() {
        let scratch = crate::testkit::scratch::Scratch::new("pane-reply");
        let base = scratch.create();
        let folder = base.join("project");
        fs::create_dir(&folder).unwrap();
        let first = Destination::capture(&folder);
        let selected = Cell::new(true);
        let current = || selected.get();
        let late = read_current(first.profile, Some(&folder), current, || {
            selected.set(false);
            assert!(read_current(first.profile, Some(&folder), current, || Some(())).is_none());
            fs::rename(&folder, base.join("previous")).unwrap();
            fs::create_dir(&folder).unwrap();
            selected.set(true);
            let second = Destination::capture(&folder);
            assert!(second.accepts(Some(&folder)));
            assert_eq!(read_current(second.profile, Some(&folder), current, || Some(17)), Some(17));
            Some(43)
        });
        assert!(late.is_none());
        assert!(!first.accepts(Some(&folder)));
        assert!(read_current::<()>(first.profile, Some(&folder), current, || panic!("stale read")).is_none());
    }

    #[test]
    fn a_failed_read_can_retry_only_on_the_original_selection() {
        let selected = Cell::new(true);
        let current = || selected.get();
        assert_eq!(read_current(Profile::Default, None, current, || None::<u8>), None);
        assert_eq!(read_current(Profile::Default, None, current, || {
            selected.set(false);
            Some(9)
        }), None);
        selected.set(true);
        assert_eq!(read_current(Profile::Default, None, current, || Some(8)), Some(8));
    }
}
