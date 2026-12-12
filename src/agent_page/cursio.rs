//! What the section `Cursio in <Agent>` of the page of one agent says that facts decide, with no window in it: the entries of the chip of Cursio's tools for this agent, which
//! one stands and what a Thread of the agent is given in the folder, and what a helper that the agent starts may do at most. The window draws it; each promise is a test.
//!
//! The level of Cursio's tools is the agent's own where the person set one (`[agent_start.NAME] tools`, `config::AgentStart`), else the general level of the Tools page. The rule of a
//! project still LOWERS the agent's own level and never raises it, and the master switch (`remote_control`) turns every level off: `View::tools_for` decides it, and this file only
//! says what it decided and why.

use crate::config::project::{Key, View};
use crate::config::{ChatTools, Config};
use crate::vendors::VendorId;
use crate::vendors::power::{self, Level};
use crate::vendors::restart_words::Rule;

/// The levels the chip offers after its first entry, from none to the most, in the words of the Tools page.
pub const LEVELS: [ChatTools; 4] = [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All];

/// The words of a level.
pub fn level_words(level: ChatTools) -> &'static str {
    match level {
        ChatTools::None => tr!("No tools"),
        ChatTools::Read => tr!("Look only"),
        ChatTools::Panes => tr!("Panes and browser"),
        ChatTools::All => tr!("Also the screen"),
    }
}

/// The place of a level on the ladder, from none to the screen.
fn rank(level: ChatTools) -> u8 {
    LEVELS.iter().position(|one| *one == level).map_or(0, |at| at as u8)
}

/// One entry of the chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The level that a pick of it sets for the agent; none is the entry that follows the general level, which takes the agent's own level out.
    pub level: Option<ChatTools>,
    pub shown: String,
}

/// The chip of Cursio's tools for one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub entries: Vec<Entry>,
    /// The entry that is lit: the agent's own level, else the first.
    pub lit: usize,
    /// What a Thread of this agent is given in the folder, after the folder's rule and the master switch.
    pub given: ChatTools,
    /// The words under the row, quiet, one after another: where the level comes from, what lowers it, and the master switch when it is shut.
    pub says: Vec<String>,
}

/// The chip for `card` in a folder whose settings are `view` (the general ones where the window has no folder).
pub fn tools(card: VendorId, config: &Config, view: &View) -> Tools {
    let title = card.spec().display_name;
    let own = config.agent_start_of(card).and_then(|start| start.tools);
    let given = view.tools_for(config, Some(card));
    let mut entries = vec![Entry { level: None, shown: tr!("Same as all agents").to_string() }];
    entries.extend(LEVELS.iter().map(|level| Entry { level: Some(*level), shown: level_words(*level).to_string() }));
    let lit = own.map_or(0, |level| 1 + LEVELS.iter().position(|one| *one == level).unwrap_or(0));
    let mut says: Vec<String> = Vec::new();
    match own {
        Some(_) => says.push(tr_f!("Set for {agent} only", agent = title)),
        None if view.is_set(Key::ChatTools) => says.push(tr_f!("{level}, by this project\u{2019}s rule", level = level_words(view.chat_tools))),
        None => says.push(tr_f!("{level}, as the Tools page has it", level = level_words(view.chat_tools))),
    }
    if let Some(own) = own
        && config.remote_control
        && view.is_set(Key::ChatTools)
        && rank(view.chat_tools) < rank(own)
    {
        says.push(tr_f!("This project\u{2019}s rule lowers it to {level}", level = level_words(view.chat_tools)));
    }
    if !config.remote_control {
        says.push(tr!("Off while remote control is off").to_string());
    }
    Tools { entries, lit, given, says }
}

/// What a helper that a Thread of this agent starts may do at most: the level of the start line that the agent's Thread has with the words of the person's table, as `vendors::power`
/// reads a line (a helper never starts with more power than its Manager).
pub fn helper_level(line: &str) -> Level {
    power::level_by(line)
}

/// The words of what a helper may do at most, after `A worker it starts may`: a short word for the row, and the same in a sentence's words. None where the card of the agent says nothing
/// of its power.
pub fn helper_words(level: Level) -> Option<(&'static str, &'static str)> {
    match level {
        Level::Unknown => None,
        Level::Safe => Some((tr!("ask first"), tr!("ask before it acts"))),
        Level::Edits => Some((tr!("edit files"), tr!("change files without asking"))),
        Level::Full => Some((tr!("do anything"), tr!("do anything without asking"))),
    }
}

/// One entry of the row `After a restart`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestartEntry {
    /// The rule that a pick of it says for the agent.
    pub rule: Rule,
    pub shown: String,
}

/// The row `After a restart` of one agent: the three rules, the one that stands, and the line under the row that says what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restart {
    pub entries: Vec<RestartEntry>,
    /// The entry that stands: the agent's own rule, else the usual one.
    pub lit: usize,
    pub says: String,
}

/// The words of a rule, as the choice of the row shows it.
pub fn rule_words(rule: Rule) -> &'static str {
    match rule {
        Rule::Same => tr!("As it was started"),
        Rule::Safe => tr!("Without extra power"),
        Rule::Plain => tr!("Session only"),
    }
}

/// What a rule does, in the line under the row.
fn rule_says(rule: Rule) -> &'static str {
    match rule {
        Rule::Same => tr!("Comes back with every flag, including ones that give it more power."),
        Rule::Safe => tr!("Comes back without flags that give it more power. Its model and folder stay."),
        Rule::Plain => tr!("Comes back to its session. Only flags that limit it stay."),
    }
}

/// The row for `card` where the config says `config`: how the agent that ran in a pane comes back after a restart (`[agent_start.NAME] resume`). None for a card that has no words for the
/// rules to decide about (`VendorSpec::restart_words`): all three would give it the same line.
pub fn restart(card: VendorId, config: &Config) -> Option<Restart> {
    if card.spec().restart_words.is_empty() {
        return None;
    }
    let rule = config.resume_rule_of(card);
    let entries = Rule::ALL.iter().map(|rule| RestartEntry { rule: *rule, shown: rule_words(*rule).to_string() }).collect();
    let lit = Rule::ALL.iter().position(|one| *one == rule).unwrap_or(0);
    Some(Restart { entries, lit, says: rule_says(rule).to_string() })
}
