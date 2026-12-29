//! The files that tell an agent what to do (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.cursorrules`, a folder of rules) are read by the agent when a
//! session begins, and not again; and the agent can live for hours after the window that began it is closed. So it can go on working from a text
//! that is no longer on the disk (a person's photo of 2026-11-02: 287 lines in the agent's head, 192 on the disk, and a checkpoint blamed for the
//! older text). The Thread says it, once, in one quiet note (`fix172` t5).
//!
//! The engine keeps the size and the time of each such file, in the Thread's folder and in the folders above it up to the root of the project, as
//! they were when the session began (and when the agent was begun again: a wake, an account that moved), and looks at them again where each turn
//! begins: a `stat` of a handful of paths, no read of what is in a file, and no timer of its own. A file that is newer or of another size, or that
//! is gone, or that was not there and is, is told in one note: once for each change, so a file that changes again is told again and one that does
//! not is never told twice. Which files are looked for is what the agent's card says it reads (`vendors::settings_sheet::Rule`); an agent whose
//! card says nothing of rules (omp) has the common list. Nothing of a file's words is read, kept or shown.

use super::*;
use crate::vendors::settings_sheet::{Rule, RuleBase};
use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

/// The files that most agents read from a project, for an agent whose card names none.
const COMMON_FILES: [&str; 4] = ["AGENTS.md", "CLAUDE.md", "GEMINI.md", ".cursorrules"];

/// The folders of rules, for the same agents: every file in one is a rule.
const COMMON_FOLDERS: [&str; 2] = [".cursor/rules", ".omp/rules"];

/// How many folders above the Thread's are looked at, however far the root of the project is.
const MOST_UP: usize = 24;

/// How many files of one folder of rules are looked at (sorted by name, so that the same ones are looked at each time).
const MOST_IN_FOLDER: usize = 64;

/// How many names one note says; the rest are counted.
const MOST_NAMED: usize = 3;

/// How long a name is, in letters, in the note.
const NAME_LETTERS: usize = 40;

/// What is looked at of a file: how long it is and when it was last written. What the file says is never read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    at: Option<SystemTime>,
}

/// What is looked for, as the agent's card says it, and what is kept of it.
#[derive(Default)]
pub(in crate::acp) struct Watch {
    /// Whether a session began: a Thread that has none looks at nothing.
    on: bool,
    folder: PathBuf,
    /// The files of a folder that the agent reads, each with the names that stand before it (the agent reads it only where none of them is there).
    files: Vec<(String, Vec<String>)>,
    /// The folders of rules, from each folder.
    folders: Vec<String>,
    /// Each file as it was when the session began; a file that was not there is not in it.
    began: BTreeMap<PathBuf, Stamp>,
    /// Each file as it was when it was told to have changed: `None` where it was told to be gone.
    told: BTreeMap<PathBuf, Option<Stamp>>,
}

impl Watch {
    /// A session began in `folder`: the files that the agent of `card` reads are as the agent has read them.
    pub(in crate::acp) fn begin(&mut self, folder: &Path, card: Option<&crate::vendors::VendorSpec>) {
        self.folder = folder.to_path_buf();
        self.files.clear();
        self.folders.clear();
        let named = card.and_then(|card| card.settings_sheet).map(|sheet| sheet.rules).filter(|rules| !rules.is_empty());
        match named {
            Some(rules) => {
                for rule in rules {
                    match rule {
                        Rule::File { base: RuleBase::Project, name, skip } => {
                            let before: Vec<String> = skip.map(|skip| skip.unless.iter().map(|name| (*name).to_string()).collect()).unwrap_or_default();
                            self.files.push(((*name).to_string(), before));
                        }
                        Rule::Folder { dir } => self.folders.push((*dir).to_string()),
                        Rule::File { .. } => {}
                    }
                }
            }
            None => {
                self.files = COMMON_FILES.iter().map(|name| ((*name).to_string(), Vec::new())).collect();
                self.folders = COMMON_FOLDERS.iter().map(|dir| (*dir).to_string()).collect();
            }
        }
        self.began = self.scan();
        self.told.clear();
        self.on = true;
    }

    /// Whether a session began.
    pub(in crate::acp) fn is_on(&self) -> bool {
        self.on
    }

    /// The names of the files that changed since the session began and that have not been told in the state they are in now.
    pub(in crate::acp) fn changed(&mut self) -> Vec<String> {
        if !self.on {
            return Vec::new();
        }
        let now = self.scan();
        let paths: BTreeSet<PathBuf> = self.began.keys().chain(now.keys()).cloned().collect();
        let mut said = Vec::new();
        for path in paths {
            let (was, is) = (self.began.get(&path).copied(), now.get(&path).copied());
            if was == is {
                // Back to what the agent read: a change after this is a change again.
                self.told.remove(&path);
                continue;
            }
            if self.told.get(&path) == Some(&is) {
                continue;
            }
            self.told.insert(path.clone(), is);
            said.push(name_of(&self.folder, &path));
        }
        said
    }

    /// Every file that the agent reads, as it stands.
    fn scan(&self) -> BTreeMap<PathBuf, Stamp> {
        let mut found = BTreeMap::new();
        for dir in folders_up(&self.folder) {
            for (name, unless) in &self.files {
                if unless.iter().any(|before| stamp_of(&crate::os_paths::below(&dir, before)).is_some()) {
                    continue;
                }
                let path = crate::os_paths::below(&dir, name);
                if let Some(stamp) = stamp_of(&path) {
                    found.insert(path, stamp);
                }
            }
            for sub in &self.folders {
                let Ok(entries) = std::fs::read_dir(crate::os_paths::below(&dir, sub)) else { continue };
                let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
                paths.sort();
                for path in paths.into_iter().take(MOST_IN_FOLDER) {
                    if let Some(stamp) = stamp_of(&path) {
                        found.insert(path, stamp);
                    }
                }
            }
        }
        found
    }
}

/// A file as it stands, through a link; none for what is not a file (a folder, a link that leads nowhere, a path that is not there).
fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok().filter(|meta| meta.is_file())?;
    Some(Stamp { len: meta.len(), at: meta.modified().ok() })
}

/// The folder and the folders above it up to the root of the project (the one that holds `.git`, a folder or the file that a worktree has). A
/// folder that has none of them above it is looked at alone: nothing says where its project ends, and a file of a folder far above it is not
/// the project's.
fn folders_up(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in folder.ancestors().take(MOST_UP) {
        found.push(dir.to_path_buf());
        if std::fs::symlink_metadata(dir.join(".git")).is_ok() {
            return found;
        }
    }
    vec![folder.to_path_buf()]
}

/// How a file is named in the note: by its path from the Thread's folder, with `../` for each folder above it.
fn name_of(folder: &Path, path: &Path) -> String {
    for (up, dir) in folder.ancestors().enumerate() {
        if let Ok(rest) = path.strip_prefix(dir) {
            // A slash between the folders on every system: Windows writes a path with backslashes, and `../` with them in one name mixes the two (b3028).
            let rest: Vec<String> = rest.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
            return format!("{}{}", "../".repeat(up), rest.join("/"));
        }
    }
    path.display().to_string()
}

/// The note that says what changed, in words that name at most `MOST_NAMED` files: what the window knows the note by is in `chat`.
pub(in crate::acp) fn instruction_words(names: &[String]) -> String {
    let shown: Vec<String> = names
        .iter()
        .take(MOST_NAMED)
        .map(|name| {
            let plain: String = name.chars().map(|letter| if letter.is_control() { '?' } else { letter }).collect();
            crate::graphemes::head(&plain, NAME_LETTERS).to_string()
        })
        .collect();
    chat::instruction_note(&shown, names.len() - shown.len())
}

impl Engine {
    /// A session began, or the agent was begun again: the files that the agent reads are as it has read them.
    pub(super) fn instructions_begin(&mut self) {
        let card = self.vendor();
        let folder = self.opts.cwd.clone();
        self.instructions.begin(&folder, card);
    }

    /// A turn begins: what changed in the files that the agent read at the session's start is said, once.
    pub(super) fn instructions_look(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on || !self.instructions.is_on() {
            return;
        }
        let names = self.instructions.changed();
        if names.is_empty() {
            return;
        }
        let said = instruction_words(&names);
        let shown = self.look.dim(&said);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: said, bad: false });
    }
}

#[cfg(test)]
mod name_tests;
