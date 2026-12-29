//! The second start of dsh over its SDK, after a Stop. The server has nothing that cancels, so a Stop ends the process and begins another (`dsh_sdk`, `cli::resume_after_stop`), and the new
//! bridge tells the engine when it starts (`dsh_sdk::RESTARTING`) and when its server is open again or was given up on (`dsh_sdk::OPEN`). A second start is quick in a home that has been
//! used (about two seconds) and is not in one that was cleaned (a minute): the Thread says at once that dsh starts again and that what is typed waits for it, and a start that has gone on past
//! what a first start of this agent is waited for (`start_within`: the card's number and the load of the computer) says so once more, with what the person can do, where it was silent for as long
//! as the server needed. Nothing here ends the process or sends a message again.

use super::*;

impl Engine {
    /// The agent's name as the words of a note say it.
    fn named_in_notes(&self) -> String {
        if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() }
    }

    /// The bridge of the process that a Stop began says that it starts: the Thread says it, and the wait is counted from now.
    pub(super) fn restart_began(&mut self, out: &mut Vec<Out>) {
        self.restarting = Some(self.now);
        let who = self.named_in_notes();
        self.window(out, chat::Event::Note { text: tr_f!("{who} starts again after the Stop; what you type waits until it is open", who = who), bad: false });
    }

    /// The server is open again, or the bridge gave up on it and said why: nothing is counted any more.
    pub(super) fn restart_over(&mut self) {
        self.restarting = None;
    }

    /// Whether a second start is being counted: the counting is private to the engine, and a test reads it here.
    #[cfg(any(test, test_support))]
    pub(in crate::acp) fn is_restarting(&self) -> bool {
        self.restarting.is_some()
    }

    /// A tick: the second start is told once more when it has gone on past the wait that a first start of this agent is given.
    pub(super) fn restart_tick(&mut self, out: &mut Vec<Out>) {
        let Some(since) = self.restarting else { return };
        let waited = self.now.saturating_sub(since);
        if waited <= self.start_within() {
            return;
        }
        self.restarting = None;
        let who = self.named_in_notes();
        let span = crate::elapsed::span(waited.as_secs());
        let text = tr_f!("{who} did not open again within {span} after the Stop. Your message goes when it opens; Stop gives up the wait", who = who, span = span);
        self.window(out, chat::Event::Note { text, bad: true });
    }
}
