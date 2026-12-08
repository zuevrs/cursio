//! The helpers of the Thread's agent (`subagent.started` and `subagent.finished`) as the helper events that the engine reads: the standard form of subagent sessions (`subagent_update`), which
//! makes the helper's card in the Thread, its row in the roster that the Agents chip and the Subagents view are drawn from, and its end.
//!
//! What the wire tells of a helper is little: `subagent.started` names the session that began it and the child's session (`parentSessionId`, `childSessionId`), and `subagent.finished` how the run
//! ended (`status`, `stopReason`) and the last words of the child. Its NAME and what it was ASKED are in the call of the `subagent` tool that began it (`name`, which the tool says defaults to
//! `agent-1`, `agent-2`..., and the words of the task) and in the first message of the child's own session, which the stream carries too (`session.event` is "every session in the runtime"). The
//! call comes first in the parent's log, so the helper that starts is the one of the oldest call that no helper has been taken for.
//!
//! Only runs INSIDE the program are told: its pages say that `subagent.finished` is sent for an in-process run and "remote runs are not reported" (a helper that a Codex, a Claude Code, an ACP
//! agent or a second dsh runs for it). A helper that starts and never ends may be at work, or may be one of those, and nothing on the wire tells them apart, so the Thread is told once, in the
//! words below, that this list is the helpers of dsh's own process.
//!
//! Reading ONE helper is here too (`read_child`): the words and the calls of a helper's own session, as the updates of that session, which the engine puts in the helper's card.
//!
//! What is NOT here, on purpose: a helper's Stop and a word sent to it. The server has no cancel for one helper and no way in for a word to a child (its pages have neither), so the card of a helper says no
//! `cancel` capability, no button of Stop is drawn, and the person asks the agent in words (`VendorAcpQuirks::helper_asks`).

use super::*;
use std::collections::VecDeque;

/// The most calls that wait for the helper that they began, and the most helpers kept in mind; past either the oldest goes.
const MOST: usize = 64;

/// The most events of one helper's own session that are read for its words and calls: a helper that never stops, or a stream made to flood, is given up past it. The card has its own bounds (a helper's
/// rows, a turn's calls); this one is for what the bridge keeps for each helper meanwhile.
pub(super) const MOST_READ: usize = 4000;

/// The most characters of what a helper was asked that stand for its name in a note, where the call that began it named none.
const MOST_NAME: usize = 40;

/// The first of what the task of a call says, as the line of what the helper was asked: the fields that the tool's own page and the common ones name, the first that has words.
const ASKED_KEYS: [&str; 6] = ["prompt", "task", "message", "instructions", "description", "objective"];

/// A call of the `subagent` tool that no helper was taken for yet.
struct Called {
    call: String,
    name: Option<String>,
    asked: Option<String>,
}

/// What is known of a helper.
struct Known {
    title: Option<String>,
    asked: Option<String>,
    ended: bool,
    /// The helper's own reading of its events (`read_child`): which of its calls were told, so that a call is told once and its result ends it. It is never the Thread's.
    reads: super::events::Tracker,
    /// How many of its events were read, for the bound.
    read: usize,
}

/// The helpers of the root session, as the bridge keeps them.
#[derive(Default)]
pub(super) struct Helpers {
    calls: VecDeque<Called>,
    known: HashMap<String, Known>,
    order: VecDeque<String>,
    told_limit: bool,
}

/// The words that say that the list holds the helpers of the program's own process.
fn limit_words() -> String {
    tr!("dsh lists the subagents that run inside its own process. A subagent that runs somewhere else is not listed, and its end is not told.").to_string()
}

fn first_line(words: &str) -> Option<String> {
    words.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string)
}

impl Helpers {
    /// How many helpers began and have not ended.
    #[cfg(test)]
    pub(super) fn running(&self) -> usize {
        self.known.values().filter(|helper| !helper.ended).count()
    }

    /// The names of those that are at work, for the word that a Stop says before it ends them.
    pub(super) fn names(&self) -> Vec<String> {
        self.order.iter().filter_map(|child| self.known.get(child).filter(|helper| !helper.ended)).map(|helper| helper.title.clone().unwrap_or_else(|| tr!("a subagent").to_string())).collect()
    }

    /// What the helper that has the session `child` is called, for a note that names it: its name where the call that began it gave one, else what it was asked, cut short. A session that is no known helper's has no name.
    pub(super) fn name_of(&self, child: &str) -> Option<String> {
        let helper = self.known.get(child)?;
        helper.title.clone().or_else(|| helper.asked.as_deref().map(|asked| cut(asked, MOST_NAME)))
    }

    /// A call of the `subagent` tool: what it names and what it asks, kept for the helper that comes of it.
    pub(super) fn called(&mut self, call: &str, input: &Value) {
        let name = text(input, "name").map(str::trim).filter(|name| !name.is_empty()).map(str::to_string);
        let asked = ASKED_KEYS.iter().find_map(|key| text(input, key).and_then(first_line));
        if self.calls.len() >= MOST {
            self.calls.pop_front();
        }
        self.calls.push_back(Called { call: call.to_string(), name, asked });
    }

    /// The result of a call of the `subagent` tool. A helper that came of the call began before its result and took the call out of the line. A call that is still in the line was refused or failed and began
    /// no helper: left there, it would give its name and its task to the next helper, and every helper after that would get the call before its own, for the rest of the Thread.
    pub(super) fn call_over(&mut self, call: &str) {
        self.calls.retain(|waiting| waiting.call != call);
    }

    /// `subagent.started`: the helper of the root session `root` that has the session `child`. A helper of a helper (its parent is another session), one with no child named, and one that is known are
    /// left alone: the card is made once. The first helper of a Thread is told with the words that say whose helpers these are.
    pub(super) fn began(&mut self, root: &str, started: &Value) -> Vec<Value> {
        let (Some(parent), Some(child)) = (text(started, "parentSessionId"), text(started, "childSessionId")) else { return Vec::new() };
        if parent != root || child.is_empty() || child == root || self.known.contains_key(child) {
            return Vec::new();
        }
        let called = self.calls.pop_front();
        let (title, asked) = called.map_or((None, None), |called| (called.name, called.asked));
        if self.order.len() >= MOST
            && let Some(oldest) = self.order.pop_front()
        {
            self.known.remove(&oldest);
        }
        self.order.push_back(child.to_string());
        self.known.insert(child.to_string(), Known { title: title.clone(), asked: asked.clone(), ended: false, reads: super::events::Tracker::default(), read: 0 });
        let mut updates = Vec::new();
        if !self.told_limit {
            self.told_limit = true;
            updates.push(json!({"sessionUpdate": "notice", "level": "info", "message": limit_words()}));
        }
        updates.push(announcement(child, title.as_deref(), asked.as_deref(), json!({"state": "running"})));
        updates
    }

    /// The first message of a helper's own session says what it was asked, where no call said it: the line goes to the helper's row. Nothing for a session that is no helper's, or one whose
    /// words are known.
    pub(super) fn heard_child(&mut self, child: &str, event: &Value) -> Vec<Value> {
        if text(event, "type") != Some("user/message") {
            return Vec::new();
        }
        let Some(helper) = self.known.get_mut(child).filter(|helper| helper.asked.is_none()) else { return Vec::new() };
        let data = event.get("data").unwrap_or(&Value::Null);
        let message = data.get("message").unwrap_or(data);
        let words = match message.get("content") {
            Some(Value::String(words)) => first_line(words),
            Some(Value::Array(blocks)) => blocks.iter().filter(|block| text(block, "type") == Some("text")).find_map(|block| text(block, "text").and_then(first_line)),
            _ => None,
        };
        let Some(asked) = words else { return Vec::new() };
        helper.asked = Some(asked.clone());
        vec![json!({"sessionUpdate": "subagent_update", "sessionId": child, "description": asked})]
    }

    /// What a helper's own session says and does, which is what a person reads of it in its card: the words of each of its steps and its thoughts, each call that it makes and what the call came to. They are
    /// the updates of ACP that the Thread's own session gets for the same events (`Tracker`, one for each helper, so that a call is told once and its result ends it), and are told as updates of the HELPER's
    /// session, which is how the engine reads a helper's words and puts a helper's calls under its card. Only these three kinds of event are read, and of what they make only the words, the thoughts and the
    /// calls: what else a helper's session logs (its title, its task list, its mode, its compactions, its goal, how much of its context it used, the end of its turn) is the helper's own and is never the Thread's.
    /// A session that is no known helper's has nothing read, and a helper has its bound (`MOST_READ`).
    pub(super) fn read_child(&mut self, child: &str, event: &Value) -> Vec<Value> {
        if !matches!(text(event, "type"), Some("assistant/message" | "tool/call" | "tool/result")) {
            return Vec::new();
        }
        let Some(helper) = self.known.get_mut(child) else { return Vec::new() };
        if helper.read >= MOST_READ {
            return Vec::new();
        }
        helper.read += 1;
        let told = |update: &Value| matches!(text(update, "sessionUpdate"), Some("agent_message_chunk" | "agent_thought_chunk" | "tool_call" | "tool_call_update"));
        helper.reads.hear(event).updates.into_iter().filter(told).collect()
    }

    /// `subagent.finished`: how the run ended. A helper that was never seen to begin is told as beginning and ending, so that its row is never an end with no beginning.
    pub(super) fn ended(&mut self, root: &str, finished: &Value) -> Vec<Value> {
        let (Some(parent), Some(child)) = (text(finished, "parentSessionId"), text(finished, "childSessionId")) else { return Vec::new() };
        if parent != root || child.is_empty() || child == root {
            return Vec::new();
        }
        let mut updates = Vec::new();
        if !self.known.contains_key(child) {
            let start = json!({"parentSessionId": parent, "childSessionId": child});
            updates.extend(self.began(root, &start));
        }
        let Some(helper) = self.known.get_mut(child) else { return updates };
        if helper.ended {
            return updates;
        }
        helper.ended = true;
        updates.push(json!({"sessionUpdate": "subagent_update", "sessionId": child, "state": state_of(finished)}));
        updates
    }

    /// Every helper at work is over: the process that ran them is gone (a Stop), and nothing will ever say it. Each is told as stopped, so that no row of the roster stays at work.
    pub(super) fn all_stopped(&mut self) -> Vec<Value> {
        let mut updates = Vec::new();
        for child in &self.order {
            if let Some(helper) = self.known.get_mut(child).filter(|helper| !helper.ended) {
                helper.ended = true;
                updates.push(json!({"sessionUpdate": "subagent_update", "sessionId": child, "state": {"state": "idle", "stopReason": "cancelled"}}));
            }
        }
        updates
    }
}

/// The update that announces a helper: its name, what it was asked (the engine takes the first line as the kind of helper that the chip says), no capability (nothing of it can be stopped
/// or told), and where it is.
fn announcement(child: &str, title: Option<&str>, asked: Option<&str>, state: Value) -> Value {
    let mut update = json!({"sessionUpdate": "subagent_update", "sessionId": child, "capabilities": {}, "state": state});
    if let Some(title) = title {
        update["title"] = json!(title);
    }
    if let Some(asked) = asked {
        update["description"] = json!(asked);
    }
    update
}

/// The state that a finished run is, in the words of ACP's: a run that was accepted ended its turn, one that was cut short by the model's ceiling or by a cancellation says so, and one that
/// failed carries the reason as its error (the roster reads `error` as a failure and the card says the words).
fn state_of(finished: &Value) -> Value {
    let reason = text(finished, "stopReason").unwrap_or_default();
    let cancelled = ["abort", "cancel", "interrupt"].iter().any(|word| reason.contains(word));
    if text(finished, "status") == Some("error") {
        let message = if reason.is_empty() { tr!("the subagent failed").to_string() } else { cut(reason, 300) };
        return json!({"state": "idle", "stopReason": if cancelled { "cancelled" } else { "error" }, "error": {"code": -32603, "message": message}});
    }
    let stop = if cancelled {
        "cancelled"
    } else if reason.contains("max") && reason.contains("token") {
        "max_tokens"
    } else {
        "end_turn"
    };
    json!({"state": "idle", "stopReason": stop})
}
