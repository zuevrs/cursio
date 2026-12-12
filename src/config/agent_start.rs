//! What a new Thread of each agent starts with (`[agent_start.claude]`, by the key of the agent's card): the three words that a profile has, a model, an effort
//! and a mode, and the level of Cursio's tools that the agent is given. The table is the person's own: Settings, Agents writes it one word at a time
//! (`config_edit::Pick::AgentStart`) and a file written by hand is read the same way. A word that is left out is the agent's own choice, as it always was.
//!
//! A start that no profile asked for (`Start Thread`, the `+` menu, the default agent) carries the three words through the road that a profile's start already
//! uses (`profiles::line_with`): they go onto the line as `--model`, `--effort` and `--mode`, the agent is asked for them once its session is up, a model or a mode
//! that it does not offer ends the start with the list of what it does (an effort that it does not offer is left out and the agent begins at its own level), and the
//! mode is read from the line by `vendors::power` as any mode is, so a helper never starts with more power than its Manager whatever this table says. A start that
//! has none of them is the line of today.
//!
//! `tools` is not a word of the line: it is what a Thread of this agent is given of Cursio's tools (`View::tools_for`). The agent's own level, where it is set,
//! is the one that holds in place of the general one (the Tools page, or the file's `chat_tools`); the rule of a project still LOWERS it, never raises it, and
//! the master switch (`remote_control`) turns every level off.
//!
//! `open_in` is no word of the line either: it is where the agent opens when the door that opens it names no form, a Thread or its own screen in a Terminal (`OpenIn`). The page of the agent writes it
//! with the older switch of how an agent opens (`Pick::AcpAgent`), and `agents::opens_in` reads it, so that a tile, the palette and a session all mean the same by it.
//!
//! The file is read like the other tables of the config: a value of the wrong kind is left out with its line and column (`Config::parse_keeping_the_good_keys`), a
//! table whose name is no agent's card is dropped by `settle`, and nothing of an agent's own file is read or written here.
//!
//! `[agent_route]` stands beside it, by the same key: which way the agent is reached by where it has two (`acp`, the way of every agent, or `sdk`, dsh's own wire that a bridge turns into the same
//! conversation). The Thread reads it where it starts (`route_for_line`), with the environment's word before the file's (`CURSIO_ROUTE_DSH`); left out, it is ACP.

use super::project::{Key, View, rank};
use super::*;
use crate::vendors::{self, AgentRoute, VendorId};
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
    /// The road that a Thread of this agent takes, for the one agent that has two (`[agent_start.pi] route = "acp"`: `acp` is the adapter, `rpc` is pi's own protocol driven by Cursio,
    /// `vendors::pi::Route`). Left out: the card's own (`pi::DEFAULT_ROUTE`, which is `rpc`). It is no word of the start line, so the table's other words never carry it.
    pub route: Option<String>,
    /// Where this agent opens when the door that opens it names no form (`thread` or `terminal`, `OpenIn`): a tile, a row of the palette, a session. Left out: a Thread. It is no word of
    /// the start line either; read it through `Config::open_in_of`, or through `agents::opens_in`, which also hears the older lists.
    pub open_in: Option<String>,
    /// How the agent comes back after a restart (`[agent_start.claude] resume`: `same`, `safe` or `plain`, `vendors::restart_words::Rule`). It is no word of the start line either. Left out: `safe`.
    pub resume: Option<String>,
}

/// Where an agent opens when nothing names the form: its Thread, which Cursio draws, or its own screen in a Terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenIn {
    Thread,
    Terminal,
}

impl OpenIn {
    /// The key it has in the agent's table.
    pub const KEY: &'static str = "open_in";

    /// The word the file has for it.
    pub const fn word(self) -> &'static str {
        match self {
            OpenIn::Thread => "thread",
            OpenIn::Terminal => "terminal",
        }
    }

    /// The choice a word of the file names (in any case, with blanks around it), none for any other word.
    pub fn of_word(word: &str) -> Option<OpenIn> {
        [OpenIn::Thread, OpenIn::Terminal].into_iter().find(|choice| word.trim().eq_ignore_ascii_case(choice.word()))
    }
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
        self.model.is_none() && self.effort.is_none() && self.mode.is_none() && self.tools.is_none() && self.route.is_none() && self.open_in.is_none() && self.resume.is_none()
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
        // The road is pi's alone, and only a word that names one is kept (written as the card writes it): any other is not heard, and the Thread takes the card's own road.
        start.route = start.route.take().filter(|_| card == VendorId::Pi).and_then(|word| vendors::pi::Route::of_word(&word)).map(|route| route.key().to_string());
        // Only a word that names a choice is kept (written as the file writes it): any other is not heard, and the agent opens as a Thread.
        start.open_in = start.open_in.take().and_then(|word| OpenIn::of_word(&word)).map(|choice| choice.word().to_string());
        // The rule of a restart is one of the three, written as the window writes it: any other word is not heard, and the agent comes back as `safe`.
        start.resume = start.resume.take().and_then(|word| vendors::restart_words::Rule::from_key(&word)).map(|rule| rule.key().to_string());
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

    /// Where the person said this agent opens (`[agent_start.KEY] open_in`), none where nothing was said or the word is no choice's. The doors read it through `agents::opens_in`, which also
    /// hears the older lists (`own_screen_agents`, `acp_agents`) and knows what is meant where nothing is said at all.
    pub fn open_in_of(&self, card: VendorId) -> Option<OpenIn> {
        self.agent_start_of(card)?.open_in.as_deref().and_then(OpenIn::of_word)
    }

    /// How the person said this agent comes back after a restart (`[agent_start.KEY] resume`): `safe` where the table says nothing or says a word that is none of the three.
    pub fn resume_rule_of(&self, card: VendorId) -> vendors::restart_words::Rule {
        self.agent_start_of(card).and_then(|start| start.resume.as_deref()).and_then(vendors::restart_words::Rule::from_key).unwrap_or_default()
    }

    /// The road that the person said a Thread of pi takes (`[agent_start.pi] route`), as the word that `vendors::pi::Route` knows it by; none where nothing was said.
    pub fn pi_route_setting(&self) -> Option<&str> {
        self.agent_start_of(VendorId::Pi)?.route.as_deref()
    }

    /// The way the Threads of the agent with this key are reached by, as the file says it (`[agent_route]`): ACP where it says nothing, which is how every agent was and is reached.
    pub fn agent_route_of(&self, key: &str) -> AgentRoute {
        self.agent_route.get(key).copied().unwrap_or_default()
    }
}

/// Brings `[agent_route]` to what the window works with: the key of each word is the key of a card that has a second way in (`VendorAcpQuirks::sdk_route`), a card's own name for itself is taken for it,
/// and two names of one card keep the first. A word for a card that has no second way, or for no card, is a promise that nothing keeps: it is dropped, and the agent is reached as it always was.
pub(super) fn settle_routes(table: &mut BTreeMap<String, AgentRoute>) {
    let mut kept: BTreeMap<String, AgentRoute> = BTreeMap::new();
    for (name, route) in std::mem::take(table) {
        let Some(card) = vendors::by_key(&name) else { continue };
        if card.spec().acp_quirks.sdk_route().is_some() {
            kept.entry(card.spec().key.to_string()).or_insert(route);
        }
    }
    *table = kept;
}

/// The word of the environment that puts the Threads of an agent on one route, for a test and for a person who tries the other route once: `CURSIO_ROUTE_` and the key of the card in capitals
/// (`CURSIO_ROUTE_DSH=sdk`). It is the first word: it holds over the file's, and a word that names no route is as if it were not there.
pub fn route_word(key: &str) -> String {
    format!("CURSIO_ROUTE_{}", key.to_ascii_uppercase())
}

/// The route that Threads of the agent with this key are reached by: the environment's word (`route_word`), then the file's (`Config::agent_route_of`), then ACP. `env` says what a variable holds, so that a
/// test asks the question with no variable set in the process.
pub fn route_of(key: &str, config: &Config, env: &dyn Fn(&str) -> Option<String>) -> AgentRoute {
    env(&route_word(key)).and_then(|word| AgentRoute::from_key(&word)).unwrap_or_else(|| config.agent_route_of(key))
}

/// The route that a Thread started with this line is reached by, for this computer as it is now (the file and the environment). ACP for a line of an agent that has no second way in, whatever the file says.
/// Read where the Thread starts, so that a change of the setting reaches the next Thread and never one that runs.
pub fn route_for_line(command: &[String]) -> AgentRoute {
    let Some(card) = vendors::acp_vendor(command, "", false).filter(|card| card.acp_quirks.sdk_route().is_some()) else {
        return AgentRoute::default();
    };
    let (config, _) = Config::load();
    route_of(card.key, &config, &|name| std::env::var(name).ok())
}

/// The agent of a card that the line of a Thread starts: the one that the words behind its ` -- ` name, as `vendors::power` reads them (an adapter that an `npx` line runs
/// too). None for a line that is no Thread's, and for a Thread of an agent that is none of the cards. The window that starts the Thread reads it, which a headless build has not.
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
