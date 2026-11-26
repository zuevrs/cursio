//! A key put on a command where the command is (b2510): the palette's `Set shortcut` and the Keyboard page both end in one of these, and the window says it with a way back
//! (`Remapped New Tab to ⌘T`, Undo). This is the arithmetic of it, with no window in it: what the file would keep for the command, what it kept before (the way back), and the words.
//! The rules of what a press can be, which key is another command's and what the file keeps for a list of keys are `edit`'s; nothing here repeats them.

use super::chord::Chord;
use super::edit::{self, Token};
use super::table::Row;
use crate::config::KeysConfig;

/// What the `[keys]` table of the file is told for some commands: the words of their keys, or none to take the line out (the command has the keys the table gives it). The shape of
/// `Pick::Keys`, so that a remap and its way back are written by the one writer.
pub type Lines = Vec<(&'static str, Option<Vec<String>>)>;

/// A key that was put on a command, and the way back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remapped {
    /// What the file keeps from now on.
    pub now: Lines,
    /// What it kept before, for the same commands: writing it undoes the remap whole.
    pub before: Lines,
    /// What the line at the foot of the window says, `Remapped New Tab to ⌘T`.
    pub words: String,
}

/// What a recorded chord comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The command has the key now.
    Remapped(Remapped),
    /// The command has this key already: nothing changes.
    Same,
    /// Another command has the key: nothing changes, and the recording says which command has it.
    Taken(&'static Row),
}

/// The chord `chord` given to `row`, in the place of its key at `at` or as one more when `at` is none. `taken` is the other command that this press runs, as `edit::taken_by` found
/// it: a key that is another command's is not taken from there.
pub fn put(row: &'static Row, keys: &KeysConfig, at: Option<usize>, chord: Chord, taken: Option<&'static Row>) -> Outcome {
    let list = edit::tokens_of(row, keys);
    let token = Token::Chord(chord);
    if list.contains(&token) {
        return Outcome::Same;
    }
    if let Some(other) = taken {
        return Outcome::Taken(other);
    }
    let now = vec![(row.id, edit::stored(row, keys, &edit::with(&list, at, token.clone())))];
    Outcome::Remapped(Remapped { before: before(keys, &now), words: words(row, &token), now })
}

/// What the file keeps now for the commands that `rows` names, in the shape that writes it back: the line it has, or none where it has no line.
pub fn before(keys: &KeysConfig, rows: &[(&'static str, Option<Vec<String>>)]) -> Lines {
    rows.iter().map(|(id, _)| (*id, keys.rows.get(*id).cloned())).collect()
}

/// What is said when `token` was put on `row`: the command by its name and the key as the system draws it.
pub fn words(row: &Row, token: &Token) -> String {
    tr_f!("Remapped {command} to {keys}", command = row.title(), keys = token.glyphs())
}
