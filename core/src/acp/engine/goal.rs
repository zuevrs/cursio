//! A Stop while the agent's goal goes on (b456, fix148).

use super::*;

impl Engine {
    /// A Stop that comes when no turn is open and the agent's goal goes on. omp runs the turns of a goal by itself, and the Thread says Working
    /// for them, with a Stop; but none of them is a turn of ours to cancel, so the Stop ended where it began, the goal went on, and it was
    /// active again at the next load (bb #6596 had the same fault with a Codex goal). The goal is paused, as the line of the goal does it
    /// (`Input::Goal`), and then the agent is asked to stop what it does now. They go in that order: a goal that is asked to stop and not to
    /// wait begins its next turn at once. The person goes on from the line of the goal, which now says paused.
    pub(super) fn stop_goal(&mut self, out: &mut Vec<Out>) {
        let Some(chat::Event::Goal { goal: Some(mut goal) }) = self.chat.goal.clone() else {
            return;
        };
        if !goal.goes_on() {
            return;
        }
        out.push(Out::Agent(notice("omp/goal", json!({"op": "pause", "objective": null}))));
        goal.status = "paused".to_string();
        self.window(out, chat::Event::Goal { goal: Some(goal) });
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
    }
}
