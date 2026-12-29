use std::path::{Path, PathBuf};

/// A cached offer belongs to one source folder and one version of the recipient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub folder: PathBuf,
    pub revision: u64,
}

impl Destination {
    pub fn resolve<'a>(&self, selected: &str, mut fresh: impl Iterator<Item = (&'a str, &'a Self, bool)>) -> Option<&'a str> {
        fresh.find_map(|(id, destination, enabled)| {
            (id == selected && destination == self && enabled).then_some(id)
        })
    }
}

/// Start with the parent so right truncation keeps the distinguishing part.
pub(super) fn project_tag(root: &Path, leaf: &str) -> String {
    let mut parts = root.ancestors().skip(1).filter_map(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned()).collect::<Vec<_>>();
    parts.push(leaf.to_owned());
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_selection_never_falls_through_to_an_enabled_twin() {
        let own = Destination { folder: "one".into(), revision: 1 };
        let project = Destination { folder: "one".into(), revision: 2 };
        let rows = [("own", &own, true), ("project", &project, true)];
        for _ in 0..2 {
            assert_eq!(project.resolve("project", rows.into_iter()), Some("project"));
            assert_eq!(own.resolve("own", rows.into_iter().rev()), Some("own"));
        }
        assert_eq!(project.resolve("project", [("own", &own, true)].into_iter()), None);
        assert_eq!(project.resolve("project", [("project", &project, false)].into_iter()), None);
        let moved = Destination { folder: "two".into(), revision: 2 };
        let changed = Destination { folder: "one".into(), revision: 3 };
        for new in [&moved, &changed] {
            assert_eq!(project.resolve("project", [("project", new, true)].into_iter()), None);
            assert_eq!(new.resolve("project", [("project", new, true)].into_iter()), Some("project"));
        }
    }

    #[test]
    fn equal_folder_names_keep_their_parent() {
        assert_ne!(project_tag(Path::new("one/src"), "src"), project_tag(Path::new("two/src"), "src"));
    }
}
