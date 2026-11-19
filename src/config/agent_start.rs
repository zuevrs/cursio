//! What a new Thread of each agent starts with (`[agent_start.claude]`, by the key of the agent's card): the three words that a profile has, a model, an effort
//! and a mode, and the level of Cursio's tools that the agent is given. The table is the person's own: Settings, Agents writes it one word at a time
//! (`config_edit::Pick::AgentStart`) and a file written by hand is read the same way. A word that is left out is the agent's own choice, as it always was.
//!
//! A start that no profile asked for (`Start Thread`, the `+` menu, the default agent) carries the three words through the road that a profile's start already
//! uses (`profiles::line_with`): they go onto the line as `--model`, `--effort` and `--mode`, the agent is asked for them once its session is up, a word that it
//! does not offer ends the start with the list of what it does, and the mode is read from the line by `vendors::power` as any mode is, so a helper never starts
//! with more power than its Manager whatever this table says. A start that has none of them is the line of today.
//!
//! `tools` is not a word of the line: it is what a Thread of this agent is given of Cursio's tools (`View::tools_for`). The agent's own level, where it is set,
//! is the one that holds in place of the general one (the Tools page, or the file's `chat_tools`); the rule of a project still LOWERS it, never raises it, and
//! the master switch (`remote_control`) turns every level off.
//!
//! The file is read like the other tables of the config: a value of the wrong kind is left out with its line and column (`Config::parse_keeping_the_good_keys`), a
//! table whose name is no agent's card is dropped by `settle`, and nothing of an agent's own file is read or written here.

use super::project::{Key, View};
use super::*;
use crate::vendors::{self, VendorId};
use std::collections::BTreeMap;

/// The words one agent's new Threads start with. Each is `None` where the person has not said it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AgentStart {
    /// The model, as the agent offers it (`opus`). Left out: the agent's own.
    pub model: Option<String>,
    /// The effort, as the agent words its levels (`high`). Left out: the agent's own.
    pub effort: Option<String>,
    /// The mode, as the agent writes the id of one (`plan`, `acceptEdits`). Left out: the agent's own.
    pub mode: Option<String>,
    /// What the agent is given of Cursio's tools. Left out: the level of the Tools page.
    pub tools: Option<ChatTools>,
}

/// The four words of the table, as the window names them when it writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartWord {
    Model,
    Effort,
    Mode,
    Tools,
}

impl StartWord {
    /// The key it has in the agent's table.
    pub const fn key(self) -> &'static str {
        match self {
            StartWord::Model => "model",
            StartWord::Effort => "effort",
            StartWord::Mode => "mode",
            StartWord::Tools => "tools",
        }
    }
}

impl AgentStart {
    /// Whether the table says nothing at all.
    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none() && self.mode.is_none() && self.tools.is_none()
    }

    /// Whether the table has a word for the line of a start (the tools level is not one).
    pub fn has_words(&self) -> bool {
        self.model.is_some() || self.effort.is_some() || self.mode.is_some()
    }

    /// What the table says of one word, as the text that is written for it.
    pub fn word(&self, word: StartWord) -> Option<String> {
        match word {
            StartWord::Model => self.model.clone(),
            StartWord::Effort => self.effort.clone(),
            StartWord::Mode => self.mode.clone(),
            StartWord::Tools => self.tools.map(|level| level.word().to_string()),
        }
    }
}

/// Brings the table of a file to what the window works with: the key of each table is the key of a card (a card's own name for itself is taken for it, and two names of
/// one card keep the first), each word is trimmed and on one line and no longer than a profile's, and a table that is left with nothing is dropped.
pub(super) fn settle(table: &mut BTreeMap<String, AgentStart>) {
    let mut kept: BTreeMap<String, AgentStart> = BTreeMap::new();
    for (name, mut start) in std::mem::take(table) {
        let Some(card) = vendors::by_key(&name) else { continue };
        start.model = profile::word(start.model.take(), profile::MOST_PROFILE_WORD);
        start.effort = profile::word(start.effort.take(), profile::MOST_PROFILE_WORD);
        start.mode = profile::word(start.mode.take(), profile::MOST_PROFILE_WORD);
        if !start.is_empty() {
            kept.entry(card.spec().key.to_string()).or_insert(start);
        }
    }
    *table = kept;
}

impl Config {
    /// What the person said a new Thread of this agent starts with, none where the table says nothing for it.
    pub fn agent_start_of(&self, card: VendorId) -> Option<&AgentStart> {
        self.agent_start.get(card.spec().key)
    }
}

/// The place of a level on the ladder of Cursio's tools: none, what only looks, the panes and the browser, and those and the screen.
fn rank(level: ChatTools) -> u8 {
    match level {
        ChatTools::None => 0,
        ChatTools::Read => 1,
        ChatTools::Panes => 2,
        ChatTools::All => 3,
    }
}

/// The agent of a card that the line of a Thread starts: the one that the words behind its ` -- ` name, as `vendors::power` reads them (an adapter that an `npx` line runs
/// too). None for a line that is no Thread's, and for a Thread of an agent that is none of the cards. The window that starts the Thread reads it, which a headless build has not.
#[cfg(any(test, feature = "gui"))]
pub fn card_of_line(line: &str) -> Option<VendorId> {
    let words: Vec<String> = crate::agents::acp_command_of(line)?.split_whitespace().map(|word| word.trim_matches(['"', '\'']).to_string()).collect();
    vendors::power::agent_of(&words)
}

impl View {
    /// What the agent of a new Thread in this folder is given of Cursio's tools, where `agent` is the card of the agent that starts (none: not known, so the folder's
    /// own level, as it always was). The level that the person set FOR THIS AGENT wins over the general level; the rule of the project still caps it (a project
    /// that says `read` gives no more than that, whatever the agent was set to), and so does the master switch, which turns every level off.
    pub fn tools_for(&self, config: &Config, agent: Option<VendorId>) -> ChatTools {
        let Some(own) = agent.and_then(|card| config.agent_start_of(card)).and_then(|start| start.tools) else {
            return self.chat_tools;
        };
        if !config.remote_control {
            return ChatTools::None;
        }
        // Only a rule of the project that HOLDS (`View::is_set`: one above the general level does not) is a cap.
        if self.is_set(Key::ChatTools) && rank(self.chat_tools) < rank(own) { self.chat_tools } else { own }
    }
}
