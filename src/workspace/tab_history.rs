//! Closing the tab in front shows the tab the person came from (`build96`, t1). The one search already keeps which tabs were in front,
//! the latest first (`Goto::visited`, bounded), so this reads that list and keeps none of its own. A tab that is closed any other way than
//! as the one in front (a tab behind it, a pane that ends and takes its tab with it) keeps the rule it always had: the tab to the right of
//! the one that went, or the last. Nothing here is saved: a window that is opened again has no tab that anyone came from.

use super::*;

/// The tab to show when `closing` goes: the newest of `visited` (latest first) that is not `closing` and that `alive` says is still
/// there. None when the list holds no other tab that is.
pub(super) fn came_from(visited: &[u64], closing: u64, alive: impl Fn(u64) -> bool) -> Option<u64> {
    visited.iter().copied().find(|&id| id != closing && alive(id))
}

impl Workspace {
    /// The tab at `at` is in front now, because the tab that was in front was closed and the person came to it from there. A project that
    /// was folded over it opens, as it does for any tab that is gone to (`select_tab_at`): the keyboard is never in a folded chip.
    pub(super) fn go_back_to(&mut self, at: usize) {
        if let Some(root) = self.tab_root_at(at) {
            self.folded.remove(&root);
        }
        self.active = at;
        self.scroll_to_tab(at);
    }

    /// The id of the tab to put in front when the tab at `ix`, which is the one in front, is closed: the one that was in front before it,
    /// when that tab is still there; none when the person has not been anywhere else (then the old rule says).
    pub(super) fn tab_to_return_to(&self, ix: usize) -> Option<u64> {
        let closing = self.tabs.get(ix)?.id;
        came_from(self.goto.visited(), closing, |id| self.tabs.iter().any(|tab| tab.id == id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alive(ids: &'static [u64]) -> impl Fn(u64) -> bool {
        move |id| ids.contains(&id)
    }

    #[test]
    fn the_newest_other_tab_that_is_still_there_is_the_one_to_return_to() {
        let visited = [9, 4, 7, 2];
        let table: [(u64, &'static [u64], Option<u64>); 7] = [
            // The tab in front is the newest entry: the next one is where the person came from.
            (9, &[9, 4, 7, 2], Some(4)),
            // The one that was came from has been closed since: the one before it.
            (9, &[9, 7, 2], Some(7)),
            (9, &[9, 2], Some(2)),
            // Nobody else to go back to: the old rule says.
            (9, &[9], None),
            (9, &[9, 5, 6], None),
            // A tab that is not the newest entry is closed (a list that was not kept up to date): never itself.
            (4, &[9, 4, 7, 2], Some(9)),
            (2, &[2], None),
        ];
        for (closing, there, want) in table {
            assert_eq!(came_from(&visited, closing, alive(there)), want, "closing {closing} with {there:?} there");
        }
        assert_eq!(came_from(&[], 1, |_| true), None, "an empty list has nobody");
    }

    #[test]
    fn a_tab_that_is_listed_twice_is_still_not_the_one_that_goes() {
        // `Goto::visit` never lists a tab twice; this holds if a list ever had it.
        assert_eq!(came_from(&[3, 3, 5], 3, |_| true), Some(5));
    }
}
