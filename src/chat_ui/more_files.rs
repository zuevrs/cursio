//! The files of the folders that a Thread's agent has besides its own, which an `@` names.
//!
//! A Thread of a Project that keeps more folders works in them as in one (`project_folders`), so a person who types `@README` means the one of any of them. The folders are the ones that the engine told the Thread the
//! agent HAS (`Terminal::project_folders_told`), never one that a setting names and never a folder beside them: nothing is read of a place that the agent was not given. Each is walked once, away from the keys and on
//! its own, so that a folder that is slow or huge holds up no other and no key, and its files are named by their paths from the folder the agent works in (`../web/src/main.rs`), as every file of an `@` is, so that
//! two folders with a file of one name are two rows with two places, and what is chosen is told to the agent in words that it reads from where it stands.

use crate::chat_offer::{AGENT_HINT, Offer};
use crate::file_find::Narrowing;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// How many rows of the list all the other folders may take together: their best, and no more, since the list is for the Thread's own folder first.
pub(super) const MOST: usize = 3;

/// One of the other folders, with the files that a walk of it found.
pub(super) struct Folder {
    /// Where the folder is.
    pub place: PathBuf,
    /// The folder that the paths below are told from: the folder the agent works in when the walk was made.
    pub from: PathBuf,
    /// The files, by their paths from `from`, in the order of the names.
    pub files: Arc<Vec<String>>,
    /// What the search of the last key went with, so that the next key looks at fewer paths (`Narrowing`).
    pub found: RefCell<Narrowing>,
    pub read_at: Instant,
}

/// What a Thread has learnt of the files of its other folders: the walks that are done, and the ones that are under way (the folder, and the folder its paths will be told from).
#[derive(Default)]
pub struct Elsewhere {
    pub(super) read: Vec<Folder>,
    pub(super) walking: Vec<(PathBuf, PathBuf)>,
}

/// Whether what was typed after the `@` can be the name of a file: no word that waits for its end (`symbol:`, `folder:`, `url:`, `git:`, `thread:`) and not the subagents' own word.
pub(super) fn names_a_file(typed: &str) -> bool {
    !typed.contains(':') && !typed.to_ascii_lowercase().starts_with(AGENT_HINT.word)
}

/// How the files of `place` are told from `from`: below it, or up from it by `..` where it is near, and by the whole place where it is far (as a file of the Files panel is told to an agent, `files::mention`).
pub(super) fn told_from(place: &Path, from: &Path) -> String {
    let way = crate::files::relative_to(place, from).unwrap_or_else(|| place.to_path_buf());
    // A control character in a name would reach the field as a key: it is put as U+FFFD, as `files::mention` does.
    way.to_string_lossy().chars().map(|ch| if ch.is_control() { '\u{fffd}' } else if ch == std::path::MAIN_SEPARATOR { '/' } else { ch }).collect()
}

/// The files of `place` as an `@` names them, told as `told` (`told_from`): the walk that every other `@` makes, held to a smaller list and to a clock, because a Thread reads each of its other folders by itself.
pub(super) fn read(place: &Path, told: &str) -> Vec<String> {
    crate::chat_offer::walk::index_elsewhere(place).into_iter().map(|path| format!("{}/{path}", told.trim_end_matches('/'))).collect()
}

/// The rows that the other folders give to `typed`: the best file of each, then the second best of each, and so on, no more than `MOST` in all. Two folders that have a file of that name give one row each.
pub(super) fn rows(read: &[Folder], typed: &str) -> Vec<Offer> {
    let found: Vec<Vec<&String>> = read
        .iter()
        .map(|folder| {
            let mut kept = folder.found.borrow_mut();
            kept.is_for(&folder.files);
            kept.find(&folder.files, typed, MOST).into_iter().filter_map(|at| folder.files.get(at)).collect()
        })
        .collect();
    let mut out = Vec::new();
    for turn in 0..MOST {
        for list in &found {
            if out.len() < MOST
                && let Some(path) = list.get(turn)
            {
                out.push(Offer::File((*path).clone()));
            }
        }
    }
    out
}

/// How many of the Thread's own files stand before the ones that its other folders give: the own folder's best come first, and the best of the others are in sight where the list is long.
const OWN_FIRST: usize = 3;

/// The rows of the Thread's own folder, and with them the ones that the other folders give (`rows`), after the first `OWN_FIRST` of the own files, or after the last it has. Within `most` rows what stood after
/// those gives way first, from the end, and then the last of the own files; the first of them never does. A file that the own rows name already is not named twice (a folder that lies in the Thread's own tells
/// the same paths).
pub(super) fn merged(mut rows: Vec<Offer>, more: Vec<Offer>, most: usize) -> Vec<Offer> {
    let more: Vec<Offer> = more.into_iter().filter(|row| !rows.contains(row)).collect();
    if more.is_empty() {
        return rows;
    }
    let files = rows.iter().enumerate().filter(|(_, row)| matches!(row, Offer::File(_))).map(|(at, _)| at + 1);
    let at = files.clone().nth(OWN_FIRST - 1).or_else(|| files.last()).unwrap_or(rows.len());
    let mut after = rows.split_off(at);
    let over = (rows.len() + more.len() + after.len()).saturating_sub(most);
    let cut = over.min(after.len());
    after.truncate(after.len() - cut);
    let cut = (over - cut).min(rows.len().saturating_sub(1));
    rows.truncate(rows.len() - cut);
    rows.extend(more);
    rows.extend(after);
    rows
}

#[cfg(test)]
mod tests;
