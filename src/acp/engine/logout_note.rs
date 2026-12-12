//! What a Thread says when an agent signed itself out because the person asked it to.
//!
//! Devin's `/logout` runs as words in a Thread (SEEN on a real run of 2026-12-12): the agent sends `_cognition.ai/agent_stopped` with the cause `shutdown`, and only then says `Logged out. Use /login to
//! authenticate again.`, and the turn ends `end_turn`. Nothing in that is a failure, so no card of a sign-in is made of it, and the agent's own advice is a word of its screen that a Thread does not give
//! a key to (its card sends the sign-in to the terminal of the pane, `SignInRoute::AtTerminal`). The notice is not read for anything else, and the agent's words stay as it said them.
//!
//! So the Thread says it itself, once, when the turn ends: that the agent is signed out and the line that signs in again, in the words that the card's sign-in has (`firstrun::code_words`). It is said only
//! for that turn: a `shutdown` where no turn is open (the agent going away when the Thread ends it) or in a turn that did not begin with `/logout` says nothing, and so does every other agent. The next
//! message goes to the agent as any message does; an agent that is signed out fails it as a sign-in, which a Thread already tells as one.

use super::*;

/// The notice that says an agent of Devin's stopped, and why.
pub(super) const STOPPED: &str = "_cognition.ai/agent_stopped";

/// The command that signs the agent out.
const COMMAND: &str = "logout";

/// The cause that the agent gives for going away because it was told to end.
const SHUTDOWN: &str = "shutdown";

/// What is said of an agent that signed itself out: that it is, and how to sign in again by the card's own line, with what the card says is done there where it says anything.
fn line(card: &crate::vendors::VendorSpec) -> String {
    match crate::firstrun::code_words(card) {
        Some(what) => tr_f!("{name} is signed out. To sign in again, run {command} at the terminal: {what}.", name = card.display_name, command = card.sign_in, what = what),
        None => tr_f!("{name} is signed out. To sign in again, run {command} at the terminal.", name = card.display_name, command = card.sign_in),
    }
}

impl Engine {
    /// The agent said it stopped (`STOPPED`): in the turn that began with `/logout` of Devin, with the cause `shutdown`, the line for the turn's end is kept (`sign_in_line`, said by
    /// `say_mcp_sign_in`). Anything else that the notice says is not read.
    pub(super) fn learn_stopped(&mut self, params: &Value) {
        if !matches!(self.phase, Phase::Turn(_)) || text(params, "cause") != Some(SHUTDOWN) {
            return;
        }
        if !self.turn_command.as_deref().is_some_and(|word| word.eq_ignore_ascii_case(COMMAND)) {
            return;
        }
        let Some(card) = self.vendor().filter(|card| card.id == crate::vendors::VendorId::Devin) else {
            return;
        };
        self.sign_in_line = Some(line(card));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;

    #[test]
    fn the_line_names_the_agent_and_the_cards_own_sign_in_line_and_what_the_card_says_to_do_there() {
        let card = VendorId::Devin.spec();
        let said = line(card);
        assert!(said.contains(card.display_name) && said.contains(card.sign_in), "{said}");
        let what = crate::firstrun::code_words(card).expect("Devin's card sends its sign-in to the terminal and says what is done there");
        assert!(said.contains(what), "{said}");
    }

    #[test]
    fn a_card_that_says_nothing_to_do_at_the_terminal_is_given_the_line_alone() {
        let card = VendorId::Claude.spec();
        assert_eq!(crate::firstrun::code_words(card), None, "the premise: Claude Code's sign-in is not sent to a terminal");
        let said = line(card);
        assert!(said.contains(card.display_name) && said.contains(card.sign_in), "{said}");
    }
}
