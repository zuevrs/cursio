//! The fold of a project's past sessions in the list at the side: the line `Past sessions` over its rows is a press that puts the rows away down to the line and brings them back, and says how
//! many they are. It is the project's own preference, kept in the layout of the computer the window is of (`State::past_folded`), so a restart finds it as it was and the same folder name on
//! another computer is another project with a fold of its own. It is not the fold of the project's heading (`Workspace::folded`), which puts the tabs away with their past sessions: this one
//! puts away the past sessions alone and leaves the tabs, the other projects and the filters of the foot as they are.

use super::session_rows::SessionsCache;
use super::*;

/// What the line over a project's past sessions says of how many they are: the number, where it is known, and nothing where it is not. A read that stopped at its bound with more behind it,
/// and agents that are being asked for the first time, leave the number unknown, and a number that may be wrong is no number.
pub(in crate::workspace) fn count_words(listed: usize, hidden: usize, cut: bool, reading: bool) -> Option<String> {
    (!cut && !reading).then(|| (listed + hidden).to_string())
}

/// Whether a fold the person made puts the rows away now: it is made, the sessions are rows of the list (the card of a strip has no such fold), and the words of the foot are not looking for
/// something among them. A search is answered whether the rows are folded or not, and the fold is as it was once the words are taken back.
fn puts_away(made: bool, rows_of_the_list: bool, narrowed: bool) -> bool {
    made && rows_of_the_list && !narrowed
}

/// The folds as they are written down: in order, so that the same folds are the same file.
fn sorted(roots: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut written: Vec<PathBuf> = roots.iter().cloned().collect();
    written.sort();
    written
}

impl Workspace {
    /// Whether the past sessions of the project at `root` are folded away as this frame draws them (`puts_away`).
    pub(super) fn history_folded(&self, root: &Path, cached: &SessionsCache) -> bool {
        puts_away(self.past_folded.contains(root), self.sessions_are_rows(), cached.filter.narrows())
    }

    /// The line over the past sessions of the project at `root` was pressed: they are put away down to the line, or brought back. The ring of a key that walked the rows is taken back to the
    /// first stop, for the row it stood on may be gone, and the change is kept with the layout.
    pub(in crate::workspace) fn toggle_history_fold(&mut self, root: &Path, cx: &mut Context<Self>) {
        if !self.past_folded.remove(root) {
            self.past_folded.insert(root.to_path_buf());
        }
        self.files.card.session_pick = 0;
        self.touch(cx);
        cx.notify();
    }

    /// A door to the sessions was used for the project in front: its past sessions are what the hand asks to see, so they are not left folded away.
    pub(in crate::workspace) fn unfold_history_in_front(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.earlier_root().filter(|root| self.past_folded.contains(root)) {
            self.past_folded.remove(&root);
            self.touch(cx);
        }
    }

    /// The folds of the projects' past sessions as they are written into the layout.
    pub(in crate::workspace) fn history_fold_saved(&self) -> Vec<PathBuf> {
        sorted(&self.past_folded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_is_the_rows_and_what_more_leaves_out() {
        assert_eq!(count_words(3, 9, false, false).as_deref(), Some("12"));
        assert_eq!(count_words(3, 0, false, false).as_deref(), Some("3"));
    }

    #[test]
    fn a_number_that_may_be_wrong_is_not_said() {
        assert_eq!(count_words(3, 9, true, false), None, "the read stopped at its bound with more behind it");
        assert_eq!(count_words(3, 9, false, true), None, "agents are being asked for the first time");
    }

    #[test]
    fn a_fold_puts_the_rows_away_in_the_list_and_gives_way_to_a_search() {
        assert!(puts_away(true, true, false));
        assert!(!puts_away(false, true, false), "nothing was folded");
        assert!(!puts_away(true, false, false), "the card of a strip has no such fold");
        assert!(!puts_away(true, true, true), "the words of the foot look among the rows: they are answered");
    }

    #[test]
    fn the_folds_are_written_in_order_whatever_order_they_were_made_in() {
        let roots: HashSet<PathBuf> = ["/b/app", "/a/app", "/b/api"].iter().map(PathBuf::from).collect();
        let written = sorted(&roots);
        assert_eq!(written, vec![PathBuf::from("/a/app"), PathBuf::from("/b/api"), PathBuf::from("/b/app")]);
        assert_eq!(sorted(&roots), written, "the same folds are the same file");
    }
}
