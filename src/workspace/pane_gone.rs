//! What a pane that is closed leaves behind, and what a press on it comes to.
//!
//! A notice that is about a pane, and a banner that the system still shows for it, can outlive the pane: a press on either would come to nothing. So the pane's closing takes both with it:
//! its notices leave the list (`Notices::forget_pane`), the window lets go of what it kept of its helpers' ends, and the shell is told (`PaneClosed`) to take back the banners that this run
//! showed for it (`Notifier::forget_pane`). What the system lets us take back is only what this run told and has not been taken away since: a banner that the person put away, or that an
//! earlier run left in the notification centre, is not ours to reach. A press on such a banner lands on a quiet word that the tab was closed, where it used to bring the window forward on
//! something else and say nothing.

use super::*;

impl Workspace {
    /// A pane is closed: what it told goes with it (see the top of the file).
    pub(super) fn forget_what_pane_told(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let notices = &mut self.notices_list;
        notices.task_routes.retain(|row, route| {
            if notices.list.get(*row).is_some_and(|notice| notice.pane == Some(id)) {
                notices.receipts.detach(route);
                notices.details.remove(row);
                return false;
            }
            true
        });
        notices.list.forget_pane(id);
        self.helper_ends.forget_manager(id);
        cx.emit(WorkspaceEvent::PaneClosed { machine: self.machine.clone(), pane: id });
    }

    /// `reveal` for a press that comes from outside the window (a banner, the jump key, the Dock's menu, a row of the rail): the pane is brought in front, and one that is not here any more
    /// is said so quietly, where the press would have brought the window forward on something else and said nothing. What was never a pane of a tab (an agent that runs outside Cursio, the
    /// words of Cursio's own that belong to no pane) was not closed, and says nothing. Whether the pane was brought in front.
    pub fn reveal_or_say(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.reveal(id, window, cx) {
            return true;
        }
        if id != 0 && !elsewhere::is_elsewhere(id) {
            self.say_plain_here(tr!(crate::update_check::follow::CLOSED).to_string(), cx);
        }
        false
    }
}
