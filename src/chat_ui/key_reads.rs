//! What a Thread does with a press by itself in the state it is in, asked as a dry run for `Explain a shortcut` (`keymap::explain`, `workspace/explain_key.rs`). The table has its commands for a press, and
//! the keys that the Thread reads from its own listener come after them (`field_keys::read_by_the_thread`, which is the same in every Thread); what is left here depends on what is on the screen, and
//! is asked of the Thread itself: a question that waits has the keys of its card, Tab brings the keyboard to a permission, Control or Option with a digit picks a row of the question and Option-H shuts
//! its card. And a command of the table whose handler passes the press on when there is nothing for it to do (Shift-Tab with no mode to step, Option-P, Option-T and Option-O with no model, no level, no
//! fast mode, or on a layout that types a letter there) is no holder of the press then: the answer is not "runs" for a key that goes on to the field.
//!
//! Nothing is answered, stepped, hidden or typed for the answer: it asks the questions that the handlers ask (`key_steps::mode_step` and its three siblings are the handlers' own), in the same order.
//! What the card does with a key that it takes (Return presses the button that the keyboard is on) is for the card to say when the keyboard is in it; the answer here is that the card has the key and the field
//! is not given it, which is all that decides where the press goes.

use super::ask_dock::{Keyed, ask_key_target};
use super::*;
use crate::keymap::explain::{Place, Reads, Where};
use gpui_kit::Keystroke;

impl ChatView {
    /// What the Thread does by itself with `keys`, as it stands now: a command of its own that no row of the table has, or a recipient other than its field. None where the press goes to the field.
    pub(crate) fn key_reads(&self, keys: &Keystroke, window: &Window, cx: &App) -> Option<Reads> {
        // The card that asks has the keyboard, and not in its field of words: the keys that it uses are its own (`ask_key`), and the field is given none of them.
        if self.ask.focus.contains_focused(window, cx)
            && !self.ask.field.read(cx).focus.is_focused(window)
            && let Some((ask, ix)) = self.ask_now(cx)
        {
            let spec = self.ask_spec(&ask, ix, cx);
            if ask_key_target(keys, spec.reach(), spec.permits(), spec.pager().is_some()) == Keyed::Card {
                return Some(Reads::GivenTo(Where::Question));
            }
        }
        // A permission waits and the keyboard is not in its card: Tab brings it there, to the primary button, or to the first for Shift-Tab.
        if keys.key == "tab"
            && !keys.modifiers.control
            && !keys.modifiers.platform
            && !keys.modifiers.alt
            && self.ask.permit
            && !self.ask.focus.contains_focused(window, cx)
            && self.ask_would_take_keyboard(cx)
        {
            return Some(Reads::Command(tr!("Bring the keyboard to the card that asks").to_string(), Place::Thread));
        }
        if let Some(what) = Self::reads_by_itself(keys) {
            return Some(Reads::Command(what.to_string(), Place::Thread));
        }
        // Control-1 to Control-9 (Option-1 to Option-9) pick a row of the question that waits without leaving the field, where the card has that row.
        if let Some(at) = field_keys::picks_row(crate::keymap::windows::windows_keys(), keys)
            && self.ask_reaches(at, cx)
        {
            return Some(Reads::Command(tr_f!("Pick row {number} of the question that waits", number = at + 1), Place::Thread));
        }
        // Option-H shuts the card of the question that waits, and opens it again; with no question it is the key of a letter.
        if keys.key == "h" && keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.shift && self.ask_now(cx).is_some() {
            return Some(Reads::Command(tr!("Hide or show the card of the question that waits").to_string(), Place::Thread));
        }
        None
    }

    /// Whether the handler of `action` takes a press that is its key, as the Thread stands now, or passes it on to what is behind it: Shift-Tab is the mode's key only where there is a mode to step and no
    /// permission waits for it; Option-P, Option-T and Option-O are the model's, the thinking's and fast mode's only where the agent lists the thing and the layout does not type a letter on the key
    /// (`render.rs` is where the handlers say it). Every other command takes its press.
    pub(crate) fn takes_the_key_of(&self, action: &dyn gpui_kit::Action, keys: &Keystroke, cx: &App) -> bool {
        let action = action.as_any();
        if action.is::<crate::actions::CycleMode>() {
            !self.ask.permit && self.mode_step(cx).is_some()
        } else if action.is::<crate::actions::ThreadNextModel>() {
            !field_keys::option_types_a_letter(keys) && self.model_step(cx).is_some()
        } else if action.is::<crate::actions::ThreadNextThinking>() {
            !field_keys::option_types_a_letter(keys) && self.thinking_step(cx).is_some()
        } else if action.is::<crate::actions::ThreadSwitchFast>() {
            !field_keys::option_types_a_letter(keys) && self.fast_step(cx).is_some()
        } else {
            true
        }
    }
}
