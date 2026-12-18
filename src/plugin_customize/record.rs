//! What a copy remembers of how it came to be: the plugin that it was made from and the choice that the person had at that moment, so that the choice can be given back.
//! A note is a small file of its own for each copy, in the folder of what Cursio keeps of plugins, and holds no secret and nothing that a plugin gave.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What `Session::from` says for a theme that was added from a file and so has no plugin that it was made from: no id is spelled like it, so it can never be taken for one.
pub(crate) const FROM_FILE: &str = "+file";

/// One copy's note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Session {
    /// The id of the copy.
    pub copy: String,
    /// The id of the plugin that it was made from, or `FROM_FILE` for a theme that was added from a file.
    pub from: String,
    /// The background of the Thread that the person had when the copy was made, as the settings file spells it (`ThreadBackground::word`): what Return to original gives back.
    pub background: String,
    /// When the copy was made, in seconds.
    pub made: u64,
}

/// The folder of the notes: beside the folders of what each plugin stores, with a name that begins with a dot, as no id does.
pub(crate) fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins").join(".customize")
}

/// The file of the note of `copy`, or none where `copy` is not an id (a note is a file of a name that the person's data cannot bend).
fn file(data_dir: &Path, copy: &str) -> Option<PathBuf> {
    crate::plugin_host::is_valid_plugin_id(copy).then(|| folder(data_dir).join(format!("{copy}.json")))
}

/// Keeps a note, whole or not at all.
pub(crate) fn save(data_dir: &Path, session: &Session) -> Result<(), String> {
    let file = file(data_dir, &session.copy).ok_or_else(|| format!("`{}` is not a plugin id", session.copy))?;
    let bytes = serde_json::to_vec_pretty(session).map_err(|error| error.to_string())?;
    crate::atomic_file::write(&file, &bytes, crate::atomic_file::Mode::Usual).map_err(|error| format!("write {}: {}", file.display(), crate::io_words::why(&error)))
}

/// The note of `copy`, or none where there is none or it does not read (a note that was cut short by a stop is no note: the copy is a plugin as any other).
pub(crate) fn load(data_dir: &Path, copy: &str) -> Option<Session> {
    let bytes = std::fs::read(file(data_dir, copy)?).ok()?;
    serde_json::from_slice::<Session>(&bytes).ok().filter(|session| session.copy == copy)
}

/// Every note that reads, in the order of the copies' ids.
pub(crate) fn all(data_dir: &Path) -> Vec<Session> {
    let Ok(entries) = std::fs::read_dir(folder(data_dir)) else { return Vec::new() };
    let mut sessions: Vec<Session> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            load(data_dir, name.strip_suffix(".json")?)
        })
        .collect();
    sessions.sort_by(|a, b| a.copy.cmp(&b.copy));
    sessions
}

/// Takes the note of `copy` away (the copy was removed, or its choice was settled).
pub(crate) fn forget(data_dir: &Path, copy: &str) {
    if let Some(file) = file(data_dir, copy) {
        let _ = std::fs::remove_file(file);
    }
}
