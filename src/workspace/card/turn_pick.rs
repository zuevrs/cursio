//! The turns of a Thread, one at a time: which turns of a Thread were kept (the list the picker of the Changes side offers), and what ONE
//! of them changed (its files, and the diff of each). The group `Changed in the last turn` (`turn_group`) is the newest of these; this is
//! what an older turn is read from, so that a person who asks "what did it do in the third turn?" is told by the checkpoints that the
//! engine keeps at the start and at the end of every turn (`checkpoint`, `acp::engine::keep`) and not by the cards of the Thread.
//!
//! It only READS. Nothing here writes a file, stages one or takes a turn back: the Thread's end-of-turn `Undo All` is the one way back,
//! and it stays the last turn's. There is no window here either, so that what is listed, cut and read can be tested with a temporary git
//! folder; the window asks `dated` and `read` out of the way of a frame, as `turn_group` asks `changed_files`.
//!
//! A turn is read as the tree at its start against the tree at its end, which is how the engine counted its files (`Item::Checkpoint`) and
//! how an undo plans its work. A checkpoint's parent is the project's HEAD of that moment and not the checkpoint before it, so "the
//! commit against its parent" would be everything that was not committed yet, and the first turn's files would show in every later turn.

use crate::chat::Item;
use crate::chat_checkpoint::Turn;
use crate::checkpoint::{self, FileChange};
use crate::{diff, graphemes};
use std::collections::HashMap;
use std::path::PathBuf;

/// The most turns that are listed: the newest. A longer Thread's older turns are not offered (the store itself keeps 200).
pub(in crate::workspace) const MOST_TURNS: usize = 50;
/// The most letters of the message that began a turn that the menu keeps, with the ellipsis: a line of the menu is about this wide.
pub(in crate::workspace) const WORDS_MOST: usize = 56;

/// What is said of a turn whose checkpoints are not there any more (the words of `chat_checkpoint::read`).
const GONE: &str = tr_const!("The checkpoint of this turn is gone");

/// A turn that was kept, as a line of the picker's menu has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Kept {
    /// Where its checkpoints are and by what name; `turn.n` is the number the picker says (`Turn 3`).
    pub(in crate::workspace) turn: Turn,
    /// When it ended, in seconds since 1970, as its end checkpoint says; 0 until `dated` has asked.
    pub(in crate::workspace) at: i64,
    /// The first words of the message of the person that began it, as one line cut whole (see `words_of`); empty where no message did.
    pub(in crate::workspace) words: String,
    /// How many files it changed; a turn that changed none is listed all the same, with 0.
    pub(in crate::workspace) files: usize,
}

/// The turns that the items of a Thread say were kept, newest first, the newest `MOST_TURNS` of them: the number, the place of the
/// checkpoints, the count of files and the words of the message that began each. A turn begins with the first message of the person that
/// is not queued after the footer of the turn before (a message that was typed while the agent worked sits after the footer of that turn
/// and flips in place when its own begins), so the words are what that turn was asked. This reads the items only (no git: `dated` is the
/// one that asks it), so it is for the thread of a window.
pub(in crate::workspace) fn told(items: &[Item]) -> Vec<Kept> {
    let mut out = Vec::new();
    let mut began = 0;
    for (at, item) in items.iter().enumerate() {
        if !matches!(item, Item::Footer { .. }) {
            continue;
        }
        if let Some(Item::Checkpoint { turn, scope, root, files }) = items.get(at + 1) {
            let asked = items[began..at].iter().find_map(|item| match item {
                // A prompt that another agent sent has its mark in front of its words (`control::tagged`), which the row of the Thread leaves off: the list says the words alone.
                Item::User { text, queued: false, .. } => Some(crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words)),
                _ => None,
            });
            let turn = Turn { root: PathBuf::from(root), scope: scope.clone(), n: *turn };
            out.push(Kept { turn, at: 0, words: asked.map(words_of).unwrap_or_default(), files: *files });
        }
        began = at + 1;
    }
    out.reverse();
    out.truncate(MOST_TURNS);
    out
}

/// A person's message as the one line the menu keeps of it: the blanks of every kind (a new line, a tab) made one space, the characters
/// that are not text (a bell, an escape) left out, and the rest cut to `WORDS_MOST` letters at the end of a whole cluster, with an ellipsis
/// where something was left. It reads no more of a message than the line needs, so a message of 20 MB costs what a short one does.
fn words_of(text: &str) -> String {
    let mut line = String::new();
    let mut letters = 0;
    for word in text.split_whitespace() {
        // Two letters past the end of the cut are all that a boundary needs to be found by, and a word of 20 MB is not copied for them: this
        // is a bound on the work, and the cut itself is `graphemes::head` below.
        let word: String = word.chars().filter(|ch| !ch.is_control()).take(WORDS_MOST + 1).collect();
        if word.is_empty() {
            continue;
        }
        if letters > 0 {
            line.push(' ');
            letters += 1;
        }
        line.push_str(&word);
        letters += word.chars().count();
        if letters > WORDS_MOST {
            break;
        }
    }
    if letters <= WORDS_MOST {
        return line;
    }
    format!("{}\u{2026}", graphemes::head(&line, WORDS_MOST - 1).trim_end())
}

/// `listed` with the time that each turn ended, from its checkpoints, and without the turns whose checkpoints are not there any more (they
/// were cleared away, or the folder is not the project's any more: there is nothing to read for them). Each project and scope is asked of
/// git once. This asks git, and is not for the thread of a window.
pub(in crate::workspace) fn dated(mut listed: Vec<Kept>) -> Vec<Kept> {
    let mut ends: HashMap<(PathBuf, String), HashMap<u32, i64>> = HashMap::new();
    listed.retain_mut(|one| {
        let ends = ends.entry((one.turn.root.clone(), one.turn.scope.clone())).or_insert_with(|| ends_of(&one.turn));
        match ends.get(&one.turn.n) {
            Some(at) => {
                one.at = *at;
                true
            }
            None => false,
        }
    });
    listed.truncate(MOST_TURNS);
    listed
}

/// The turns of `turn`'s scope that have both of their checkpoints, with when each ended; nothing where git could not say.
fn ends_of(turn: &Turn) -> HashMap<u32, i64> {
    match checkpoint::turns(&turn.root, &turn.scope) {
        Ok(turns) => turns.into_iter().filter_map(|one| one.start.as_ref().and(one.end.as_ref()).map(|end| (one.n, end.at))).collect(),
        Err(_) => HashMap::new(),
    }
}

/// Whether the picker is drawn for these turns: a Thread with one turn that was kept has nothing to pick between, and one with none (the
/// key `checkpoints` is off, or an agent in a Terminal) keeps the group of the last turn as it was.
pub(in crate::workspace) fn shown(listed: &[Kept]) -> bool {
    listed.len() >= 2
}

/// What the picker calls the turn `n` of those that were kept up to `newest`: `Turn 3 of 7`.
pub(in crate::workspace) fn label(n: u32, newest: u32) -> String {
    tr_f!("Turn {n} of {newest}", n = n, newest = newest)
}

/// One file that a turn changed, as the rows of the picked turn have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct TurnFile {
    /// What git said of it between the two checkpoints: its path, where a renamed file was, and what became of it.
    pub(in crate::workspace) change: FileChange,
    /// How many lines went in and came out; none for a file that was moved, whose lines are told by its old name and its new one.
    pub(in crate::workspace) count: Option<diff::Count>,
}

/// What ONE turn changed: its files in the order of their paths, and the two trees that its diffs are made between.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Read {
    pub(in crate::workspace) turn: Turn,
    /// The tree that its diffs begin from (the project at the start of the turn, with what git brought in meanwhile put in) and the tree at its end.
    trees: (String, String),
    pub(in crate::workspace) files: Vec<TurnFile>,
}

/// The files that `turn` changed between its two checkpoints, with the lines each one put in and took out. A path that is not a valid name
/// is left out, since no row can be that file. A turn that is not there says so, in the words of `chat_checkpoint::read`. This asks git, and
/// is not for the thread of a window.
pub(in crate::workspace) fn read(turn: &Turn) -> Result<Read, String> {
    let turns = checkpoint::turns(&turn.root, &turn.scope).map_err(|error| error.to_string())?;
    let found = turns.into_iter().find(|one| one.n == turn.n);
    let (Some(start), Some(end)) = (found.as_ref().and_then(|one| one.start.as_ref()), found.as_ref().and_then(|one| one.end.as_ref())) else {
        return Err(tr!(GONE).to_string());
    };
    // What git brought in meanwhile (a pull, a rebase, a checkout) is not what the turn changed: its files are read from the start with that put in.
    let base = checkpoint::turn_base(&turn.root, start, end);
    let changes = checkpoint::turn_diff(&turn.root, &base, &end.tree).map_err(|error| error.to_string())?;
    // The counts are a courtesy: a file is listed without them when git cannot say.
    let counts = checkpoint::numstat(&turn.root, &base, &end.tree).map(|said| diff::parse_numstat(&said)).unwrap_or_default();
    let mut files: Vec<TurnFile> = changes
        .into_iter()
        .filter(|change| change.utf8)
        .map(|change| {
            let count = if change.from.is_some() { None } else { counts.get(&change.path).copied() };
            TurnFile { change, count }
        })
        .collect();
    files.sort_by(|a, b| a.change.path.cmp(&b.change.path));
    Ok(Read { turn: turn.clone(), trees: (base, end.tree.clone()), files })
}

impl Read {
    /// The diff of one of the files, as git writes it between the two trees of the turn (a file that was only moved has a header and no
    /// lines), as a job that owns what it needs, to be run out of the way of the window: it asks git, and is not for the thread of a window.
    pub(in crate::workspace) fn patcher(&self, file: &TurnFile) -> impl FnOnce() -> Result<String, String> + Send + 'static {
        let (root, trees, change) = (self.turn.root.clone(), self.trees.clone(), file.change.clone());
        move || checkpoint::patch(&root, &trees.0, &trees.1, &change).map_err(|error| error.to_string())
    }
}

/// The newest turn of a Thread that has a checkpoint, whether or not it changed a file, and where its mark is among the items. It looks from
/// the end, so a frame that asks costs the items since the last turn and not the whole Thread.
pub(in crate::workspace) fn latest(items: &[Item]) -> Option<(usize, Turn)> {
    let at = items.iter().rposition(|item| matches!(item, Item::Checkpoint { .. }))?;
    let Item::Checkpoint { turn, scope, root, .. } = &items[at] else { return None };
    Some((at, Turn { root: PathBuf::from(root), scope: scope.clone(), n: *turn }))
}

/// The older turn that the picker is on, when it is on one: `picked` names a turn that is listed and is not the newest. A turn that was
/// picked and is gone (its checkpoints were cleared away) is no pick: the list is of the newest turn again.
pub(in crate::workspace) fn looking(listed: &[Kept], picked: Option<u32>) -> Option<&Kept> {
    let picked = picked?;
    if listed.first()?.turn.n == picked {
        return None;
    }
    listed.iter().find(|one| one.turn.n == picked)
}

/// Where an arrow of the picker goes from the turn `from` (the newest when none is picked): the turn before it, or the one after it, in
/// `listed`, which is newest first. None at the ends, and for a turn that is not listed.
pub(in crate::workspace) fn step(listed: &[Kept], from: Option<u32>, older: bool) -> Option<u32> {
    let at = match from {
        Some(n) => listed.iter().position(|one| one.turn.n == n)?,
        None => 0,
    };
    let to = if older { at + 1 } else { at.checked_sub(1)? };
    listed.get(to).map(|one| one.turn.n)
}

/// What is said of a file of a turn that has no line to show: one that was only moved, and any other whose change is not in its lines
/// (a mode, say).
pub(in crate::workspace) fn nothing_to_show(kind: checkpoint::ChangeKind) -> &'static str {
    match kind {
        checkpoint::ChangeKind::Renamed => tr!("The file was only moved: its lines are the same."),
        _ => tr!("The turn changed this file, but not in a line that can be shown."),
    }
}

/// How many files a turn changed, as the menu of the picker says it.
pub(in crate::workspace) fn files_words(files: usize) -> String {
    match files {
        0 => tr!("no files").to_string(),
        files => tr_n!(files, "{n} file", "{n} files"),
    }
}

#[cfg(test)]
#[path = "turn_pick_tests.rs"]
mod tests;

// What the picker shows in a project that has a commit (`fix114`, q3).
#[cfg(test)]
#[path = "turn_pick_head_tests.rs"]
mod head_tests;
