//! Only a reminder. No command, credential or account choice is read from disk.
use crate::agents::recovery::login::installation::Profile;
use std::time::{SystemTime, UNIX_EPOCH};
use std::path::{Path, PathBuf};

fn path(base: &Path, product: &str, folder: &Path) -> Option<PathBuf> {
    let name = folder.file_name()?.to_str()?;
    if folder != base.join(product).join(name) || !folder.symlink_metadata().is_ok_and(|entry| entry.is_dir()) {
        return None;
    }
    if ![product, name].into_iter().all(|word| !word.is_empty() && word != "." && word != ".."
        && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))) {
        return None;
    }
    let pending = base.join("pending-login");
    let group = pending.join(product);
    let file = group.join(name);
    if [pending, group, file.clone()].iter().any(|entry| entry.symlink_metadata().is_ok_and(|meta| meta.is_symlink())) {
        return None;
    }
    Some(file)
}

/// A reminder can outlive the terminal. The age only changes the guidance,
/// never the provider's timeout or the authority of a running Thread.
const FRESH: u128 = 15 * 60 * 1_000_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Attempt {
    pub runs: bool,
    started: u128,
    target: Profile,
    selected: Profile,
}

fn now() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()
}

impl Attempt {
    fn fresh(self, at: u128, folder: &Path, selected: Profile) -> bool {
        at.checked_sub(self.started).is_some_and(|age| age < FRESH)
            && self.selected == selected && selected != Profile::Unknown && self.target.matches(Some(folder))
    }

    pub(super) fn current(self, folder: &Path, selected: Profile) -> bool {
        self.fresh(now(), folder, selected)
    }

    fn encode(self) -> Option<String> {
        let Profile::Managed(device, number) = self.target else { return None };
        let active = match self.selected {
            Profile::Default => String::new(),
            Profile::Managed(volume, id) => format!(":{volume}:{id}"),
            Profile::Unknown => return None,
        };
        let mode = if self.runs { "run" } else { "tab" };
        Some(format!("{mode}:{}:{device}:{number}{active}", self.started))
    }

    fn decode(value: &str) -> Option<Self> {
        let mut fields = value.split(':');
        let runs = match fields.next()? {
            "run" => true,
            "tab" => false,
            _ => return None,
        };
        // Old reminders carry no proof of identity. They can still be dismissed or retried.
        if value.len() == 3 {
            return Some(Self { runs, started: 0, target: Profile::Unknown, selected: Profile::Unknown });
        }
        let started = fields.next()?.parse().ok()?;
        let target = Profile::Managed(fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
        let selected = match fields.next() {
            None => Profile::Default,
            Some(volume) => Profile::Managed(volume.parse().ok()?, fields.next()?.parse().ok()?),
        };
        let attempt = Self { runs, started, target, selected };
        (attempt.encode()? == value).then_some(attempt)
    }
}

pub(super) fn load(base: &Path, product: &str, folder: &Path) -> Option<Attempt> {
    let file = path(base, product, folder)?;
    Attempt::decode(&crate::os_fs::read_plain(&file, 128)?)
}

/// A second Settings window may have started another login since this row
/// was drawn. Serialize comparison and replacement, without waiting on the UI.
fn change<T>(base: &Path, product: &str, folder: &Path, expected: Option<Attempt>, edit: impl FnOnce(&Path) -> Option<T>) -> Option<T> {
    let file = path(base, product, folder)?;
    let guard = base.join("pending-login").join(".lock");
    crate::atomic_file::write_new(&guard, b"", crate::atomic_file::PRIVATE).ok()?;
    if !guard.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let lock = std::fs::OpenOptions::new().read(true).write(true).open(guard).ok()?;
    lock.try_lock().ok()?;
    if path(base, product, folder).as_ref() != Some(&file) || load(base, product, folder) != expected {
        return None;
    }
    edit(&file)
}

pub(super) fn start(base: &Path, product: &str, folder: &Path, runs: bool, selected: Profile, expected: Option<Attempt>) -> Option<Attempt> {
    change(base, product, folder, expected, |file| {
        let started = now();
        let started = if expected.is_some_and(|old| old.started == started) { started + 1 } else { started };
        let attempt = Attempt { runs, started, target: Profile::at(Some(folder)), selected };
        crate::atomic_file::write_quick(file, attempt.encode()?.as_bytes(), crate::atomic_file::PRIVATE).ok()?;
        Some(attempt)
    })
}

pub(super) fn dismiss(base: &Path, product: &str, folder: &Path, expected: Attempt) -> bool {
    change(base, product, folder, Some(expected), |file| std::fs::remove_file(file).ok()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_never_starts_login_and_keeps_profiles_apart() {
        let root = crate::testkit::scrollsave::use_test_draft_dir("login-return");
        let base = root.path();
        let folder = base.join("alpha").join("work");
        let other = base.join("beta").join("work");
        for dir in [&folder, &other] {
            std::fs::create_dir_all(dir).unwrap();
        }
        assert!(start(base, "../alpha", &folder, false, Profile::Default, None).is_none());
        assert!(start(base, "alpha", &other, false, Profile::Default, None).is_none());
        let first = start(base, "alpha", &folder, false, Profile::Default, None).unwrap();
        let second = start(base, "beta", &other, true, Profile::Default, None).unwrap();
        for _ in 0..2 {
            assert_eq!(load(base, "alpha", &folder), Some(first));
            assert_eq!(load(base, "beta", &folder), None);
            assert!(!dismiss(base, "beta", &folder, first));
            assert_eq!(load(base, "beta", &other), Some(second));
        }
        let retry = start(base, "alpha", &folder, true, Profile::Default, Some(first)).unwrap();
        assert_eq!(load(base, "alpha", &folder), Some(retry));
        let file = path(base, "alpha", &folder).unwrap();
        crate::atomic_file::write_quick(&file, b"run-more", crate::atomic_file::PRIVATE).unwrap();
        assert_eq!(load(base, "alpha", &folder), None);
        assert!(!dismiss(base, "alpha", &folder, retry));
        assert_eq!(load(base, "alpha", &folder), None);
        assert_eq!(load(base, "beta", &other), Some(second));
    }

    #[test]
    fn late_actions_cannot_consume_a_competing_login() {
        let root = crate::testkit::scrollsave::use_test_draft_dir("login-competing");
        let base = root.path();
        let folder = base.join("delta").join("night");
        std::fs::create_dir_all(&folder).unwrap();
        let begin = |expected| start(base, "delta", &folder, true, Profile::Default, expected);
        let first = begin(None).unwrap();
        assert!(first.fresh(first.started, &folder, Profile::Default));
        assert!(!first.fresh(first.started + FRESH, &folder, Profile::Default));
        assert!(!first.fresh(first.started - 1, &folder, Profile::Default));
        assert!(!first.fresh(first.started, &folder, Profile::at(Some(&folder))));
        let next = begin(Some(first)).unwrap();
        assert!(begin(None).is_none());
        assert!(begin(Some(first)).is_none());
        assert!(!dismiss(base, "delta", &folder, first));
        assert_eq!(load(base, "delta", &folder), Some(next));
        std::fs::rename(&folder, base.join("moved")).unwrap();
        std::fs::create_dir(&folder).unwrap();
        assert!(!next.current(&folder, Profile::Default));
        assert!(dismiss(base, "delta", &folder, next));
        assert!(begin(None).unwrap().current(&folder, Profile::Default));
        for malformed in ["tab", "run", "tab:1:2", "run:7:8:9:0", "tab:1:2:3:4:5:6", "run:0:0:0"] {
            assert!(!Attempt::decode(malformed).is_some_and(|attempt| attempt.current(&folder, Profile::Default)));
        }
    }

    #[test]
    fn legacy_reminder_can_be_retried_and_locked_edits_fail_closed() {
        let root = crate::testkit::scrollsave::use_test_draft_dir("login-legacy");
        let base = root.path();
        let folder = base.join("gamma").join("archive");
        std::fs::create_dir_all(&folder).unwrap();
        let file = path(base, "gamma", &folder).unwrap();
        crate::atomic_file::write_quick(&file, b"tab", crate::atomic_file::PRIVATE).unwrap();
        let legacy = load(base, "gamma", &folder).unwrap();
        assert!(!legacy.current(&folder, Profile::Default));
        let retry = |previous| start(base, "gamma", &folder, false, Profile::Default, Some(previous));
        let pending = retry(legacy).unwrap();
        let guard = std::fs::OpenOptions::new().read(true).write(true).open(base.join("pending-login").join(".lock")).unwrap();
        guard.try_lock().unwrap();
        assert!(retry(pending).is_none());
        assert!(!dismiss(base, "gamma", &folder, pending));
        drop(guard);
        assert!(retry(pending).unwrap().current(&folder, Profile::Default));
    }
}
