//! A key that an entry of `[keys]` types into the Terminal pane that has the keyboard, in place of running a command (`build132`, b648; Rex's
//! `Send Key`). The entry is `send-` and the key, written as `cursio keys` writes one (`ctrl-u`, `alt-b`, `f5`, `shift-tab`, a single character), and
//! its words are the chords that press it, as for any command:
//!
//! ```toml
//! [keys]
//! send-ctrl-u = "cmd-shift-u"
//! send-f5 = ["alt-cmd-r", "ctrl-alt-r"]
//! ```
//!
//! Only a Terminal pane hears it (the bindings live in the `Terminal` context): the field of a Thread is not a terminal, so a Thread is sent nothing.
//! What is typed is `keys::word_bytes` for the pane that has the keyboard. An entry whose key is no key is told when the file is read
//! (`edit::problems`) and is left out. There is no row for it in the palette: a key cannot be picked there without a sheet of its own, so the entry in
//! the file is the feature.

use super::chord::Chord;
use crate::actions::SendKey;
use crate::config::KeysConfig;
use gpui_kit::{App, KeyBinding};

/// What the id of such an entry begins with: the editor's own word for it, since it leaves these entries when every command's keys are put back.
pub const PREFIX: &str = crate::config_edit::SEND_PREFIX;

/// The context the bindings live in: a terminal pane, and no other.
const CONTEXT: &str = "Terminal";

/// The key that an id names when the id is of this kind: `send-ctrl-u` names `ctrl-u`.
pub fn key_of(id: &str) -> Option<&str> {
    id.strip_prefix(PREFIX).filter(|key| !key.is_empty())
}

/// Whether `key` can be typed: it is one that `cursio keys` knows, from the one table of words that both read (`control::key_bytes`).
pub fn is_key(key: &str) -> bool {
    crate::control::key_bytes(key, false).is_some()
}

/// The entries of the file that type a key, each with its key: those whose key is a key. The others are told by `edit::problems` and bind nothing.
pub fn entries(keys: &KeysConfig) -> impl Iterator<Item = (&str, &Vec<String>)> {
    keys.rows.iter().filter_map(|(id, words)| key_of(id).filter(|key| is_key(key)).map(|key| (key, words)))
}

/// The bindings of those entries: one for each chord of each entry, to `SendKey` in the Terminal context. A word that is not one chord (a key after
/// the prefix, a double tap) makes none: an entry that types a key takes chords only, and `edit::problems` says so.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    let mut all = Vec::new();
    for (key, words) in entries(keys) {
        for chord in words.iter().filter_map(|word| Chord::parse(word)) {
            all.extend(super::bindings::bind(&chord.unparse(), Box::new(SendKey(key.to_string())), CONTEXT, cx));
        }
    }
    all
}
