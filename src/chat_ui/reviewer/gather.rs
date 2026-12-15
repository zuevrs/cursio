//! What the window reads of a turn for its brief: the request and the answer from the rows, and the files with
//! their diff from the turn's own checkpoint where it was kept, else from what the rows of the turn say each file went through. Nothing is read that the turn did not
//! touch: no other file of the folder, and no environment.

use super::brief::{DIFF_BYTES, Turn};
use crate::chat::{Detail, Item};
use crate::chat_checkpoint::Turn as Kept;
use crate::chat_ui::cards::{Edited, turn_edits};
use crate::chat_ui::govern::{begins_at_a_disk, relative};
use crate::chat_ui::rows::turn_answer;
use crate::checkpoint;
use std::path::PathBuf;

/// What is said when the checkpoints of a turn are not there any more.
const GONE: &str = "the checkpoint of this turn is gone";

/// The turn that ends at `end` (`cards::turn_end`) as the rows of the Thread say it: what the person asked, what the agent said, and the files that the agent's own calls
/// changed, each with the lines that the call showed of its change. `cwd` is the folder of the Thread, which a path is told from. Nothing here reads the disk.
pub(crate) fn turn_of_rows(items: &[Item], end: usize, cwd: &str) -> Turn {
    let to = end.saturating_add(1).min(items.len());
    let request = items[..to]
        .iter()
        .rev()
        .find_map(|item| match item {
            Item::User { text, queued: false, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let answer = turn_answer(items, to).map(|(_, text)| text).unwrap_or_default();
    // A turn that ends in its footer is read up to the footer, which is the turn's own: handed the place after it, the turn would be taken to begin where it ends and have no change (`cards::turn_start`).
    let edits = turn_edits(items, if matches!(items.get(end), Some(Item::Footer { .. })) { end } else { to }, cwd);
    Turn { request, answer, files: edits.iter().map(|file| relative(&file.path, cwd).to_string()).collect(), diff: diff_of_rows(&edits, cwd) }
}

/// The checkpoints of the turn that ends at `end`, where it has them: the row under its footer says so (`Item::Checkpoint`, with files in it). A turn that was told again
/// from a session has no footer and none.
pub(crate) fn kept_turn(items: &[Item], end: usize) -> Option<Kept> {
    if !matches!(items.get(end), Some(Item::Footer { .. })) {
        return None;
    }
    match items.get(end + 1)? {
        Item::Checkpoint { turn, scope, root, files } if *files > 0 => Some(Kept { root: PathBuf::from(root), scope: scope.clone(), n: *turn }),
        _ => None,
    }
}

/// The files that a kept turn changed and their change, as the turn's own checkpoints say it and `git diff` writes it. This asks git for each file, and stops asking
/// once more than the brief can carry has been read (the names of the rest are all that is wanted then): not for a frame of the window.
pub(crate) fn read_kept(turn: &Kept) -> Result<(Vec<String>, String), String> {
    let turns = checkpoint::turns(&turn.root, &turn.scope).map_err(|error| error.to_string())?;
    let found = turns.into_iter().find(|one| one.n == turn.n);
    let (Some(start), Some(end)) = (found.as_ref().and_then(|one| one.start.as_ref()), found.as_ref().and_then(|one| one.end.as_ref())) else {
        return Err(GONE.to_string());
    };
    // What git brought in meanwhile (a pull, a rebase, a checkout) is not what the agent changed: the reviewer reads the files from the start with that put in.
    let base = checkpoint::turn_base(&turn.root, start, end);
    let changes = checkpoint::turn_diff(&turn.root, &base, &end.tree).map_err(|error| error.to_string())?;
    let (mut files, mut diff) = (Vec::new(), String::new());
    for change in changes.iter().filter(|change| change.utf8) {
        files.push(change.path.clone());
        if diff.len() <= DIFF_BYTES {
            diff.push_str(&checkpoint::patch(&turn.root, &base, &end.tree, change).map_err(|error| error.to_string())?);
            if !diff.ends_with('\n') {
                diff.push('\n');
            }
        }
    }
    Ok((files, diff))
}

/// What the calls of a turn showed of its files as a diff reads: git's headers, and the lines that were the same, taken away and put in. It has no line numbers and
/// no hunks (the calls never said them), and says where lines were left out. A header names a file with `/` between its names, as git writes it, whatever the system spells it with.
fn diff_of_rows(edits: &[Edited], cwd: &str) -> String {
    let mut out = String::new();
    for file in edits {
        let place = relative(&file.path, cwd);
        let path = crate::os_paths::with_slashes(place);
        if begins_at_a_disk(place) {
            out.push_str(&format!("--- {path}\n+++ {path}\n"));
        } else {
            out.push_str(&format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n"));
        }
        for line in &file.lines {
            match line {
                Detail::Same(text) => out.push_str(&format!(" {text}\n")),
                Detail::Added(text) => out.push_str(&format!("+{text}\n")),
                Detail::Removed(text) => out.push_str(&format!("-{text}\n")),
                Detail::Skip(lines) => out.push_str(&format!("@@ {lines} lines that did not change are left out @@\n")),
                // A file whose line ends alone changed has no line to put in a diff, and nothing of it was left out.
                line if line.is_ends_only() => {}
                Detail::More(_) | Detail::Cut { .. } => out.push_str("@@ more of the change was not kept @@\n"),
                _ => {}
            }
        }
    }
    out
}
