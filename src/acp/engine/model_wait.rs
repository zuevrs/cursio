//! A model that was asked for at the start waits for the list that omp has not given yet (`fix209_manager_calls_and_starts`, item 5).
//!
//! `agent start omp --model X` (and the tool `agent_start` with `model`) puts `--model X` on the line of `cursio acp`, and the engine chooses it when the
//! session is up (`apply_initial_model`) out of the options that the session was opened with. omp's own protocol (`omp_rpc`) opens a session on
//! `get_state` and lists the models in `get_available_models`, which it answers when it is able to: within a second or two when it is well, later when
//! the providers that it asks are slow (the owner's router). Until then the options hold ONE model, the one omp is in, so a model that was asked for was
//! judged against a list that was not there yet, and a Thread that was up and ready ended with `model X is not offered by omp (offered: Y)`. The stand-in
//! of `src/acp/tests/slow_start.rs` found it: it answers `get_available_models` 8 seconds late.
//!
//! The bridge says what the engine cannot know (it sees only options): a session that it opens before omp has answered `get_available_models` carries
//! `modelsPending`, and the update that brings the list (or omp's refusal to give one) carries `modelsListed`. The rules, which `slow_start.rs` pins:
//! - nothing is waited for unless a model was asked for and the options do not hold it: a start with no `--model`, or with one that the options hold, is
//!   what it was, and `Hello { ready: true }` is told as soon as the session is, in every case;
//! - while a model waits, what is said goes to the queue and is shown waiting (as for a side, `hold_for_side`), so that the first turn never runs on
//!   the wrong model: the model is chosen first and the words go after it;
//! - when the list comes, the model is chosen out of it, or the Thread ends with the words that it always had, now with the whole list in them;
//! - a list that does not come ends the wait by the engine's own clock (`LIST_WITHIN`, no sleep anywhere: `Talk::later` in a test), and the model is
//!   judged by what there is, as it was before this file.

use super::*;

/// How long a model that was asked for waits for the list. omp answers it in about two seconds when it is well; 20 is for a Mac that is loaded and a
/// router that is slow, and past it the answer is not waited for any longer, for a Thread that waits for ever on a command that omp will not answer is
/// worse than the words that it ended with before.
const LIST_WITHIN: Duration = Duration::from_secs(20);

/// A model that was asked for and that the list does not hold yet.
pub(super) struct ModelWait {
    requested: String,
    /// The engine's time at which the list is not waited for any longer.
    until: Duration,
}

impl Engine {
    /// What the bridge says of the list in the options that it tells: `modelsPending` when the session is opened before the list is known, and
    /// `modelsListed` in the update that brings it.
    pub(super) fn learn_models_flags(&mut self, said: &Value) {
        if said.get("modelsPending").and_then(Value::as_bool) == Some(true) {
            self.models_pending = true;
        }
        if said.get("modelsListed").and_then(Value::as_bool) == Some(true) {
            self.models_pending = false;
        }
    }

    /// The model that was asked for is not in the options, and the list is on its way: it waits for it. False where there is nothing to wait for (the
    /// agent has said all it lists, or never said that it had more).
    pub(super) fn wait_for_models(&mut self, requested: &str) -> bool {
        if !self.models_pending {
            return false;
        }
        self.model_wait = Some(ModelWait { requested: requested.to_string(), until: self.now + LIST_WITHIN });
        true
    }

    /// The list came (`learn_models_flags` says so, or its time is up): the model that waited is chosen out of it, or the Thread ends saying that it is
    /// not offered, and what was said while it waited goes on its way after the choice.
    pub(super) fn models_came(&mut self, out: &mut Vec<Out>) {
        if self.models_pending {
            return;
        }
        let Some(wait) = self.model_wait.take() else {
            return;
        };
        if self.choose_initial_model(&wait.requested, out) && self.phase == Phase::Idle {
            self.next(out);
        }
    }

    /// The tick lets go of a model that has waited for the list past its time: the list is taken as the one that there is.
    pub(super) fn model_wait_tick(&mut self, out: &mut Vec<Out>) {
        if self.model_wait.as_ref().is_some_and(|wait| self.now >= wait.until) {
            self.models_pending = false;
            self.models_came(out);
        }
    }
}
