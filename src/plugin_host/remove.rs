//! Taking a plugin away for good: every place that keeps something of it, in an order that never leaves a plugin that is gone from the list
//! and could still come back.
//!
//! A plugin is kept in five places. Its folder, `<plugins dir>/<id>`. The person's approval of it, one entry of `approved.json`. What the
//! person said of it in `config.toml`: its id in `[plugins] enabled` and its `[plugin.<id>]` table (taken out by the host's backend, through
//! `config_edit::forget_plugin`, which this file does not know). What it left in Cursio's data folder: `plugins/<id>/` (its store, its log, the
//! record of its last build and the record of where it came from) and its snapshots in `plugins/.snapshots/<id>/`. And the links that its skills
//! made in the agents' folders (`library_skills::forget_plugin_skills`).
//!
//! The supervisor turns the plugin off and stops its process before it calls `remove_files`, which takes the approval first and the folder last.
//! The folder is what the list of plugins is made of, so a removal that is cut short leaves a plugin that is still listed, off and not approved,
//! that a person can remove again, and never one that is gone from the list and could still be run.

use super::*;

/// What is kept of a plugin, one flag for each place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub folder: bool,
    pub approval: bool,
    /// What `config.toml` says of it. Only a caller that has read the config knows it: `kept` and `remove_files` leave it false.
    pub settings: bool,
    pub data: bool,
    pub snapshots: bool,
}

impl Kept {
    /// Whether there is anything to take away.
    pub fn anything(&self) -> bool {
        self.folder || self.approval || self.settings || self.data || self.snapshots
    }

    /// The places, as words for a line that says what is taken: `its folder, its approval and its stored data`.
    pub fn words(&self) -> String {
        let mut places = Vec::new();
        for (kept, words) in [
            (self.folder, "its folder"),
            (self.approval, "its approval"),
            (self.settings, "its settings"),
            (self.data, "its stored data"),
            (self.snapshots, "its snapshots"),
        ] {
            if kept {
                places.push(words);
            }
        }
        match places.as_slice() {
            [] => "nothing".to_string(),
            [only] => (*only).to_string(),
            [first @ .., last] => format!("{} and {last}", first.join(", ")),
        }
    }
}

/// What is kept of plugin `id` in the places of files. A folder is there when something stands at its place, a link to a folder that is not
/// there any more included.
pub fn kept(plugins_dir: &Path, data_dir: &Path, id: &str, approvals: &ApprovalStore) -> Kept {
    Kept {
        folder: std::fs::symlink_metadata(plugins_dir.join(id)).is_ok(),
        approval: approvals.plugins.contains_key(id),
        settings: false,
        data: plugin_data_dir(data_dir, id).exists(),
        snapshots: crate::plugin_install::snapshots_dir_for(data_dir, id).exists(),
    }
}

/// Takes away what `path` is: a folder with all that is in it, a link without what it points to (a plugin that a person linked from their own
/// folder of work is unlinked and the work stays), a file. What is not there is not a failure.
fn take(path: &Path) -> std::io::Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if meta.file_type().is_symlink() {
        // A link to a folder is taken as a file on a Unix and as a folder on Windows.
        std::fs::remove_file(path).or_else(|_| std::fs::remove_dir(path))
    } else if meta.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Takes away the files of plugin `id`: its approval (in `approvals`, which is saved), then its data, its snapshots and, last, its folder.
/// Says what there was to take, or why a place could not be taken: the places after it are left, the folder with them, so that the plugin is
/// still there to be removed again. An `id` that is not a plugin's is refused before anything is looked at, for it is made into a path.
pub fn remove_files(plugins_dir: &Path, data_dir: &Path, id: &str, approvals: &mut ApprovalStore) -> Result<Kept, String> {
    if !is_valid_plugin_id(id) {
        return Err(format!("`{id}` is not a valid plugin id"));
    }
    let had = kept(plugins_dir, data_dir, id, approvals);
    if had.approval {
        let record = approvals.plugins.remove(id);
        if let Err(error) = approvals.save(data_dir) {
            if let Some(record) = record {
                approvals.plugins.insert(id.to_string(), record);
            }
            return Err(crate::io_words::cannot_at("save", &ApprovalStore::path(data_dir), &error));
        }
    }
    for path in [plugin_data_dir(data_dir, id), crate::plugin_install::snapshots_dir_for(data_dir, id), plugins_dir.join(id)] {
        take(&path).map_err(|error| crate::io_words::cannot_at("remove", &path, &error))?;
    }
    Ok(had)
}
