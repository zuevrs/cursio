//! Only a reminder. No command, credential or account choice is read from disk.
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

pub(super) fn save(base: &Path, product: &str, folder: &Path, runs: bool) -> bool {
    let Some(file) = path(base, product, folder) else { return false };
    let value = if runs { b"run" } else { b"tab" };
    crate::atomic_file::write_quick(&file, value, crate::atomic_file::PRIVATE).is_ok()
}

pub(super) fn load(base: &Path, product: &str, folder: &Path) -> Option<bool> {
    let file = path(base, product, folder)?;
    match crate::os_fs::read_plain(&file, 3)?.as_str() {
        "run" => Some(true),
        "tab" => Some(false),
        _ => None,
    }
}

pub(super) fn dismiss(base: &Path, product: &str, folder: &Path) {
    if let Some(file) = path(base, product, folder) {
        let _ = std::fs::remove_file(file);
    }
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
        assert!(!save(base, "../alpha", &folder, false));
        assert!(!save(base, "alpha", &other, false));
        assert!(save(base, "alpha", &folder, false));
        assert!(save(base, "beta", &other, true));
        for _ in 0..2 {
            assert_eq!(load(base, "alpha", &folder), Some(false));
            assert_eq!(load(base, "beta", &folder), None);
            dismiss(base, "beta", &folder);
            assert_eq!(load(base, "beta", &other), Some(true));
        }
        assert!(save(base, "alpha", &folder, true));
        assert_eq!(load(base, "alpha", &folder), Some(true));
        let file = path(base, "alpha", &folder).unwrap();
        crate::atomic_file::write_quick(&file, b"run-more", crate::atomic_file::PRIVATE).unwrap();
        assert_eq!(load(base, "alpha", &folder), None);
        dismiss(base, "alpha", &folder);
        assert_eq!(load(base, "alpha", &folder), None);
        assert_eq!(load(base, "beta", &other), Some(true));
    }
}
