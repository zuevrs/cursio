//! Links name an exact file. A missing target must never turn into a
//! basename search, even when the assistant has several Project grants.
use super::path::{Directory, Preview};
use std::path::{Component, Path};

pub(super) fn relative<'a>(root: &Path, target: &'a Path) -> Option<&'a str> {
    let name = target.strip_prefix(root).ok()?;
    if name.file_name().is_none() || !name.components().all(|part| matches!(part, Component::Normal(_))) {
        return None;
    }
    name.to_str()
}

// Match only the original absolute spelling against a single additional
// grant. Never widen the Thread to its parent or guess among nested grants.
pub(super) fn attached<'a, 'b>(target: &'a Path, current: usize, roots: impl Iterator<Item = &'b Path>) -> Option<(usize, &'a str)> {
    if !target.is_absolute() { return None }
    let mut matches = roots.enumerate().filter(|(_, root)| target.starts_with(root));
    let (index, root) = matches.next()?;
    if index == current || matches.next().is_some() { return None }
    Some((index, relative(root, target)?))
}

/// Directory::inspect checks links and file identity. A writer can also
/// truncate or overwrite the very same inode while it is being read.
pub(super) fn inspect(root: &Directory, name: &str) -> Option<Preview> {
    stable(root, name, || root.inspect(name))
}

fn stable(root: &Directory, name: &str, read: impl FnOnce() -> Option<Preview>) -> Option<Preview> {
    let before = root.inspect(name)?;
    let after = read()?;
    match (&before, &after) {
        (Preview::Text(a), Preview::Text(b)) if a == b => Some(after),
        (Preview::Large, Preview::Large) | (Preview::Binary, Preview::Binary) => Some(after),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn exact_handoff_survives_retry_without_switching_roots() {
        let temp = std::env::temp_dir().join(format!("handoff-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let project = base.join("north");
        let other = base.join("south");
        for folder in [&project, &other] {
            fs::create_dir_all(folder.join("part")).unwrap();
        }
        let root = Directory::project(&project).unwrap();
        let target = project.join("part/δ.md");
        let name = relative(root.path(), &target).unwrap();
        fs::write(other.join(name), "other").unwrap();
        assert!(relative(root.path(), &other.join(name)).is_none());
        assert!(relative(root.path(), &project.join("../south/part/δ.md")).is_none());
        assert!(relative(&project.join("part"), &project.join("δ.md")).is_none());
        assert!(inspect(&root, name).is_none());
        for words in ["draft", "revision"] {
            fs::write(&target, words).unwrap();
            assert!(matches!(inspect(&root, name), Some(Preview::Text(value)) if value == words));
            assert!(stable(&root, name, || {
                fs::write(&target, "concurrent replacement").unwrap();
                root.inspect(name)
            }).is_none());
            fs::remove_file(&target).unwrap();
            fs::remove_dir(project.join("part")).unwrap();
            assert!(inspect(&root, name).is_none());
            fs::create_dir(project.join("part")).unwrap();
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(other.join(name), &target).unwrap();
            assert!(inspect(&root, name).is_none());
        }
        fs::remove_dir_all(base).unwrap();
    }
}
