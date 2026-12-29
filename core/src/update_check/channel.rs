//! Which release channel the person has chosen for an agent whose own update follows one (`vendors::update_feed::Channel`: Claude Code's `autoUpdatesChannel`), read from the agent's OWN settings
//! file and from nothing else. Only the one key is looked at, and what is taken of it is a short word that is compared with the card's: no other text of the file is kept, shown or sent, and the file is
//! never written (the agent's own settings are the person's).
//!
//! What it cannot say, it does not say: a file that is not there, is too big, is no JSON object, has no such key or has a word that is no plain word names no channel, and the feed's newest then
//! stands as it did before the channel was read. A file that cannot be read at that moment is another thing (`Standing::Unsaid`): an agent writes its settings in place, and a read that comes
//! while it does finds the file empty, cut short or locked. That says nothing of the channel, so what was known of it before stands, and a limit goes only when a read that is whole says that the channel was left.

use crate::vendors::update_feed::Channel;
use crate::vendors::VendorSpec;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The largest settings file that is read: a settings file is a few hundred bytes, and one past this is not what the agent wrote.
const MOST_BYTES: u64 = 1024 * 1024;

/// The longest word of a channel that is taken (`latest`, `stable`).
const MOST_LETTERS: usize = 24;

/// What a read of an agent's settings says of the channel that trails the feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The settings name it.
    Follows,
    /// They were read, and they name no such channel: there is no file, or it is too big, or a folder, or no JSON object, or has no such key, or another word.
    Left,
    /// They could not be read just now (the folder cannot be looked at, the read failed, or the text is not whole yet): nothing is said of the channel, and what was known of it before stands.
    Unsaid,
}

/// The JSON in `text`, as far as it is whole: none for a text that is cut short, empty or no JSON.
fn parsed(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// The word that the JSON object `value` has at its top-level `key`, in lower case: none where it is no object, the key is not there or is not a string, or the string is not a short word of letters.
fn word_in(value: &serde_json::Value, key: &str) -> Option<String> {
    let word = value.as_object()?.get(key)?.as_str()?.trim();
    (!word.is_empty() && word.len() <= MOST_LETTERS && word.chars().all(|letter| letter.is_ascii_alphabetic())).then(|| word.to_ascii_lowercase())
}

/// The word that the JSON object in `text` has at its top-level `key`, in lower case: none where the text is no JSON object, the key is not there or is not a string, or the string is not a short word of
/// letters (nothing else of the file is ever returned). The tests read a text through it; `standing_of` reads the same two steps apart, since a text that is no JSON is not a text that names no channel.
#[cfg(any(test, test_support))]
pub fn named_in(text: &str, key: &str) -> Option<String> {
    word_in(&parsed(text)?, key)
}

/// The folder of an agent's own settings, as the pass and the look at the files read it. A build of the tests has none that exists (the home of the process is the person's, and no test reads it):
/// a test that wants one gives its own (`agents::reach_on`, `reread::reread_in`).
pub fn home_of(spec: &VendorSpec) -> PathBuf {
    if cfg!(any(test, test_support)) { PathBuf::from("/nonexistent/agent-home") } else { spec.current_home() }
}

/// What the settings file in `folder` (the agent's own) says of the channel that trails the feed (`Channel::word`): `Left` where it says none (see the top of the file), and `Unsaid` where it could not be read whole.
pub fn standing(folder: &Path, channel: &Channel) -> Standing {
    let file = folder.join(channel.file);
    match std::fs::metadata(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Standing::Left,
        Err(_) => return Standing::Unsaid,
        // A folder, a pipe or a file past the bound is no settings file of an agent, and is not read (a read of a pipe waits for ever).
        Ok(meta) if !meta.is_file() || meta.len() > MOST_BYTES => return Standing::Left,
        Ok(_) => {}
    }
    standing_of(std::fs::read_to_string(&file), channel)
}

/// `standing` for a read that is done: what `read` came to, as the file of the channel's settings (a test gives the read that it wants, a failure of the system among them).
pub(super) fn standing_of(read: std::io::Result<String>, channel: &Channel) -> Standing {
    match read {
        // The file went between the look at it and the read of it: it is not there.
        Err(error) if error.kind() == ErrorKind::NotFound => Standing::Left,
        Err(_) => Standing::Unsaid,
        Ok(text) => match parsed(&text) {
            None => Standing::Unsaid,
            Some(value) if word_in(&value, channel.key).is_some_and(|word| word == channel.word) => Standing::Follows,
            Some(_) => Standing::Left,
        },
    }
}
