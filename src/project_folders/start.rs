//! What a start is given of the folders that its Project keeps, and the word of the line that says it.
//!
//! Only a Thread that a person STARTS, in the Project's own folder, on this Computer, is asked for the folders of its Project: they are named on the line that starts it, as ids and never as places
//! (`--project-folder ID`), so that the places and what the disk says of them are read when the agent begins (`reach::resolve`) and again whenever it goes back to a session, and a folder that the Project
//! let go of since, or that is another folder now, is not given.
//!
//! Every other kind of start is given none, and nothing about a Project that gains a folder changes it:
//! - a Worktree, a copy of the Project in a folder of its own that is isolated from the person's checkout on purpose,
//! - an Automation, which runs when nobody is there to see what it was given,
//! - the task of an assistant, which is allowed in the Projects that were named for it and in the folders that those name (`assistants`),
//! - an agent that another agent started (a helper, a side, a role of a Manager).
//!
//! A Thread that is already running is never given a folder: it was asked for what the Project kept when it began, and that is all it is asked for, however long it runs.

use super::store::{is_id, Snapshot};
use super::MOST_FOLDERS;
use std::path::Path;

/// What begins a session. Only a Thread that a person begins is ever asked for folders; the other kinds are named so that a test holds each of them to none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Start {
    /// A Thread that a person began in this window, in the Project's own folder.
    Thread,
    /// A Task in its Worktree.
    Worktree,
    /// An Automation that runs by itself.
    Automation,
    /// An assistant's work in a Project.
    Assistant,
    /// An agent that another agent started: a helper, a side, a role of a Manager.
    Helper,
}

impl Start {
    /// Whether a start of this kind is asked for the folders of its Project.
    pub const fn gets_folders(self) -> bool {
        matches!(self, Start::Thread)
    }
}

/// The ids of the folders that a start of the kind `start`, in the Project at `root` of the Computer `computer`, is asked for: every folder that the Project keeps now, in the order that they were added, for a
/// Thread that a person starts on this Computer; none for any other. A Project that keeps none is as it always was.
pub fn ids_for(snapshot: &Snapshot, computer: &str, root: &Path, start: Start) -> Vec<String> {
    if !start.gets_folders() || !computer.is_empty() {
        return Vec::new();
    }
    snapshot.folders_for(computer, root).iter().take(MOST_FOLDERS).map(|folder| folder.id.clone()).collect()
}

/// The word of the line, which `cursio acp` reads among its own words (before the ` -- ` that begins the agent).
pub const WORD: &str = "--project-folder";

/// A command that starts a chat, with `--project-folder ID` among Cursio's own words (before the `--`) for each id of `ids` that the line does not name already. Any other command is as it was, and so is one given
/// no id. An id that is not the shape of one is left out: nothing a person typed is put on a line.
pub fn with_ids(command: &str, ids: &[String]) -> String {
    if ids.is_empty() || crate::agents::acp_command_of(command).is_none() {
        return command.to_string();
    }
    let at = command.find(" -- ").unwrap_or(command.len());
    let named = ids_in(&command[..at]);
    let mut added = String::new();
    for id in ids.iter().filter(|id| is_id(id) && !named.contains(id)) {
        let word = format!(" {WORD} {id}");
        if !added.contains(&word) {
            added.push_str(&word);
        }
    }
    format!("{}{added}{}", &command[..at], &command[at..])
}

/// The ids that the words of a line name with `--project-folder`, in the order that they stand and each once. A word that is not the shape of an id is not one.
fn ids_in(words: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut words = words.split_whitespace();
    while let Some(word) = words.next() {
        let named = if word == WORD { words.next().map(str::to_string) } else { word.strip_prefix(&format!("{WORD}=")).map(str::to_string) };
        if let Some(id) = named.filter(|id| is_id(id))
            && !found.contains(&id)
        {
            found.push(id);
        }
    }
    found
}

/// The ids that a chat of Cursio's line names with `--project-folder` among its own words (before the `--` that begins the agent). A line that is no chat of Cursio's has none.
pub fn ids_in_line(command: &str) -> Vec<String> {
    if crate::agents::acp_command_of(command).is_none() {
        return Vec::new();
    }
    let at = command.find(" -- ").unwrap_or(command.len());
    ids_in(&command[..at])
}

/// A command that starts a chat, with every `--project-folder` among Cursio's own words taken out. Any other command is as it was.
pub fn without_ids(command: &str) -> String {
    if crate::agents::acp_command_of(command).is_none() {
        return command.to_string();
    }
    let at = command.find(" -- ").unwrap_or(command.len());
    let mut own = command[..at].to_string();
    for id in ids_in(&own) {
        own = own.replace(&format!(" {WORD} {id}"), "").replace(&format!(" {WORD}={id}"), "");
    }
    format!("{own}{}", &command[at..])
}

/// The line of a Thread that goes on in the place of one that was begun with the folders `had`, in `cwd`: `command` with the ids of `had` that belong to a Project whose own folder holds `cwd`, and no other. What
/// the line named before is not trusted (it may be the folders of another Thread), and a folder that the Project has let go of since is not carried: a Thread that goes on is never given more than the one before it
/// was, nor a folder that is no longer the Project's. A Thread that goes on in another folder (a folder chosen for its tab, a Worktree) has none.
pub fn kept(snapshot: &Snapshot, had: &[String], command: &str, cwd: Option<&Path>) -> String {
    let bare = without_ids(command);
    let Some(cwd) = cwd else { return bare };
    let keep: Vec<String> = had
        .iter()
        .filter(|id| snapshot.folder(id).is_some_and(|(project, _)| project.computer.is_empty() && crate::os_fs::is_within(cwd, Path::new(&project.root))))
        .cloned()
        .collect();
    with_ids(&bare, &keep)
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
