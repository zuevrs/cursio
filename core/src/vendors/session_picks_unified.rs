//! The unified `cursor-agent`'s reader for `session_picks`: what its screen leaves for a session under `agent-host/sessions/<id>/` in the program's home (`~/.grok`, which `GROK_HOME` moves).
//!
//! SEEN on 2.0.9 (a session that `session/new` made with no prompt, 2026-12-04): the folder holds `meta.json`, `session.sqlite` and small files. Two of them say what a Thread shows in its chips:
//! `grok-session-model` is the id of the model and nothing else (`grok-4.7`, no line break), and `grok-session-effort` is the id of a model, a line break and the level it thinks at (`grok-4.7`, `high`):
//! the ids that the Thread's `model` and `reasoning_effort` options list. The Thread and the screen of this program keep ONE store, so no copy goes between them (`sessions::cursor_live`). The store's own
//! `session.sqlite`, the `meta.json` and every other file of the folder are never read.
//!
//! NOT SEEN: that the screen rewrites these two files the moment a person picks in its menu, and where it keeps its mode (`default`, `plan`, `ask`): the mode is not read. A file that was not written
//! after the screen began says nothing (`STORED_GRACE`: the program may write them back as it starts), and then the pick that the pane held stands, as it does for an agent that has no reader.

use super::session_picks::{Found, Look, Pick};
use super::session_picks_read::STORED_GRACE;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Each of the two files holds a word or two: a file longer than this is none of the program's.
const MOST_FILE: u64 = 1024;
/// An id or a level is one short word.
const MOST_WORD: usize = 128;

/// What the screen of the unified program left for the session of `look` after `since` (Unix seconds). The id is a safe one (`session_picks::read` asks), so it is one name in the folder.
pub(super) fn read(look: &Look, since: u64) -> Found {
    sessions_folder().map(|sessions| read_in(&sessions.join(look.session), since)).unwrap_or_default()
}

/// Where the program keeps its sessions.
#[cfg(not(any(test, test_support)))]
fn sessions_folder() -> Option<PathBuf> {
    Some(super::grok::grok_folder().join("agent-host").join("sessions"))
}

/// In a test, under the folder that the test names for the screen's files, so that no test looks at the person's own home.
#[cfg(any(test, test_support))]
fn sessions_folder() -> Option<PathBuf> {
    crate::sessions::cursor_live::screen_base().map(|base| base.join("grok-home").join("agent-host").join("sessions"))
}

/// What the two files in `folder` say that was picked after `since`: the model, and the level it thinks at where the level's file is the one of that model.
pub(super) fn read_in(folder: &Path, since: u64) -> Found {
    let after = |at: u64| at >= since + STORED_GRACE;
    let model_file = small_file(&folder.join("grok-session-model"));
    // The model that the file names, whenever it was written: the level's file says which model it is the level of, and it is the level of this one or of none.
    let model = model_file.as_ref().and_then(|(_, text)| word_of(text));
    let mut found = Found::default();
    if let Some((at, _)) = &model_file
        && after(*at)
        && let Some(model) = model
    {
        found.model = Some(Pick::Is(model.to_string()));
    }
    if let (Some((at, text)), Some(model)) = (small_file(&folder.join("grok-session-effort")), model) {
        let mut lines = text.lines();
        if after(at)
            && lines.next().and_then(word_of) == Some(model)
            && let Some(level) = lines.next().and_then(word_of)
        {
            found.effort = Some(Pick::Is(level.to_string()));
        }
    }
    found
}

/// A small plain file of the folder as the second it was written at and its text: none where it is something else, is longer than `MOST_FILE` or cannot be read.
fn small_file(file: &Path) -> Option<(u64, String)> {
    let meta = std::fs::metadata(file).ok().filter(|meta| meta.is_file() && meta.len() <= MOST_FILE)?;
    let at = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some((at, std::fs::read_to_string(file).ok()?))
}

/// An id or a level as the program writes it: one word, with no space or control character in it.
fn word_of(text: &str) -> Option<&str> {
    let word = text.trim();
    (!word.is_empty() && word.len() <= MOST_WORD && !word.chars().any(|ch| ch.is_whitespace() || ch.is_control())).then_some(word)
}
