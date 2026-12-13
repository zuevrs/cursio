//! `Stop the agent` by name. The Stop of a turn is the round button at the field, the key Escape (with nothing written) and the button of the live line; a person who does not see
//! any of them (words are written in the field, the Thread is scrolled up, the pane is narrow) had no door to type the word at. The palette and the menu bar now ask for the very
//! press that the button makes (`press_stop`), and the question of whether there is anything to stop is the one that draws the button as Stop (`can_stop`), so the three doors can never
//! disagree about it.

use super::*;

impl ChatView {
    /// Whether there is something for a Stop to stop: a turn that runs, or a question of the agent that waits for an answer. The question to sign in is no turn of the agent's to stop:
    /// nothing runs while it waits, and a stop square there asked what it would stop, so it is not counted. This is what draws the button at the field as Stop and what
    /// lists `Stop the agent` as one that can be pressed.
    pub(crate) fn can_stop(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some_and(|ask| !ask.shape.sign_in))
    }

    /// The press that the palette and the menu bar make for `Stop the agent`: the button's own (`press_stop`, so a stop that is on its way is not asked twice and one that went unheard
    /// for ten seconds is the second stop), made only while there is something to stop. Whether it was made.
    pub(crate) fn stop_by_name(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_stop(cx) {
            return false;
        }
        self.press_stop(cx);
        true
    }
}
