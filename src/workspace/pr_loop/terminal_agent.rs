//! The agent of a Task that runs in its own screen (`build143_pr_loop_every_task`): how the loop finds it in a Terminal pane and how it reads what
//! that agent is doing.
//!
//! A Thread tells the window all that the loop needs: its log says when the agent works, asks or ends, and its field holds the words of the
//! person. A Terminal pane tells less, so each fact is read here from what the window has, and a fact that cannot be read counts AGAINST typing,
//! never for it:
//! - Whether an agent is in the pane is the question the server asks (`server::is_agent_pane`), with the facts the window has (what the agent said
//!   by its hooks, and whether an agent of a card is found under the pane's shell), and a shell in front is never an agent: what is typed there
//!   would run.
//! - How the agent stands is the rail's dot (`Workspace::rail_agents`: the same state that the person reads); a menu or a card on its screen is a
//!   question, and the agent is busy.
//! - Whether the person is typing is a key pressed in the pane within the quiet time of the server's `when idle` (`HUMAN_TYPING_COOLDOWN`), or
//!   words in the box of the agent that were not sent, read by the `draft_frame` slice of its card (Claude Code and Codex have one). A box that
//!   cannot be read (no slice, or a screen that is not at its box) is `Typing::BoxUnread`: the loop waits and the Branch view says so.
//! - What the agent may do is read from the words it was started with (`vendors::power`) when the switch is turned on and at every look, so before
//!   a send: one that cannot be read, or has moved, stops the fixing. A mode that the person changes on the agent's own screen is not seen: only
//!   the start line is.

use super::{Agent, Power, Typing};
use crate::vendors::draft_frame::{self, Held};
use crate::vendors::power::Level;
use crate::workspace::*;

/// How the loop's agent is seated: in a Thread's pane or in a Terminal pane. What the loop last found is kept (`Looking::seated`), so that a
/// pane that has gone is told as what it was: a Thread that is gone, or an agent that left its Pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seated {
    Thread,
    Terminal,
}

/// What the window knows of the Terminal pane whose agent the loop is to ask, one fact each.
#[derive(Clone, Debug)]
pub(super) struct Facts {
    /// An agent is in the pane, and no shell is in front of it.
    pub agent: bool,
    /// The pane is started and is not resuming a session.
    pub up: bool,
    /// How the rail draws the agent: none where the rail does not know the pane for an agent's, which is a state that cannot be read.
    pub dot: Option<crate::rail::Look>,
    /// A menu or a permission card is on its screen.
    pub menu: bool,
    /// A key was pressed in the pane within the quiet time, other than the loop's own message.
    pub typed: bool,
    /// What the agent's box holds.
    pub held: Held,
    /// What the agent may do now, read from the words it was started with: none where they cannot be read.
    pub power: Option<Power>,
}

/// How the agent stands, from the facts, and whether the person may be writing to it. The order is the Thread's: not there, not up, what it may
/// do, then what it does. `kept` is what the agent could do when the switch was turned on.
pub(super) fn stand(facts: &Facts, kept: Option<&Power>) -> (Agent, Typing) {
    if !facts.agent {
        return (Agent::Left, Typing::No);
    }
    let typing = if facts.typed {
        Typing::Pane
    } else {
        match facts.held {
            Held::Words(_) | Held::Occupied => Typing::Pane,
            Held::Nothing => Typing::No,
            Held::Unknown => Typing::BoxUnread,
        }
    };
    if !facts.up {
        return (Agent::Busy, typing);
    }
    let Some(now) = &facts.power else { return (Agent::PowerUnread, typing) };
    if kept.is_some_and(|kept| kept != now) {
        return (Agent::Changed, typing);
    }
    // The rail's own word, as the server's typing guard has it (`target_input_state`): at work and asking are not a state to type into, a turn
    // that is done or ended on an error is, and so is an agent that has said nothing and is not seen at work or at a question.
    use crate::rail::Look;
    let at_rest = matches!(facts.dot, Some(Look::Done | Look::Idle | Look::Error));
    if facts.menu || !at_rest {
        return (Agent::Busy, typing);
    }
    (Agent::Idle, typing)
}

/// What a start line may do, as the loop keeps it for a Terminal agent: its level, in the words of the ladder (`vendors::power::Level`). The
/// card of an agent that says nothing of its level gives none, and the loop then does not know what it may do.
pub(super) fn power_of_level(level: Level) -> Option<Power> {
    let word = match level {
        Level::Unknown => return None,
        Level::Safe => "safe",
        Level::Edits => "edits",
        Level::Full => "full",
    };
    Some(Power { who: "Terminal".to_string(), settings: vec![("level".to_string(), word.to_string())] })
}

/// The program that a process line names, as the server reads it: the first word, its last part, without the dash of a login shell.
fn binary_of(process: &str) -> &str {
    crate::os_paths::last_part(process.split_whitespace().next().unwrap_or("")).trim_start_matches('-')
}

/// Whether a key that was pressed `ago` before now is a person's: within the quiet time of the server, and not the loop's own message, whose
/// paste and Return the window writes as keys (`own` is how long ago the loop sent, and what came within `OWN_WRITE` after that is its own).
pub(super) fn is_person(ago: Option<Duration>, own: Option<Duration>) -> bool {
    let Some(ago) = ago else { return false };
    if ago >= crate::server::HUMAN_TYPING_COOLDOWN {
        return false;
    }
    // The key came `own - ago` after the send; when the send is younger than the key, the key was the earlier and is the person's.
    !own.is_some_and(|own| own >= ago && own - ago <= OWN_WRITE)
}

/// How long after the loop's send a key still is the loop's own: the Return that follows its paste after `REPLY_DELAY`, with room for a slow turn
/// of the executor.
const OWN_WRITE: Duration = Duration::from_millis(1_200);

#[cfg(test)]
thread_local! {
    /// What the tests say the agent in each test pane was started with: their panes have a made-up shell number, which may be a real process on
    /// the computer, and the process table is never read in a test.
    static TEST_WORDS: std::cell::RefCell<std::collections::HashMap<PaneId, Vec<String>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Says what the agent in a test pane was started with, as the words of its process (none: nothing is found under the shell).
#[cfg(test)]
#[cfg(unix)]
pub(in crate::workspace) fn set_test_words(pane: PaneId, words: Option<&[&str]>) {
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
    pub(in crate::workspace) fn loop_words_of(&self, id: PaneId) -> Option<Vec<String>> {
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

    /// What the agent in this Terminal pane may do, as the words of its start line say it: none where they cannot be read, name no agent of a
    /// card, or the card says nothing of the agent.
    pub(super) fn loop_terminal_power(&self, id: PaneId) -> Option<Power> {
        let words = self.loop_words_of(id)?;
        power_of_level(crate::vendors::power::level_of(&words)?)
    }

    /// Which agent of a card runs in this Terminal pane, as the key of its card (`VendorSpec::key`): by the program the pane shows where that is an
    /// agent's, else by the words the agent under its shell was started with (a script that a runtime runs shows the runtime). None where neither names
    /// one: the loop then compares nothing, which is what it did before it kept the agent (b882).
    pub(super) fn loop_terminal_agent_key(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let by_program = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).process.as_deref().and_then(|process| crate::vendors::by_binary(binary_of(process))));
        let vendor = by_program.or_else(|| crate::vendors::power::agent_of(&self.loop_words_of(id)?))?;
        Some(vendor.spec().key.to_string())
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

    /// The facts of a Terminal pane's agent. `sent` is when the loop sent its last message to this pane (none: it never did). A key and the send are
    /// compared at ONE instant: the reads below take milliseconds, and a key that was written a hair after the send must not be told from it by how
    /// long they took (the second send of a look that follows its first was held back for a person who was only the loop).
    pub(super) fn loop_terminal_facts(&self, id: PaneId, sent: Option<Instant>, cx: &gpui_kit::App) -> Facts {
        let now = Instant::now();
        let agent = self.loop_terminal_agent_in(id, cx);
        let Some(pane) = self.panes.get(&id).filter(|_| agent) else {
            return Facts { agent: false, up: false, dot: None, menu: false, typed: false, held: Held::Unknown, power: None };
        };
        let terminal = pane.terminal.read(cx);
        let key = (self.machine.clone(), id);
        let dot = self.rail_agents(cx).into_iter().find(|seen| seen.key == key).map(|seen| seen.look);
        let menu = crate::menu::find(&terminal.screen_text_marked()).is_some();
        let frame = terminal
            .process
            .as_deref()
            .and_then(|process| crate::vendors::by_binary(binary_of(process)))
            .and_then(|vendor| vendor.spec().draft_frame_for(self.program_kind_for(vendor.spec())));
        // The screen comes with the place of the agent's cursor, as the window's own reading of a half typed line has it (fix203, t8): an agent that
        // adds words of its own after the person's (omp) is read only where the cursor says which words are the person's, and is `Unknown` without it.
        let held = match (frame, terminal.screen_and_cursor_at_rest()) {
            (Some(frame), Some((screen, cursor))) => draft_frame::look_at(frame, &screen, usize::from(terminal.dimensions().0), Some(cursor)),
            _ => Held::Unknown,
        };
        Facts {
            agent,
            up: terminal.is_up(),
            dot,
            menu,
            typed: is_person(terminal.typed_since(now), sent.map(|at| now.saturating_duration_since(at))),
            held,
            power: self.loop_terminal_power(id),
        }
    }

    /// How the agent in this Terminal pane stands now, and whether the person may be writing to it.
    pub(super) fn loop_terminal_state(&self, id: PaneId, kept: Option<&Power>, sent: Option<Instant>, cx: &gpui_kit::App) -> (Agent, Typing) {
        stand(&self.loop_terminal_facts(id, sent, cx), kept)
    }
}

#[cfg(test)]
#[path = "terminal_agent_tests.rs"]
mod tests;
