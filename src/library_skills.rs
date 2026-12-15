//! The library's skills, offered to the agents: a link in the agent's skills folder to the library's copy.
//!
//! A skill is a folder, and the agents that read skills read them from a folder of their own (`~/.claude/skills`,
//! `~/.codex/skills`, `~/.cursor/skills`, `~/.config/opencode/skills`, and pi's and omp's). One copy in the library,
//! linked to from each, means
//! an edit is made once. What is there that is not Cursio's is never touched: a folder the person put there, or a
//! link that goes somewhere else, stays as it is and is said to be in the way. What is Cursio's is told by where
//! the link goes (into the library, whose copy has a `.cursio-managed` file in it): `remove` takes away those
//! links and nothing else. A folder that stands where a link would is a copy that Cursio made only when it has that same file in it and no `.git`
//! anywhere inside; a folder of the person's own that happens to be file for file the library's skill is theirs. A link that an earlier Cursio window left
//! (it leads to `<folder>/library/skills/<name>`, with a folder named for Cursio just above `library`) and that leads nowhere now, because that window's
//! folder is gone, is made again to this library's copy without a question; one whose copy is still there is that Cursio's and is left alone.
//!
//! Nothing is done by `skills_plan`: it says what would be, which is what a dry run prints. `apply` does it.

use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::install::shown;
use crate::library::{Agent, Folders, Library, Line, MARKER, State};

/// Why a plan does not do what was asked for a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// What stands where the link would go is not a link of this library's: a folder, a file or a link of the agent's own. It stays as it is and nothing is wrong with it, so a caller that
    /// wants the skill given only where nothing is in the way (the first screen) goes on; the command line still says it as a line that is `bad`.
    LeftAlone,
    /// Something is wrong: a name that no skill can have, a skill that the library does not have, or a link of this library's own that does not lead to the skill.
    Fault,
}

/// One thing a plan does, or leaves, for one skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Link { skill: String, link: PathBuf, target: PathBuf },
    Unlink { skill: String, link: PathBuf },
    Keep { skill: String, why: String },
    Refuse { skill: String, why: String, cause: Refusal },
    /// A link that led to the library of an earlier window, which is gone, is made again to this library's copy (`earlier_library`).
    Relink { skill: String, link: PathBuf, target: PathBuf },
    /// OpenCode reads Claude Code's folder of skills as well as its own (`vendors::customize`: the readers of `~/.claude/skills`) and logs a skill that stands in both as a duplicate at
    /// every start. While Claude Code's link of a skill stands, OpenCode is given none of its own and the library notes that it was given the skill (`Library::covered_file`).
    Cover { skill: String },
    /// The note of `Cover` goes: OpenCode is taken off the skill while Claude Code's link stands.
    Uncover { skill: String },
    /// Claude Code is given a skill that OpenCode has a link of its own to: that link is taken away and the skill is noted, as `Cover` does.
    GiveWay { skill: String, link: PathBuf },
    /// Claude Code's link of a skill is taken away and OpenCode was relying on it: OpenCode's own link is made, and the note goes.
    PutBack { skill: String, link: PathBuf, target: PathBuf },
}

/// What would be done for one agent.
#[derive(Clone, Debug)]
pub struct Plan {
    pub agent: Agent,
    /// The agent's folder of skills; none when it has none to offer, or is not here.
    pub dir: Option<PathBuf>,
    /// Whether that folder is made first.
    pub make_dir: bool,
    pub steps: Vec<Step>,
    /// Why there is nothing to do for the agent, when that is so.
    pub note: Option<String>,
    library: Library,
}

impl Plan {
    /// Whether anything would change.
    pub fn changes(&self) -> bool {
        self.steps.iter().any(|step| matches!(step, Step::Link { .. } | Step::Unlink { .. } | Step::Relink { .. } | Step::GiveWay { .. } | Step::PutBack { .. }))
    }

    /// Whether the plan leaves something of the agent's own where a skill would have been put (`Refusal::LeftAlone`): no fault, and nothing is done for that skill. The cause is typed,
    /// so that a caller never reads it from the words of the line.
    pub fn left_alone(&self) -> bool {
        self.steps.iter().any(|step| matches!(step, Step::Refuse { cause: Refusal::LeftAlone, .. }))
    }

    /// What would be made or taken away, as paths: the files a dry run lists.
    pub fn touches(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        if self.make_dir && self.changes() {
            out.extend(self.dir.clone());
        }
        for step in &self.steps {
            match step {
                Step::Link { link, .. } | Step::Unlink { link, .. } | Step::Relink { link, .. } | Step::GiveWay { link, .. } | Step::PutBack { link, .. } => out.push(link.clone()),
                _ => {}
            }
        }
        out
    }

    /// The dry run: what would be done, line by line, and nothing is.
    pub fn text(&self) -> Vec<Line> {
        let title = self.agent.title();
        let open = Agent::OpenCode.title();
        let mut out = Vec::new();
        if let Some(note) = &self.note {
            out.push(Line::said(format!("{title}: {note}")));
            return out;
        }
        if self.make_dir && self.changes() {
            out.extend(self.dir.iter().map(|dir| Line::said(format!("{title}: would make the folder {}", shown(dir)))));
        }
        for step in &self.steps {
            out.push(match step {
                Step::Link { link, target, .. } => {
                    Line::said(format!("{title}: would link {} -> {}", shown(link), shown(target)))
                }
                Step::Unlink { link, .. } => Line::said(format!("{title}: would take away the link {}", shown(link))),
                Step::Relink { link, target, .. } => {
                    Line::said(format!("{title}: would re-link {} -> {}: the old link led to a library that is gone", shown(link), shown(target)))
                }
                Step::Keep { skill, why } => Line::said(format!("{title}: {skill}: {why}")),
                Step::Refuse { skill, why, .. } => Line::failed(format!("{title}: {skill}: {why}")),
                Step::Cover { skill } => Line::said(format!("{title}: {skill}: would be given by Claude Code's link, which it reads too: none of its own would be made")),
                Step::Uncover { skill } => Line::said(format!("{title}: {skill}: would no longer be given to it: Claude Code's link stays")),
                Step::GiveWay { skill, link } => {
                    Line::said(format!("{open}: {skill}: would take away its own link {}: it reads Claude Code's, which is being made", shown(link)))
                }
                Step::PutBack { skill, link, target } => {
                    Line::said(format!("{open}: {skill}: would link {} -> {}: Claude Code's link, which gave it, is going", shown(link), shown(target)))
                }
            });
        }
        out
    }
}

/// Where the library's copy of a skill is, as the link says it (either `library/skills/<name>` or `<plugins_dir>/<id>/skills/<name>`).
fn target_of(library: &Library, name: &str) -> PathBuf {
    let own = library.skill_dir(name);
    if own.is_dir() {
        return own;
    }
    if let Some(plugin_dir) = library.plugin_skill_dir(name) {
        return plugin_dir;
    }
    own
}

fn same_place(a: &Path, b: &Path) -> bool {
    a == b || matches!((crate::os_fs::canonical(a), crate::os_fs::canonical(b)), (Ok(a), Ok(b)) if a == b)
}

/// What a skill is given where the system will not make a link to the library's copy: a Windows account that may make neither a symbolic
/// link (it has no Developer Mode) nor a junction gets a copy of the skill's folder, so that the agent has the skill to read all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    Linked,
    Copied,
}

/// What a folder that stands where the link to a skill would stand is, when it may be a copy that Cursio made (`Placed::Copied`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copied {
    /// No copy of this skill of the library's, or one that has something in it that the library's has not, or one that the person changed after Cursio wrote it (`WRITTEN`), or one with no mark of
    /// Cursio's or a `.git`: it is the person's own.
    NotOurs,
    /// The library's folder, file for file, with the mark of a copy that Cursio made in it (for a skill that has no mark of its own, the one that its copy was given) and no `.git` in it.
    Same,
    /// A copy that the library's skill has been changed since: it carries the same mark of Cursio's and nothing that the library's has not.
    Stale,
}

/// Every plain file under `root` by its path from `root`, with its bytes, as `library::copy_tree` would copy them (no `.git`, no `.DS_Store`,
/// nothing that is a link): what two copies of a skill are told apart by. None where something cannot be read, or when there is more than the
/// library keeps in a skill: more than `MAX_SKILL_FILES` files or `MAX_SKILL_BYTES` bytes, which is told from the files' sizes (`library::measure_tree`) before any
/// file is opened, and held to again as each is read, so that a folder of the person's own that is far larger is never read into memory (b4886).
fn tree_of(root: &Path) -> Option<BTreeMap<PathBuf, Vec<u8>>> {
    use std::io::Read;
    fn collect(root: &Path, folder: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>, left: &mut u64) -> Option<()> {
        for entry in std::fs::read_dir(folder).ok()?.flatten() {
            let kind = entry.file_type().ok()?;
            let (path, name) = (entry.path(), entry.file_name());
            if kind.is_dir() {
                if name != ".git" {
                    collect(root, &path, files, left)?;
                }
            } else if kind.is_file() && name != ".DS_Store" {
                if files.len() >= crate::library::MAX_SKILL_FILES {
                    return None;
                }
                // One byte more than what is left is read, to tell a file that grew since it was measured from one that fits.
                let mut bytes = Vec::new();
                std::fs::File::open(&path).ok()?.take(*left + 1).read_to_end(&mut bytes).ok()?;
                *left = left.checked_sub(bytes.len() as u64)?;
                files.insert(path.strip_prefix(root).ok()?.to_path_buf(), bytes);
            }
        }
        Some(())
    }
    crate::library::measure_tree(root).ok()?;
    let mut files = BTreeMap::new();
    let mut left = crate::library::MAX_SKILL_BYTES;
    collect(root, root, &mut files, &mut left).map(|()| files)
}

/// Whether anything named `.git` is at any depth under `folder`: `tree_of` leaves the folders of that name out, so a checkout of the person's own that is file for file a skill of the
/// library looks like a copy of it, and taking it away would take its history. A folder that cannot be read says yes, which keeps what is there.
fn holds_git(folder: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else { return true };
    entries.flatten().any(|entry| {
        entry.file_name() == ".git"
            || match entry.file_type() {
                Ok(kind) => kind.is_dir() && holds_git(&entry.path()),
                Err(_) => true,
            }
    })
}

/// Whether the folder `link` is a copy of the skill that is at `target` in the library, and how current it is. A copy that the person added a
/// file to is theirs and is left as it is.
fn copied(link: &Path, target: &Path) -> Copied {
    // A link, to this skill or to another place, is no copy: the folder that it leads to is not what stands here.
    if !std::fs::symlink_metadata(link).is_ok_and(|meta| meta.file_type().is_dir()) {
        return Copied::NotOurs;
    }
    // What makes a folder a copy that Cursio made is its mark, which `copy_tree` takes along from the library's skill (the library writes it into every skill that it made): a folder of the person's
    // own has none, and one that is file for file the same as the skill, put there by hand, is theirs and is never taken away (b4550). A `.git` in it is the history of a checkout that `tree_of`
    // does not show.
    let mark = |folder: &Path| std::fs::read(folder.join(MARKER)).ok();
    let Some(made) = mark(link) else { return Copied::NotOurs };
    if holds_git(link) {
        return Copied::NotOurs;
    }
    let (Some(mut mine), Some(library)) = (tree_of(link), tree_of(target)) else { return Copied::NotOurs };
    // What the copy was when Cursio wrote it, where it said (`WRITTEN`, which is not one of the skill's files). A copy that holds other bytes than those, with the library's skill the same or
    // not, was changed by the person after it was made, and a change of theirs is not put right by writing the library's skill over it. A copy made before the record has none: it is told by the library's skill alone.
    let written = mine.remove(Path::new(WRITTEN)).and_then(|bytes| String::from_utf8(bytes).ok());
    let edited = written.is_some_and(|sum| sum.trim() != sum_of(&mine));
    // A skill with no mark of its own (a plugin's) has none to take along: the copy of it was given one that says where it was made from (`mark_copy`), and that file is not one of the skill's.
    let given = mark(target).is_none() && made == copy_mark(target).as_bytes();
    if given {
        mine.remove(Path::new(MARKER));
    }
    if mine == library {
        return Copied::Same;
    }
    if edited {
        return Copied::NotOurs;
    }
    if (given || Some(&made) == mark(target).as_ref()) && mine.keys().all(|path| library.contains_key(path)) {
        return Copied::Stale;
    }
    Copied::NotOurs
}

/// What a copy of a skill that has no mark of its own is given, and what it says: where it was made from, as a link says where it leads. A folder with this in it, and with the files of that skill
/// and no others, is a copy that Cursio made, as a copy of a skill of the library's own is by the mark that it takes along.
const COPY_MARK: &str = "cursio copy of: ";

fn copy_mark(source: &Path) -> String {
    format!("{COPY_MARK}{}\n", source.display())
}

/// The folder that the copy at `link` says it was made from (`copy_mark`): none for a folder that does not say.
fn copy_source(link: &Path) -> Option<PathBuf> {
    use std::io::Read as _;
    // The mark is one line: a file of a folder of the person's that is longer than any path is not one that Cursio wrote.
    let mut text = String::new();
    std::fs::File::open(link.join(MARKER)).ok()?.take(8192).read_to_string(&mut text).ok()?;
    text.strip_prefix(COPY_MARK)?.strip_suffix('\n').map(PathBuf::from)
}

/// Gives the copy at `link` of the skill at `target` the mark that it did not take along, where the skill has none.
fn mark_copy(target: &Path, link: &Path) -> Result<(), String> {
    let file = link.join(MARKER);
    if file.exists() {
        return Ok(());
    }
    crate::atomic_file::write(&file, copy_mark(target).as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::cannot("write", shown(&file), &error))
}

/// What a copy of a skill is given besides its mark: the sum of the files that were written into it (`sum_of` of `tree_of`, the mark in, this file out). With it a file that the person changed in the
/// copy is told from a copy that the library's skill has been changed since, and the person's change is never written over (`copied`).
const WRITTEN: &str = ".cursio-written";

/// A sum of a tree of files: each path and each file's bytes, with their lengths, in the order of the paths, so that no two trees that differ in a name or a byte have one.
fn sum_of(tree: &BTreeMap<PathBuf, Vec<u8>>) -> String {
    let mut sha = Sha256::new();
    for (path, bytes) in tree {
        let name = path.to_string_lossy();
        sha.update((name.len() as u64).to_le_bytes());
        sha.update(name.as_bytes());
        sha.update((bytes.len() as u64).to_le_bytes());
        sha.update(bytes);
    }
    sha.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Writes into the copy at `link` the sum of what it holds now (`WRITTEN`). A copy that is too large to be read as a tree is not one that `copied` could tell, so it gets none.
fn record_written(link: &Path) -> Result<(), String> {
    let Some(tree) = tree_of(link) else { return Ok(()) };
    let file = link.join(WRITTEN);
    crate::atomic_file::write(&file, sum_of(&tree).as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::cannot("write", shown(&file), &error))
}

/// Puts the library's skill at `target` where an agent reads it, `link`: a link to it, made by `link_with`, and where that is refused and
/// `copy_instead` is asked for (Windows, where the refusal is for want of a right that the account does not have) a copy of the folder. A
/// copy that cannot be made leaves nothing behind and is told with the refusal that came first, which says what the person can do about it.
/// A skill that has no mark of its own, as a plugin's has none, is copied with one that says where the copy was made from (`mark_copy`): without it the copy would read as the person's own folder.
/// A failure on a Unix, or where something is at `link` already, is a failure as it was.
fn place_skill(
    target: &Path,
    link: &Path,
    copy_instead: bool,
    link_with: &dyn Fn(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<Placed> {
    let refused = match link_with(target, link) {
        Ok(()) => return Ok(Placed::Linked),
        Err(refused) => refused,
    };
    if !copy_instead || !target.is_dir() || std::fs::symlink_metadata(link).is_ok() {
        return Err(refused);
    }
    match crate::library::copy_tree(target, link).and_then(|()| mark_copy(target, link)).and_then(|()| record_written(link)) {
        Ok(()) => Ok(Placed::Copied),
        Err(why) => {
            let _ = std::fs::remove_dir_all(link);
            Err(std::io::Error::other(format!("{refused}, and a copy of the folder could not be made either: {why}")))
        }
    }
}

/// How a link of an agent's skills folder that is not one of this library's stands to the library of an earlier Cursio window (a trial window, another copy of the app, a data folder
/// that was moved). A link of Cursio's own is shaped by where it goes, `<some folder>/library/skills/<name>` (`Library::skills_dir`), whichever Cursio made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Earlier {
    /// It leads somewhere that is not shaped so, or to a `library` that no Cursio is named for just above it: the link is the person's own.
    NotShaped,
    /// It leads to such a place and the copy is still there: it is another Cursio's, which keeps it.
    There,
    /// It leads to such a place and nothing is there any more, as after the folder of a window was thrown away: the link gives the agent nothing.
    Gone,
}

/// Which of the three a link is. The target is read as the link has it, and whether it is there is asked of the system by following the link itself (a relative target is followed
/// from the link's folder, as the agent would follow it).
fn earlier_library(link: &Path, name: &str) -> Earlier {
    let Ok(target) = std::fs::read_link(link) else { return Earlier::NotShaped };
    let mut parts = target.components().rev().map(|part| part.as_os_str());
    let shaped = parts.next().is_some_and(|last| last == name)
        && parts.next().is_some_and(|skills| skills == "skills")
        && parts.next().is_some_and(|library| library == "library");
    // `library/skills/<name>` is a shape that a person's own folders have too, so it is not enough: the data folder of a Cursio is named for it, either right above `library` (`Cursio`,
    // `cursio`) or one above that (a trial window's `.cursio-trial-r12/home`), and a link into any other place is the person's own, whether or not anything is at its end (b4550).
    let named = parts.take(2).any(|folder| folder.to_string_lossy().to_ascii_lowercase().contains("cursio"));
    if !shaped || !named {
        return Earlier::NotShaped;
    }
    match std::fs::metadata(link) {
        Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => Earlier::Gone,
        _ => Earlier::There,
    }
}

/// How a skill stands with an agent that has a folder of skills, from what is there.
pub fn state_in(library: &Library, dir: &Path, name: &str) -> State {
    let link = dir.join(name);
    let Ok(meta) = std::fs::symlink_metadata(&link) else { return State::Not };
    if !meta.file_type().is_symlink() {
        if meta.is_dir() {
            match copied(&link, &target_of(library, name)) {
                Copied::Same => return State::Installed,
                Copied::Stale => return State::Different(format!("{} is a copy of the skill that is not what the library has today", shown(&link))),
                Copied::NotOurs => {}
            }
        }
        return State::Different(format!("{} is a {} of its own, not a link to the library", shown(&link), if meta.is_dir() { "folder" } else { "file" }));
    }
    if !library.is_our_link(&link) {
        return match earlier_library(&link, name) {
            // The library that the link led to went with the window that had it: the agent has nothing from it, and giving the skill again puts the link right (`skills_plan`).
            Earlier::Gone => State::Not,
            Earlier::There => State::Different(format!("{} is a link to another Cursio's copy of the skill", shown(&link))),
            Earlier::NotShaped => State::Different(format!("{} is a link to somewhere else", shown(&link))),
        };
    }
    match crate::os_fs::canonical(&link) {
        Err(_) => State::Different(format!("{} is a link to a skill that is gone from the library", shown(&link))),
        Ok(found) if same_place(&found, &target_of(library, name)) => State::Installed,
        Ok(_) => State::Different(format!("{} is a link to another skill of the library", shown(&link))),
    }
}

/// Lists all skills offered by the library, including built-in skills (`cursio`, `cursio-plugins`) alongside user-added skills.
#[cfg(test)]
pub fn scan(library: &Library) -> Vec<crate::library::Skill> {
    let mut items = library.skills().items;
    for builtin in crate::library::builtin_skills() {
        if !items.iter().any(|s| s.name == builtin.name) {
            items.push(builtin);
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}

/// Installs the named skills from `library` into `agent`'s skills folder under `folders`.
#[cfg(test)]
pub fn install(library: &Library, agent: Agent, folders: &Folders, names: &[String]) -> Vec<Line> {
    let plan = skills_plan(library, agent, folders, names, false);
    apply(&plan)
}

/// How a skill stands with each agent that is here and reads skills (`state_for`).
pub fn chips(library: &Library, folders: &Folders, name: &str) -> Vec<(Agent, State)> {
    Agent::all()
        .iter().copied()
        .filter(|agent| agent.has_skills() && folders.here(*agent))
        .filter(|agent| folders.skills_dir(*agent).is_some())
        .map(|agent| (agent, state_for(library, folders, agent, name)))
        .collect()
}

/// How a skill stands with an agent as the person sees it: what `state_in` finds in the agent's own folder, except that OpenCode, which reads Claude Code's folder as well, has a
/// skill that Claude Code's link gives it for as long as the note of `Step::Cover` stands.
pub fn state_for(library: &Library, folders: &Folders, agent: Agent, name: &str) -> State {
    let own = folders.skills_dir(agent).map_or(State::Not, |dir| state_in(library, &dir, name));
    if agent == Agent::OpenCode && own == State::Not && covered(library).iter().any(|have| have == name) && claude_has(library, folders, name) {
        return State::Installed;
    }
    own
}

/// Whether Claude Code is here and has the library's link of the skill, which OpenCode reads.
fn claude_has(library: &Library, folders: &Folders, name: &str) -> bool {
    folders.here(Agent::Claude) && folders.skills_dir(Agent::Claude).is_some_and(|dir| state_in(library, &dir, name) == State::Installed)
}

/// The skills that OpenCode was given without a link of its own (`Step::Cover`).
fn covered(library: &Library) -> Vec<String> {
    let text = std::fs::read_to_string(library.covered_file()).unwrap_or_default();
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// Notes that OpenCode was given the skill without a link of its own, or drops the note. The file goes when no note is left in it.
fn mark(library: &Library, name: &str, on: bool) -> std::io::Result<()> {
    let mut names = covered(library);
    if on == names.iter().any(|have| have == name) {
        return Ok(());
    }
    names.retain(|have| have != name);
    if on {
        names.push(name.to_string());
        names.sort();
    }
    let file = library.covered_file();
    if names.is_empty() {
        return match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::atomic_file::write(&file, format!("{}\n", names.join("\n")).as_bytes(), crate::atomic_file::Mode::Usual)
}

/// Drops the notes of skills that are going out of the library, so that taking Claude Code's link away does not give OpenCode a link to a skill that is leaving.
fn unmark(library: &Library, names: &[String]) {
    for name in names {
        let _ = mark(library, name, false);
    }
}

/// The step that makes OpenCode's own link where Claude Code's is going and OpenCode relied on it: none where nothing was noted, the library has no such skill, or OpenCode has
/// something of its own in the place.
fn put_back(library: &Library, folders: &Folders, name: &str) -> Option<Step> {
    if !folders.here(Agent::OpenCode) || library.skill(name).is_err() || !covered(library).iter().any(|have| have == name) {
        return None;
    }
    let dir = folders.skills_dir(Agent::OpenCode)?;
    (state_in(library, &dir, name) == State::Not).then(|| Step::PutBack { skill: name.to_string(), link: dir.join(name), target: target_of(library, name) })
}

/// The step that takes OpenCode's own link of a skill away where Claude Code's is being made: none where OpenCode has no link of the library's.
fn give_way(library: &Library, folders: &Folders, name: &str) -> Option<Step> {
    if !folders.here(Agent::OpenCode) {
        return None;
    }
    let dir = folders.skills_dir(Agent::OpenCode)?;
    (state_in(library, &dir, name) == State::Installed).then(|| Step::GiveWay { skill: name.to_string(), link: dir.join(name) })
}

/// A step of another agent's plan that is done to OpenCode's folder, as a plan of OpenCode's own: its lines are worded with OpenCode's name.
fn opencode_plan(library: &Library, step: Step) -> Plan {
    Plan { agent: Agent::OpenCode, dir: None, make_dir: false, steps: vec![step], note: None, library: library.clone() }
}

/// The note of `Cover`, made or dropped after the step that goes with it was done: nothing is noted for a step that failed. The line that says why the note could not be written.
fn note_after(library: &Library, skill: &str, on: bool, done: &[Line]) -> Option<Line> {
    if done.iter().any(|line| line.bad) {
        return None;
    }
    mark(library, skill, on).err().map(|error| Line::failed(format!("{}: {skill}: {}", Agent::OpenCode.title(), crate::io_words::cannot("write", shown(&library.covered_file()), &error))))
}

/// What would be done to put the skills `names` in the agent's folder, or (with `remove`) take them out of it.
pub fn skills_plan(library: &Library, agent: Agent, folders: &Folders, names: &[String], remove: bool) -> Plan {
    skills_plan_with(library, agent, folders, names, remove, &[])
}

/// The same for skills that a command is taking into the library itself (`pending`): a dry run says the links they would be given though the library does not
/// have them yet.
pub fn skills_plan_with(library: &Library, agent: Agent, folders: &Folders, names: &[String], remove: bool, pending: &[String]) -> Plan {
    plan_for(library, agent, folders, names, remove, pending, false)
}

/// The plan of an agent whose own folder is made before the skill is linked (the first run makes it: `agents_page::change`). `folders.here` is not asked, for it is not true until the
/// folder is there, so the dry run of that Set up says the links that it will make. Built for the tests until the screen that asks calls it (`welcome::choice::changes`).
#[cfg(test)]
pub fn skills_plan_made(library: &Library, agent: Agent, folders: &Folders, names: &[String]) -> Plan {
    plan_for(library, agent, folders, names, false, &[], true)
}

/// The plan itself; `made` is whether the agent's folder is taken to be there already.
fn plan_for(library: &Library, agent: Agent, folders: &Folders, names: &[String], remove: bool, pending: &[String], made: bool) -> Plan {
    let in_library = |name: &str| pending.iter().any(|each| each == name) || library.skill(name).is_ok();
    let mut plan = Plan { agent, dir: None, make_dir: false, steps: Vec::new(), note: None, library: library.clone() };
    let Some(dir) = folders.skills_dir(agent) else {
        plan.note = Some(format!("no skills for it: {}", agent.no_skills_because().unwrap_or("it has no folder of skills")));
        return plan;
    };
    if !made && !folders.here(agent) {
        plan.note = Some(format!("not here: it has no folder at {}", shown(folders.folder(agent))));
        return plan;
    }
    plan.make_dir = !dir.is_dir();
    let noted = if agent == Agent::OpenCode { covered(library) } else { Vec::new() };
    for name in names {
        let skill = name.clone();
        let link = dir.join(name);
        if let Err(why) = crate::library::check_name(name) {
            plan.steps.push(Step::Refuse { skill, why, cause: Refusal::Fault });
            continue;
        }
        let state = state_in(library, &dir, name);
        let target = target_of(library, name);
        // A copy that Cursio made where a link could not be made is Cursio's as a link is, and a stale one is put right by being made again.
        let stale_copy = matches!(state, State::Different(_)) && copied(&link, &target) == Copied::Stale;
        let has_link = state == State::Installed;
        let covers = !remove
            && agent == Agent::OpenCode
            && matches!(state, State::Installed | State::Not)
            && in_library(name)
            && claude_has(library, folders, name);
        let step = if remove {
            match state {
                State::Not if noted.contains(name) => Step::Uncover { skill },
                State::Not => Step::Keep { skill, why: "not there".to_string() },
                _ if library.is_our_link(&link) || stale_copy => Step::Unlink { skill, link },
                State::Different(_) => {
                    Step::Refuse { skill, why: format!("{} is not a link of Cursio's: left alone", shown(&link)), cause: Refusal::LeftAlone }
                }
                State::Installed => Step::Unlink { skill, link },
            }
        } else if !in_library(name) {
            Step::Refuse { skill, why: "there is no such skill in the library".to_string(), cause: Refusal::Fault }
        } else {
            match state {
                State::Installed if covers => {
                    plan.steps.push(Step::Unlink { skill: skill.clone(), link });
                    Step::Cover { skill }
                }
                State::Not if covers => Step::Cover { skill },
                State::Installed => Step::Keep { skill, why: "already linked".to_string() },
                State::Not if earlier_library(&link, name) == Earlier::Gone => Step::Relink { skill, link, target },
                State::Not => Step::Link { skill, link, target },
                State::Different(_) if stale_copy => Step::Link { skill, link, target },
                State::Different(why) => {
                    // What is not a link of this library's is the agent's own, and is left as it is with no fault in it; a link of this library's own that does not lead to the skill is a fault.
                    let cause = if library.is_our_link(&link) { Refusal::Fault } else { Refusal::LeftAlone };
                    Step::Refuse { skill, why: format!("{why}: left alone"), cause }
                }
            }
        };
        let unlinked = matches!(step, Step::Unlink { .. });
        let will_have = matches!(step, Step::Link { .. } | Step::Relink { .. }) || (has_link && matches!(step, Step::Keep { .. }));
        plan.steps.push(step);
        if remove && agent == Agent::OpenCode && unlinked && noted.contains(name) {
            plan.steps.push(Step::Uncover { skill: name.clone() });
        }
        if remove && agent == Agent::Claude && unlinked {
            plan.steps.extend(put_back(library, folders, name));
        }
        if !remove && agent == Agent::Claude && will_have {
            plan.steps.extend(give_way(library, folders, name));
        }
    }
    plan.dir = Some(dir);
    plan
}

/// Does what a plan says, and says what it did. A link is taken away only if it is still one of Cursio's when its
/// turn comes.
pub fn apply(plan: &Plan) -> Vec<Line> {
    let title = plan.agent.title();
    let mut out = Vec::new();
    if let Some(note) = &plan.note {
        out.push(Line::said(format!("{title}: {note}")));
        return out;
    }
    for step in &plan.steps {
        match step {
            Step::Link { skill, link, target } => {
                let made = plan
                    .library
                    .ensure_builtin_skill(skill)
                    .map_err(std::io::Error::other)
                    // A copy that the library's skill has left behind is taken away first, so that what is put there is today's.
                    .and_then(|()| match copied(link, target) {
                        Copied::Stale => std::fs::remove_dir_all(link),
                        _ => Ok(()),
                    })
                    .and_then(|()| link.parent().map_or(Ok(()), std::fs::create_dir_all))
                    .and_then(|()| place_skill(target, link, cfg!(windows), &|original, link| crate::os_fs::link_folder(original, link)));
                out.push(match made {
                    Ok(Placed::Linked) => Line::said(format!("{title}: linked {} -> {}", shown(link), shown(target))),
                    Ok(Placed::Copied) => Line::said(format!("{title}: copied {} to {} (no link could be made there)", shown(target), shown(link))),
                    Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("link", shown(link), &error))),
                });
            }
            Step::Unlink { skill, link } => {
                let copy = !plan.library.is_our_link(link) && copied(link, &target_of(&plan.library, skill)) != Copied::NotOurs;
                out.push(if !copy && !plan.library.is_our_link(link) {
                    Line::failed(format!("{title}: {skill}: {} is not a link of Cursio's any more: left alone", shown(link)))
                } else if copy {
                    match std::fs::remove_dir_all(link) {
                        Ok(()) => Line::said(format!("{title}: took away the copy {}", shown(link))),
                        Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("take away", shown(link), &error))),
                    }
                } else {
                    match crate::os_fs::remove_link(link) {
                        Ok(()) => Line::said(format!("{title}: took away the link {}", shown(link))),
                        Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("take away", shown(link), &error))),
                    }
                });
            }
            Step::Relink { skill, link, target } => {
                // The old link is taken away only while it still leads to a library that is gone, as a link is taken away only while it is still Cursio's: what a person put there since is theirs.
                out.push(if earlier_library(link, skill) != Earlier::Gone {
                    Line::failed(format!("{title}: {skill}: {} does not lead to a library that is gone any more: left alone", shown(link)))
                } else {
                    let made = plan
                        .library
                        .ensure_builtin_skill(skill)
                        .map_err(std::io::Error::other)
                        .and_then(|()| crate::os_fs::remove_link(link))
                        .and_then(|()| place_skill(target, link, cfg!(windows), &|original, link| crate::os_fs::link_folder(original, link)));
                    match made {
                        Ok(Placed::Linked) => {
                            Line::said(format!("{title}: {skill}: re-linked: the old link led to a library that is gone ({} -> {})", shown(link), shown(target)))
                        }
                        Ok(Placed::Copied) => Line::said(format!(
                            "{title}: {skill}: re-linked: the old link led to a library that is gone (copied {} to {}: no link could be made there)",
                            shown(target),
                            shown(link)
                        )),
                        Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("link", shown(link), &error))),
                    }
                });
            }
            Step::Cover { skill } => out.push(match mark(&plan.library, skill, true) {
                Ok(()) => Line::said(format!("{title}: {skill}: Claude Code's link of it gives it to {title} too: none of its own is made")),
                Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("write", shown(&plan.library.covered_file()), &error))),
            }),
            Step::Uncover { skill } => out.push(match mark(&plan.library, skill, false) {
                Ok(()) => Line::said(format!("{title}: {skill}: no longer given to {title}: Claude Code's link stays")),
                Err(error) => Line::failed(format!("{title}: {skill}: {}", crate::io_words::cannot("write", shown(&plan.library.covered_file()), &error))),
            }),
            Step::GiveWay { skill, link } => {
                let mut lines = apply(&opencode_plan(&plan.library, Step::Unlink { skill: skill.clone(), link: link.clone() }));
                lines.extend(note_after(&plan.library, skill, true, &lines));
                out.extend(lines);
            }
            Step::PutBack { skill, link, target } => {
                let mut lines = apply(&opencode_plan(&plan.library, Step::Link { skill: skill.clone(), link: link.clone(), target: target.clone() }));
                lines.extend(note_after(&plan.library, skill, false, &lines));
                out.extend(lines);
            }
            Step::Keep { skill, why } => out.push(Line::said(format!("{title}: {skill}: {why}"))),
            Step::Refuse { skill, why, .. } => out.push(Line::failed(format!("{title}: {skill}: {why}"))),
        }
    }
    out
}

/// Takes the links to a skill away from every agent, before the skill is taken out of the library: a link to a copy
/// that is gone would only be in the way.
pub fn forget(library: &Library, folders: &Folders, name: &str) -> Vec<Line> {
    unmark(library, &[name.to_string()]);
    let mut out = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| agent.has_skills() && folders.here(*agent)) {
        let plan = skills_plan(library, agent, folders, &[name.to_string()], true);
        // What is not ours is left alone and is not worth a line here.
        out.extend(apply(&plan).into_iter().filter(|line| !line.bad));
    }
    out
}

/// What `forget` would do, said and not done: the lines of what is taken away from the agents that have the skill, and the paths that it touches.
/// Nothing is written, not even the note that OpenCode was given a skill.
pub fn would_forget(library: &Library, folders: &Folders, name: &str) -> (Vec<Line>, Vec<PathBuf>) {
    let mut lines = Vec::new();
    let mut files = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| agent.has_skills() && folders.here(*agent)) {
        let plan = skills_plan(library, agent, folders, &[name.to_string()], true);
        if plan.changes() {
            files.extend(plan.touches());
            lines.extend(plan.text().into_iter().filter(|line| !line.bad));
        }
    }
    (lines, files)
}

/// The copies of skills of plugins (`place_skill`) in an agent's folder of skills that were made from a folder that `wanted` says yes to: those that say where they were made from (`copy_mark`) and
/// are still what Cursio made of that folder, which is there to be told from (`copied`, which reads both folders whole, so it is asked of the copies that are wanted only).
fn plugin_copies(library: &Library, dir: &Path, wanted: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let plugins = library.plugins_dir();
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    read.flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let link = entry.path();
            let source = copy_source(&link)?;
            (source.starts_with(&plugins) && wanted(&source) && copied(&link, &source) != Copied::NotOurs).then_some(link)
        })
        .collect()
}

/// Takes away a copy of a skill of a plugin, as the link of it is taken away: what OpenCode was noted to be given by it goes too.
fn take_away_copy(library: &Library, agent: Agent, link: &Path) -> Line {
    let skill = link.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    unmark(library, std::slice::from_ref(&skill));
    match std::fs::remove_dir_all(link) {
        Ok(()) => Line::said(format!("{}: took away the copy {}", agent.title(), shown(link))),
        Err(error) => Line::failed(format!("{}: {skill}: {}", agent.title(), crate::io_words::cannot("take away", shown(link), &error))),
    }
}

/// Removes any symlink in agent skill folders (`~/.claude/skills`, `~/.codex/skills`, `~/.cursor/skills`, etc.)
/// that points into `<plugins_dir>/<plugin_id>/skills/` when a plugin is disabled or removed, and any copy of a skill of it that Cursio made where no link could be made.
pub fn forget_plugin_skills(library: &Library, folders: &Folders, plugin_id: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let skills = library.plugins_dir().join(plugin_id).join("skills");
    for agent in Agent::all().iter().copied().filter(|agent| agent.has_skills() && folders.here(*agent)) {
        let Some(dir) = folders.skills_dir(agent) else { continue };
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut names = Vec::new();
        for entry in read.flatten() {
            let link = entry.path();
            if library.is_plugin_skill_link(&link, Some(plugin_id)) {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        if !names.is_empty() {
            unmark(library, &names);
            let plan = skills_plan(library, agent, folders, &names, true);
            out.extend(apply(&plan).into_iter().filter(|line| !line.bad));
        }
        for link in plugin_copies(library, &dir, &|source| source.starts_with(&skills)) {
            let line = take_away_copy(library, agent, &link);
            if !line.bad {
                out.push(line);
            }
        }
    }
    out
}

/// Removes any symlink in agent skill folders that points into `<plugins_dir>/<id>/skills/` for any plugin
/// that is not currently enabled (or whose folder was removed), and any copy of a skill of such a plugin that Cursio made where no link could be made while its folder is still there to be told from.
pub fn prune_disabled_plugin_skills(library: &Library, folders: &Folders) -> Vec<Line> {
    let (plugins_dir, enabled) = library.plugins_source();
    let mut out = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| agent.has_skills() && folders.here(*agent)) {
        let Some(dir) = folders.skills_dir(agent) else { continue };
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut names = Vec::new();
        for entry in read.flatten() {
            let link = entry.path();
            if !library.is_plugin_skill_link(&link, None) {
                continue;
            }
            let valid_enabled = enabled.iter().any(|id| {
                library.is_plugin_skill_link(&link, Some(id))
                    && plugins_dir.join(id).join("skills").is_dir()
                    && link.exists()
            });
            if !valid_enabled {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        if !names.is_empty() {
            unmark(library, &names);
            let plan = skills_plan(library, agent, folders, &names, true);
            out.extend(apply(&plan).into_iter().filter(|line| !line.bad));
        }
        for link in plugin_copies(library, &dir, &|source| !enabled.iter().any(|id| source.starts_with(plugins_dir.join(id).join("skills")))) {
            let line = take_away_copy(library, agent, &link);
            if !line.bad {
                out.push(line);
            }
        }
    }
    out
}

#[cfg(test)]
mod copy_tests;

#[cfg(test)]
mod plugin_copy_tests;

#[cfg(test)]
mod tree_bound_tests;

#[cfg(test)]
mod opencode_reads_claude_tests;

#[cfg(test)]
mod earlier_library_tests;

#[cfg(test)]
mod made_first_tests;

#[cfg(all(test, windows))]
mod earlier_junction_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-library-skills-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// A throwaway home with fake trees for the agents, and a library with two skills.
    fn fixture(name: &str) -> (PathBuf, Folders, Library) {
        let home = home(name);
        for folder in [".claude", ".codex", ".cursor"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        let library = Library::at(home.join("lib"));
        library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
        library.add_skill("notes", "Take notes", "Step two", false).unwrap();
        let folders = Folders::under(&home);
        (home, folders, library)
    }

    #[test]
    fn a_skill_is_linked_into_the_folder_of_each_agent_and_taken_out_again() {
        let (home, folders, library) = fixture("link");
        for agent in [Agent::Claude, Agent::Codex] {
            let plan = skills_plan(&library, agent, &folders, &names(&["pdf", "notes"]), false);
            assert!(plan.changes() && plan.make_dir, "{agent:?}: the folder of skills is not there yet");
            // The dry run says exactly what it would make, and makes nothing.
            let text: Vec<String> = plan.text().into_iter().map(|line| line.text).collect();
            assert_eq!(text.len(), 3, "{text:?}");
            assert!(text[0].contains("would make the folder") && text[1].contains("would link") && text[2].contains("notes"));
            assert!(!folders.skills_dir(agent).unwrap().exists());
            let lines = apply(&plan);
            assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
            let link = folders.skills_dir(agent).unwrap().join("pdf");
            assert_eq!(std::fs::read_link(&link).unwrap(), library.skill_dir("pdf"));
            assert!(link.join("SKILL.md").is_file(), "the link leads to the library's copy");
            assert_eq!(state_in(&library, &folders.skills_dir(agent).unwrap(), "pdf"), State::Installed);
        }
        // Cursor was not asked: nothing is made there.
        assert!(!folders.cursor.join("skills").exists());
        let chips = chips(&library, &folders, "pdf");
        assert_eq!(chips, [(Agent::Claude, State::Installed), (Agent::Codex, State::Installed), (Agent::Cursor, State::Not)]);
        // Again: nothing to do.
        let again = skills_plan(&library, Agent::Claude, &folders, &names(&["pdf"]), false);
        assert!(!again.changes() && matches!(&again.steps[0], Step::Keep { why, .. } if why == "already linked"));
        // Out: only the links that go into the library.
        let out = skills_plan(&library, Agent::Claude, &folders, &names(&["pdf"]), true);
        assert!(matches!(out.steps[0], Step::Unlink { .. }));
        assert!(apply(&out).iter().all(|line| !line.bad));
        assert!(!folders.claude.join("skills/pdf").exists() && folders.claude.join("skills/notes").exists());
        assert!(library.skill("pdf").is_ok(), "the library's copy is as it was");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn what_is_there_that_is_not_cursios_is_never_overwritten_or_taken_away() {
        let (home, folders, library) = fixture("foreign");
        let dir = folders.skills_dir(Agent::Claude).unwrap();
        // A folder of the person's, with the name of a skill of the library.
        std::fs::create_dir_all(dir.join("pdf")).unwrap();
        std::fs::write(dir.join("pdf/SKILL.md"), "mine\n").unwrap();
        // A link of the person's to somewhere else (as this account may make one: a symbolic link, or where a Windows account may not, a junction).
        let elsewhere = home.join("dotfiles").join("notes");
        std::fs::create_dir_all(&elsewhere).unwrap();
        crate::os_fs::link_folder(&elsewhere, &dir.join("notes")).unwrap();

        assert!(matches!(state_in(&library, &dir, "pdf"), State::Different(why) if why.contains("folder of its own")));
        assert!(matches!(state_in(&library, &dir, "notes"), State::Different(why) if why.contains("somewhere else")));
        let plan = skills_plan(&library, Agent::Claude, &folders, &names(&["pdf", "notes"]), false);
        assert!(!plan.changes());
        assert!(plan.steps.iter().all(|step| matches!(step, Step::Refuse { why, .. } if why.contains("left alone"))));
        let lines = apply(&plan);
        assert!(lines.iter().all(|line| line.bad));
        assert_eq!(std::fs::read_to_string(dir.join("pdf/SKILL.md")).unwrap(), "mine\n");
        assert_eq!(std::fs::read_link(dir.join("notes")).unwrap(), elsewhere);
        // And taking away is as careful.
        let out = skills_plan(&library, Agent::Claude, &folders, &names(&["pdf", "notes"]), true);
        assert!(!out.changes() && out.steps.iter().all(|step| matches!(step, Step::Refuse { .. })));
        apply(&out);
        assert!(dir.join("pdf/SKILL.md").is_file() && dir.join("notes").exists());
        // A skill that is not in the library is not linked, and a bad name is refused.
        let plan = skills_plan(&library, Agent::Codex, &folders, &names(&["ghost", "../x"]), false);
        assert!(!plan.changes() && plan.steps.iter().all(|step| matches!(step, Step::Refuse { .. })));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_link_that_is_left_after_its_skill_was_taken_away_is_still_cursios_to_remove() {
        let (home, folders, library) = fixture("dangling");
        apply(&skills_plan(&library, Agent::Cursor, &folders, &names(&["pdf"]), false));
        let link = folders.cursor.join("skills/pdf");
        assert!(link.exists());
        library.remove_skill("pdf").unwrap();
        assert!(!link.exists() && std::fs::symlink_metadata(&link).is_ok(), "a link to nothing");
        assert!(matches!(state_in(&library, &folders.cursor.join("skills"), "pdf"), State::Different(why) if why.contains("gone")));
        assert!(library.is_our_link(&link));
        let out = skills_plan(&library, Agent::Cursor, &folders, &names(&["pdf"]), true);
        assert!(matches!(out.steps[0], Step::Unlink { .. }));
        assert!(apply(&out).iter().all(|line| !line.bad));
        assert!(std::fs::symlink_metadata(&link).is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_skill_is_taken_from_every_agent_before_it_leaves_the_library() {
        let (home, folders, library) = fixture("forget");
        for agent in [Agent::Claude, Agent::Codex, Agent::Cursor] {
            apply(&skills_plan(&library, agent, &folders, &names(&["pdf", "notes"]), false));
        }
        // One agent has a skill of its own with the same name: it stays.
        crate::os_fs::remove_link(&folders.codex.join("skills/pdf")).unwrap();
        std::fs::create_dir_all(folders.codex.join("skills/pdf")).unwrap();
        let lines = forget(&library, &folders, "pdf");
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(!folders.claude.join("skills/pdf").exists() && !folders.cursor.join("skills/pdf").exists());
        assert!(folders.codex.join("skills/pdf").is_dir());
        assert!(folders.claude.join("skills/notes").exists(), "the others are as they were");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_agent_that_is_not_here_or_has_no_folder_of_skills_is_not_offered_any() {
        let (home, folders, library) = fixture("not-offered");
        let plan = skills_plan(&library, Agent::Gemini, &folders, &names(&["pdf"]), false);
        assert!(plan.steps.is_empty() && plan.note.as_deref().unwrap().contains("no skills for it"));
        assert!(apply(&plan).iter().all(|line| !line.bad));
        for agent in [Agent::OpenCode, Agent::Pi] {
            let plan = skills_plan(&library, agent, &folders, &names(&["pdf"]), false);
            assert!(plan.note.as_deref().unwrap().contains("not here"), "{agent:?}");
        }
        assert!(!folders.opencode.exists() && !folders.pi.exists(), "nothing was made for an agent that is not here");
        // OpenCode, omp and pi are offered once they have a folder.
        std::fs::create_dir_all(&folders.opencode).unwrap();
        let opencode_plan = skills_plan(&library, Agent::OpenCode, &folders, &names(&["pdf"]), false);
        assert!(opencode_plan.changes());
        assert!(apply(&opencode_plan).iter().all(|line| !line.bad));
        let opencode_link = folders.opencode.join("skills/pdf");
        assert_eq!(std::fs::read_link(&opencode_link).unwrap(), library.skill_dir("pdf"));
        assert!(opencode_link.join("SKILL.md").is_file());
        std::fs::create_dir_all(&folders.omp).unwrap();
        assert!(skills_plan(&library, Agent::Omp, &folders, &names(&["pdf"]), false).changes());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_written_with_a_relative_path_into_the_library_is_known_for_ours_too() {
        let (home, folders, library) = fixture("relative");
        let dir = folders.skills_dir(Agent::Claude).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let relative = PathBuf::from("../../lib/skills/pdf");
        crate::os_fs::symlink(&relative, dir.join("pdf")).unwrap();
        assert!(library.is_our_link(&dir.join("pdf")));
        assert_eq!(state_in(&library, &dir, "pdf"), State::Installed);
        // One that escapes by `..` is not.
        crate::os_fs::symlink("../../lib/skills/../../outside", dir.join("sneaky")).unwrap();
        assert!(!library.is_our_link(&dir.join("sneaky")));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn builtin_cursio_skill_is_scanned_concise_and_installs_into_agent_skills_folder() {
        let (home, folders, library) = fixture("builtin-cursio");
        let scanned = scan(&library);
        let cursio = scanned.iter().find(|s| s.name == "cursio").expect("built-in cursio skill in scan");
        // Mended to the new fact (`pack_agents_one_briefing_1128`, rule 8): the description is the briefing's routing text (what an agent that has no start note reads from its start on), which
        // sends it to the manual for anything about Cursio itself and not only for handing work to another agent; the test holds that it is that text and that it fits what the agents that cap it allow.
        assert_eq!(cursio.description, crate::briefing::SKILL_DESCRIPTION);
        assert!(cursio.description.chars().count() <= 1024, "{}", cursio.description.chars().count());

        let md = crate::library::builtin_cursio_skill_md();
        let line_count = md.lines().count();
        assert!(line_count <= 25, "built-in cursio SKILL.md must be <= 25 lines, got {line_count}");
        assert!(md.contains("name: cursio") && md.contains("cursio whoami") && md.contains("cursio close --subtree"));

        // Never installed silently: before install, no agent has skills/cursio.
        assert!(!folders.claude.join("skills/cursio/SKILL.md").exists());

        // Installing creates <agent-dir>/skills/cursio/SKILL.md via symlink to the library's materialized copy.
        let lines = install(&library, Agent::Claude, &folders, &names(&["cursio"]));
        assert!(lines.iter().all(|l| !l.bad), "{lines:?}");
        let installed_md = folders.claude.join("skills/cursio/SKILL.md");
        assert!(installed_md.is_file());
        assert_eq!(std::fs::read_to_string(&installed_md).unwrap(), md);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn builtin_cursio_plugins_skill_stub_has_expected_front_matter_length_and_installs() {
        let (home, folders, library) = fixture("builtin-cursio-plugins");
        let scanned = scan(&library);
        assert!(scanned.iter().any(|s| s.name == "cursio-plugins"), "built-in cursio-plugins skill in scan");

        let md = crate::library::builtin_cursio_plugins_skill_md();
        let line_count = md.lines().count();
        assert!(
            line_count <= 40,
            "built-in cursio-plugins SKILL.md must be <= 40 lines, got {line_count}"
        );
        assert!(md.contains("name: cursio-plugins"));
        assert!(md.contains("Use only when the user asks for a plugin."));
        assert!(md.contains("cursio plugin new ID"));
        assert!(md.contains("cursio plugin build ID"));
        assert!(md.contains("cursio plugin reload ID"));
        assert!(md.contains("cursio plugin enable ID"));
        assert!(md.contains("cursio plugin logs ID"));
        assert!(md.contains("64 MiB"));

        let lines = install(&library, Agent::Claude, &folders, &names(&["cursio-plugins"]));
        assert!(lines.iter().all(|l| !l.bad), "{lines:?}");
        let installed_md = folders.claude.join("skills/cursio-plugins/SKILL.md");
        assert!(installed_md.is_file());
        assert_eq!(std::fs::read_to_string(&installed_md).unwrap(), md);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn plugin_skills_appear_with_plugin_badge_are_not_auto_installed_and_unlink_when_disabled() {
        let (home, folders, base_library) = fixture("plugin-skills");
        let plugins_dir = home.join("plugins");
        let skill_dir = plugins_dir.join("linear").join("skills").join("triage");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: triage\ndescription: Triage Linear issues\n---\nSteps to triage.\n",
        )
        .unwrap();

        // While plugin is enabled: skill appears with `[Plugin]` badge and is not attached to any agent automatically
        let enabled_lib = base_library.clone().with_plugins(&plugins_dir, ["linear"]);
        let listed = enabled_lib.skills().items;
        let triage = listed
            .iter()
            .find(|s| s.name == "triage")
            .expect("plugin skill listed when enabled");
        assert_eq!(triage.description, "[Plugin] Triage Linear issues");
        assert!(!folders.claude.join("skills/triage").exists());

        // User can explicitly attach it to an agent via library_skills::install / skills_plan
        let lines = install(&enabled_lib, Agent::Claude, &folders, &names(&["triage"]));
        assert!(lines.iter().all(|l| !l.bad), "{lines:?}");
        let claude_link = folders.claude.join("skills/triage");
        assert!(claude_link.join("SKILL.md").is_file());
        assert_eq!(
            state_in(&enabled_lib, &folders.skills_dir(Agent::Claude).unwrap(), "triage"),
            State::Installed
        );

        // When the plugin is disabled: skill disappears from list and its symlink is removed from agent folders
        let disabled_lib = base_library.with_plugins(&plugins_dir, Vec::<String>::new());
        assert!(
            !disabled_lib.skills().items.iter().any(|s| s.name == "triage"),
            "disabled plugin skill must not be listed"
        );
        let removed = forget_plugin_skills(&disabled_lib, &folders, "linear");
        assert_eq!(removed.len(), 1, "{removed:?}");
        assert!(std::fs::symlink_metadata(&claude_link).is_err());

        let _ = std::fs::remove_dir_all(&home);
    }
}
