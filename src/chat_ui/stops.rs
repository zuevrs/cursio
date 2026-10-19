//! The stops of the Tab key that the conversation makes for itself: a row or a word that a click opens (the `more` of an error, a file of
//! the card of what changed, the send button) is a plain element, which the keyboard cannot reach until it has a focus handle that lives
//! from one frame to the next. The buttons of the library keep theirs; these are kept here, by name.

use super::*;

impl ChatView {
    /// The focus handle of the stop called `name`, made on the first ask and the same on every later one, so that the keyboard stays on
    /// the stop while the rows are drawn again. The name is what a script and `controls::stop_here` call the stop.
    pub(super) fn stop_handle(&self, name: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(name.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// A handle that is no stop and is only there to say that the keyboard is among what is under it: the words that show where the pointer
    /// is on a row (`group_hover`) show where the keyboard is on it as well (`in_focus`), as `cards::when_pointed` does for a message.
    pub(super) fn group_handle(&self, name: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(format!("{name}#group")).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Takes the keyboard back to the field to write in, from a stop of the conversation that it was on: Escape is one step back, and the
    /// field is where it came from. False where the keyboard is not on a stop of ours (the field has it, a card that asks has it, a menu
    /// is open: those have an Escape of their own), so that the key goes on to whoever may use it.
    pub(super) fn step_back_to_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(here) = crate::controls::stop_here(window) else { return false };
        if self.focus.contains_focused(window, cx) || self.ask.focus.contains_focused(window, cx) {
            return false;
        }
        // On an arrow or the close of the bar of the find, Escape shuts the bar, as it does from the bar's own field: it is what the
        // keyboard opened, and `close_find` gives the keyboard back to the field.
        if self.find.is_open() && here.starts_with("chat-find-") && here != "chat-find-open" {
            self.close_find(window, cx);
            return true;
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }
}
