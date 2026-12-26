use super::super::id::ProjectId;
use super::super::record::{Allowed, Assistant};
use super::super::store::{is_home, owner_of_home};
use std::path::Path;

impl Assistant {
    // Resolve only within this record. A stale selection must never enter the
    // default branch, even if there is just one surviving grant.
    pub(crate) fn bound_folder(&self, project: &ProjectId) -> Option<&Allowed> {
        let mut matches = self.allowed.iter().filter(|place| &place.project == project);
        let place = matches.next()?;
        if matches.next().is_some() || ProjectId::of(&self.host, Path::new(&place.root)) != *project {
            return None;
        }
        if is_home(&place.root) && owner_of_home(&place.root).as_ref() != Some(&self.id) {
            return None;
        }
        Some(place)
    }

    /// Check the exact grant again, including its on-disk identity. A parent
    /// grant or a redirected symlink must not replace the chosen Project.
    pub(crate) fn opening_clearance(&self, folder: &Path) -> Option<super::super::boundary::Cleared> {
        let clear = self.check_use("", folder).ok()?;
        let place = self.bound_folder(&clear.project)?;
        (Path::new(&place.root) == folder && clear.root == folder && clear.folder == folder).then_some(clear)
    }

    /// The caller checks the selected directory on disk before focusing a pending
    /// pane or starting a Thread. Never skip a missing selection for another root.
    pub(crate) fn opening_folder(&self, selected: Option<&ProjectId>, here: Option<&Path>) -> Option<&Path> {
        if !self.is_active() || !self.host.is_empty() {
            return None;
        }
        let project = selected.or_else(|| {
            self.allowed.iter().find(|place| Some(Path::new(&place.root)) == here)
                .or_else(|| self.allowed.iter().find(|place| is_home(&place.root)))
                .or_else(|| match self.allowed.as_slice() {
                    [only] => Some(only),
                    _ => None,
                })
                .map(|place| &place.project)
        })?;
        self.bound_folder(project).map(|place| Path::new(&place.root))
    }
}
