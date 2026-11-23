//! The word under the list that says how many rows the field, the chips and the funnel are leaving out (b3712; Cursor counts what its filter hides with a second pass of the list that
//! has none): `N hidden`, there while a filter is on and something is left out, and nowhere else. What the folds at the foot hold (the archived sessions and the ones with no title) has a
//! row of its own and a count of its own, and is not counted here.

use super::*;
use super::session_rows::SessionsCache;

/// What the word under the list says.
pub(super) fn hidden_words(count: usize) -> String {
    tr_f!("{count} hidden", count = count)
}

impl Workspace {
    /// How many rows the filter leaves out: the agents at work that it does not let through, and the sessions that are over that it does not let through. None while no filter is on.
    /// The group `Earlier` of the list of tabs has no agents at work among its rows (they are the tabs above it), so it counts the sessions that are over alone.
    pub(super) fn sessions_hidden(&self, root: &Path, cached: &SessionsCache, cx: &gpui_kit::App) -> usize {
        if !cached.filter.narrows() {
            return 0;
        }
        let arranged = &cached.arranged;
        let let_through = arranged.pinned.len() + arranged.rest.len() + arranged.archived + arranged.untitled;
        let over = cached.items.len().saturating_sub(let_through);
        let at_work = if self.files.card.in_list.get() { 0 } else { self.running_lines(root, cx).len().saturating_sub(self.running_shown(root, cx).len()) };
        over + at_work
    }

    /// The word, as the last line of the list.
    pub(super) fn hidden_row(&self, count: usize) -> gpui_kit::AnyElement {
        probe::named(said(hidden_words(count), self.theme), || "sessions-hidden".to_string()).into_any_element()
    }
}
