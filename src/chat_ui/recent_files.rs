//! The files that a Thread worked on last, for the `@` list to put first: what its calls read or changed and what the person's messages carried along.

use super::cards::is_a_file_here;
use super::govern::{begins_at_a_disk, relative};
use crate::chat::{Detail, Item};
use std::path::Path;

/// How many rows from the end of the Thread are looked through. The files of a Thread that has gone on for days are those of its last hours, and the key typed after an `@` does not walk
/// twenty thousand rows.
const ROWS_LOOKED_AT: usize = 600;

/// How many files are kept: a few screens of the list, no more.
const MOST_FILES: usize = 24;

/// A path that a call or a message named, as a path from the folder `cwd` where the agent works (the form of the paths of the project's list of files, with `/` between the names), or
/// none where it is not below that folder: a path that climbs out of it, begins at a disk or at home is no file of the project's.
fn from_the_folder(named: &str, cwd: &str) -> Option<String> {
    let named = named.trim();
    if named.is_empty() {
        return None;
    }
    let rest = relative(named, cwd);
    let rest = rest.strip_prefix("./").unwrap_or(rest);
    if rest.is_empty() || begins_at_a_disk(rest) || rest.starts_with('~') || rest.split(crate::os_paths::separators()).any(|part| part == "..") {
        return None;
    }
    Some(crate::os_paths::with_slashes(rest).into_owned())
}

/// The files that the Thread worked on last, the latest first and each once, as paths from `root`: the files that its calls named (what a call read or changed is told by its card)
/// and those that came along with a message of the person's. A file that is not in the folder, or is not there any more, is left out.
pub(super) fn recent_files(items: &[Item], root: &Path) -> Vec<String> {
    let cwd = root.display().to_string();
    let mut found: Vec<String> = Vec::new();
    'rows: for item in items.iter().rev().take(ROWS_LOOKED_AT) {
        let named: Vec<&str> = match item {
            Item::Tool(tool) => tool
                .details
                .iter()
                .rev()
                .filter_map(|detail| match detail {
                    Detail::File(path) => Some(path.as_str()),
                    _ => None,
                })
                .collect(),
            Item::User { files, .. } => files.iter().rev().map(String::as_str).collect(),
            _ => continue,
        };
        for path in named {
            let Some(path) = from_the_folder(path, &cwd) else { continue };
            if !found.contains(&path) && is_a_file_here(&path, Some(root)) {
                found.push(path);
                if found.len() >= MOST_FILES {
                    break 'rows;
                }
            }
        }
    }
    found
}
