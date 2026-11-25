//! The feed of a manager: a line that says how the panes it started stand (`2 working, 1 needs you`) and a line for each of the last things they did, newest first
//! (`manager::lines`). The rows that drew it under the manager's row in the Sessions panel are gone with the panel (his A1089a); what is left is what the harness
//! says of it (`feed_describe`) and which of its lines a live child row already says (`said_by_live_row`).

use super::*;

/// How many lines stand under a manager's row before the rest is said in one line (a window shows 50 lines of what a pane did, a run of one
/// thing folded into one; the strip over the manager's chat scrolls through all of them).
const SHOWN: usize = 5;

/// Whether `line` in the Sessions feed only repeats what a live child row shown below the manager already says:
/// the child is listed below with `live_look`, the line is not a folded run (`times == 1`), and the line is either
/// `Started` or the same state (`feed_look(line.kind) == look`) that the live row already shows.
pub(super) fn said_by_live_row(line: &crate::manager::Line, live_look: Option<rail::Look>) -> bool {
    let Some(look) = live_look else {
        return false;
    };
    line.there
        && line.times == 1
        && (line.kind == crate::wire::FeedKind::Started || family::feed_look(line.kind) == look)
}

#[cfg(test)]
#[path = "feed_tests.rs"]
mod feed_tests;

impl Workspace {
    /// What the section under the row of `manager` says, in words, for a script: the words of its head, a row for each line it shows and
    /// how many more there are. Nothing when the pane is no manager or has nothing to show.
    pub(super) fn feed_describe(&self, manager: PaneId, out: &mut String, cx: &gpui_kit::App) {
        let shown_kids = self.shown_kids_of(manager, cx);
        for line in self.sessions_feed(manager, &shown_kids, cx).describe(&format!("sessions feed pane {manager}"), SHOWN) {
            out.push_str(&line);
            out.push('\n');
        }
    }
}
