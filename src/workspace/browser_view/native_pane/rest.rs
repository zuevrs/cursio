//! The person's pages, let go of when the Browser has been out of sight for ten minutes.
//!
//! The system's web view keeps programs of its own for as long as one page of it exists: one that runs the pages, one for the network and one for the graphics, about 60 MB between them,
//! and a blank tab holds them as much as a page does. A Browser that was opened once and left for the rest of the day must not hold them for good, and the system need not be short of
//! memory for that to be so. `sleep.rs` lets the view go and makes it again when the Browser is next drawn, with its tabs, when the system says it is short; this is the same let-go on the
//! window's own clock, asked about once a second (`tune_history`), after a wait that is the same for every window.

use super::*;

/// How long no pane of the Browser may have been in front, with the person's own pages in the window, before the system's web view is let go of whatever the system says.
pub(super) const REST_AFTER: Duration = Duration::from_secs(10 * 60);

impl Workspace {
    /// The look at the Browser that the window makes every second, at `now`: the web view is let go of once no pane of the Browser has been in front for `REST_AFTER` (`native_sleep_for_memory`
    /// times it from the first look that saw the Browser go out of view, and begins again when it is seen). A pick that is on is the person's work in the page, so it keeps the page, in
    /// sight or not. Whether the web view was let go of.
    pub(in crate::workspace) fn native_rest_look(&mut self, now: Instant, cx: &mut Context<Self>) -> bool {
        if self.browser.native.as_ref().is_some_and(|native| native.picking) || self.browser.annotate.is_on() {
            self.giving.pages_unseen_since = None;
            return false;
        }
        self.native_sleep_for_memory(REST_AFTER, now, cx)
    }
}
