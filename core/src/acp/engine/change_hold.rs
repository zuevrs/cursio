//! A setting that the agent answered a change of with the OLD value, held at what the person chose until the agent says its own word
//! (`fix192_real_sweep_faults`, t3, b815).
//!
//! The first real sweep (2026-11-04, row 19) saw the chip of omp show the new model, the old one and the new one again after one choice, and read it so:
//! omp answers `session/set_config_option` for the model with the options as they were before the switch, and says the new value about 100 ms later in a
//! `config_option_update`. The engine tells what a person chose at once (`Engine::change`), then what the agent's answer says, then what its update says,
//! and a hold at the chosen value, between the answer and the update, was the cure. THAT READING DOES NOT HOLD for `omp --mode rpc`, which is what Cursio
//! starts (the tap of omp 18.14.0 of the same day, `fix197`, b829): omp answers `set_model` with the NEW model, but BEFORE its answer it says
//! `model_changed` (no model, only its type) and `thinking_level_changed`, and the bridge (`omp_rpc.rs`) told the engine the options out of its own
//! cache, which still had the old model, on each of them: four `settings` events for one choice (the chosen one, the old twice, the new one). The cure is
//! in the bridge (`options_may_lag`: while a change waits, the events teach it and tell the engine nothing), and with real omp this hold has nothing to
//! hold. It stays for an answer that does say the value it had before (no capture in this tree shows one, and none refutes it for omp's own `acp`
//! mode). Only a card that says so (`old_value_in_change_answer`, omp's) has its answer read this way; for every other agent the answer is what the
//! settings are, as it always was.
//!
//! The rules, which `src/acp/tests/change_held.rs` pins:
//! - only the setting that was changed is held, and only when the answer says the value it had BEFORE the change and not the one that was asked,
//!   and only when no newer change of it waits for its answer; every other setting that the answer says is learned at once;
//! - held, the setting is what the person chose in every `settings` event that `learn_settings` tells (the model's preset, which the card works
//!   out from the model, is worked out from the held one); the agent's word, the value that was asked or any other, ends the hold, and so does the
//!   next change of the setting (`set_current`);
//! - a hold has a time by the engine's own clock (no sleep anywhere, `Talk::later` in the tests). When it has run out and the agent has said
//!   nothing, the answer is believed, and the change goes back by the road a refused one goes (`changed`: the chip returns to what it was and the
//!   Thread says that it did not change). The tick lets go of a hold, a word of the agent never does, so a word that comes in the tick's gap is
//!   still read as a word.

use super::*;

/// A setting that is held at what a person chose, for the agent's own update to say it.
pub(super) struct ChangeHold {
    /// The session it was held in: a hold never reaches into the next session of an engine that began again.
    session: String,
    /// The setting's id.
    id: String,
    /// What the setting was before the change, and what the agent's answer still says.
    before: String,
    /// What the person chose, which is what the chip says while the setting is held.
    value: String,
    /// The engine's time at which the agent's answer is believed.
    until: Duration,
}

impl Engine {
    /// The agent answered `change` (which is no longer in `changes`) with `result`: a card that says its answers hold the old value holds the setting
    /// when this one does. A change that was taken back for want of an answer is told as late and never held: the Thread already said that it did
    /// not change.
    pub(super) fn hold_if_stale(&mut self, change: &Change, result: &Result<Value, Failure>) {
        let Ok(result) = result else {
            return;
        };
        let Some(within) = self.vendor().and_then(|card| card.acp_quirks.old_value_in_change_answer()) else {
            return;
        };
        let Some(session) = self.session.clone() else {
            return;
        };
        // The person has asked for another value since: the chip shows that one, and its own answer will say what the setting is.
        if self.changes.values().any(|other| other.id == change.id && !other.taken_back) {
            return;
        }
        let said = settings_of(result.get("configOptions"));
        let Some(setting) = said.iter().find(|setting| setting.id == change.id) else {
            return;
        };
        if setting.current != change.before || setting.current == change.value {
            return;
        }
        self.change_holds.retain(|hold| hold.id != change.id);
        self.change_holds.push(ChangeHold {
            session,
            id: change.id.clone(),
            before: change.before.clone(),
            value: change.value.clone(),
            until: self.now + within,
        });
    }

    /// The settings that the agent has just told, with the held ones kept at what the person chose. A hold ends when the agent says the value that
    /// was asked or any other than the old one: that is its word, and it is what the setting is.
    pub(super) fn keep_change_holds(&mut self, settings: &mut [chat::Setting]) {
        let session = self.session.clone();
        for hold in std::mem::take(&mut self.change_holds) {
            if session.as_deref() != Some(hold.session.as_str()) {
                continue;
            }
            let Some(setting) = settings.iter_mut().find(|setting| setting.id == hold.id) else {
                continue;
            };
            if setting.current != hold.before {
                continue;
            }
            setting.current.clone_from(&hold.value);
            self.change_holds.push(hold);
        }
    }

    /// The holds that have run out with no word of the agent: its answer is believed, and the change goes back as a refused one does.
    pub(super) fn release_change_holds(&mut self, out: &mut Vec<Out>) {
        let now = self.now;
        let (due, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.change_holds).into_iter().partition(|hold| now >= hold.until);
        self.change_holds = kept;
        for hold in due {
            if self.session.as_deref() != Some(hold.session.as_str()) {
                continue;
            }
            let failure = Failure { code: INTERNAL_ERROR, message: format!("{} still says {}", self.who, hold.before), data: None };
            self.changed(&hold.id, &hold.before, &hold.value, Err(failure), out);
        }
    }

    /// The setting's value is said by somebody now (a change of the person's, the agent's own update of its mode): no hold of it stands.
    pub(super) fn drop_change_hold(&mut self, id: &str) {
        self.change_holds.retain(|hold| hold.id != id);
    }
}
