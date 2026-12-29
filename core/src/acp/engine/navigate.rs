//! Going to another branch of the session that a Thread is in (omp's `/tree`; its RPC `navigate_tree` moves the place inside one session file). It is the going back
//! to a session that the window's list of sessions does (`swap`), to the session the Thread is in already, with the place that omp is to stand at told along with the
//! request (`leaf`): omp moves its place first, and what it says of the session after that is what lies on the way to the new place. So the Thread stays as it was until
//! omp has answered, and where omp cannot move it says why and the Thread is as it was.

use super::*;

impl Engine {
    /// The window asks to stand at the turn `id` of the tree of the session. Only omp's own protocol has the move; where the Thread cannot be gone back in (another agent, a
    /// turn that runs, a question that waits, messages that wait) nothing is started and the Thread says why, in the words of `open_session`.
    pub(super) fn go_to_turn(&mut self, id: String, out: &mut Vec<Out>) {
        let id = id.trim().to_string();
        let Some(session) = self.session.clone().filter(|_| !id.is_empty()) else { return };
        let kept = self.leaf.replace(id);
        let under_way = self.swap.is_some();
        self.open_session(session, out);
        // A refusal started nothing: the place that was asked for is not kept for the next session that is opened some other way, and the place of a move that was
        // already under way (a second pick while the first waits) is not taken from it.
        if under_way || self.swap.is_none() {
            self.leaf = kept;
        }
    }
}
