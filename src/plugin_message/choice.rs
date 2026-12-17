//! Which plugin draws the messages: the one that a person chose, if it can.
//!
//! Nothing draws messages until a person says so. A plugin that declares `[messages]` has a switch in its card (`SWITCH`, written to `[plugin.ID] messages = true`), and that switch is the
//! whole choice: there is no default, no first come and no automatic pick, so installing, enabling or updating a plugin never changes how a Thread looks. Turning the switch off, turning the
//! plugin off, taking it away, or a plugin whose code is not running, gives the Thread back to Cursio at once, and a plugin that comes back is drawn again only if its switch is still on.
//!
//! One plugin draws at a time. Two switches on is a mistake that no plugin may settle for the person (the file can be edited by hand): neither draws, and each card says why
//! (`Resolved::Conflict`), so that the person turns one of them off.

use super::{API, Role, SWITCH};
use crate::config::Config;

/// What the choice looks at for each plugin that declares `[messages]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    /// The version of the contract that its manifest names (`[messages] api`).
    pub api: u32,
    /// The kinds of message that its manifest asks to draw.
    pub roles: Vec<Role>,
    /// Whether its code is running in this window now.
    pub runs: bool,
    /// Whether its switch is on.
    pub chosen: bool,
}

/// The plugin that draws, and what it draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub roles: Vec<Role>,
}

impl Provider {
    /// Whether it draws messages of this kind.
    pub fn draws(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }
}

/// How the choice came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    /// No plugin draws: nothing was chosen, or what was chosen is not up. The Thread is as Cursio draws it.
    Stock,
    /// This plugin draws.
    Plugin(Provider),
    /// More than one switch is on, and none draws. The ids, in order.
    Conflict(Vec<String>),
}

/// The plugin that draws among `candidates`.
pub fn resolve(candidates: &[Candidate]) -> Resolved {
    let mut chosen: Vec<&Candidate> = candidates.iter().filter(|candidate| candidate.chosen && candidate.api == API).collect();
    chosen.sort_by(|a, b| a.id.cmp(&b.id));
    match chosen.as_slice() {
        [] => Resolved::Stock,
        [one] if one.runs && !one.roles.is_empty() => Resolved::Plugin(Provider { id: one.id.clone(), roles: one.roles.clone() }),
        [_] => Resolved::Stock,
        many => Resolved::Conflict(many.iter().map(|candidate| candidate.id.clone()).collect()),
    }
}

/// The ids of the plugins whose switch is on in this config, in order: what the person chose, whether or not the plugin is there.
pub fn chosen(config: &Config) -> Vec<String> {
    config.plugin.iter().filter(|(_, entry)| entry.settings.get(SWITCH).and_then(serde_json::Value::as_bool) == Some(true)).map(|(id, _)| id.clone()).collect()
}
