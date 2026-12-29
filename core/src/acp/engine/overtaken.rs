//! A permission that the agent went on without: the call it asks leave for is told as ended while the question still stands.
//!
//! An agent that is answered in its own screen as well, or that gives up waiting by a clock of its own and says no `$/cancel_request`
//! (`withdrawn.rs`), runs the call and ends it, and the card of the question stood on the Thread for good: an answer given to it went to a
//! request that nothing waited for, and every question that waited behind it stayed unasked. The card is taken away when the call it is about
//! is told as completed or failed, the request is answered as given up (what the end of a turn does for every question), and the next
//! question that waits is asked. The Thread is told that the card is closed as answered, not as refused: the call ran, and its row and its
//! output stay where the card stood (`chat_ui::govern::PermissionPairs`).

use super::*;

impl Engine {
    /// An update of a call that ends it (`completed` or `failed`) takes away the permission that waits for that very call. Nothing else
    /// does: a question about another call, one that is no permission (a set of questions, a plan, a form), and a call that only goes on
    /// (`in_progress`, which some agents say while they still wait for the answer) leave the card as it is.
    pub(super) fn permission_overtaken(&mut self, update: &Value, out: &mut Vec<Out>) {
        if self.asks.is_empty() || !matches!(text(update, "status"), Some("completed" | "failed")) {
            return;
        }
        let Some(call) = text(update, "toolCallId").filter(|call| !call.is_empty()) else {
            return;
        };
        let Some(at) = self.asks.iter().position(|pending| matches!(pending.what, What::Permission) && pending.ask.call == call) else {
            return;
        };
        // The question that stands on the screen is wiped off it; one that waits behind was never drawn.
        if at == 0 {
            let erase = self.asks[0].choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        let Some(pending) = self.asks.remove(at) else {
            return;
        };
        // The call ran, so the card is closed as answered by someone with nothing said, and not as a refusal: a refusal says `Skipped` of a command that ran and takes the
        // row of the call, with its output, away from the Thread. The approval of a plan whose call failed is not one: the agent did not leave planning.
        let ran = pending.ask.plan.is_none() || text(update, "status") == Some("completed");
        self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: ran });
        out.push(Out::Agent(reply(&pending.id, pending.given_up())));
        let shown = self.look.dim("  \u{b7} not answered: the agent went on without it");
        self.line(out, Block::Tool, &shown);
        if at == 0 {
            self.on_to_the_next_ask(out);
        } else if let Some(front) = self.asks.front() {
            // The one that is drawn is told that one fewer waits behind it.
            let told = self.ask_event(front);
            self.window(out, told);
        }
    }
}
