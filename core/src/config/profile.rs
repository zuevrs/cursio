//! Agent profiles (`[[profile]]`, build150 t2, research31d R10): a name for one way of starting an agent. Each has a name, an agent (one of the
//! cards of `vendors/`: a profile names one and never adds one), a model, an effort, a mode and ONE line that says when to use it. The `+` menu
//! lists them, and a Manager reads them through `agent_list` and starts a helper by the name (`agent start --profile`).
//!
//! The file is read like the other tables of arrays: a value of the wrong kind is left out with its line and column
//! (`Config::parse_keeping_the_good_keys`), a key that is not known is kept and never read, and an entry that cannot be told apart or kept
//! (no name, a second of one name, a name that is too long, no agent word) is left out by `settle`. An agent that is no card is KEPT, so that the
//! Settings card can say so beside it: nothing starts from it.

use super::*;
use crate::vendors::{self, VendorId};

/// How many profiles are kept: a list that a person scrolls, and a Manager reads whole.
pub const MOST_PROFILES: usize = 24;

/// The most letters in a profile's name: it is what a Manager says, and a menu line.
pub const MOST_PROFILE_NAME: usize = 40;

/// The most letters in a model, an effort or a mode word: the words of an agent are a few words long.
pub const MOST_PROFILE_WORD: usize = 80;

/// The most letters in the one line `When to use`.
pub const MOST_PROFILE_WHEN: usize = 200;

/// One `[[profile]]`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProfileConfig {
    /// What a person and a Manager call it (`Review`). Two are told apart by their words in lower case.
    pub name: String,
    /// The agent it starts, as a card knows it: its key (`claude`), its program or its name (`Claude Code`).
    pub agent: String,
    /// The model, as the agent offers it. Left out: the one the agent begins with.
    pub model: Option<String>,
    /// The effort, as the agent words its levels (`high`). Left out: the agent's own.
    pub effort: Option<String>,
    /// The mode, as the agent writes the id of one (`plan`, `acceptEdits`). Left out: the agent's own. What the mode lets the agent do
    /// without asking is what `server_power` reads when a Manager starts a helper by this profile.
    pub mode: Option<String>,
    /// One line that says when to reach for it.
    pub when_to_use: Option<String>,
}

impl ProfileConfig {
    /// The card of the agent it names, none where no card is called that.
    pub fn card(&self) -> Option<VendorId> {
        vendors::by_key(&self.agent)
    }

    /// What the mode of the profile lets its agent do without asking, as the card of the agent says it: `Unknown` where the profile says no mode,
    /// or the card has no row for it (never guessed). A start by this profile asks for at least this much, which is what a Manager's own power is
    /// held against (`vendors::power` reads it from the line itself; this is the same lookup, for a test that reads a profile as data).
    #[cfg(any(test, test_support))]
    pub fn mode_level(&self) -> vendors::power::Level {
        match (self.card(), self.mode.as_deref()) {
            (Some(card), Some(mode)) => vendors::power::mode_row(card.spec(), mode).map_or(vendors::power::Level::Unknown, |row| row.level),
            _ => vendors::power::Level::Unknown,
        }
    }

    /// What the profile starts, in one line for a menu or a row: the agent's name, and the model, the effort and the mode that were said, with a dot
    /// between. An agent that is no card is said as it was written.
    pub fn summary(&self) -> String {
        let agent = self.card().map_or_else(|| self.agent.clone(), |card| card.spec().display_name.to_string());
        let mut words = vec![agent];
        words.extend([&self.model, &self.effort, &self.mode].into_iter().flatten().cloned());
        words.join(" \u{b7} ")
    }

    /// The name as it is told apart: trimmed, in lower case.
    pub fn name_key(name: &str) -> String {
        name.trim().to_lowercase()
    }

    /// The profile that is called `name` in a list of them, in any case.
    pub fn find<'a>(profiles: &'a [ProfileConfig], name: &str) -> Option<&'a ProfileConfig> {
        let wanted = ProfileConfig::name_key(name);
        (!wanted.is_empty()).then(|| profiles.iter().find(|profile| ProfileConfig::name_key(&profile.name) == wanted)).flatten()
    }
}

/// A word of a profile as it is kept: without the characters that turn a line round (`wire::without_turning`), trimmed, one line, none where nothing
/// is left, cut at a whole letter where it is too long.
pub(super) fn word(said: Option<String>, most: usize) -> Option<String> {
    let said = said?;
    let one_line = crate::wire::without_turning(&said).split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = crate::graphemes::head(&one_line, most).to_string();
    (!cut.is_empty() && !cut.chars().any(char::is_control)).then_some(cut)
}

/// Brings the profiles of a file to what the window and the commands work with: each word trimmed and on one line, the first of a name kept,
/// and an entry that cannot be told apart or started from left out. An agent that is no card is not left out here (see the top of the file).
pub(super) fn settle(profiles: &mut Vec<ProfileConfig>) {
    let mut names = std::collections::HashSet::new();
    profiles.retain_mut(|profile| {
        profile.name = crate::wire::without_turning(&profile.name).trim().to_string();
        profile.agent = crate::wire::without_turning(&profile.agent).trim().to_string();
        profile.model = word(profile.model.take(), MOST_PROFILE_WORD);
        profile.effort = word(profile.effort.take(), MOST_PROFILE_WORD);
        profile.mode = word(profile.mode.take(), MOST_PROFILE_WORD);
        profile.when_to_use = word(profile.when_to_use.take(), MOST_PROFILE_WHEN);
        let named = !profile.name.is_empty() && profile.name.chars().count() <= MOST_PROFILE_NAME && !profile.name.chars().any(char::is_control);
        let agent = !profile.agent.is_empty() && profile.agent.chars().count() <= MOST_PROFILE_WORD && !profile.agent.chars().any(char::is_control);
        named && agent && names.insert(ProfileConfig::name_key(&profile.name))
    });
    profiles.truncate(MOST_PROFILES);
}
