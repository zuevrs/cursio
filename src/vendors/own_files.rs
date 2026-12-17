//! Which files are an agent's OWN, as against the person's work: the plan that Claude Code's Plan mode writes to `~/.claude/plans/NAME.md`,
//! a note, a setting, a session, anything in the folder that a card names as its agent's home (`default_home_rel`, and the other places of
//! `own_places`). Such a file is not a change that the person asked to review, keep or undo, and Cursio counted it as one (b724: a Plan mode
//! turn ended with `1 File Changed +12` and an `Undo all` that would have deleted the plan).
//!
//! ONE function answers, `is_agents_own`, and every place that counts "the files that this turn changed" asks it: the card at the end of a turn,
//! the fold line, the chip over the field, the undo of a turn, the checkpoint. The cards say where the places are; nothing here knows an agent
//! by its name. A `.claude/` folder INSIDE the person's project is the person's own (its `settings.json`, its commands) and counts: only a path
//! inside a place under the home folder, or where the environment moved it (`CLAUDE_CONFIG_DIR`), is the agent's.
//!
//! What is decided from the words of the path alone, with no look at the disk: `~`, `.` and `..`, a trailing slash, a relative path (it is
//! under the Thread's folder, and a folder that is the home itself makes `.claude/plans/x.md` the agent's), and on macOS and Windows a difference in case.
//! What needs the disk and is looked at only when the words say no: a link on the way that leads into a place, and a place that is itself a link. The disk is asked on a thread of its
//! own and waited for a blink (`stuck_disk::looked`), because a card asks this at every frame on the window's thread: a folder that does not answer is, for now, the person's, and the
//! answer is not kept, so that the next look asks it again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

/// How many verdicts a thread keeps before it forgets them all: the card asks again at every frame it is in sight, and a turn of two thousand
/// files must not look at the disk two thousand times for each frame.
const MEMO_LIMIT: usize = 8192;

/// The places under `home` where agents keep their own files, as every card says: its home folder and the other places it names.
pub fn places_under(home: &Path) -> Vec<PathBuf> {
    let mut places = Vec::new();
    for id in super::all() {
        let card = id.spec();
        places.push(card.default_home_in(home));
        places.extend(card.own_places.iter().map(|rel| crate::os_paths::below(home, rel)));
    }
    places
}

/// The same for this process: also the folder of each card as the environment moves it (`current_home`), and the folder of the accounts, whose
/// profiles are the homes of an agent that runs under a profile of its own.
fn places_now(home: &Path) -> Vec<PathBuf> {
    let mut places = places_under(home);
    places.extend(super::all().iter().map(|id| id.spec().current_home()));
    places.push(crate::accounts::accounts_dir());
    places
}

/// Keeps what can be a place: an absolute path that is not a root, and is neither the person's home (by any of its names) nor a folder that holds
/// it. A variable that says `/` or the home itself, or a link from the agent's folder to the home, must not make every file of the person's
/// the agent's.
fn sane(mut places: Vec<PathBuf>, homes: &[PathBuf]) -> Vec<PathBuf> {
    places.retain(|place| place.is_absolute() && place.parent().is_some() && !homes.iter().any(|home| inside(home, place)));
    places.sort();
    places.dedup();
    places
}

/// The places, as they are named and where they lead when their own links are followed (`~/.claude` that is a link into a folder of dotfiles).
pub(crate) struct Places {
    named: Vec<PathBuf>,
    followed: Vec<PathBuf>,
}

impl Places {
    pub(crate) fn new(places: Vec<PathBuf>, home: &Path) -> Places {
        let homes: Vec<PathBuf> = std::iter::once(home.to_path_buf()).chain(followed(home)).collect();
        let named = sane(places, &homes);
        let led_to = sane(named.iter().filter_map(|place| followed(place)).collect(), &homes);
        let followed = led_to.into_iter().filter(|real| !named.contains(real)).collect();
        Places { named, followed }
    }

    /// Whether `full` (clean and absolute) is in one of them. A place that holds the `project` too is none: a Thread whose own folder is in the
    /// home of an agent (the person works on his `~/.claude/skills`) works on what is there, and the files there are his.
    fn hold(&self, full: &Path, project: Option<&Path>) -> bool {
        self.named.iter().chain(&self.followed).any(|place| inside(full, place) && !project.is_some_and(|folder| inside(folder, place)))
    }

    /// The places that lie inside `top`, as paths under it: what a checkpoint of the project at `top` leaves out.
    fn under(&self, top: &Path) -> Vec<PathBuf> {
        let depth = top.components().count();
        let mut found: Vec<PathBuf> = self
            .named
            .iter()
            .chain(&self.followed)
            .filter(|place| place.components().count() > depth && inside(place, top))
            .map(|place| place.components().skip(depth).collect())
            .collect();
        found.sort();
        found.dedup();
        found
    }
}

/// What the disk has said so far about the folders that paths are in: where each leads when its links are followed.
#[derive(Default)]
pub(crate) struct Disk {
    folders: HashMap<PathBuf, Option<PathBuf>>,
    /// Whether a folder did not answer within a blink since the flag was last read (`asked_in_vain`): what was said then is no verdict to keep.
    in_vain: bool,
}

/// What a look at the disk for these answers is called to `stuck_disk`: it is `own`'s, so that it turns away no other kind of look at the same folder.
const LOOK: &str = "own";

impl Disk {
    /// Where a folder leads when the links on its way are followed, asked once. A folder that does not answer in a blink is none for now and is not remembered as such.
    fn real_folder(&mut self, folder: &Path) -> Option<PathBuf> {
        if let Some(known) = self.folders.get(folder) {
            return known.clone();
        }
        let asked = folder.to_path_buf();
        let Some(real) = crate::stuck_disk::looked(LOOK, folder, move || followed(&asked)) else {
            self.in_vain = true;
            return None;
        };
        self.folders.insert(folder.to_path_buf(), real.clone());
        real
    }

    /// Where `path` leads when the links on its way are followed, and when the file is itself a link, where that leads. The folder is asked once
    /// for all the files in it; the file is one look.
    fn follow(&mut self, path: &Path) -> Option<PathBuf> {
        let name = path.file_name()?;
        let leaf = self.real_folder(path.parent()?)?.join(name);
        let asked = leaf.clone();
        let led = crate::stuck_disk::looked_in(LOOK, &leaf, move || match std::fs::symlink_metadata(&asked) {
            Ok(meta) if meta.file_type().is_symlink() => followed_link(&asked),
            _ => asked,
        });
        if led.is_none() {
            self.in_vain = true;
        }
        led
    }

    /// Whether a folder did not answer in a blink since this was last asked: the verdict that was made meanwhile is a guess and is not kept.
    pub(crate) fn asked_in_vain(&mut self) -> bool {
        std::mem::take(&mut self.in_vain)
    }
}

/// Whether `path`, as an agent said it, is one of the agent's own files. `cwd` is the folder of the Thread, which a relative path is under (empty
/// where it is not known: then a relative path is nobody's but the person's). Asked on the window's thread at every frame that a card is
/// drawn, so each answer is kept (`Memo`).
pub fn is_agents_own(path: &str, cwd: &str) -> bool {
    let Some(home) = crate::procinfo::home() else { return false };
    MEMO.with(|memo| memo.borrow_mut().verdict(&home, path, cwd))
}

/// `is_agents_own` by the words of the path alone: the disk is not asked, so a file that is the agent's only through a link on its way is not told. What a look asks that is made for every name that a
/// call mentioned, at every update of a Thread, where a folder on a share that is slow must not hold the update a blink for each name, and a file that is offered is the person's to attach whatever it is.
pub fn is_agents_own_by_words(path: &str, cwd: &str) -> bool {
    let Some(home) = crate::procinfo::home() else { return false };
    MEMO.with(|memo| memo.borrow_mut().by_words(&home, path, cwd))
}

std::thread_local! {
    static MEMO: RefCell<Memo> = RefCell::new(Memo::default());
}

/// What this thread has been asked and the answers, for the home that it was asked under: the places are read once (they read the cards, the
/// environment and the accounts) and a path is looked at once. A thread that is given another home starts again, and so does one that has
/// answered a great many.
#[derive(Default)]
pub(crate) struct Memo {
    home: PathBuf,
    places: Option<Places>,
    disk: Disk,
    said: HashMap<String, HashMap<String, bool>>,
    count: usize,
}

impl Memo {
    /// Starts again when the home is not the one that was asked under, or when it has answered a great many. The places are read from the disk (the links of each of them are followed): a home that does
    /// not answer in a blink leaves the memo with none, and the next look asks again.
    fn ready(&mut self, home: &Path) {
        if self.places.is_none() || self.home != home || self.count >= MEMO_LIMIT {
            let owner = home.to_path_buf();
            let places = crate::stuck_disk::looked("own-places", home, move || Places::new(places_now(&owner), &owner));
            *self = Memo { home: if places.is_some() { home.to_path_buf() } else { PathBuf::new() }, places, ..Memo::default() };
        }
    }

    pub(crate) fn verdict(&mut self, home: &Path, path: &str, cwd: &str) -> bool {
        self.ready(home);
        if let Some(known) = self.said.get(cwd).and_then(|paths| paths.get(path)) {
            return *known;
        }
        let verdict = match self.places.as_ref() {
            Some(places) => owns_in(path, cwd, home, places, &mut self.disk),
            None => return false,
        };
        // A folder that did not answer has made a guess of this one: it is the person's for now, and asked again at the next look.
        if self.disk.asked_in_vain() {
            return verdict;
        }
        self.said.entry(cwd.to_string()).or_default().insert(path.to_string(), verdict);
        self.count += 1;
        verdict
    }

    /// `verdict` by the words alone (`owns_by_words`): the places are the memo's, read once, and nothing else is asked of the disk.
    fn by_words(&mut self, home: &Path, path: &str, cwd: &str) -> bool {
        self.ready(home);
        self.places.as_ref().is_some_and(|places| owns_by_words(path, cwd, home, places))
    }
}

/// The first half of `owns_in`: whether a place of an agent holds the path by what it says, with no look at the disk.
pub(crate) fn owns_by_words(path: &str, cwd: &str, home: &Path, places: &Places) -> bool {
    let Some(full) = resolve(path, cwd, home) else { return false };
    let project = resolve(cwd, "", home);
    places.hold(&full, project.as_deref())
}

/// The answer for these places and this home, the words first and then the disk.
pub(crate) fn owns_in(path: &str, cwd: &str, home: &Path, places: &Places, disk: &mut Disk) -> bool {
    let Some(full) = resolve(path, cwd, home) else { return false };
    let project = resolve(cwd, "", home);
    if places.hold(&full, project.as_deref()) {
        return true;
    }
    // A share or a device of Windows is not asked about, unless the folder of the Thread or the home is on it: the disk would be the network (with the name of the person), for a path that an agent wrote and that
    // a card asks about at every frame, each new one an ask of its own. By its words it is in no place of an agent's, and so it is not.
    if crate::os_fs::is_far_from(&full, project.as_deref()) && crate::os_fs::is_far_from(&full, Some(home)) {
        return false;
    }
    let Some(real) = disk.follow(&full).filter(|real| *real != full) else { return false };
    let project = project.and_then(|folder| disk.real_folder(&folder));
    places.hold(&real, project.as_deref())
}

/// The places of agents that lie inside `top`, the working tree of a project, as paths under it (`.claude` where the project is the home itself):
/// what a checkpoint of the project must leave out, since a file in them is not the person's to take back.
pub fn places_inside(top: &Path) -> Vec<PathBuf> {
    let Some(home) = crate::procinfo::home() else { return Vec::new() };
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        memo.ready(&home);
        memo.places.as_ref().map(|places| places.under(top)).unwrap_or_default()
    })
}

/// The path as a clean absolute one by its words alone: `~` and `~/x` are the person's home and what is in it, a relative path is under `cwd`
/// (which may begin with `~` too, and gives nothing where it is itself relative), `.` is gone, `..` takes away the folder before it, and a slash
/// at the end means nothing.
fn resolve(path: &str, cwd: &str, home: &Path) -> Option<PathBuf> {
    let path = path.trim();
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    let expand = |text: &str| -> PathBuf {
        match text {
            "~" => home.to_path_buf(),
            _ => match crate::os_paths::tilde_below(text) {
                Some(rest) => crate::os_paths::below(home, rest),
                None => PathBuf::from(text),
            },
        }
    };
    let mut full = expand(path);
    if full.is_relative() {
        let base = expand(cwd.trim());
        if !base.is_absolute() {
            return None;
        }
        full = base.join(full);
    }
    Some(clean(&full))
}

/// The path without `.` and `..` and without a slash at the end; a `..` above the root stays at the root.
fn clean(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other.as_os_str()),
        }
    }
    clean
}

/// Whether `path` is `place` or is in it, whole folders at a time (`~/.claude-notes` is not in `~/.claude`). A Mac and a Windows PC tell `.Claude`
/// from `.claude` by nothing, and so do we there.
fn inside(path: &Path, place: &Path) -> bool {
    let mut path = path.components();
    place.components().all(|part| path.next().is_some_and(|mine| same_part(mine.as_os_str(), part.as_os_str())))
}

fn same_part(a: &OsStr, b: &OsStr) -> bool {
    a == b || (cfg!(any(target_os = "macos", windows)) && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase())
}

/// Where `path` leads when the links on its way are followed: the longest part of it that is on the disk is made canonical, and what is not
/// there yet (a plan that is about to be written) is put back after it.
fn followed(path: &Path) -> Option<PathBuf> {
    let mut head = path.to_path_buf();
    let mut rest: Vec<OsString> = Vec::new();
    loop {
        if let Ok(real) = crate::os_fs::canonical(&head) {
            return Some(rest.iter().rev().fold(real, |whole, part| whole.join(part)));
        }
        rest.push(head.file_name()?.to_os_string());
        if !head.pop() {
            return None;
        }
    }
}

/// Where a file that is a link leads: to the file it names when that is there, and by what the link says when it is not yet (a link to a plan
/// that is about to be written leads where the plan will be). A link of a link that leads nowhere is left at the first.
fn followed_link(link: &Path) -> PathBuf {
    if let Ok(real) = crate::os_fs::canonical(link) {
        return real;
    }
    let Ok(target) = std::fs::read_link(link) else { return link.to_path_buf() };
    let target = if target.is_absolute() { target } else { link.parent().map_or(target.clone(), |folder| folder.join(&target)) };
    let target = clean(&target);
    followed(&target).unwrap_or(target)
}
