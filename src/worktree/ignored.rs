//! The files that git ignores in a Task's Worktree: what goes with its folder when the Task is archived. `git worktree remove` refuses only for what git lists
//! as changed, and `State` counts the same, so a `.env` or a local database that the project keeps out of git went with the folder and nothing said so. The
//! question before an archive says which files go, by kind and by count and never as a list of thousands: the few that a person would miss (a setting, a
//! key, a database) are named, and the rest is counted, as what a build or an install makes again and as others.
//!
//! The look is bounded as the measuring of sizes is (`Limits`): git names what it ignores (a folder that is wholly ignored is one name), a folder among them is
//! walked for its files until the bound is used up, and the counts then say `at least`. A copy that the Task was given and that holds what it was given is the
//! project's own file as it was, and goes with no loss (`copied_as_given`, as `state_of` leaves it out of the changes). It is meant to be run away from the
//! window's thread.

use super::size::Limits;
use super::*;
use crate::diff::thousands;
use std::collections::HashSet;

/// How many files are named; the others that a person would miss are counted with the rest.
const NAMED: usize = 3;

/// The folders whose files a build, an install or a cache makes again, wherever they are in the Worktree (`web/node_modules` is one).
const REGENERATED: [&str; 19] = [
    "target",
    "node_modules",
    ".venv",
    "venv",
    ".next",
    ".nuxt",
    ".svelte-kit",
    "dist",
    "build",
    "out",
    ".gradle",
    ".cache",
    ".turbo",
    ".parcel-cache",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
];

/// What an ignored file is, to the line that says what goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A setting, a key or a local database: a file that a person made or filled and no command makes again.
    Named,
    /// What a build, an install or a cache makes again.
    Build,
    Other,
}

/// What the file at `path` (from the top of the Worktree, with `/`) is.
pub(super) fn kind_of(path: &str) -> Kind {
    let mut parts = path.trim_end_matches('/').rsplit('/');
    let name = parts.next().unwrap_or_default();
    if REGENERATED.contains(&name) || parts.any(|part| REGENERATED.contains(&part)) {
        return Kind::Build;
    }
    if is_named(name) { Kind::Named } else { Kind::Other }
}

/// Whether the file called `name` is one that a person would miss: a setting or a key that is written by hand, or a local database.
fn is_named(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if matches!(lower.as_str(), ".env" | ".envrc" | ".npmrc" | ".netrc" | ".pypirc") || lower.starts_with(".env.") {
        return true;
    }
    // A name that says it is for this machine only (`config.local.json`, `settings.local`).
    if lower.contains(".local.") || lower.ends_with(".local") {
        return true;
    }
    // What Windows keeps beside a folder is a cache and no database of a person's.
    if lower == "thumbs.db" {
        return false;
    }
    matches!(lower.rsplit_once('.'), Some((_, "sqlite" | "sqlite3" | "db" | "db3" | "pem" | "key" | "p12" | "pfx" | "keystore")))
}

/// What git ignores in a Worktree, as far as it was looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ignored {
    /// The files that a person would miss, by their path, the first few (`NAMED`).
    pub named: Vec<String>,
    /// How many files a build, an install or a cache makes again.
    pub build: usize,
    /// How many files there are besides: the others, and the named ones past the first few.
    pub other: usize,
    /// The look stopped at its bound, so the counts are of what it saw and there are more.
    pub cut: bool,
}

impl Ignored {
    pub(super) fn add(&mut self, path: &str, kind: Kind) {
        match kind {
            Kind::Named if self.named.len() < NAMED => self.named.push(path.to_string()),
            Kind::Named | Kind::Other => self.other += 1,
            Kind::Build => self.build += 1,
        }
    }

    /// Whether there is nothing in the Worktree that git ignores.
    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.build == 0 && self.other == 0
    }

    /// Whether a person may miss what goes: a file that is named, or one that is none of what a build makes again. Files that only a build made are no loss.
    pub fn matters(&self) -> bool {
        !self.named.is_empty() || self.other > 0
    }

    /// The line of the question: what goes, the named files first and then the counts. None where there is nothing.
    pub fn words(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut parts: Vec<String> = self.named.clone();
        if self.build > 0 {
            parts.push(if self.cut {
                tr_f!("at least {count} generated files", count = thousands(self.build))
            } else {
                tr_n!(self.build, "{n} generated file", "{n} generated files", n = thousands(self.build))
            });
        }
        if self.other > 0 {
            parts.push(if self.cut {
                tr_f!("at least {count} other files", count = thousands(self.other))
            } else {
                tr_n!(self.other, "{n} other file", "{n} other files", n = thousands(self.other))
            });
        }
        Some(tr_f!("Files that git ignores go too: {list}.", list = parts.join(", ")))
    }
}

/// What the line says when git could not say what it ignores: no more than that they go, which is so whatever there is.
pub const UNREAD: &str = tr_const!("Files that git ignores go too.");

/// What the question says of a look: nothing before it was made or where nothing goes, the words of what it found, and `UNREAD` where git gave no answer;
/// and whether a person may miss what goes (the line is a warning then).
pub fn said(look: Option<&Option<Ignored>>) -> Option<(String, bool)> {
    match look? {
        Some(found) => found.words().map(|words| (words, found.matters())),
        None => Some((tr!(UNREAD).to_string(), true)),
    }
}

/// What one look may still go through: the entries and the time, as `Limits` gives them.
struct Room {
    until: Instant,
    left: usize,
    looked: usize,
    out: bool,
}

impl Room {
    fn new(limits: Limits) -> Room {
        Room { until: Instant::now() + limits.time, left: limits.entries, looked: 0, out: false }
    }

    /// Whether one more entry may be looked at; once it says no it says no. The clock is asked now and then, for a read of it costs more than a look at a name.
    fn take(&mut self) -> bool {
        if self.out {
            return false;
        }
        if self.left == 0 || (self.looked.is_multiple_of(64) && Instant::now() >= self.until) {
            self.out = true;
            return false;
        }
        self.left -= 1;
        self.looked += 1;
        true
    }
}

/// What git ignores in the Worktree of `entry`, looked at within `limits`. None when git could not be asked (it did not answer, or refused the folder):
/// that is no answer, and a Worktree with nothing ignored is `Some` of an empty look.
pub fn look(entry: &Entry, limits: Limits) -> Option<Ignored> {
    look_into(entry, limits, true)
}

/// The same look for a pass that nobody watches and that has only to know whether a person would miss something: a folder that a build makes again is not walked, as nothing in
/// it can be missed and a big one (`node_modules`) would use up the room, so `build` counts only the files that git names itself and `cut` says that what could be missed
/// was not all looked at.
pub fn look_for_loss(entry: &Entry, limits: Limits) -> Option<Ignored> {
    look_into(entry, limits, false)
}

fn look_into(entry: &Entry, limits: Limits, walk_builds: bool) -> Option<Ignored> {
    if !entry.path.is_dir() {
        return Some(Ignored::default());
    }
    let args = ["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"];
    let said = run(&entry.path, &args, GIT_QUICK).ok().filter(|said| said.ok)?;
    let names: Vec<&str> = said.out.split('\0').filter(|name| !name.is_empty()).collect();
    // Git names a folder that holds only ignored files and, for one that no pattern ignores as a whole, each file in it too: what is under a folder that
    // is walked is not looked at a second time.
    let folders: HashSet<&str> = names.iter().copied().filter(|name| name.ends_with('/')).collect();
    let under = |name: &str| name.match_indices('/').any(|(at, _)| name[..=at] != *name && folders.contains(&name[..=at]));
    let mut wanted: Vec<&str> = names.into_iter().filter(|name| !under(name)).collect();
    // A folder that a build makes again holds nothing that a person would miss, and a big one can use up the room before what comes after it in git's order is looked at (a
    // `web/.env` after `node_modules/`): those folders are the last to be walked, so the bound hides the count of what a build made and not a setting.
    let build_folder = |name: &str| name.ends_with('/') && kind_of(name) == Kind::Build;
    wanted.sort_by_key(|name| build_folder(name));
    let mut found = Ignored::default();
    let mut room = Room::new(limits);
    for name in wanted {
        if build_folder(name) && !walk_builds {
            continue;
        }
        if !room.take() {
            break;
        }
        if name.ends_with('/') {
            walk(entry, name, &mut found, &mut room);
        } else if !copied_as_given(entry, name) {
            found.add(name, kind_of(name));
        }
    }
    found.cut = room.out;
    Some(found)
}

/// What git ignores in the Worktree at `path`, where it is one that git lists: None where it is not, or git could not be asked.
pub fn look_at(path: &Path, limits: Limits) -> Option<Ignored> {
    let wanted = whole(path);
    let entries = list(path).ok()?;
    let entry = entries.iter().find(|entry| whole(&entry.path) == wanted)?;
    look(entry, limits)
}

/// Counts the files under `folder` (from the top of the Worktree, ending in `/`) into `found` until `room` is used up. A link is one file and is never entered.
fn walk(entry: &Entry, folder: &str, found: &mut Ignored, room: &mut Room) {
    let mut folders = vec![folder.trim_end_matches('/').to_string()];
    while let Some(here) = folders.pop() {
        let Ok(names) = fs::read_dir(entry.path.join(&here)) else { continue };
        for item in names.flatten() {
            if !room.take() {
                return;
            }
            let path = format!("{here}/{}", item.file_name().to_string_lossy());
            match item.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(path),
                _ if copied_as_given(entry, &path) => {}
                _ => found.add(&path, kind_of(&path)),
            }
        }
    }
}
