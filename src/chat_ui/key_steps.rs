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

impl ChatView {
    /// Shift-Tab in the field: the agent is asked for the mode that follows the one that is on in its list, as the menu of the mode asks for it (`access_pick`). It says whether it asked: where
    /// the agent lists no mode, or none but the one that is on, the key is for what it was before.
    pub(super) fn step_mode(&mut self, cx: &mut Context<Self>) -> bool {
        let setup = self.setup_for_count(cx);
        // Where the plan is an option of its own beside the mode (Codex's collaboration mode), the key is the switch of the plan, as it is on the agent's own screen; a plan that is a value of the
        // mode itself (Claude's) is one of the values that the walk below goes through.
        if let Some(switch) = super::access::plan_of(&setup.who, &setup.footer, None).and_then(|plan| plan.plan).filter(|switch| !switch.in_mode) {
            self.access_plan(&switch, None, cx);
            return true;
        }
        // omp's approval mode stands where a mode does, but a key that is pressed again and again, and without looking, never walks it: it is chosen from the menu.
        let Some(control) = setup.footer.mode.as_ref().filter(|control| control.id != omp_approval::ID) else {
            return false;
        };
        let look = super::mode_rows::look_of(&setup.who);
        let at = control.rows.iter().position(|row| row.current);
        let Some(next) = after(control.rows.len(), at, |place| opens_everything(look, &control.id, &control.rows[place].value)) else {
            return false;
        };
        let row = &control.rows[next];
        let called = Called { what: WHAT_MODE, title: row.title.clone() };
        let (id, value) = (control.id.clone(), row.value.clone());
        self.access_pick(id, value, Some(called), cx);
        true
    }

    /// Option-P in the field: the agent is asked for the model that follows the one that is on in its list, going round to the first after the last, as the menu of the model asks for it (`set`,
    /// with the note that a pick there leaves). It says whether it asked: where the agent lists no model, or none but the one that is on, the key is for what it was.
    pub(super) fn step_model(&mut self, cx: &mut Context<Self>) -> bool {
        let setup = self.setup_for_count(cx);
        let Some(control) = setup.footer.model.as_ref() else {
            return false;
        };
        let at = control.rows.iter().position(|row| row.current);
        let Some(next) = after(control.rows.len(), at, |_| false) else {
            return false;
        };
        let row = &control.rows[next];
        let called = Called { what: WHAT_MODEL, title: row.title.clone() };
        let (id, value) = (control.id.clone(), row.value.clone());
        self.set(id, value, Some(called), cx);
        true
    }

    /// Option-T in the field: the agent is asked for the level of how much it thinks that follows the one that is on, going round. Where the agent lists none (a level that its own settings force has no
    /// list either) or has only the one that is on, the key is for what it was.
    pub(super) fn step_thinking(&mut self, cx: &mut Context<Self>) -> bool {
        let setup = self.setup_for_count(cx);
        let Some((control, id)) = setup.footer.model.as_ref().and_then(|control| control.levels_id.clone().map(|id| (control, id))) else {
            return false;
        };
        let at = control.levels.iter().position(|row| row.current);
        let Some(next) = after(control.levels.len(), at, |_| false) else {
            return false;
        };
        let row = &control.levels[next];
        let called = Called { what: WHAT_THINKING, title: row.label.clone() };
        let value = row.value.clone();
        self.set(id, value, Some(called), cx);
        true
    }

    /// Option-O in the field: fast mode is asked for the other way, as the switch in the menu of the model does it (and with no note, as that row leaves none). Where the agent has no fast mode the key is
    /// for what it was.
    pub(super) fn switch_fast(&mut self, cx: &mut Context<Self>) -> bool {
        let setup = self.setup_for_count(cx);
        let Some(switch) = chat_offer::fast_switch(&setup.footer) else {
            return false;
        };
        let value = if switch.on { switch.off_value } else { switch.on_value };
        self.set(switch.id, value, None, cx);
        true
    }

    /// Option-Shift-Tab in the field or on a stop of the Thread: the keyboard goes to the stop before it, which from the field is the last chip over it and, where there is none, the strip of the
    /// person's messages, and from a chip is the chip before that. It is what Shift-Tab did for every agent before it became the key of the mode, and a permission that waits is a stop of the same walk.
    pub(super) fn field_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
    }
}
