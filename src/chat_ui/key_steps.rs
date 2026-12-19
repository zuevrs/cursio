//! The key that steps the mode of an agent from the field of the Thread (b3576; Cursor has it as its key for the mode): Shift-Tab asks the agent for the next mode of its list, going round to the
//! first after the last, and asks the agent as the menu does (`ChatView::set`), so what comes back is what the chips already take and the note in the Thread says it as the menu's pick would.
//!
//! Option-P, Option-T and Option-O do the same for the model, for how much it thinks and for fast mode (`step_model`, `step_thinking`, `switch_fast`): each asks the agent as the menu of the model does, and
//! is the Thread's only where the agent lists the thing, so that on any other the key types what the Option key types.
//!
//! Codex's own screen gives the same key to its collaboration mode (Default and Plan) and leaves the permission presets to its permissions page, so in a Codex Thread the key turns the plan on and off
//! (`step_mode`) and the presets are chosen from the menu.
//!
//! The key is the Thread's only where there is something to step: an agent that lists no mode leaves Shift-Tab to the window (it moves the keyboard back, as it did). For every agent, with modes or
//! none, the keyboard goes back from the field with Option-Shift-Tab (`field_back`, the row `chat-field-back` of the keymap). The mode that asks about
//! nothing (`ModeKind::FullAccess`) is never stepped into, so that a key that is pressed again and again, and without looking, never takes the questions away; it is taken from the menu only.

use super::*;
use crate::chat::setting_notes::{Called, WHAT_MODE, WHAT_MODEL, WHAT_THINKING};
use crate::vendors::{ModeKind, ModeLook};

/// The place that follows `at` in a list of `len`, going round, that `passed` does not say to pass over; none where there is no other place to go to (a list of one, or one in which all the others
/// are passed). Where no place is on (`at` is none) it is the first that is not passed. A place that is on and is passed over itself (the mode that asks about nothing, put there from the menu)
/// is stepped away from all the same.
pub(super) fn after(len: usize, at: Option<usize>, passed: impl Fn(usize) -> bool) -> Option<usize> {
    let first = at.map_or(0, |at| at + 1);
    (0..len).map(|step| (first + step) % len).find(|place| Some(*place) != at && !passed(*place))
}

/// Whether the mode that has this value asks about nothing (`ModeKind::FullAccess`), read as the menu of the mode reads its rows (`mode_rows::kind_of`): the card names the values of the `Mode` setting and, for an
/// agent whose mode is an option of its own (Hermes Agent's `edit_approval_policy`, Droid's `autonomy_level`), the values of that option under its id. The key is never stepped into such a mode.
pub(super) fn opens_everything(look: ModeLook, setting_id: &str, value: &str) -> bool {
    super::mode_rows::kind_of(look, setting_id, value) == Some(ModeKind::FullAccess)
}

/// What a key that steps a setting asks of the agent, worked out before it asks: the key does it (`take_step`), and `Explain a shortcut` asks whether it would, with nothing done.
pub(super) enum Step {
    /// The switch of the plan, where it is an option of its own beside the mode.
    Plan(super::access::PlanSwitch),
    /// The mode that follows, as the menu of the mode asks for it (`access_pick`).
    Mode { id: String, value: String, called: Called },
    /// Another setting that goes to its next value (`set`), with the note that the menu's pick leaves where it leaves one.
    Set { id: String, value: String, called: Option<Called> },
}

impl ChatView {
    /// Shift-Tab in the field: the mode that follows the one that is on in the agent's list. None where the agent lists no mode, or none but the one that is on: the key is for what it was before.
    pub(super) fn mode_step(&self, cx: &App) -> Option<Step> {
        let setup = self.setup_for_count(cx);
        // Where the plan is an option of its own beside the mode (Codex's collaboration mode), the key is the switch of the plan, as it is on the agent's own screen; a plan that is a value of the
        // mode itself (Claude's) is one of the values that the walk below goes through.
        if let Some(switch) = super::access::plan_of(&setup.who, &setup.footer, None).and_then(|plan| plan.plan).filter(|switch| !switch.in_mode) {
            return Some(Step::Plan(switch));
        }
        // omp's approval mode stands where a mode does, but a key that is pressed again and again, and without looking, never walks it: it is chosen from the menu.
        let control = setup.footer.mode.as_ref().filter(|control| control.id != omp_approval::ID)?;
        let look = super::mode_rows::look_of(&setup.who);
        let at = control.rows.iter().position(|row| row.current);
        let next = after(control.rows.len(), at, |place| opens_everything(look, &control.id, &control.rows[place].value))?;
        let row = &control.rows[next];
        Some(Step::Mode { id: control.id.clone(), value: row.value.clone(), called: Called { what: WHAT_MODE, title: row.title.clone() } })
    }

    /// Option-P in the field: the model that follows the one that is on in the agent's list, going round to the first after the last. None where the agent lists no model, or none but the one that is on,
    /// and the key is for what it was.
    pub(super) fn model_step(&self, cx: &App) -> Option<Step> {
        let setup = self.setup_for_count(cx);
        let control = setup.footer.model.as_ref()?;
        let at = control.rows.iter().position(|row| row.current);
        let next = after(control.rows.len(), at, |_| false)?;
        let row = &control.rows[next];
        Some(Step::Set { id: control.id.clone(), value: row.value.clone(), called: Some(Called { what: WHAT_MODEL, title: row.title.clone() }) })
    }

    /// Option-T in the field: the level of how much the agent thinks that follows the one that is on, going round. None where the agent lists none (a level that its own settings force has no list
    /// either) or has only the one that is on, and the key is for what it was.
    pub(super) fn thinking_step(&self, cx: &App) -> Option<Step> {
        let setup = self.setup_for_count(cx);
        let (control, id) = setup.footer.model.as_ref().and_then(|control| control.levels_id.clone().map(|id| (control, id)))?;
        let at = control.levels.iter().position(|row| row.current);
        let next = after(control.levels.len(), at, |_| false)?;
        let row = &control.levels[next];
        Some(Step::Set { id, value: row.value.clone(), called: Some(Called { what: WHAT_THINKING, title: row.label.clone() }) })
    }

    /// Option-O in the field: fast mode the other way, as the switch in the menu of the model does it (and with no note, as that row leaves none). None where the agent has no fast mode, and the key is
    /// for what it was.
    pub(super) fn fast_step(&self, cx: &App) -> Option<Step> {
        let setup = self.setup_for_count(cx);
        let switch = chat_offer::fast_switch(&setup.footer)?;
        let value = if switch.on { switch.off_value } else { switch.on_value };
        Some(Step::Set { id: switch.id, value, called: None })
    }

    /// Asks the agent for what a key stepped (`Step`).
    fn take_step(&mut self, step: Step, cx: &mut Context<Self>) {
        match step {
            Step::Plan(switch) => self.access_plan(&switch, None, cx),
            Step::Mode { id, value, called } => self.access_pick(id, value, Some(called), cx),
            Step::Set { id, value, called } => self.set(id, value, called, cx),
        }
    }

    /// Shift-Tab in the field: the agent is asked for the next mode of its list. It says whether it asked.
    pub(super) fn step_mode(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.mode_step(cx) else { return false };
        self.take_step(step, cx);
        true
    }

    /// Option-P in the field: the agent is asked for the next model of its list, as the menu of the model asks for it (with the note that a pick there leaves). It says whether it asked.
    pub(super) fn step_model(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.model_step(cx) else { return false };
        self.take_step(step, cx);
        true
    }

    /// Option-T in the field: the agent is asked for the next level of how much it thinks. It says whether it asked.
    pub(super) fn step_thinking(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.thinking_step(cx) else { return false };
        self.take_step(step, cx);
        true
    }

    /// Option-O in the field: fast mode is asked for the other way. It says whether it asked.
    pub(super) fn switch_fast(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.fast_step(cx) else { return false };
        self.take_step(step, cx);
        true
    }

    /// Option-Shift-Tab in the field or on a stop of the Thread: the keyboard goes to the stop before it, which from the field is the last chip over it and, where there is none, the strip of the
    /// person's messages, and from a chip is the chip before that. It is what Shift-Tab did for every agent before it became the key of the mode, and a permission that waits is a stop of the same walk.
    pub(super) fn field_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
    }
}
