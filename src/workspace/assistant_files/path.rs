use std::path::{Component, Path, PathBuf};

/// A result names a regular file below its own tree. Reject even an intermediate
/// link that leads outside, before looking up the rest of the name.
pub(super) fn resolve(root: &Path, relative: &str) -> Option<PathBuf> {
    if !root.is_absolute() || relative.contains([':', '\\']) || relative.chars().any(char::is_control) {
        return None;
    }
    let mut found = root.to_owned();
    for part in Path::new(relative).components() {
        let Component::Normal(name) = part else { return None };
        found.push(name);
        if found.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
    }
    found.is_file().then_some(found)
}

/// The panel may choose a repository above cwd, but may never widen the grant.
pub(super) fn panel_scope(grant: &Path, panel: &Path, cwd: &Path) -> bool {
    grant.is_absolute() && panel.starts_with(grant) && cwd.starts_with(panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_repository_cannot_widen_a_folder_grant() {
        let cwd = Path::new(file!()).canonicalize().unwrap();
        let own = cwd.parent().unwrap();
        let outer = own.parent().unwrap();
        assert!(panel_scope(own, own, own));
        assert!(panel_scope(outer, own, own));
        assert!(!panel_scope(own, outer, own));
        assert!(!panel_scope(outer, own, &outer.join("other")));
        assert!(!panel_scope(Path::new(""), outer, own));
    }

    #[test]
    fn only_a_present_file_below_the_tree_opens() {
        let root = Path::new(file!()).canonicalize().unwrap();
        let folder = root.parent().unwrap();
        assert_eq!(resolve(folder, "path.rs"), Some(root.clone()));
        for name in ["", "..", "../assistant_files.rs", "gone.rs", "/etc/passwd", "C:\\file"] {
            assert!(resolve(folder, name).is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_replacement_link_cannot_borrow_the_old_name() {
        let root = std::env::temp_dir().join(format!("assistant-files-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let link = root.join("result");
        std::os::unix::fs::symlink(Path::new(file!()).canonicalize().unwrap(), &link).unwrap();
        assert!(resolve(&root, "result").is_none());
        std::fs::remove_file(link).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
