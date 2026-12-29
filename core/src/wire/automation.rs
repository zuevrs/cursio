//! What an agent asks of the person about an Automation (`cursio automation add|edit|remove`, and the `automation_*` tools of `cursio mcp`), as it travels to the session server.
//!
//! An Automation is a `[[schedule]]` of the config file, and an agent never writes the file: it ASKS (`Request::Automation`). The server looks at what only it can know (who asks, whether that one
//! may make this one, what the Automation would start) and puts the change to the person as a card in a window; the file is written when the person says yes. A command that a person types
//! writes the file itself, so the server only tells it that nothing was asked (`Reply::Automation::by_person`).

use serde::{Deserialize, Serialize};

/// What an Automation says, in the words of the form that the Settings window has and of `cursio automation`. A word that is left out stays as it is on an edit, and is not in the entry
/// on an add; an edit that says an empty word takes it out of the entry.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct AutomationFields {
    /// When it runs: `daily 09:00`, `every 30m`, `weekdays 18:30`, a cron line, `on file_changed "src/**"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The folder that a command or an agent starts in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The agent that is started, as its start line says it (`claude`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// What the agent is asked once it has come up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// A command to run in a pane of its own, in place of an agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Whether a run that is due while the one before it goes on waits for it (`true`) or is skipped (`false`); not said, it stays as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<bool>,
}

/// What is asked.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Automation {
    /// A new Automation called `name`.
    Add { name: String, fields: AutomationFields },
    /// The Automation called `name` says what `fields` say from now on, and is called `rename` when that is given.
    Edit {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rename: Option<String>,
        fields: AutomationFields,
    },
    /// The Automation called `name` is taken out.
    Remove { name: String },
}

impl Automation {
    /// The name of the Automation that the ask is about: the one it has now, for an edit that gives it another.
    pub fn name(&self) -> &str {
        match self {
            Automation::Add { name, .. } | Automation::Edit { name, .. } | Automation::Remove { name } => name,
        }
    }

    /// The word of the command line for what is asked.
    pub fn verb(&self) -> &'static str {
        match self {
            Automation::Add { .. } => "add",
            Automation::Edit { .. } => "edit",
            Automation::Remove { .. } => "remove",
        }
    }
}
