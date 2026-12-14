//! The default keys that moved since the last release, and the one question a person is asked about each (his b4153).
//!
//! A release that moves a default key changes what a person's fingers do, without a word, for the person who never chose a key for that command: Close tab was Shift-Command-W and is
//! Option-Command-W, and Control-Tab, which went to the next tab, opens the list of recent agents. `MOVED_DEFAULTS` lists the moves of a version, one line for each command and each
//! keyboard (a PC's table is the Mac's twin and does not move with it: `windows.rs`). `due` says which of them are put to a person at the first start of the version that made them: the
//! ones of this keyboard whose command has no key of the person's own and whose old key is not the person's own for another command, that were not asked before. The answers are kept in a small
//! file of their own (`Asked`, `moved_keys.json` beside `update.json`), so that a move is asked once, however the card went away. `keep` says what a press of `Keep` writes, so that the
//! keymap does what the answer says: the person's own keys for the command, as the Keyboard page would write them, with the key taken from the command that has it now. `Use` writes nothing.
//! The card that asks is `workspace/moved_keys.rs`.

use super::edit::{self, Token};
use super::table::{self, Row};
use crate::atomic_file;
use crate::config::KeysConfig;
use crate::update_version;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The keyboard that a move was made for: the table of the Mac's keys, or its twin for Windows (`windows.rs`). A release can move a key on one and leave the other where it stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    Mac,
    Windows,
}

impl Keyboard {
    /// The keyboard of the window that runs: the one whose table is bound (`windows::windows_keys`).
    pub fn here() -> Keyboard {
        if super::windows::windows_keys() { Keyboard::Windows } else { Keyboard::Mac }
    }
}

/// One default key that moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The command, by its id in `table.rs`.
    pub action: &'static str,
    /// The key it had in the last release, spelled as the file spells a chord.
    pub old: &'static str,
    /// The key it has now.
    pub new: &'static str,
    /// The version that made the move: the first start of it is when the person is asked.
    pub version: &'static str,
    /// The keyboard it was made for.
    pub keyboard: Keyboard,
}

/// The default keys that moved since the last release (`0.1.0-alpha.5`), from the history of `table.rs` and `windows.rs` (`git log -S` over them, and the key tables of that release
/// against these): a key that a command had and has no more. A command that only GAINED a key is not a move, and a command that is new has nothing to keep. The five lines are the moves
/// of the release before the record of shipped keys (`shipped.rs`), which finds a move by itself from then on and needs no line: they stay for the person who comes from `0.1.0-alpha.5`.
///
/// - Close tab was Shift-Command-W on a Mac and is Option-Command-W: Shift-Command-W closes the window now. A PC's Close tab is the same (`Alt+Shift+W`, `Ctrl+F4`), so nothing moved there.
/// - Next tab and Previous tab had Control-Tab and Control-Shift-Tab beside their other key, and the two are the list of recent agents now (`recent-agents`, `least-recent-agents`): on a Mac
///   the other key stays (Shift-Command-] and Shift-Command-[), on a PC it is Control-Page Down and Control-Page Up.
pub const MOVED_DEFAULTS: &[Moved] = &[
    Moved { action: "close-tab", old: "cmd-shift-w", new: "alt-cmd-w", version: "0.1.0-alpha.6", keyboard: Keyboard::Mac },
    Moved { action: "next-tab", old: "ctrl-tab", new: "cmd-shift-]", version: "0.1.0-alpha.6", keyboard: Keyboard::Mac },
    Moved { action: "previous-tab", old: "ctrl-shift-tab", new: "cmd-shift-[", version: "0.1.0-alpha.6", keyboard: Keyboard::Mac },
    Moved { action: "next-tab", old: "ctrl-tab", new: "ctrl-pagedown", version: "0.1.0-alpha.6", keyboard: Keyboard::Windows },
    Moved { action: "previous-tab", old: "ctrl-shift-tab", new: "ctrl-pageup", version: "0.1.0-alpha.6", keyboard: Keyboard::Windows },
];

/// How many rounds `keep` takes a key from the commands that have it: a command has few keys and the key is one, so the second round has nothing left to take.
const MOST_ROUNDS: usize = 4;

/// How many answers the file keeps: the table has a handful, and a file that someone filled does not grow what is held in memory.
const MOST_ANSWERS: usize = 200;

/// A move that was put to the person, or is queued to be, and the answer it got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub action: String,
    pub old: String,
    pub new: String,
    /// Whether the person kept the old key. A move whose card went away with no press is as asked and answered `Use`: the new key is what the keymap has.
    pub kept: bool,
    /// Whether the move waits for its card: it was made out at the first start of its version and the card has not been drawn yet (the cards come one at a time, and a person may end the
    /// window with some still to come). It comes at the next start, until it is drawn.
    #[serde(default)]
    pub waiting: bool,
}

/// The moves that were put to the person, as `moved_keys.json` keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    #[serde(default)]
    pub moves: Vec<Answer>,
}

impl Asked {
    /// Where it is kept: the file of the update record's own folder, with a name of its own.
    pub fn beside(update_record: &Path) -> PathBuf {
        update_record.with_file_name("moved_keys.json")
    }

    /// What `path` holds; nothing there, or what cannot be read (it is kept beside as `moved_keys.json.bad` before the next save), is nothing asked.
    pub fn load(path: &Path) -> Asked {
        atomic_file::keep_what_cannot_be_read::<Asked>(path);
        let mut asked: Asked = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        asked.moves.truncate(MOST_ANSWERS);
        asked
    }

    /// Writes it whole, and waits for the disk: it is a small file that is written once for a move, and an answer that a power cut took away would be asked again.
    pub fn save(&self, path: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_file::write(path, &bytes, atomic_file::PRIVATE);
        }
    }

    fn answer_of(&self, one: &Moved) -> Option<&Answer> {
        self.moves.iter().find(|answer| answer.action == one.action && answer.old == one.old && answer.new == one.new)
    }

    /// Whether the move was put to the person already: its card was drawn.
    pub fn has(&self, one: &Moved) -> bool {
        self.answer_of(one).is_some_and(|answer| !answer.waiting)
    }

    /// Whether the move was made out at an earlier start and its card has not been drawn yet.
    pub fn waits(&self, one: &Moved) -> bool {
        self.answer_of(one).is_some_and(|answer| answer.waiting)
    }

    /// Whether the person kept the old key of the move.
    #[cfg(test)]
    pub fn kept(&self, one: &Moved) -> bool {
        self.answer_of(one).is_some_and(|answer| answer.kept)
    }

    /// The move is made out for its card, which is not drawn yet. True when this is a line that was not there (a move that is there is as it was: it waits, or it was asked).
    pub fn queue(&mut self, one: &Moved) -> bool {
        if self.answer_of(one).is_some() || self.moves.len() >= MOST_ANSWERS {
            return false;
        }
        self.moves.push(Answer { action: one.action.to_string(), old: one.old.to_string(), new: one.new.to_string(), kept: false, waiting: true });
        true
    }

    /// The move is put to the person and answered `kept`, or `Use` (false): a move that is there has its answer replaced, not a second line, and it waits no more.
    pub fn put(&mut self, one: &Moved, kept: bool) {
        match self.moves.iter_mut().find(|answer| answer.action == one.action && answer.old == one.old && answer.new == one.new) {
            Some(answer) => {
                answer.kept = kept;
                answer.waiting = false;
            }
            None => {
                if self.moves.len() < MOST_ANSWERS {
                    self.moves.push(Answer { action: one.action.to_string(), old: one.old.to_string(), new: one.new.to_string(), kept, waiting: false });
                }
            }
        }
    }
}

/// Whether the old key of a move is the person's own for another command: they gave it, in the file, to a command that is not the one that moved. Keeping it for the moved command would take it from
/// there, and a person's own key is never taken.
fn old_is_theirs(one: &Moved, keys: &KeysConfig) -> bool {
    let Some(old) = Token::parse(one.old).map(|token| edit::same_token(&token)) else { return true };
    table::all().iter().any(|row| row.id != one.action && edit::is_changed(row, keys) && edit::tokens_of(row, keys).iter().any(|held| edit::same_token(held) == old))
}

/// The moves to put to a person at the start of the version `running`, when the one that ran before it was `last_run` (`update.json`: empty for the first start ever, which asks nothing, as a
/// person who has just come has no habit to keep), on `keyboard`, with the keys the person's file has, and what was asked before: the ones that a version after `last_run` and not after `running`
/// made, or that an earlier start made out and has not drawn the card of yet (`Asked::waits`), whose command exists, may be given keys, and has none of the person's own (a file that spells the
/// table's keys another way has not changed it), whose old key is not the person's own for another command, and that were not asked. In the order of the table.
pub fn due(moves: &[Moved], keyboard: Keyboard, last_run: &str, running: &str, keys: &KeysConfig, asked: &Asked) -> Vec<Moved> {
    let (last_run, running) = (last_run.trim(), running.trim());
    if !update_version::is_version(running) {
        return Vec::new();
    }
    moves
        .iter()
        .copied()
        .filter(|one| {
            one.keyboard == keyboard
                && !update_version::is_newer(running, one.version)
                && !asked.has(one)
                && (asked.waits(one) || update_version::is_newer(last_run, one.version))
                && table::row_of(one.action).is_some_and(|row| row.rebindable && !edit::is_changed(row, keys))
                && !old_is_theirs(one, keys)
        })
        .collect()
}

/// The keys of `row` put in the keys of the person's file, as the Keyboard page puts them: the words of the chords, in order. An empty list is a command with no key.
fn put_keys(keys: &mut KeysConfig, row: &Row, list: &[Token]) {
    keys.rows.insert(row.id.to_string(), list.iter().map(Token::unparse).collect());
}

/// What a press of `Keep` writes: for each command that has the old key as well, its keys without it, and last the keys of the command with the old key first (it is the one that the palette and
/// the menus show) and the keys it has besides. It is what `Pick::Keys` takes: a list for a command that has other keys than the table's, and none for one that goes back to the table's own
/// (its line is taken out of the file). Nothing for a move whose command or key is not there.
pub fn keep(one: &Moved, keys: &KeysConfig) -> Vec<(&'static str, Option<Vec<String>>)> {
    let (Some(row), Some(old)) = (table::row_of(one.action), Token::parse(one.old)) else { return Vec::new() };
    let mut now = keys.clone();
    let mut list = vec![old.clone()];
    let same = edit::same_token(&old);
    list.extend(edit::tokens_of(row, &now).into_iter().filter(|token| edit::same_token(token) != same));
    let mut changed: Vec<&'static Row> = vec![row];
    own(&mut now, row, &list, &KeysConfig::default(), &mut changed);
    // The commands that give the key up come first and the one that takes it last, in the order that the Keyboard page writes a key it takes from another command.
    changed.rotate_left(1);
    changed.into_iter().map(|row| (row.id, edit::stored(row, &now, &edit::tokens_of(row, &now)))).collect()
}

/// `list` becomes the person's own keys for `row` in `now`, and the key is the person's choice for this command now: whoever else has it gives it up, as the Keyboard page takes a key from the
/// command that has it. A command that `protected` has a line of its own for gives nothing up (`shipped.rs` passes the person's file: a key the person set is never taken). The commands that gave
/// a key up are added to `changed`, after the ones that are there.
pub(super) fn own(now: &mut KeysConfig, row: &'static Row, list: &[Token], protected: &KeysConfig, changed: &mut Vec<&'static Row>) {
    put_keys(now, row, list);
    for _ in 0..MOST_ROUNDS {
        let found = edit::clashes(now).into_iter().find_map(|(a, b, chord)| {
            let other = if a.id == row.id {
                b
            } else if b.id == row.id {
                a
            } else {
                return None;
            };
            (!protected.rows.contains_key(other.id)).then_some((other, chord))
        });
        let Some((other, chord)) = found else { break };
        // The clash names the key as the commands are compared (`same_key`), so the keys of the other command are compared so too.
        let taken = edit::same_token(&Token::Chord(chord));
        let rest: Vec<Token> = edit::tokens_of(other, now).into_iter().filter(|token| edit::same_token(token) != taken).collect();
        put_keys(now, other, &rest);
        if !changed.iter().any(|done| done.id == other.id) {
            changed.push(other);
        }
    }
}

/// What the card says of a move, in the words of the window: the question, what the two buttons say, and for each command that gives the old key up when it is kept, one line that says so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub question: String,
    pub keep: String,
    pub use_new: String,
    pub gives_up: Vec<String>,
}

/// The words of the card for a move, by the keys the person's file has now. None where the command or a key is not there.
pub fn words(one: &Moved, keys: &KeysConfig) -> Option<Words> {
    let row = table::row_of(one.action)?;
    let (old, new) = (Token::parse(one.old)?.glyphs(), Token::parse(one.new)?.glyphs());
    let gives_up = keep(one, keys)
        .into_iter()
        .filter(|(id, _)| *id != row.id)
        .filter_map(|(id, _)| table::row_of(id))
        .map(|other| tr_f!("{action} gives up {old}.", action = other.title(), old = old))
        .collect();
    Some(Words {
        question: tr_f!("{action} now uses {new}. Keep {old} instead?", action = row.title(), new = new, old = old),
        keep: tr_f!("Keep {old}", old = old),
        use_new: tr_f!("Use {new}", new = new),
        gives_up,
    })
}
