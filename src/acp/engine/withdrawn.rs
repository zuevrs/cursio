//! A question that the agent took back (`$/cancel_request`, ACP's own cancellation; b743).
//!
//! The agent withdraws a request it made when it no longer waits for the answer: Codex's SDK does it when its own time for the question ran
//! out or its turn was cancelled, and omp's `cancel` of a dialog (the person answered it in omp's own screen) is worded the same way by the
//! bridge (`omp_rpc.rs`). The card of that question stood on the screen and in the Thread for good, and an answer given to it went to an
//! agent that had gone on. It is taken away now, the agent is answered as ACP says a receiver MUST (a cancelled request is answered, with a
//! result or with the code `-32800`, or the agent waits for the answer for good), and the next question that waits is asked.

use super::*;

impl Engine {
    /// The agent took back the request with this `requestId`. A request that is no question that waits here (it was answered already, or it
    /// is no request of ours to answer, as the way to sign in that the engine asks itself) is let go of: there is nothing to take away and
    /// nothing to answer.
    pub(super) fn request_withdrawn(&mut self, params: &Value, out: &mut Vec<Out>) {
        let Some(wanted) = params.get("requestId").filter(|id| !id.is_null()) else {
            return;
        };
        // A request that was held for the snapshot of the turn's start was never read: it is dropped as it is.
        if self.keep_drops_held(wanted, out) {
            return;
        }
        // A question that the agent did not wait for is a capsule that goes, or a card that says that it is too late (`air_later`).
        if self.later_withdrawn(wanted, out) {
            return;
        }
        let Some(at) = self.asks.iter().position(|pending| &pending.id == wanted && !matches!(pending.what, What::SignIn { .. })) else {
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
        let was_later = Self::is_later(&pending);
        self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        out.push(Out::Agent(refuse(&pending.id, REQUEST_CANCELLED, "request cancelled")));
        let shown = self.look.dim("  \u{b7} not answered: the agent stopped waiting");
        self.line(out, Block::Tool, &shown);
        if was_later {
            self.say_too_late(out);
        }
        if at == 0 {
            self.on_to_the_next_ask(out);
        } else if let Some(front) = self.asks.front() {
            // The one that is drawn is told that one fewer waits behind it.
            let told = self.ask_event(front);
            self.window(out, told);
        }
    }
}
