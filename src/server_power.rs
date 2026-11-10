//! The cap on a helper's power (`build30_helper_power_down`; the owner's `orch_power` A of 2026-10-24: "a helper never starts with more
//! power than its Manager"; the other half, that an agent may answer a helper's question but may not allow its permission ask, is
//! `Server::gate_input`).
//!
//! Every door that starts an agent for an agent ends in `Server::handle` as `Request::Launch` or `Request::OpenTab` (`cursio agent start`,
//! `spawn --run`, `tab new`, `worktree new --agent`, and the MCP tools over them); the window's own starts are `Request::Spawn` and do not
//! pass here, and neither do a plugin's (`agents.start`: code that the person installed) or a schedule's (no Manager). So the cap is ONE
//! look at the top of `handle`, and the person's palette, Board and plain shell are never capped.
//!
//! The cap only REFUSES, whole, with words (exit 5 for the command line, `Reply::Refused` for the windows as the caps of `[orchestration]`
//! do), before anything is made: a tab refused for its last pane has made none. It never changes what a helper is given and never lowers
//! it. What a start line asks for, and what a Manager is, is read by `vendors::power` from the cards; this file only finds the caller's
//! pane and reads its words.
//!
//! What a Manager may do is read as of NOW (build76, backlog b198; the owner's answer "Да: по текущему режиму, а где он неизвестен, по словам запуска"):
//! the server keeps the id of the mode that a Thread last said it is in (`PaneInner::hear_mode`, from the `settings` frame that `hear_output` hears where
//! it hears `hello` and `over`: no second listener), and `vendors::power::reading_of` takes the row of that mode in the agent's card where the card says
//! a level, and the words the agent was started with where it does not. A helper that is already running is never changed: the rule is about a START.

use super::*;
use crate::vendors::power::{self, Level};

/// The longest id of a mode that is kept: a real one is a word or two, and a frame is text that an agent's adapter writes.
const MODE_ID: usize = 64;

impl PaneInner {
    /// Keeps the id of the mode that the Thread says it is in, from its `settings` frame: the first setting that is the mode (by its id or its category),
    /// and none when the frame has no mode or an id that is no mode's. A frame that is not a whole Settings event changes nothing, and a Thread that is
    /// over says no more.
    pub(super) fn hear_mode(&mut self, json: &str) {
        if self.chat_over {
            return;
        }
        let Ok(crate::chat::Event::Settings { items }) = serde_json::from_str::<crate::chat::Event>(json) else {
            return;
        };
        self.mode = items
            .into_iter()
            .find(|item| item.id == "mode" || item.category == "mode")
            .map(|item| item.current)
            .filter(|id| !id.is_empty() && id.len() <= MODE_ID);
    }
}

#[cfg(test)]
thread_local! {
    /// What the tests say each test pane's agent was started with: the test panes have no process, and the number that they would be read by
    /// (`100 + id`) may be a real one on the computer, whose words must not be taken for the pane's.
    static TEST_WORDS: std::cell::RefCell<std::collections::HashMap<u32, Vec<String>>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// How many times a Manager's words were read on this thread, which is what a test of "a start that asks for nothing reads nothing" counts.
    static TEST_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Says what the agent in a test pane was started with, as the words of its process.
#[cfg(test)]
pub(super) fn set_test_words(pane: u32, words: &[&str]) {
    TEST_WORDS.with(|table| table.borrow_mut().insert(pane, words.iter().map(|word| word.to_string()).collect()));
}

/// How many times a Manager's words were read on this thread.
#[cfg(test)]
pub(super) fn reads() -> usize {
    TEST_READS.with(std::cell::Cell::get)
}

impl Pane {
    /// The words the agent in this pane was started with, read from its process tree (`power::agent_words_below`).
    fn agent_words(&self) -> Option<Vec<String>> {
        #[cfg(test)]
        {
            TEST_READS.with(|reads| reads.set(reads.get() + 1));
            TEST_WORDS.with(|table| table.borrow().get(&self.id).cloned())
        }
        #[cfg(not(test))]
        power::agent_words_below(self.pid, None)
    }
}

impl Server {
    /// Refuses a start whose lines ask for more power than the agent that makes it has. Only what is sent by an AGENT is looked at: a start with
    /// no parent is a person's (`cursio agent start` in a shell where nobody set `CURSIO_PANE`), and so is one that names a plain shell's pane
    /// (a person typed it there), as `gate_input` takes them. A pane that is not there is an agent's (it is what `gate_input` takes it for).
    /// Whether a pane is an agent's is `Pane::is_agent`, which is `is_agent_pane` with all the server knows; the command line asks the same
    /// function with the facts it has, for the starts that the server cannot judge (`agent_pane_*` in `server_power_tests.rs` says where they
    /// answer differently for one pane). A start that asks for nothing known is never looked at further: the reading of the process tree is
    /// spent only on a start that asks for more than a plain one.
    pub(super) fn check_power(&self, request: &Request) -> Result<(), String> {
        let (parent, lines): (Option<u32>, Vec<&str>) = match request {
            Request::Launch(launch) => (launch.parent_pane, launch.input.as_deref().into_iter().collect()),
            // The tab belongs to the first parent that one of its panes names (`open_tab_with` does the same for the caps), and every pane of
            // it is read against that Manager before any is started.
            Request::OpenTab(spec) => (spec.panes.iter().find_map(|pane| pane.parent_pane), spec.panes.iter().filter_map(|pane| pane.input.as_deref()).collect()),
            _ => return Ok(()),
        };
        let Some(parent) = parent else {
            return Ok(());
        };
        let asked = power::asked_by_all(lines.iter().copied());
        if !asked.above(Level::Safe) {
            return Ok(());
        }
        let manager = self.pane(parent);
        if let Some(pane) = &manager {
            let config = config::Config::load().0;
            if !pane.is_agent(&lock(&pane.inner), &config) {
                return Ok(());
            }
        }
        let name = manager
            .as_ref()
            .and_then(|pane| lock(&pane.inner).name.clone())
            .unwrap_or_else(|| format!("pane {parent}"));
        let words = manager.as_ref().and_then(|pane| pane.agent_words());
        // What the Manager may do NOW is the mode its Thread is in, where its card knows that mode, and the words it was started with where not.
        let mode = manager.as_ref().and_then(|pane| lock(&pane.inner).mode.clone());
        let refused = power::verdict_in(asked, &name, words.as_deref(), mode.as_deref())
            .map_err(|message| power::with_way_out(message, lines.iter().copied(), asked));
        // The windows are told as well as the agent that asked: the row of the Manager says why its helper did not start.
        if let Err(message) = &refused {
            self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
        }
        refused
    }
}
