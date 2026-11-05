//! The agent of a Task that runs in its own screen (`build143_pr_loop_every_task`): how the loop finds it in a Terminal pane.
//!
//! A Thread tells the window all that the loop needs about its agent. A Terminal pane tells less, so each fact is read here from what the
//! window has, and a fact that cannot be read counts AGAINST typing, never for it. Whether an agent is in the pane is the question the server
//! asks (`server::is_agent_pane`), with the facts the window has: what the agent said by its hooks (a status), and whether an agent of a card is
//! found under the pane's shell. A shell in front is never an agent, whatever was said before it came: what is typed there would run.

use crate::workspace::*;

/// How the loop's agent is seated: in a Thread's pane or in a Terminal pane. What the loop last found is kept (`Looking::seated`), so that a
/// pane that has gone is told as what it was: a Thread that is gone, or an agent that left its Pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seated {
    Thread,
    Terminal,
}

/// The program that a process line names, as the server reads it: the first word, its last part, without the dash of a login shell.
fn binary_of(process: &str) -> &str {
    process.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").trim_start_matches('-')
}

#[cfg(test)]
thread_local! {
    /// What the tests say the agent in each test pane was started with: their panes have a made-up shell number, which may be a real process on
    /// the computer, and the process table is never read in a test.
    static TEST_WORDS: std::cell::RefCell<std::collections::HashMap<PaneId, Vec<String>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Says what the agent in a test pane was started with, as the words of its process (none: nothing is found under the shell).
#[cfg(test)]
pub(super) fn set_test_words(pane: PaneId, words: Option<&[&str]>) {
    TEST_WORDS.with(|table| match words {
        Some(words) => {
            table.borrow_mut().insert(pane, words.iter().map(|word| word.to_string()).collect());
        }
        None => {
            table.borrow_mut().remove(&pane);
        }
    });
}

impl Workspace {
    /// The words that the agent under this pane's shell was started with (`vendors::power::agent_words_below`): the pane's shell is known by the
    /// session, and none where it is not (a pane of another computer, one that has not said).
    fn loop_words_of(&self, id: PaneId) -> Option<Vec<String>> {
        #[cfg(test)]
        {
            TEST_WORDS.with(|table| table.borrow().get(&id).cloned())
        }
        #[cfg(not(test))]
        {
            if self.machine.is_some() {
                return None;
            }
            crate::vendors::power::agent_words_below(self.session.shell_pid(id)?, None)
        }
    }

    /// Whether an agent is in this Terminal pane now: the question the server asks (`server::is_agent_pane`) with the facts the window has, and
    /// never a pane that has a Thread, an ended program, a lost computer or a shell in front. The cheap facts come first; the process table is
    /// read only for a pane whose program is not an agent's by name and has said nothing.
    pub(super) fn loop_terminal_agent_in(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&id) else { return false };
        if pane.chat.is_some() {
            return false;
        }
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return false;
        }
        let Some(process) = terminal.process.as_deref().filter(|process| !process.trim().is_empty()) else { return false };
        if crate::procinfo::is_shell(binary_of(process)) {
            return false;
        }
        let said = crate::server::AgentFacts { said: terminal.status.is_some(), ..Default::default() };
        crate::server::is_agent_pane(said, process, &self.config) || self.loop_words_of(id).is_some()
    }
}
