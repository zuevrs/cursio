//! What the Branch view keeps of one commit that a person opened, and of the base they picked to compare the branch with.
//!
//! A press on a commit of the graph opens its page in place of the view (`card::commit_block` draws it, `card::commit_page` is its plan): git is asked once what the
//! commit changed against its first parent (`cursio git diff --commit HASH --stat`, away from the window, like every ask of `ship`, so a project on another computer is
//! asked there), and the answer is kept as long as the page is open, for what a commit changed never changes. A press on a file of the page looks at that file's own diff
//! (`peek::card_peek_commit`).
//!
//! The base is the branch that the graph, the probe of the merge and the files of the Branch scope are read against. It is the project's usual one, or the one of the pull
//! request where the branch has one (GitHub's word); a branch that has none can be compared with another, which the verdict row's `Into main` opens the menu of.

use super::*;
use crate::workspace::card::commit_page;

/// How many branches the menu of the base lists: the ones a pull request can go into (`bases_of`) and then the project's own.
const MOST_COMPARED: usize = 10;

/// The commit that a person opened in the Branch view of a folder, and what git said it changed once it did.
pub(in crate::workspace) struct Viewing {
    /// The whole hash: what git is asked, and what the row of the graph that was pressed is found by.
    pub oid: String,
    /// None while git is read.
    pub got: Option<Result<gitops::Changes, gitops::Error>>,
    /// The ask that is out. It goes with the page, which cancels it.
    _reading: Option<Task<()>>,
}

/// What `cursio git diff --commit HASH --stat` printed, as the files of the commit.
fn changes_of(said: Result<Value, gitops::Error>) -> Result<gitops::Changes, gitops::Error> {
    let value = said?;
    field::<gitops::Changes>(&value, "commit_changes").ok_or_else(|| gitops::Error::Failed { code: None, output: "what git said of the commit could not be read".to_string() })
}

/// The branches that the Branch view can be compared with: those a pull request can go into (`bases_of`: the remotes' own, the usual trunk first), then the project's own
/// in the order git gave them, the latest commit first. The branch that is checked out is none of them, no name is twice, and there are at most `MOST_COMPARED`.
pub(in crate::workspace) fn compared_with(branches: &[gitops::BranchRef], current: Option<&str>) -> Vec<String> {
    let mut names = bases_of(branches, current);
    for branch in branches.iter().filter(|branch| !branch.remote) {
        if names.len() >= MOST_COMPARED {
            break;
        }
        if Some(branch.name.as_str()) != current && crate::remote::safe_git_branch(&branch.name).is_some() && !names.contains(&branch.name) {
            names.push(branch.name.clone());
        }
    }
    names
}

impl Workspace {
    /// A commit of the graph was pressed: its page stands in place of the view, and git is asked what the commit changed.
    pub(in crate::workspace) fn branch_commit_open(&mut self, root: &Path, oid: &str, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let (asked, name) = (root.to_path_buf(), oid.to_string());
        let reading = cx.spawn(async move |this, cx| {
            let (at, hash) = (asked.clone(), name.clone());
            let got = cx.background_executor().spawn(async move { changes_of(ask(&place, &at, &Do::CommitChanges(hash))) }).await;
            let _ = this.update(cx, |this, cx| this.branch_commit_read(asked, name, got, cx));
        });
        folder.commit = Some(Viewing { oid: oid.to_string(), got: None, _reading: Some(reading) });
        cx.notify();
    }

    /// What git said of the commit came back: it is the page's, unless the page is another one by now.
    fn branch_commit_read(&mut self, root: PathBuf, oid: String, got: Result<gitops::Changes, gitops::Error>, cx: &mut Context<Self>) {
        let Some(viewing) = self.files.card.ship.folders.get_mut(&root).and_then(|folder| folder.commit.as_mut()).filter(|viewing| viewing.oid == oid) else { return };
        viewing.got = Some(got);
        cx.notify();
    }

    /// The way back from the page of a commit to the view.
    pub(in crate::workspace) fn branch_commit_close(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.ship.folders.get_mut(root).and_then(|folder| folder.commit.take()).is_some() {
            cx.notify();
        }
    }

    /// The popover that held the page of a commit is away, or the chip was pressed: the card opens as the view the next time, whichever way the popover went (a press beside it,
    /// Escape, the chip again).
    pub(in crate::workspace) fn branch_commit_forget(&mut self, pane: PaneId) {
        let Some(root) = self.branch_folder_of(pane) else { return };
        if let Some(folder) = self.files.card.ship.folders.get_mut(&root) {
            folder.commit = None;
        }
    }

    /// Whether a commit is open in the Branch view of this folder.
    pub(in crate::workspace) fn branch_commit_shown(&self, root: &Path) -> bool {
        self.files.card.ship.folders.get(root).is_some_and(|folder| folder.commit.is_some())
    }

    /// The base that a person picked to compare the branch with, for the files of the Branch scope to be read against. A pull request goes into the base that GitHub has for
    /// it, so a base that was picked is only for a branch that has none; none where nothing was picked.
    pub(in crate::workspace) fn branch_base_picked(&self, root: &Path) -> Option<String> {
        let folder = self.files.card.ship.folders.get(root)?;
        if matches!(folder.pr, Some(Ok(Some(_)))) {
            return None;
        }
        folder.base.clone()
    }

    /// `Into main` of the verdict row was pressed: the branches that the view can be compared with are asked for, and their menu opens where the press fell
    /// (`open_base_menu`).
    pub(in crate::workspace) fn branch_base_pick_menu(&mut self, root: &Path, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        // A second press while the branches are being asked for does nothing: the menu opens once.
        if folder.picking.is_some() {
            return;
        }
        let (asked, branch) = (root.to_path_buf(), folder.branch.clone());
        folder.picking = Some(cx.spawn_in(window, async move |this, cx| {
            let at_root = asked.clone();
            let said = cx.background_executor().spawn(async move { ask(&place, &at_root, &Do::Branches) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(folder) = this.files.card.ship.folders.get_mut(&asked) else { return };
                folder.picking = None;
                if folder.branch != branch {
                    return;
                }
                // The base that the view is read against now, and the one a person picked (none where it is the usual one).
                let used = folder.graph.as_ref().and_then(|graph| graph.as_ref().ok()).map(|graph| graph.base.clone());
                let picked = folder.base.clone();
                let found = said.ok().and_then(|value| field::<Vec<gitops::BranchRef>>(&value, "branches")).unwrap_or_default();
                let lines = commit_page::base_lines(compared_with(&found, branch.as_deref()), used.as_deref(), picked.as_deref());
                this.open_base_menu(asked, lines, at, window, cx);
            });
        }));
    }

    /// A base was chosen in the menu (or the usual one again, `None`): the graph, the probe and the files of the Branch scope are read against it now. What was read against
    /// the old base stays on the screen until the new answer is there, and an ask that is out for the old one is dropped.
    pub(in crate::workspace) fn branch_base_pick(&mut self, root: &Path, base: Option<String>, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        if !folder.rebase(base) {
            return;
        }
        // The page of a commit is of the commits that were shown against the old base.
        folder.commit = None;
        self.files.card.ship.stale = true;
        self.branch_tick(cx);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "commit_view_tests.rs"]
mod tests;
