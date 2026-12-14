//! Which release channel the person has chosen for an agent whose own update follows one (`vendors::update_feed::Channel`: Claude Code's `autoUpdatesChannel`), read from the agent's OWN settings
//! file and from nothing else. Only the one key is looked at, and what is taken of it is a short word that is compared with the card's: no other text of the file is kept, shown or sent, and the file is
//! never written (the agent's own settings are the person's).
//!
//! What it cannot say, it does not say: a file that is not there, is too big, is no JSON object, has no such key or has a word that is no plain word names no channel, and the feed's newest then
//! stands as it did before the channel was read.

use crate::vendors::update_feed::Channel;
use crate::vendors::VendorSpec;
use std::path::{Path, PathBuf};

/// The largest settings file that is read: a settings file is a few hundred bytes, and one past this is not what the agent wrote.
const MOST_BYTES: u64 = 1024 * 1024;

/// The longest word of a channel that is taken (`latest`, `stable`).
const MOST_LETTERS: usize = 24;

/// The word that the JSON object in `text` has at its top-level `key`, in lower case: none where the text is no JSON object, the key is not there or is not a string, or the string is not a short word of
/// letters (nothing else of the file is ever returned).
pub fn named_in(text: &str, key: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let word = value.as_object()?.get(key)?.as_str()?.trim();
    (!word.is_empty() && word.len() <= MOST_LETTERS && word.chars().all(|letter| letter.is_ascii_alphabetic())).then(|| word.to_ascii_lowercase())
}

/// The folder of an agent's own settings, as the pass and the look at the files read it. A build of the tests has none that exists (the home of the process is the person's, and no test reads it):
/// a test that wants one gives its own (`agents::reach_on`, `reread::reread_in`).
pub fn home_of(spec: &VendorSpec) -> PathBuf {
    if cfg!(test) { PathBuf::from("/nonexistent/agent-home") } else { spec.current_home() }
}

/// Whether the settings file in `folder` (the agent's own) names the channel that trails the feed (`Channel::word`): none of the ways of saying nothing (see the top of the file) is a yes.
pub fn follows(folder: &Path, channel: &Channel) -> bool {
    let text = crate::os_fs::read_plain(&folder.join(channel.file), MOST_BYTES);
    text.and_then(|text| named_in(&text, channel.key)).is_some_and(|word| word == channel.word)
}
