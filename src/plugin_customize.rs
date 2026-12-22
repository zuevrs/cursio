//! Changing a plugin with an agent. The person asks, an agent edits a personal copy of the plugin, and the plugin that it was made from is never touched.
//!
//! The copy is a plugin of its own: its own folder, its own id, and none of what the original was given (no approval, no turn-on, no settings, no stored data),
//! so it stands off until the person turns it on through the same review as any other plugin. `verdict` says what a change comes to: a change that only moves scenes,
//! which the window reads as data and never runs, may be looked at before anything is turned on, and a change to code or to what the plugin may do is not looked at,
//! it waits for the review. `record` keeps what the person had before, so that the choice can be given back.

use crate::plugin_host;
use std::path::{Path, PathBuf};

pub(crate) mod after_review;
pub(crate) mod choice;
pub(crate) mod copy;
pub(crate) mod prompt;
pub(crate) mod record;
pub(crate) mod start;
pub(crate) mod trial;
pub(crate) mod verdict;

#[cfg(test)]
mod after_review_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod mend_tests;
#[cfg(test)]
mod prompt_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod revert_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod support;
#[cfg(test)]
mod trial_tests;
#[cfg(test)]
mod verdict_tests;
#[cfg(test)]
mod walk_tests;

/// Where plugins are and what is kept of them, for the checks of an id that nothing may stand under.
#[derive(Clone, Debug)]
pub(crate) struct Places {
    /// The person's own folder of plugins: where a copy is put.
    pub plugins_dir: PathBuf,
    /// The folder of what is kept: approvals, what plugins store and the notes of a copy.
    pub data_dir: PathBuf,
    /// The settings file, whose words about an id (`[plugins]`, `[plugin.ID]`) a copy must not meet, where there is one.
    pub config_file: Option<PathBuf>,
    /// The folder of the plugins that come with the app, where there is one.
    pub included: Option<PathBuf>,
}

impl Places {
    /// The places of this computer.
    pub(crate) fn here() -> Places {
        Places {
            plugins_dir: crate::config::plugins_dir(),
            data_dir: crate::config::data_dir(),
            config_file: Some(crate::config::config_path()),
            included: crate::plugin_included::dir(),
        }
    }

    /// The folder of the plugin `id`, where the person's own folder of plugins has it, else where the app's has it.
    pub(crate) fn folder_of(&self, id: &str) -> Option<PathBuf> {
        let own = self.plugins_dir.join(id);
        if own.is_dir() {
            return Some(own);
        }
        self.included.as_ref().map(|folder| folder.join(id)).filter(|folder| folder.is_dir())
    }

    /// Whether anything stands under `id`: a folder (whatever the case of its name, as a Mac and a Windows computer see names), a plugin that comes with the app, what an earlier
    /// plugin of that id stored or kept, an approval, or a word of the settings file. A copy takes an id that none of these has, so that nothing that belonged to an earlier plugin
    /// of the name is ever the copy's.
    pub(crate) fn is_taken(&self, id: &str) -> bool {
        let named = |folder: &Path| {
            std::fs::read_dir(folder).is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(id)))
        };
        named(&self.plugins_dir)
            || self.included.as_deref().is_some_and(named)
            || plugin_host::plugin_data_dir(&self.data_dir, id).exists()
            || plugin_host::ApprovalStore::load(&self.data_dir).plugins.contains_key(id)
            || self.config_file.as_deref().is_some_and(|file| crate::os_fs::read_text(file).is_ok_and(|text| text.contains(id)))
    }
}
