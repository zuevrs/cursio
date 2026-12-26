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
//!
//! The same hold serves a level of effort that the model that is being changed to may offer and the model that the agent is in now does not (Droid's own words for its model: `Changing
//! this may also change the available Reasoning Effort options`). A start by a profile (`--model B --effort max`) asks for the model, and the list of efforts that the agent says is
//! still the one of the model it began in until the model's answer brings the new `configOptions`: judged against that list, `max` was left out with `does not offer`, and the Thread began
//! at the agent's own level. Now the effort waits for the answer (`defer_for_model`), is judged against the list that the answer brings, and is asked before the first turn
//! (`next` waits while the hold stands, as it does for the list of omp). The rules, which `src/acp/tests/effort_after_model.rs` pins:
//! - even a shared effort waits: the model switch may reset it, including when it was already current;
//! - an answer that says no options (Gemini's `{}` for its model is one) tells nothing of the levels of the new model, so what waited is judged against the list there is, and the
//!   Thread says only what it knows: the chip shows the model that was chosen, as it always did, and no level that nobody offered;
//! - a refusal of the model, or no answer within `CHANGE_WITHIN`, is judged the same way, against the list of the model that the agent is still in, and the chip is back on it (`changed`);
//! - the choices of a Thread that is woken (`change_again`) or begun again on another account (`change_shown`) wait in the same way: the model is asked first, and the level after the
//!   answer, if the new list holds it;
//! - what the person picks while a choice waits is the later word (`drop_overtaken_words`): a level picked for the setting that a choice waits for is asked at once and the older choice is let go of,
//!   and so is every choice that waited when a model other than the one the chips show is picked; the first message still goes only when the model has answered, as it did;
//! - a new session does not answer what was asked of the one that was left (`drop_waiting`), so nothing waits across it.

use super::*;

/// How long a model that was asked for waits for the list. omp answers it in about two seconds when it is well; 20 is for a Mac that is loaded and a
/// router that is slow, and past it the answer is not waited for any longer, for a Thread that waits for ever on a command that omp will not answer is
/// worse than the words that it ended with before.
const LIST_WITHIN: Duration = Duration::from_secs(20);

/// What a hold on the first turn waits for.
enum Waits {
    /// A model that was asked for and that the list does not hold yet.
    List { requested: String, later: Vec<Later> },
    /// Choices that the list that is up does not hold, asked while the change of the model waits for its answer.
    Answer { later: Vec<Later> },
}

/// A choice that waits for the answer to the change of the model.
pub(super) enum Later {
    /// The effort that a profile asked for at the start (`--effort`): judged as at the start, with its one quiet line if it is not offered.
    Effort(String),
    /// A choice that a Thread had and asks again of the agent that came back: asked if the list that the answer brings holds it, and let go of if not.
    Setting { id: String, value: String },
}

impl Later {
    /// Whether this choice, asked later than `held`, is a word for the same setting: the later word is the one that stands.
    fn replaces(&self, held: &Later) -> bool {
        match (self, held) {
            (Later::Effort(_), Later::Effort(_)) => true,
            (Later::Setting { id, .. }, Later::Setting { id: held, .. }) => id == held,
            _ => false,
        }
    }
}

/// What waits for a list or an answer before the first turn goes.
pub(super) struct ModelWait {
    what: Waits,
    /// The engine's time at which the list, or the answer, is not waited for any longer.
    until: Duration,
}

/// Whether a setting is the effort of a start by a profile: what `--effort` is asked for.
pub(super) fn is_effort(setting: &chat::Setting) -> bool {
    setting.category == "thought_level" || setting.id == "thought_level"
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
        self.model_wait = Some(ModelWait { what: Waits::List { requested: requested.to_string(), later: Vec::new() }, until: self.now + LIST_WITHIN });
        true
    }

    /// The list came (`learn_models_flags` says so, or its time is up): the model that waited is chosen out of it, or the Thread ends saying that it is
    /// not offered, and what was said while it waited goes on its way after the choice.
    pub(super) fn models_came(&mut self, out: &mut Vec<Out>) {
        if self.models_pending {
            return;
        }
        // What waits for the answer to a change is not a list that is on its way (`settle_after_model`).
        let Some(ModelWait { what: Waits::List { requested, later }, .. }) = self.model_wait.take_if(|wait| matches!(wait.what, Waits::List { .. })) else {
            return;
        };
        if !self.choose_initial_model(&requested, out) {
            return;
        }
        for choice in later {
            self.defer_for_model(choice);
        }
        if self.model_wait.is_none() && self.phase == Phase::Idle {
            self.next(out);
        }
    }

    /// The tick lets go of a model that has waited for the list past its time: the list is taken as the one that there is. What waits for the answer to a change of the
    /// model past its time (the change itself is taken back by the same tick, before this, which settles it: this is for a wait that nothing will end) is judged by what there is.
    pub(super) fn model_wait_tick(&mut self, out: &mut Vec<Out>) {
        let Some(listing) = self.model_wait.as_ref().filter(|wait| self.now >= wait.until).map(|wait| matches!(wait.what, Waits::List { .. })) else {
            return;
        };
        if listing {
            self.models_pending = false;
            self.models_came(out);
        } else {
            self.settle_after_model(out);
        }
    }

    /// Whether the answer to a change of the model is on its way: the model of the settings is asked for and the agent has not said yet. Nothing waits for it while a list of
    /// models is waited for (omp's), which is the other hold.
    pub(super) fn model_answer_awaited(&self) -> bool {
        !self.model_list_awaited() && self.model_change_waits()
    }

    pub(super) fn model_list_awaited(&self) -> bool {
        matches!(self.model_wait, Some(ModelWait { what: Waits::List { .. }, .. }))
    }

    /// Whether a change of the model that the agent has not answered is waiting (a change that was taken back for want of an answer is not).
    fn model_change_waits(&self) -> bool {
        self.changes.values().any(|change| !change.taken_back && self.is_model_setting(&change.id))
    }

    /// Whether `id` is the id of the model among the settings that the agent lists.
    fn is_model_setting(&self, id: &str) -> bool {
        self.settings.iter().any(|setting| setting.id == id && (setting.id == "model" || setting.category == "model"))
    }

    /// A choice that the list that is up does not hold waits for the answer to the change of the model that was asked (`model_answer_awaited` says that one is on its way): the list
    /// that the answer brings is the one it is judged against. The later word for the same setting is the one that stands.
    pub(super) fn defer_for_model(&mut self, choice: Later) {
        let until = self.now + CHANGE_WITHIN;
        let wait = self.model_wait.get_or_insert(ModelWait { what: Waits::Answer { later: Vec::new() }, until });
        let later = match &mut wait.what {
            Waits::List { later, .. } | Waits::Answer { later } => later,
        };
        later.retain(|held| !choice.replaces(held));
        later.push(choice);
    }

    /// The person picked `value` for `id` while choices wait for the answer to the change of the model. That pick is a later word than the choices, which were made before it: a choice for
    /// the same setting is let go of, for the level that it holds would be asked after the pick and undo it, and the chip would say a level that the person had moved off. A model other than
    /// the one that the chips show is not the model that the waiting choices were for, so a pick of one lets every one of them go; a pick of the model that they show, or of any other setting,
    /// leaves them. A value that the list does not hold is no pick that is asked (`change`), and leaves them too. The wait itself stands until the model has answered, so the first message goes where it did.
    pub(super) fn drop_overtaken_words(&mut self, id: &str, value: &str) {
        if self.model_wait.is_none() || !self.holds(id, value) {
            return;
        }
        let is_level = self.settings.iter().any(|setting| setting.id == id && is_effort(setting));
        let other_model = self.is_model_setting(id) && self.settings.iter().any(|setting| setting.id == id && setting.current != value);
        if let Some(wait) = &mut self.model_wait {
            let later = match &mut wait.what {
                Waits::List { later, .. } | Waits::Answer { later } => later,
            };
            later.retain(|held| match held {
                Later::Effort(_) => !(is_level || other_model),
                Later::Setting { id: held, .. } => held != id && !other_model,
            });
        }
    }

    /// Whether the settings that the agent lists now hold `value` for `id`.
    fn holds(&self, id: &str, value: &str) -> bool {
        self.settings.iter().any(|setting| setting.id == id && setting.choices.iter().any(|choice| choice.value == value))
    }

    /// Whether a value for `id` that the list does not hold may be one of the model that is being changed to: `id` is not the model, and the answer to the change of the model is on its way.
    fn waits_for_levels(&self, id: &str) -> bool {
        !self.is_model_setting(id) && self.model_answer_awaited()
    }

    /// Restore effort after the model even when both models offer the same levels.
    /// A saved id is never a display name on another provider.
    pub(super) fn change_again(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        if self.is_model_setting(id) && !self.holds(id, value) {
            self.model_not_asked(value, false, out);
            return;
        }
        if self.waits_for_levels(id) && (!self.holds(id, value) || self.settings.iter().any(|setting| setting.id == id && is_effort(setting))) {
            self.defer_for_model(Later::Setting { id: id.to_string(), value: value.to_string() });
            return;
        }
        self.change(id, value, out);
    }

    /// A choice that the chips of the session that was left showed, asked of the agent that was begun again on another account: as `change_again`, except that a value that nothing
    /// offers is let go of with no word (an account that has not the model of the other keeps its own).
    pub(super) fn change_shown(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        if self.holds(id, value) || self.waits_for_levels(id) {
            self.change_again(id, value, out);
        }
    }

    /// A change of `id` was answered, or refused, or taken back: where it is the model and no other change of the model waits, what waited for it is judged against the list that the
    /// agent says now.
    pub(super) fn after_model_answered(&mut self, id: &str, out: &mut Vec<Out>) {
        if matches!(self.model_wait, Some(ModelWait { what: Waits::Answer { .. }, .. })) && self.is_model_setting(id) && !self.model_change_waits() {
            self.settle_after_model(out);
        }
    }

    /// What waited for the answer to the change of the model is judged against the list that the agent says now, and then asked or left out: the effort of a profile as at the
    /// start (with its one quiet line, told here since the `Hello` has been), a choice of the Thread's by whether the list holds it. What waited for the first turn goes after that.
    fn settle_after_model(&mut self, out: &mut Vec<Out>) {
        let Some(ModelWait { what: Waits::Answer { later }, .. }) = self.model_wait.take_if(|wait| matches!(wait.what, Waits::Answer { .. })) else {
            return;
        };
        for choice in later {
            match choice {
                Later::Effort(requested) => {
                    self.apply_initial_choice(Some(requested), "effort", false, is_effort, out);
                    self.tell_effort_note(out);
                }
                Later::Setting { id, value } => {
                    if self.holds(&id, &value) {
                        self.change(&id, &value, out);
                    }
                }
            }
        }
        if self.model_wait.is_none() && self.phase == Phase::Idle {
            self.next(out);
        }
    }

    /// A session that is made again does not answer what was asked of the one that was left (`changes` is cleared): what waited for such an answer is let go of with it.
    pub(super) fn drop_waiting(&mut self) {
        self.model_wait = None;
        self.models_pending = false;
    }

    /// The line that says an effort was left out (`effort_note`), told as a quiet note.
    pub(super) fn tell_effort_note(&mut self, out: &mut Vec<Out>) {
        if let Some(words) = self.effort_note.take() {
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
    }
}
