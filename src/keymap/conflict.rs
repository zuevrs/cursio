//! What stands in the way of a key that is about to be given to a command, before it is saved: the other commands whose keys are the same key where
//! both can be pressed, and the commands whose keys the new one starts or goes on from (`cmd-k` and `cmd-k>cmd-s`, a key after the prefix and a sequence
//! that begins with the prefix). The Keyboard page asks it when a key has been recorded, names the first command and jumps to it by its `id`.
//!
//! It reads nothing of its own. It gives the command the key in a copy of the file and asks the passes that the whole file is told by (`edit::clashes`,
//! `chain_clashes`, `sequence_clashes`, `double_clashes`, `waits`), keeping the pairs that the new key is one of, so the page before the save and the banner
//! after it can never disagree about who has a key, in which place, or how a key is compared (`edit::same_key`).
//!
//! The system's own keys are no command's and are not here: `reserved::owner_of` says who holds a chord, `chains::prefix_of` is the prefix, and
//! `edit::prefix_holders` is what a chord that is about to become the prefix meets. A key that a layout types another way, and a key that a command has only
//! outside its home place (the palette's `cmd-k` in a Thread), are the live keymap's to say (`edit::holders`), which hears the press as it arrives; a command's
//! keys here are the ones that the file or the table gives it, as `edit::tokens_of` reads them.
//!
//! Only its tests ask for it so far, so the module stands behind `cfg(test)` (`dead_rules`) until the Keyboard page asks, and the `cfg` goes then.

use super::chains;
use super::chord::Chord;
use super::edit::{self, Token};
use super::table::{self, Row};
use crate::config::KeysConfig;

/// How the key of another command stands to a key that is about to be given to a command. The order is the order of what the page says first: the
/// keys that are the same come before the waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    /// The same key, where both can be pressed: only one of the two runs.
    Same,
    /// The new key is the start of a longer key of the other command (a sequence): the new key runs when the time for the next chord is over.
    Starts,
    /// The new key goes on from the whole key of the other command: that key waits for the next chord before it runs.
    Follows,
}

/// Another command whose key meets the key that is about to be given to a command, and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// The command that has the key: the page names it and jumps to its `id`. When it cannot be changed, a key cannot be taken from it.
    pub row: &'static Row,
    pub hold: Hold,
    /// The chords where the two keys meet, as the passes of the file say them: the key itself for `Same` (none for a double tap, which is no chord), and the
    /// longer of the two keys for `Starts` and `Follows`.
    pub path: Vec<Chord>,
}

/// The other commands whose keys meet `token`, a key that is about to be given to `row` as one more of its keys, in the keys of the file as `keys` has them.
/// None when the key is free, or when `row` cannot be given keys. The first are the commands that have the same key, the ones that cannot be changed
/// before the ones that can (the page offers to take the key from the one it names, and that frees nothing while another holder stays out of its reach),
/// then the others in the order of the table; the commands that wait follow.
///
/// A chord meets the commands that have it where both can be pressed (`edit::overlap`), and a pair that takes turns on a key is none. A sequence is heard
/// wherever the keyboard is, and so is the start of one, so those meet a command whatever its place is. A command's own other keys are no one else's: they
/// are never named, so a key that `row` has already, or goes on from one of its own, meets nothing of its own.
pub fn holders_of(keys: &KeysConfig, row: &Row, token: &Token) -> Vec<Holder> {
    if !row.rebindable {
        return Vec::new();
    }
    // The file as it would be once the key is given: each pass reads the key as the banner over the page will.
    let mut trial = keys.clone();
    let list = edit::with(&edit::tokens_of(row, keys), None, token.clone());
    trial.rows.insert(row.id.to_string(), list.iter().map(Token::unparse).collect());
    let prefix = chains::prefix_of(&trial);
    let whole = edit::whole_path(token, prefix.as_ref());
    let mut found: Vec<Holder> = Vec::new();
    match token {
        Token::Chord(chord) => {
            let wanted = edit::same_key(chord);
            for (first, second, held) in edit::clashes(&trial) {
                if held == wanted {
                    add(&mut found, other_of(first, second, row), Hold::Same, vec![held]);
                }
            }
        }
        Token::Chain(chord) => {
            let wanted = edit::same_key(chord);
            for (first, second, held) in edit::chain_clashes(&trial) {
                if held == wanted {
                    add(&mut found, other_of(first, second, row), Hold::Same, whole.clone().unwrap_or_else(|| vec![held]));
                }
            }
        }
        Token::Double(tap) => {
            for (first, second, held) in edit::double_clashes(&trial) {
                if held == *tap {
                    add(&mut found, other_of(first, second, row), Hold::Same, Vec::new());
                }
            }
        }
        Token::Sequence(_) => {}
    }
    // A key of more than one chord is the same key as a sequence, or a key after the prefix, that walks the same chords.
    if let Some(path) = whole.as_ref().filter(|path| path.len() > 1) {
        for (first, second, held) in edit::sequence_clashes(&trial) {
            if held == *path {
                add(&mut found, other_of(first, second, row), Hold::Same, held);
            }
        }
    }
    if let Some(path) = &whole {
        // A command's own two keys can start one another (`waits` says it of every command); that is no other command.
        for wait in edit::waits(&trial).into_iter().filter(|wait| wait.short.id != wait.long.id) {
            if wait.short.id == row.id && wait.short_path == *path {
                add(&mut found, Some(wait.long), Hold::Starts, wait.long_path);
            } else if wait.long.id == row.id && wait.long_path == *path {
                add(&mut found, Some(wait.short), Hold::Follows, wait.long_path);
            }
        }
    }
    let place = |other: &Row| table::all().iter().position(|each| each.id == other.id);
    found.sort_by_key(|held| (held.hold, held.row.rebindable, place(held.row)));
    // A command that meets the key in two of its own keys is named once for each way.
    found.dedup_by(|later, earlier| later.row.id == earlier.row.id && later.hold == earlier.hold);
    found
}

/// The command of a pair that is not `row`, when `row` is one of the two.
fn other_of(first: &'static Row, second: &'static Row, row: &Row) -> Option<&'static Row> {
    if first.id == row.id {
        Some(second)
    } else if second.id == row.id {
        Some(first)
    } else {
        None
    }
}

fn add(found: &mut Vec<Holder>, other: Option<&'static Row>, hold: Hold, path: Vec<Chord>) {
    if let Some(row) = other {
        found.push(Holder { row, hold, path });
    }
}
