use std::path::{Component, Path, PathBuf};

/// An expiry ends this attempt. Only a later, delivered follow-up can
/// supersede it. A claimed or refused send is no evidence of recovery.
pub(super) fn waiting(live: bool, expired: Option<u64>, sent: Option<u64>) -> bool {
    live || expired.is_some_and(|at| sent.is_none_or(|sent| sent <= at))
}

pub(super) fn same_folder(expected: &Path, observed: &Path) -> bool {
    expected.is_absolute() && observed.is_absolute() && expected.is_dir()
        && expected.canonicalize().ok().zip(observed.canonicalize().ok()).is_some_and(|(a, b)| a == b)
}

/// Both sides of a rename must belong to the folder handed to the helper.
/// A missing folder and a malformed scope never expand the grant to the root.
pub(super) fn contains(root: &Path, cwd: &Path, name: &str) -> bool {
    let Ok(scope) = cwd.strip_prefix(root) else { return false };
    let path = Path::new(name);
    root.is_absolute() && !name.is_empty() && path.starts_with(scope)
        && scope.components().chain(path.components()).all(|part| {
            matches!(part, Component::Normal(piece) if !piece.eq_ignore_ascii_case(".git"))
        })
}

/// Git can still report a tracked deletion below a directory replaced
/// by a link. Never enter that directory, even when it points back inside.
/// A genuinely deleted parent has no more components to walk.
pub(super) fn attributable(root: &Path, cwd: &Path, name: &str) -> bool {
    if !contains(root, cwd, name) {
        return false;
    }
    let mut parent = root.to_path_buf();
    let mut parts = Path::new(name).components().peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            break;
        }
        parent.push(part);
        match parent.symlink_metadata() {
            Ok(meta) if meta.is_dir() && !meta.is_symlink() => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return true,
            _ => return false,
        }
    }
    true
}

/// Recheck the target after resolving links. A file under a sibling project
/// in the same repository is outside a scoped handoff too.
pub(super) fn review(root: &Path, cwd: &Path, name: &str) -> Option<PathBuf> {
    if !attributable(root, cwd, name) {
        return None;
    }
    let real = root.canonicalize().ok()?;
    let scope = real.join(cwd.strip_prefix(root).ok()?);
    let target = root.join(name);
    if !target.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let file = target.canonicalize().ok()?;
    let resolved = file.strip_prefix(&real).ok()?.to_str()?;
    (cwd.canonicalize().ok()? == scope && file.starts_with(scope) && file.is_file() && contains(root, cwd, resolved)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_a_later_delivery_recovers_an_expired_request() {
        for sent in [None, Some(4), Some(5)] {
            assert!(waiting(false, Some(5), sent));
        }
        assert!(!waiting(false, Some(5), Some(6)));
        assert!(waiting(true, Some(5), Some(6)));
        assert!(!waiting(false, None, None));
    }

    #[cfg(unix)]
    #[test]
    fn deleted_files_and_redirected_parents_are_distinct() {
        use std::os::unix::fs::symlink;
        let mark = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("receipt-{}-{mark}", std::process::id()));
        let project = root.join("client");
        let nested = project.join("modules");
        let sibling = root.join("client-next");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(&sibling).unwrap();
        let name = "client/modules/data";
        fs::write(sibling.join("data"), b"foreign").unwrap();
        fs::remove_dir(&nested).unwrap();
        assert!(attributable(&root, &project, name));
        assert!(review(&root, &project, name).is_none());
        symlink(&sibling, &nested).unwrap();
        assert!(!attributable(&root, &project, name));
        assert!(review(&root, &project, name).is_none());
        fs::remove_file(&nested).unwrap();
        fs::create_dir(&nested).unwrap();
        fs::write(project.join("local"), b"unrelated").unwrap();
        symlink("../local", root.join(name)).unwrap();
        assert!(review(&root, &project, name).is_none());
        fs::remove_file(root.join(name)).unwrap();
        fs::write(root.join(name), b"recovered").unwrap();
        assert!(review(&root, &project, name).is_some());
        assert_eq!(fs::read(sibling.join("data")).unwrap(), b"foreign");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repeated_review_stays_in_the_original_project() {
        let mark = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("handoff-scope-{}-{mark}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let a = root.join("a");
        let b = root.join("ab");
        for folder in [&a, &b] {
            fs::create_dir(folder).unwrap();
            fs::write(folder.join("file"), b"original").unwrap();
        }
        assert!(!same_folder(&a, &b));
        assert!(!same_folder(&a, &root.join("missing")));
        assert!(!same_folder(&a, Path::new("")));
        assert!(same_folder(&a, &a));
        for bad in ["", "ab/file", "a/../ab/file", "/a/file", "a/.git/HEAD", "a/.GIT/config"] {
            assert!(!contains(&root, &a, bad));
        }
        assert!(!contains(&root, &root.join("../other"), "file"));
        assert!(review(&root, &a, "a/file").is_some());
        assert!(review(&root, &b, "a/file").is_none());
        assert!(review(&root, &root, "ab/file").is_some());
        fs::remove_file(a.join("file")).unwrap();
        assert!(review(&root, &a, "a/file").is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(b.join("file"), a.join("file")).unwrap();
            assert!(review(&root, &a, "a/file").is_none());
            fs::remove_file(a.join("file")).unwrap();
            let metadata = a.join(".git");
            fs::create_dir(&metadata).unwrap();
            fs::write(metadata.join("HEAD"), b"fixture").unwrap();
            std::os::unix::fs::symlink(metadata.join("HEAD"), a.join("file")).unwrap();
            assert!(review(&root, &a, "a/file").is_none());
            fs::remove_file(a.join("file")).unwrap();
        }
        fs::write(a.join("file"), b"recovered").unwrap();
        assert!(review(&root, &a, "a/file").is_some());
        assert_eq!(fs::read(b.join("file")).unwrap(), b"original");
        fs::remove_dir_all(root).unwrap();
    }
}
