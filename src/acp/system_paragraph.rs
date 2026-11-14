//! What a Thread tells its agent about where it runs (b1544): a short paragraph, given to the agent as the system prompt of the session.
//!
//! The protocol lets a client add words to what an agent says of itself: `systemPrompt` in the requests that begin a session or go back to one
//! (`session/new`, `session/fork`, `session/load`, `session/resume`). An agent that did not say in `initialize` that it takes the field cannot
//! apply it, and answers the request with an error instead of making the session, so the field goes only where it was advertised (`advertised`).
//! The mode is always `append`: the other, `override`, would replace the agent's own prompt, and Cursio never asks for that.
//!
//! The words are pure: the same agent and the same tools give the same bytes every time, with no number, path, clock or random in them, because
//! Codex refuses a changed text for a thread that is at work and Claude Code keeps the first one it was given.

use serde_json::Value;

/// Whether the agent said in `initialize` that it takes a system prompt (`agentCapabilities.sessionCapabilities.systemPrompt`), from the part of
/// the answer that says what the agent can do. The field is an object whose members name what more the agent takes: Claude Code's adapter says
/// `{"mode":{"override":{}}}` and Codex's says `{}`, and either is a yes. Missing, `null` and anything that is not an object are a no: a request
/// that carries the field to an agent that cannot apply it fails the session, so what is not plainly a yes is not taken for one.
pub(super) fn advertised(capabilities: &Value) -> bool {
    capabilities.get("sessionCapabilities").and_then(|sessions| sessions.get("systemPrompt")).is_some_and(Value::is_object)
}
