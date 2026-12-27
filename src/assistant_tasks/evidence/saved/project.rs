use super::*;

/// Keep access revocation separate from a missing or retargeted checkout.
/// A retry can recover when the original branch is checked out again.
pub(crate) struct ProjectTree<'a>(pub(crate) &'a Operation);

impl ProjectTree<'_> {
    fn belongs(&self, place: &Place) -> bool {
        self.0.place.as_ref() == Some(place) && crate::assistant_tasks::checkout::scoped(
            Path::new(&self.0.folder), Path::new(&place.path), Path::new(&place.cwd), &place.branch, &place.commit, false,
        )
    }
}

impl Witness for ProjectTree<'_> {
    fn look(&self, place: &Place) -> Result<Found, Why> {
        if !self.belongs(place) {
            return Err(Why::Gone);
        }
        let folder = WorktreeId::of_task(self.0).ok_or(Why::Gone)?;
        if self.0.tree.is_some_and(|expected| expected != folder) {
            return Err(Why::Gone);
        }
        let found = GitWitness::default().look(place)?;
        if WorktreeId::of_task(self.0) != Some(folder) || !self.belongs(place)
            || crate::assistant_tasks::checkout::within(Path::new(&place.path), &["rev-parse", "--verify", "HEAD"])
                .as_deref() != Some(found.anchor.revision.as_str())
        {
            return Err(Why::Gone);
        }
        Ok(found)
    }
}
