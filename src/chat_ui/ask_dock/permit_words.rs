//! What the empty field says under a permission that waits. A permission answers to the keyboard only once the keyboard has been used in its card, and Tab is what puts it there
//! (`ask_take_keyboard`): a Return in the field writes nothing and runs nothing, on purpose, so that a key meant for the field never lets a command go (`permit_press`). The buttons
//! say their own keys only after that first Tab (`key_hints`), so a person looking at a bare `Run` had nothing to learn the way from. The field says it, in words only: no key
//! changed, and Return in the field stays what it was.

use super::*;

/// The words that say how a permission is answered by the keys, for a card whose primary button runs a shell command (`runs`) or allows a call, in a field that has the room of
/// `class`: the whole sentence where the room is, and the two keys alone where it is not.
pub(super) fn keys_words(runs: bool, class: narrow::Class) -> String {
    match (class >= narrow::Class::Medium, runs) {
        (true, true) => tr!("Tab, then Return to run").to_string(),
        (true, false) => tr!("Tab, then Return to allow").to_string(),
        (false, _) => tr!("Tab, then Return").to_string(),
    }
}

impl ChatView {
    /// What the empty field says while a permission waits and the keyboard has not been used in its card, or none: the card is up (not put away to its pill, and its answer not on
    /// its way), it has buttons for Return to press, and it is no approval of a plan (the plan has its own words, `plan_waits_in_field`). Once the keyboard is in the card and has
    /// been used there the buttons say their keys themselves (`key_hints`), and the field has its ordinary words again; a click back into the field brings these back, for Return
    /// there is still no press of a button.
    pub(in crate::chat_ui) fn permit_field_words(&self, window: &Window, cx: &App) -> Option<String> {
        let (ask, ix) = self.ask_now(cx)?;
        // The link cannot deliver a keyboard approval while authentication
        // owns the terminal. Resume the hint with the same card afterwards.
        if ask.what != AskKind::Permission || self.terminal.read(cx).signing_in() {
            return None;
        }
        // The draft is the card's own only while it is of this ask: a card that `ask_sync` has not come to yet is drawn from nothing (`ask_dock`).
        let own = self.ask.of == Some(place_of(&ask));
        if own && (self.ask.draft.shut || self.ask.draft.sent) {
            return None;
        }
        let spec = self.ask_spec(&ask, ix, cx);
        if !spec.permits() || spec.plan_at.is_some() {
            return None;
        }
        // The card's own `keyed` (`ask_card`): the keyboard is in the card and was used there, which is when its buttons say their keys.
        if own && self.ask.draft.keys && self.ask.focus.is_focused(window) {
            return None;
        }
        let runs = spec.runs;
        let class = self.hint_class(window, |class| keys_words(runs, class));
        Some(keys_words(runs, class))
    }
}
