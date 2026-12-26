use super::*;
use crate::assistants::record::Assistant;

impl Workspace {
    /// The row offers repair even before a Project is chosen. Resolve the current
    /// seat again on press, without planning a launch or resuming a stopped pane.
    pub(super) fn repair_from_sidebar(&mut self, one: &Assistant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.assistants.sheet.is_some() {
            return true;
        }
        let key = &one.seat_for(Part::Talks).agent;
        let standing = self.with_agent_facts(key, |facts| one.standing(Part::Talks, facts));
        let Some(blocked) = standing.blocked() else { return false };
        self.assistant_repair(&one.id, blocked.next, key, window, cx);
        true
    }
}
