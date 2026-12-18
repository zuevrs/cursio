//! What the Branch view keeps of two commits that a person picked to compare, and of the first of them while the second is not picked yet.
//!
//! A press on a commit of the graph with the secondary key held (⌘, or Ctrl elsewhere, as the files of the Changes list are picked) marks it as the commit the change is FROM;
//! the press on a second one opens the page of the comparison in place of the view (`card::compare_block` draws it, `card::compare_page` is its plan), the second being what the
//! change is TO. git is asked once how the second differs from the first (`cursio git diff --from A --to B --stat`, away from the window, like every ask of `ship`, so a project
//! on another computer is asked there) and the answer is kept as long as the page is open. The two commits are asked for by their hashes and in their order: swapping them asks
//! again, for the other order is another change (an added file is a deleted one), and nothing is ever read from the folder, the index or HEAD, so a hash that git does not have
//! is told as such and never answered with the files that are there. Nothing here changes the base that the view is read against, and nothing is checked out.

use super::*;
use crate::workspace::card::compare_page;

/// The two commits that a person picked in the Branch view of a folder, in order, and what git said of how the second differs from the first once it did.
pub(in crate::workspace) struct Comparing {
    /// The whole hash of what the change is from.
    pub from: String,
    /// The whole hash of what it is to.
    pub to: String,
    /// None while git is read.
    pub got: Option<Result<gitops::Compare, gitops::Error>>,
    /// The ask that is out. It goes with the page, which cancels it.
    _reading: Option<Task<()>>,
}

/// What `cursio git diff --from A --to B --stat` printed, as how the two commits differ.
fn compare_of(said: Result<Value, gitops::Error>) -> Result<gitops::Compare, gitops::Error> {
    let value = said?;
    field::<gitops::Compare>(&value, "compare_changes").ok_or_else(|| gitops::Error::Failed { code: None, output: "what git said of the two commits could not be read".to_string() })
}

impl Workspace {
    /// A commit of the graph was pressed with the secondary key held: the first such press marks it as what the change is from, the same commit pressed again takes the mark off, and the press
    /// on another opens the comparison with the marked one as the first. Nothing is opened or read by the first press.
    pub(in crate::workspace) fn branch_compare_press(&mut self, root: &Path, oid: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        match folder.marked.take() {
            None => folder.marked = Some(oid.to_string()),
            Some(first) if first == oid => {}
            Some(first) => return self.branch_compare_open(root, &first, oid, window, cx),
        }
        cx.notify();
    }

    /// The page of the comparison of `from` and `to` stands in place of the view, and git is asked how the second differs from the first. The review of an older comparison (or of a
    /// commit) that is open in the panel is of another change than the page now says, and is put away.
    pub(in crate::workspace) fn branch_compare_open(&mut self, root: &Path, from: &str, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let ours = super::super::peek::pile::Of::Compare(from.to_string(), to.to_string());
        let stale = self.files.card.pile.as_ref().is_some_and(|pile| pile.root == root && matches!(pile.of, super::super::peek::pile::Of::Compare(..) | super::super::peek::pile::Of::Commit(_)) && pile.of != ours);
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let (asked, first, second) = (root.to_path_buf(), from.to_string(), to.to_string());
        let reading = cx.spawn(async move |this, cx| {
            let (at, a, b) = (asked.clone(), first.clone(), second.clone());
            let got = cx.background_executor().spawn(async move { compare_of(ask(&place, &at, &Do::CompareChanges { from: a, to: b })) }).await;
            let _ = this.update(cx, |this, cx| this.branch_compare_read(asked, first, second, got, cx));
        });
        folder.marked = None;
        folder.commit = None;
        folder.compare = Some(Comparing { from: from.to_string(), to: to.to_string(), got: None, _reading: Some(reading) });
        if stale {
            self.close_peek(window, cx);
        }
        cx.notify();
    }

    /// What git said of the two commits came back: it is the page's, unless the page is another one by now (the two commits swapped, or others).
    fn branch_compare_read(&mut self, root: PathBuf, from: String, to: String, got: Result<gitops::Compare, gitops::Error>, cx: &mut Context<Self>) {
        let Some(comparing) = self.files.card.ship.folders.get_mut(&root).and_then(|folder| folder.compare.as_mut()).filter(|comparing| comparing.from == from && comparing.to == to) else { return };
        comparing.got = Some(got);
        cx.notify();
    }

    /// The two commits of the page change places: what the change is from is what it was to, and git is asked again for the new order.
    pub(in crate::workspace) fn branch_compare_swap(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some((from, to)) = self.files.card.ship.folders.get(root).and_then(|folder| folder.compare.as_ref()).map(|comparing| (comparing.to.clone(), comparing.from.clone())) else { return };
        self.branch_compare_open(root, &from, &to, window, cx);
    }

    /// The way back from the page of a comparison to the view.
    pub(in crate::workspace) fn branch_compare_close(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.ship.folders.get_mut(root).and_then(|folder| folder.compare.take()).is_some() {
            cx.notify();
        }
    }

    /// The commit that a person marked as what the change is from, while the second is not picked: the row of the graph that has it says so.
    pub(in crate::workspace) fn branch_compare_marked(&self, root: &Path) -> Option<&str> {
        self.files.card.ship.folders.get(root)?.marked.as_deref()
    }

    /// The files of the comparison that the Branch view's page is open on, in the order of the page: the list that `[` and `]` walk for a file of that comparison.
    pub(in crate::workspace) fn compare_files(&self, root: &Path, from: &str, to: &str) -> Option<&[gitops::Changed]> {
        let comparing = self.files.card.ship.folders.get(root)?.compare.as_ref().filter(|comparing| comparing.from == from && comparing.to == to)?;
        Some(comparing.got.as_ref()?.as_ref().ok()?.files.as_slice())
    }

    /// The page of the comparison that a person opened in the Branch view of `root`, as the window knows it now: none where none is open. The two rows are what the graph said of the
    /// commits (a hash the graph no longer shows has its first letters and no words) until git has answered with its own.
    pub(in crate::workspace) fn compare_page_of(&self, root: &Path, plan: &crate::workspace::card::branch_view::Plan, most: Option<usize>) -> Option<compare_page::Page> {
        let comparing = self.files.card.ship.folders.get(root)?.compare.as_ref()?;
        let end = |oid: &str| {
            let line = plan.rows.iter().find(|line| line.oid == oid);
            compare_page::End {
                oid: oid.to_string(),
                short: line.map_or_else(|| crate::graphemes::head(oid, 7).to_string(), |line| line.short.clone()),
                subject: line.map(|line| line.subject.clone()).unwrap_or_default(),
            }
        };
        let asked = compare_page::Asked { from: end(&comparing.from), to: end(&comparing.to), got: comparing.got.as_ref() };
        Some(compare_page::page(&asked, |error| explain(error).0, most))
    }
}

#[cfg(test)]
#[path = "compare_view_tests.rs"]
mod tests;
