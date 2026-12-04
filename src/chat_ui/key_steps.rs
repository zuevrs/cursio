//! The key that steps the mode of an agent from the field of the Thread (b3576; Cursor has it as its key for the mode): Shift-Tab asks the agent for the next mode of its list, going round to the
//! first after the last, and asks the agent as the menu does (`ChatView::set`), so what comes back is what the chips already take and the note in the Thread says it as the menu's pick would.
//!
//! The key is the Thread's only where there is something to step: an agent that lists no mode leaves Shift-Tab to the window (it moves the keyboard back, as it did). For every agent, with modes or
//! none, the keyboard goes back from the field with Option-Shift-Tab (`field_back`, the row `chat-field-back` of the keymap). The mode that asks about
//! nothing (`ModeKind::FullAccess`) is never stepped into, so that a key that is pressed again and again, and without looking, never takes the questions away; it is taken from the menu only.

use super::*;
use crate::chat::setting_notes::{Called, WHAT_MODE};
use crate::vendors::ModeKind;

/// The place that follows `at` in a list of `len`, going round, that `passed` does not say to pass over; none where there is no other place to go to (a list of one, or one in which all the others
/// are passed). Where no place is on (`at` is none) it is the first that is not passed. A place that is on and is passed over itself (the mode that asks about nothing, put there from the menu)
/// is stepped away from all the same.
pub(super) fn after(len: usize, at: Option<usize>, passed: impl Fn(usize) -> bool) -> Option<usize> {
    let first = at.map_or(0, |at| at + 1);
    (0..len).map(|step| (first + step) % len).find(|place| Some(*place) != at && !passed(*place))
}

impl ChatView {
    /// Shift-Tab in the field: the agent is asked for the mode that follows the one that is on in its list, as the menu of the mode asks for it (`access_pick`). It says whether it asked: where
    /// the agent lists no mode, or none but the one that is on, the key is for what it was before.
    pub(super) fn step_mode(&mut self, cx: &mut Context<Self>) -> bool {
        let setup = self.setup_for_count(cx);
        // omp's approval mode stands where a mode does, but a key that is pressed again and again, and without looking, never walks it: it is chosen from the menu.
        let Some(control) = setup.footer.mode.as_ref().filter(|control| control.id != omp_approval::ID) else {
            return false;
        };
        let look = super::mode_rows::look_of(&setup.who);
        let at = control.rows.iter().position(|row| row.current);
        let Some(next) = after(control.rows.len(), at, |place| look.mode_kind(&control.rows[place].value) == Some(ModeKind::FullAccess)) else {
            return false;
        };
        let row = &control.rows[next];
        let called = Called { what: WHAT_MODE, title: row.title.clone() };
        let (id, value) = (control.id.clone(), row.value.clone());
        self.access_pick(id, value, Some(called), cx);
        true
    }

    /// Option-Shift-Tab in the field or on a stop of the Thread: the keyboard goes to the stop before it, which from the field is the last chip over it and, where there is none, the strip of the
    /// person's messages, and from a chip is the chip before that. It is what Shift-Tab did for every agent before it became the key of the mode, and a permission that waits is a stop of the same walk.
    pub(super) fn field_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
    }
}
