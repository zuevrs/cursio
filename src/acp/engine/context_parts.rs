//! What the context is made of, as the answer to `/context` says it, or the status line of an extension of omp's says it, told to the Thread as a snapshot (`chat::parts`).
//!
//! The answer is of a command that a person gave: typed, or pressed in the tray of the ring. Nothing is asked here. Claude Code's comes as the agent's message of the turn that began with the
//! command; omp's as the finished call that its bridge tells for the command's reply, and, where a Thread runs omp's own ACP in place of its RPC mode (the fallback of `cli::omp_falls_back`), as
//! the agent's message too, for that is how omp's ACP says a command's output (`#emitCommandOutput` of its `acp-agent.ts`). Each is read where it is the form that is read
//! (`acp::context_parts`), and the Thread is told the snapshot for the session, the agent and the model it was said for. The words stay in the Thread as they were: this only reads them.

use super::*;
use crate::acp::context_parts::{claude, omp, omp_status};
use crate::chat::parts::wall_ms;
use crate::vendors::VendorId;

/// The command whose answer is read.
const COMMAND: &str = "context";

/// The words of the reply that omp's bridge tells as a call: the text of each of its parts.
fn reply_of(update: &Value) -> Option<String> {
    let content = update.get("content")?.as_array()?;
    let words: Vec<&str> = content.iter().filter_map(|part| part.get("content").and_then(|inner| text(inner, "text"))).collect();
    (!words.is_empty()).then(|| words.join("\n"))
}

/// The transcript already joins the words of one answer. A different message, a step, or
/// clipping its beginning shortens that text, so never read it as the whole report then.
pub(super) struct Reply {
    basis: chat::parts::Basis,
    bytes: usize,
    deferred: bool,
}

impl Engine {
    /// The answer of `/context` that Claude Code or omp gave to the turn that began with it, read into what the context is made of and told to the Thread. Any other turn, any other agent and any
    /// words that are not that answer say nothing.
    pub(super) fn learn_context_parts(&mut self, update: &Value, out: &mut Vec<Out>) {
        if self.turn_command.as_deref() != Some(COMMAND) {
            return;
        }
        let Some(vendor) = self.vendor().map(|card| card.id) else {
            return;
        };
        match (vendor, text(update, "sessionUpdate")) {
            (VendorId::Claude | VendorId::Omp, Some("agent_message_chunk")) if vendor == VendorId::Claude || !self.opts.omp_rpc => {
                let Some(words) = update.get("content").and_then(|content| text(content, "text")).filter(|words| !words.is_empty()) else {
                    return;
                };
                let reply = self.context_reply.get_or_insert_with(|| Reply { basis: self.chat.readout.basis(), bytes: 0, deferred: false });
                let first = reply.bytes == 0;
                reply.bytes = reply.bytes.saturating_add(words.len());
                // A chunk may stop halfway through the denominator. Wait for
                // the joined answer unless the report already has its header.
                let ready = first && match vendor {
                    VendorId::Omp => words.starts_with("Context window:"),
                    VendorId::Claude => words.lines().any(|line| line.trim_start().starts_with('|'))
                        && words.lines().any(|line| line.contains("Tokens:") && line.contains(')')),
                    _ => false,
                };
                if ready {
                    self.read_context_answer(vendor, words, out);
                } else {
                    reply.deferred = true;
                }
            }
            // omp in RPC mode tells the whole report as a finished call, never as the agent's message.
            (VendorId::Omp, Some("tool_call" | "tool_call_update")) if text(update, "kind") == Some(crate::activity::SLASH) && text(update, "status") == Some("completed") => {
                if let Some(words) = reply_of(update) {
                    self.read_context_answer(vendor, &words, out);
                }
            }
            _ => {}
        }
    }

    /// The table header or even a token count can span several updates. Parse the joined
    /// answer once at the end, not on every keystroke of a streamed report.
    pub(super) fn finish_context_reply(&mut self, words: &str, out: &mut Vec<Out>) {
        let Some(reply) = self.context_reply.take() else { return };
        if !reply.deferred || reply.bytes != words.len() || reply.basis != self.chat.readout.basis() {
            return;
        }
        if let Some(vendor) = self.vendor().map(|card| card.id) {
            self.read_context_answer(vendor, words, out);
        }
    }

    fn read_context_answer(&mut self, vendor: VendorId, words: &str, out: &mut Vec<Out>) {
        let snapshot = match vendor {
            VendorId::Claude => {
                self.learn_context_window(words, out);
                claude::read(words)
            }
            VendorId::Omp => omp::read(words),
            _ => None,
        };
        let Some(mut snapshot) = snapshot else {
            return;
        };
        snapshot.basis = self.chat.readout.basis();
        snapshot.at = wall_ms();
        self.window(out, chat::Event::ContextParts { parts: snapshot, older: false });
    }

    /// What an extension that the person gave omp says the context is made of, as the bridge kept it for the session and the model that omp is in (`omp_status`): told to the Thread as the snapshot of
    /// that session and that model, at the moment it came. Nothing is asked of omp here. A reading that is of another session or model than the Thread's, or older than one it holds, is dropped by
    /// the Thread's own rule (`Readout`), and the bridge has dropped the late ones before.
    pub(super) fn learn_omp_context(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc {
            return;
        }
        let Some(reading) = omp_status::told(update) else {
            return;
        };
        let mut parts = reading.parts;
        parts.basis = chat::parts::Basis { session: Some(reading.session), model: Some(reading.model), ..self.chat.readout.basis() };
        parts.at = wall_ms();
        // The extension can be the first reading after restore. A category sum
        // or a rounded percentage is not a measured total.
        let reading = parts.total.zip(parts.window).filter(|_| parts.basis.fits(&self.chat.readout.basis()));
        self.window(out, chat::Event::ContextParts { parts: parts.bounded(), older: false });
        if let Some((used, size)) = reading
            && used > 0 && size > 0
            && self.chat.readout.shown().is_none()
            && self.chat.readout.parts().is_some_and(|held| held.snapshot.total == Some(used) && held.snapshot.window == Some(size))
        {
            self.window(out, chat::Event::Usage { used, size, cost: None });
        }
    }
}
