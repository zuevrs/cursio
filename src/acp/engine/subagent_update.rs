//! A helper told in the standard form of subagent sessions (the protocol's draft, b1518): the agent says that it made a child session and owns it, with
//! `subagent_update` sent on the session that the child is a child of, before any word of the child. Codex's adapter (`codex-acp` 2.6.0) speaks it to a client
//! that says `subagents` in `initialize`, which is every client whose card does not keep it back (`says_subagents`). The first update that names a session that is
//! not known announces the child, with its `title` (a name that the adapter takes from the agent's path) and its `description` (its role); the ones after it carry
//! what changed and leave out what did not: `state` (`running`, `idle` with how the last work ended, `requires_action`, `unknown`) and `capabilities`, which nothing here uses.
//! A stop for a fault may carry the error (`ErrorStopReason`, SDK 2.12.0), and the card that failed says its words (`fault_lines`).
//!
//! The child's own calls were always read: they come on its session, and `Engine::updated` puts each under the id of that session (`parentToolCallId`). What was
//! missing was the call that they are steps of. With no card to nest in, a person saw a helper's commands among the parent's own rows with nothing to say whose they
//! were, and the roster and the rail had no helper. The card is a call of the kind `subagent` whose id is the child's session id, as the card of a helper of the other
//! contracts is (`subagent_spawned`): `chat_tools::Tree` nests a step under the call that its `parent` names, and a helper's helper under the helper's card.

use super::*;

/// The most characters of a child's role that a chip of its card says (the same bound as the kind of child that a call says, `child::agent_of`).
const MOST_ROLE: usize = 40;

/// The most characters of the name of the model that a child runs.
const MOST_MODEL: usize = 200;

/// Where a child is, as the `state` of an update says it, for the roster and its card: `running` and `requires_action` (the question has a card of its
/// own) are at work, `idle` is done for now and how its last work ended is told by its `stopReason` where the agent says one. Nothing for `unknown`, a state of a
/// kind that is not known, or none at all: what is known of the child stays.
fn status_of(state: &Value) -> Option<plan::AgentStatus> {
    Some(match text(state, "state")? {
        "running" | "requires_action" => plan::AgentStatus::Running,
        "idle" => match text(state, "stopReason") {
            Some("cancelled") => plan::AgentStatus::Aborted,
            Some("error" | "refusal" | "max_tokens" | "max_turn_requests") => plan::AgentStatus::Failed,
            _ => plan::AgentStatus::Completed,
        },
        _ => return None,
    })
}

/// What a helper that stopped on a fault says failed (`ErrorStopReason`, ACP of SDK 2.12.0: the `error` that comes beside `stopReason: "error"` is a JSON-RPC error, and agents are asked to
/// send it): the lines of its `message`, each plain and short (`wire::tidy`), as many as a card keeps, so that the card that failed says why as the row of any call that failed does. Nothing
/// where the stop is not an error, or the agent left its words out.
fn fault_lines(state: &Value) -> Vec<Detail> {
    if text(state, "state") != Some("idle") || text(state, "stopReason") != Some("error") {
        return Vec::new();
    }
    let message = state.get("error").and_then(|error| text(error, "message")).unwrap_or_default();
    super::super::transcript::cap(message.lines().filter_map(|line| crate::wire::tidy(line, MOST_LINE)).map(Detail::Output).collect())
}

impl Engine {
    /// What a child session says of its own options: the model it runs, and nothing else of them. Codex's adapter sends it as a `config_option_update` on the child's session
    /// after it announced the child, and again when the model is learnt better (`reportModel`). The options of a child are never the Thread's own (`learn_settings`), so the
    /// rest of them is left, as the words and thoughts of a child are.
    pub(super) fn child_model(&mut self, child: &str, update: &Value, out: &mut Vec<Out>) {
        let Some(model) = settings_of(update.get("configOptions")).into_iter().find(|setting| setting.category == "model" || setting.id == "model") else {
            return;
        };
        if self.chat.roster.runs_model(child, &cut(&model.current, MOST_MODEL)) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
    }

    /// A `subagent_update` that `update` is. `from` is the child's session that said it, where that is a helper's helper; none where the Thread's own did.
    pub(super) fn subagent_update(&mut self, update: &Value, from: Option<&str>, out: &mut Vec<Out>) {
        let Some(id) = text(update, "sessionId").map(str::trim).filter(|id| !id.is_empty()) else {
            return;
        };
        // A session that is said to be its own child, or the child of the child that says so, is not a helper.
        if Some(id) == self.session.as_deref() || Some(id) == from {
            return;
        }
        let known = self.chat.roster.agents().iter().find(|agent| agent.id == id).cloned();
        let said = |key: &str| text(update, key).map(str::trim).filter(|word| !word.is_empty());
        // What an update leaves out is what it said before: the first line of the role is the kind of helper, the title is its name.
        let role = said("description").and_then(|words| words.lines().map(str::trim).find(|line| !line.is_empty())).map(|line| cut(line, MOST_ROLE));
        let agent = role.or_else(|| known.as_ref().map(|known| known.agent.clone()).filter(|agent| agent != "subagent"));
        let title = said("title")
            .map(|title| cut(title, MOST_LINE))
            .or_else(|| known.as_ref().map(|known| known.description.clone()).filter(|title| !title.is_empty()))
            .or_else(|| agent.clone())
            .unwrap_or_else(|| "Subagent".to_string());
        let status = update.get("state").and_then(status_of).or_else(|| known.as_ref().map(|known| known.status)).unwrap_or(plan::AgentStatus::Running);
        // Over dsh's SDK a helper runs apart from the turn that began it and says its own end (`subagent.finished`, which wakes the agent: `dsh_sdk::signals`), as the helper of dsh's ACP profile does
        // (`held_helpers.rs`): so the roster has it running apart, the parent's turn ends done for now and not done while it works, and the Thread keeps its card at work. Where an agent's helpers say
        // nothing of how they run (Codex's adapter) the row is as it always was.
        let sub = plan::Subagent {
            id: id.to_string(),
            agent: agent.clone().unwrap_or_else(|| "subagent".to_string()),
            description: title.clone(),
            task: title.clone(),
            status,
            detached: self.on_sdk_bridge(),
            ..plan::Subagent::default()
        };
        if self.chat.roster.told_by_task(id, vec![sub]) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        // The card is made by the update that announces the child, and again by the one that sets it to work after its end: the card that its end closed may
        // belong to a turn before (the window looks for a card in the turn that goes on), and in this turn the card is told again, which changes nothing in it.
        // The update that says it is over closes it once.
        let over = status.is_over();
        if known.is_none() || (!over && known.as_ref().is_some_and(|known| known.status.is_over())) {
            let (parent, kind) = (from.map(str::to_string), child::KIND.to_string());
            self.show(Draw::Began { id: id.to_string(), title: title.clone(), kind, parent, agent: agent.clone(), args: None }, out);
        }
        if over && !known.as_ref().is_some_and(|known| known.status.is_over()) {
            let ok = status != plan::AgentStatus::Failed;
            let details = update.get("state").map(fault_lines).unwrap_or_default();
            self.show(Draw::Ended { id: id.to_string(), title: title.clone(), ok, details, printed: None }, out);
        }
        // What a session that is read back says of its helpers is what happened, not news: the rail is told of the ones that are at work now.
        if !self.is_replaying() {
            let note = crate::wire::SubagentNote { id: id.to_string(), name: agent, task: Some(title.clone()), activity: (!over).then_some(title), done: over };
            self.tell(Told { subagent: Some(note), ..Told::default() }, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The states that the adapter says, and the roster's word for each: a stop that is a fault is a failure, and what a state does not say stays as it was.
    #[test]
    fn a_state_is_read_as_where_the_child_is() {
        let status = |state: Value| status_of(&state);
        assert_eq!(status(json!({"state": "running"})), Some(plan::AgentStatus::Running));
        assert_eq!(status(json!({"state": "requires_action", "reason": "approval"})), Some(plan::AgentStatus::Running));
        assert_eq!(status(json!({"state": "idle"})), Some(plan::AgentStatus::Completed));
        assert_eq!(status(json!({"state": "idle", "stopReason": "end_turn"})), Some(plan::AgentStatus::Completed));
        assert_eq!(status(json!({"state": "idle", "stopReason": "cancelled"})), Some(plan::AgentStatus::Aborted));
        for fault in ["error", "refusal", "max_tokens", "max_turn_requests"] {
            assert_eq!(status(json!({"state": "idle", "stopReason": fault})), Some(plan::AgentStatus::Failed), "{fault}");
        }
        assert_eq!(status(json!({"state": "idle", "stopReason": "a_reason_nobody_knows"})), Some(plan::AgentStatus::Completed));
        for none in [json!({"state": "unknown"}), json!({"state": "something_new"}), json!({}), json!(null), json!("running")] {
            assert_eq!(status(none.clone()), None, "{none}");
        }
    }
}
