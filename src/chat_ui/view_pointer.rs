//! The pointer of a quiet switch, for a Thread that was made again before the person's first message (`fix176_thread_across_agents`, t7).
//!
//! A switch of agent after a turn that ended well does not say the pointer to the brief at once: it goes in front of the person's next message, and the
//! new Thread's field holds it until then (`restart_prelude`). A Thread that is made again in that time (the head's `>_` and back, a window that is
//! opened again) has a field that is new, and the pointer is in the pane's record (`Terminal::pointer_for_a_new_field`, filed with the session): the field
//! takes it from there, once, so that the agent that was chosen still reads the brief with the first words it is given.

use super::*;

impl ChatView {
    /// The field has no brief of its own and the pane's record has the pointer of a quiet switch that was not said yet: the field takes it, to go in front
    /// of the message that is sent next (and of a message that waited for the agent to come up, `flush_held`). Where there is none and the Thread is an assistant's that has not said who it is, the field takes that
    /// instead (`take_up_the_standing`).
    pub(super) fn take_up_the_pointer(&mut self, cx: &mut Context<Self>) {
        if self.restart_prelude.is_none() {
            let pointer = self.terminal.update(cx, |terminal, _| terminal.pointer_for_a_new_field());
            if let Some(pointer) = pointer {
                self.restart_prelude = Some(pointer);
            }
        }
        // Where nothing of the window's goes in front of the words, an assistant's Thread says who it is (`standing.rs`).
        self.refresh_standing(true, cx);
        self.take_up_the_standing();
    }

    /// The pointer of a quiet switch is known after the Thread was made (a switch back to an agent's own session knows which pointer it is only when the agent says which session it is in): it goes
    /// in front of the person's next message, and what stands in the field is left as it is, for the person may have begun a message while the agent started. Nothing is held where the field has one already.
    pub(crate) fn hold_prelude(&mut self, prelude: String) {
        if self.restart_prelude.is_none() {
            self.restart_prelude = Some(prelude);
        }
    }
}
