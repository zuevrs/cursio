//! The files that the Thread in front wrote, for the funnel's `Changed in this Thread` over the list of the changes.
//!
//! What git lists cannot say who changed a file: a person's edit, another agent's, a build and this Thread's tool all show as the same change. So the only files said to be a Thread's are the
//! ones that a call of that Thread told it wrote (`Detail::File` of a call that changes files, an edit, a write, a delete or a move, and that ended well), read against the folder the Thread works
//! in and kept where they lie in the project that the panel shows. A call that only read a file names it the same way and is not believed. A name with no folder to be read against, a file that
//! is the agent's own (its settings, plans and notes), a file in another project and a call that failed or was stopped are not attributed, and the rest of the changes are nobody's in
//! particular: the funnel leaves them out only when it is asked to, and never takes them for this Thread's.
//!
//! The fact is about paths. A file that the Thread wrote and that a person (or another Thread) changed after it is still listed as the Thread's, since the lines of a file are not told apart,
//! and a file that the Thread wrote and that is not changed any more is not in the list at all, for the list is made of the rows git has.

use super::*;
use crate::acp::Detail;
use crate::activity::Verb;
use crate::chat::{Item, ToolState};
use crate::vendors::own_files::is_agents_own_by_words;
use std::collections::HashSet;
use std::path::{Component, Path};
use std::sync::Arc;

/// What a Thread's rows are asked, kept with them (`Rows::memo_for`): the files that it wrote under one project, read against one folder.
const WRITTEN: &str = "thread_written";

/// The files that a Thread wrote under a project, by their path from its root as git says them.
#[derive(Debug, Default, PartialEq)]
pub(in crate::workspace) struct Attributed {
    files: HashSet<String>,
    /// The folders that those files are in, each as git writes a folder that is all new (`a/b/`), for a row of the list that stands for a whole folder.
    folders: HashSet<String>,
}

impl Attributed {
    /// Whether a row of git is a file that the Thread wrote, or a folder with one of them in it.
    pub(in crate::workspace) fn has(&self, path: &str) -> bool {
        self.files.contains(path) || (path.ends_with('/') && self.folders.contains(path))
    }

    pub(in crate::workspace) fn len(&self) -> usize {
        self.files.len()
    }
}

/// The files that the calls of a Thread wrote under `root`. `folder` is where the Thread works (`ChatLog::folder`), which a name that is not whole is read against: with none, such a name is
/// nobody's.
pub(in crate::workspace) fn written_by(items: &[Item], folder: Option<&Path>, root: &Path) -> Attributed {
    let said = folder.and_then(Path::to_str).unwrap_or_default();
    let mut wrote = Attributed::default();
    for item in items {
        let Item::Tool(tool) = item else { continue };
        // A call that only read a file names it as one that wrote it does, so the kind of the call says which of them it is.
        if tool.state != ToolState::Done || !matches!(Verb::of_kind(&tool.kind), Verb::Edit) {
            continue;
        }
        for detail in &tool.details {
            let Detail::File(named) = detail else { continue };
            if is_agents_own_by_words(named, said) {
                continue;
            }
            let Some(path) = below(root, folder, named) else { continue };
            for (at, _) in path.match_indices('/') {
                wrote.folders.insert(path[..=at].to_string());
            }
            wrote.files.insert(path);
        }
    }
    wrote
}

/// The path of a file from `root`, as git says it, when it lies in it: a name that is not whole is read against `folder`, and the `.` and `..` of the name are read out without asking the disk,
/// so that one that climbs out of the project is no file of it whatever it begins with. None for a place outside the project, for the project itself and for a name with nothing to read it against.
fn below(root: &Path, folder: Option<&Path>, named: &str) -> Option<String> {
    let named = named.trim();
    // `~` is the home folder in an agent's words, not a folder of the project, and what is under it is not read from here.
    if named.is_empty() || named == "~" || named.starts_with("~/") || named.starts_with("~\\") {
        return None;
    }
    let given = Path::new(named);
    let whole = if given.is_absolute() { given.to_path_buf() } else { folder?.join(given) };
    let plain = crate::sessions::collapsed(&whole)?;
    if !crate::os_fs::is_within(&plain, root) {
        return None;
    }
    let names: Vec<String> = plain
        .components()
        .skip(root.components().count())
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    (!names.is_empty()).then(|| names.join("/"))
}

impl Workspace {
    /// The Thread whose files the funnel keeps: the Thread that the keyboard is in, or, when it is in a shell beside, the one Thread that the tab has. A tab with two Threads and the keyboard
    /// in neither has none, for guessing which of them is meant would say a file is a Thread's that is not.
    fn thread_in_front(&self, cx: &gpui_kit::App) -> Option<PaneId> {
        let tab = self.tabs.get(self.active)?;
        let is_thread = |pane: &PaneId| self.panes.get(pane).is_some_and(|pane| pane.terminal.read(cx).chat().is_some());
        if is_thread(&tab.focused) {
            return Some(tab.focused);
        }
        let mut threads = tab.root.leaves().into_iter().filter(is_thread);
        let only = threads.next()?;
        threads.next().is_none().then_some(only)
    }

    /// What the Thread in front wrote under `root`, none where there is no such Thread (and for a window on another computer, whose files are not these). Kept with the rows of the Thread, so
    /// it is made once for as long as they do not change.
    pub(in crate::workspace) fn thread_wrote(&self, root: &Path, cx: &gpui_kit::App) -> Option<Arc<Attributed>> {
        if self.machine.is_some() {
            return None;
        }
        let pane = self.thread_in_front(cx)?;
        let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
        let folder = log.folder();
        Some(log.items.memo_for(WRITTEN, (folder.clone(), root.to_path_buf()), |items| written_by(items, folder.as_deref(), root)))
    }

    /// Has the funnel hold what the Thread in front wrote under the project that is shown, as it is now. Called with every frame of the panel while the funnel asks for it, and when its menu opens.
    pub(in crate::workspace) fn thread_files_follow(&mut self, cx: &mut Context<Self>) {
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        let wrote = root.and_then(|root| self.thread_wrote(&root, cx));
        let slot = &mut self.files.card.changes_filter.thread;
        // The words of a Thread that is being written make its rows new with every frame, and the files that it names are the same: the window is told only when they are not.
        let same = match (slot.as_ref(), wrote.as_ref()) {
            (Some(was), Some(now)) => Arc::ptr_eq(was, now) || **was == **now,
            (None, None) => true,
            _ => false,
        };
        if !same {
            *slot = wrote;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
