//! The questions that a plugin asks a person (`ui.input`, `ui.pick`, b2918): the host's side.
//!
//! A question is one request that waits a long while for its answer, and the engine is where the rules of the waiting live, so that they hold whatever backend asks the windows:
//!
//! - ONE question is open in the whole host. A plugin that asks while any question is open (its own, or another plugin's) is answered `busy` at once, and decides for itself what to do.
//! - The windows are asked through `EngineEffect::PromptOpen` and the backend says at once whether there is anyone to ask (`no_client`, `unsupported`). The answer comes later, from a window,
//!   as `Engine::prompt_answered`; the question also ends when its `timeout` runs out (`tick`), when the person closes it, and when the plugin that asked is stopped (`stop_slot`).
//! - While a person is being asked the plugin's own clock stops. A command that asks for an argument is a request of the host's that the plugin answers when it has the argument, and a person
//!   takes far longer than the two seconds that a command is given (and than the five that the window that pressed it waits): so the command that is waiting when the plugin asks is told to the
//!   window as done, and the deadlines of the plugin's other pending calls (a tool, a CLI call, a command pressed meanwhile) are not looked at while its question is open: each of them has its
//!   whole budget again from the moment the question ends.
//! - A plugin whose code runs in the window (Luau) cannot wait for a person, so it is answered `unsupported`. Its scenes and commands have no call that asks.
//! - What comes back is held to what was asked (`PromptSpec::answer`): an id that was not offered is never given to the plugin.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptReason, PromptSpec};

/// A question that a plugin asked and that no one has answered yet.
#[derive(Clone, Debug)]
pub struct OpenPrompt {
    /// The number that the windows know it by: from the host's own counter, so that no two questions have one.
    pub number: u64,
    /// The id of the plugin's request: the answer is the response to it.
    pub rpc: Value,
    pub spec: PromptSpec,
    /// When the question gives up.
    pub deadline: Instant,
}

impl Engine {
    /// A plugin's `ui.input` or `ui.pick`. Returns what `handle_local_call` returns: the question was taken (`Some(None)`: the response comes later), or the line that answers it at once.
    pub(super) fn prompt_asked(&mut self, id: &str, req_id: Option<Value>, spec: &PromptSpec, now: Instant, effects: &mut Vec<EngineEffect>) -> Option<Option<String>> {
        let (is_luau, run_id) = {
            let slot = self.slots.get(id)?;
            (slot.manifest.as_ref().is_ok_and(PluginManifest::is_luau), slot.run_id)
        };
        // A notification has no response to carry an answer, so there is nothing to ask for: it is taken, and nothing is asked.
        let Some(rpc) = req_id else {
            return Some(None);
        };
        let respond = |reason: PromptReason| Some(Some(RpcFrame::Response(RpcResponse::err(rpc.clone(), reason.word(), reason.sentence())).to_line()));
        if is_luau || run_id.is_none() {
            return respond(PromptReason::Unsupported);
        }
        if self.slots.values().any(|slot| slot.prompt.is_some()) {
            return respond(PromptReason::Busy);
        }
        let number = self.next_prompt;
        self.next_prompt += 1;
        let deadline = now + Duration::from_secs(spec.timeout.clamp(1, crate::plugin_proto::prompt::TIMEOUT_MOST));
        if let Some(slot) = self.slots.get_mut(id) {
            slot.prompt = Some(OpenPrompt { number, rpc, spec: spec.clone(), deadline });
            // The command that is being run is what asked (a command that wants an argument): the window that pressed it waits for the plugin for five seconds and a person takes longer, so it
            // is told that the command is on its way, and what the plugin says at the end of it is not told to anyone. Its response finds no command waiting and is let go.
            for (_, (req_token, _, _)) in std::mem::take(&mut slot.pending_commands) {
                effects.push(EngineEffect::CommandDone { req_token, result: Ok(CommandResult { ok: true, message: None }) });
            }
        }
        effects.push(EngineEffect::PromptOpen { plugin: id.to_string(), number, spec: spec.clone() });
        Some(None)
    }

    /// A window answered question `number` (the first of the windows that did, which the server decided). The plugin is answered with the result, or with the reason if the person closed the
    /// question or the answer did not fit. An answer to a question that is not open (it ended while the answer was on its way) is nothing.
    pub fn prompt_answered(&mut self, number: u64, answer: &PromptAnswer, now: Instant) -> Vec<EngineEffect> {
        let result = match self.open_prompt(number) {
            Some(open) => open.spec.answer(answer),
            None => return Vec::new(),
        };
        self.finish_prompt(number, result, false, now)
    }

    /// Question `number` could not be asked of anyone (`no_client`, `unsupported`) or ended for a reason of the server's: the plugin is answered with the reason and the windows, if any had it,
    /// are told to close it.
    pub fn prompt_unasked(&mut self, number: u64, reason: PromptReason, now: Instant) -> Vec<EngineEffect> {
        self.finish_prompt(number, Err(reason), true, now)
    }

    /// The questions whose time has run out: the plugin is answered `timeout` and the windows close theirs. Called by `tick`.
    pub(super) fn prompts_over(&mut self, now: Instant) -> Vec<EngineEffect> {
        let late: Vec<u64> = self.slots.values().filter_map(|slot| slot.prompt.as_ref()).filter(|open| now >= open.deadline).map(|open| open.number).collect();
        late.into_iter().flat_map(|number| self.finish_prompt(number, Err(PromptReason::Timeout), true, now)).collect()
    }

    /// Whether any plugin has a question open (what `busy` is answered by): what a test reads.
    #[cfg(test)]
    pub fn prompt_is_open(&self) -> bool {
        self.slots.values().any(|slot| slot.prompt.is_some())
    }

    /// The question `number`, while it is open.
    pub fn open_prompt(&self, number: u64) -> Option<&OpenPrompt> {
        self.slots.values().filter_map(|slot| slot.prompt.as_ref()).find(|open| open.number == number)
    }

    /// Ends question `number`: its plugin is answered, the calls that were waiting on the plugin have their whole budget again from `now`, and, when `close_windows`, the windows are told that it is over.
    fn finish_prompt(&mut self, number: u64, result: Result<Value, PromptReason>, close_windows: bool, now: Instant) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let fresh = now + self.budgets.call_timeout;
        let Some(slot) = self.slots.values_mut().find(|slot| slot.prompt.as_ref().is_some_and(|open| open.number == number)) else {
            return effects;
        };
        let Some(open) = slot.prompt.take() else {
            return effects;
        };
        if let Some(run_id) = slot.run_id {
            let response = match result {
                Ok(value) => RpcResponse::ok(open.rpc, value),
                Err(reason) => RpcResponse::err(open.rpc, reason.word(), reason.sentence()),
            };
            effects.push(EngineEffect::SendLine { id: slot.id.clone(), run_id, line: RpcFrame::Response(response).to_line() });
        }
        // The time that the person took was not the plugin's: what it was asked to do while it waited has the budget that it would have had if it had begun now. A command and a CLI call have the
        // host's, and a tool its own (`timeout_ms` of its entry), which is longer than the host's by up to half a minute.
        for call in slot.pending_commands.values_mut() {
            call.2 = fresh;
        }
        let tools: Vec<(String, Duration)> = slot
            .manifest
            .as_ref()
            .map(|manifest| manifest.tools.iter().map(|spec| (spec.name.clone(), Duration::from_millis(spec.timeout_ms.clamp(1, MAX_TOOL_TIMEOUT_MS)))).collect())
            .unwrap_or_default();
        for call in slot.pending_tools.values_mut() {
            call.2 = tools.iter().find(|(name, _)| *name == call.1).map_or(fresh, |(_, own)| now + *own);
        }
        for call in slot.pending_cli.values_mut() {
            call.2 = fresh;
        }
        if close_windows {
            effects.push(EngineEffect::PromptClose { number });
        }
        effects
    }
}
