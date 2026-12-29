//! A question that the agent asks and does not wait for (N12 of research105b; Codex's bridge, `request_user_input_async`).
//!
//! Codex's bridge sends the questions of that tool twice: as an ordinary message of the agent, and as a session-scoped `elicitation/create` that carries
//! `_meta.codex.delivery: "async"`. It does not wait for the answer: the turn goes on, an answer that is accepted is steered into it, one that is declined sends
//! nothing, and when the turn ends the bridge takes the request back (`$/cancel_request`, `withdrawn.rs`); an answer that comes after that is dropped by the bridge
//! with a warning. A card over the field that the rail calls `Needs you` would say what is not so, so the window is told of such a form as a capsule
//! (`chat::Event::Later`, `? 2 questions` in the working line) and the form is held here until the person opens it (`chat::Input::OpenLater`). It then is the card of
//! any ask, with a line that says that the agent can keep working (`chat::Shape::later`), and the rail is not told that the agent waits. Where there is no window to show
//! a capsule in (a terminal, a script) the form is asked as it always was, and a form that carries no such word is asked as it always was everywhere.

use super::*;

/// What the agent's answer is when it comes too late to be sent: the card was open when the agent took its question back.
const TOO_LATE: &str = "the agent no longer waits for this question, so the answer was not sent";

/// Whether the agent says that it does not wait for this form. Anything but the word `async` in `_meta.codex.delivery` (no `_meta`, another word, a value that is
/// no text) is a form that is waited for.
pub(super) fn is_async(params: &Value) -> bool {
    params.get("_meta").and_then(|meta| meta.get("codex")).and_then(|codex| codex.get("delivery")).and_then(Value::as_str) == Some("async")
}

impl Engine {
    /// Whether a question that waits is one that the agent does not wait for.
    pub(super) fn is_later(pending: &Pending) -> bool {
        matches!(&pending.what, What::Form { form, .. } if form.later)
    }

    /// The agent asked a question that it does not wait for: the window is told of a capsule, and the question is held. Nothing is drawn, the rail is not
    /// told that the agent waits, and no answer is sent until the person opens the capsule and gives all of it.
    pub(super) fn later_ask(&mut self, pending: Pending, out: &mut Vec<Out>) {
        let (count, title) = match &pending.what {
            What::Form { form, .. } => (form.fields.len(), first_line(&elicit::title_of(form)).unwrap_or_default()),
            _ => (1, first_line(&pending.ask.title).unwrap_or_default()),
        };
        let shown = format!("  {}", self.look.dim(&format!("\u{b7} asked, and goes on: {}", cut(&title, self.room().saturating_sub(30)))));
        self.line(out, Block::Tool, &shown);
        self.window(out, chat::Event::Later { id: pending.chat_id, count, title });
        self.later.push(pending);
    }

    /// The person pressed the capsule: the question is asked as a card, in front of whatever waits.
    pub(super) fn later_open(&mut self, ask: u64, out: &mut Vec<Out>) {
        let Some(at) = self.later.iter().position(|pending| pending.chat_id == ask) else {
            return;
        };
        let pending = self.later.remove(at);
        self.window(out, chat::Event::LaterGone { id: ask });
        self.asks.push_front(pending);
        self.draw_ask(out);
    }

    /// The agent took back a request that is held as a capsule: the capsule goes and the agent is answered as ACP says a receiver must. False where the request is
    /// not one that is held.
    pub(super) fn later_withdrawn(&mut self, wanted: &Value, out: &mut Vec<Out>) -> bool {
        let Some(at) = self.later.iter().position(|pending| &pending.id == wanted) else {
            return false;
        };
        let pending = self.later.remove(at);
        self.window(out, chat::Event::LaterGone { id: pending.chat_id });
        out.push(Out::Agent(refuse(&pending.id, REQUEST_CANCELLED, "request cancelled")));
        true
    }

    /// The card of a question that the agent did not wait for was open when the agent took the question back: the card goes (`withdrawn.rs`) and one line says why
    /// the answer, if one was being written, will not be sent.
    pub(super) fn say_too_late(&mut self, out: &mut Vec<Out>) {
        self.window(out, chat::Event::Note { text: TOO_LATE.to_string(), bad: false });
    }
}
