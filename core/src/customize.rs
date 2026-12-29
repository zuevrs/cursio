//! What the agents on this Mac have of the seven kinds that the Customize view lists, read from their files (`build172_customize_one_place`, C2).
//!
//! No window code: this is the data, and `settings_ui::customize` draws it. WHERE to look is the cards' business (`vendors::customize`, the last
//! slice of a card); this reads those places, and the readers that already exist for the rest (the agent sheet's for an agent's servers, the card's
//! hooks slice for Cursio's own hooks, the library's own states for what it has given).
//!
//! The rules of reading, all of them pinned by `customize/tests.rs`:
//! - A file is read at its HEAD only (`MOST_HEAD`, 4 KiB): a name and one line of what it says. The old scan read up to 256 KiB of every file
//!   and kept it. A file that cannot be read, or is not text, is a row marked `unreadable`; it is never a panic and never leaves the list.
//! - A row that could not be read for a reason that can pass (the system would not give the file: another program has it open for a moment, as a scanner or an
//!   indexer does) is read again at every look, with no change of the stamp to wait for, since its size and time are the same after it is let go
//!   (`Customize::is_stale`, `Reading::may_pass`). A file that is not text, is not a plain file or is not there is as it is until it changes, and its stamp shows when.
//! - At most `MOST_PER_AGENT` things of one kind of one agent (500); the rest is told in a note and not listed. The old scan had one cap of 500.
//! - A place that keeps its skills below category folders (`Shape::SkillCategories`, Hermes Agent's) is read one level down and no deeper, and at most `MOST_PER_AGENT` of its folders are entered as categories.
//! - A kind that an agent has and Cursio cannot read is NOT read here and gives no entry: the view draws a quiet line for it from the card's
//!   `Unknown` cell (`vendors::customize::Cell::standing`), so a list that is not read is never taken for one that is empty.
//! - What is cheap is told apart from what is dear: `stamp_of` only looks at the sizes and times of the files and folders, `read` reads them. A
//!   caller that wants the list again asks `stamp_of` first (the file of the person's servers, `~/.claude.json`, can be 4 MiB: it is read once for
//!   each change of its stamp and never once for each frame).
//! - It reads and never writes. What a hook runs, what a server is given in its environment or headers and what a file says beyond its first
//!   lines are never kept.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::agent_sheet::{Facts, Places};
use crate::library::{Agent, Folders, Library, State};
pub use crate::library_mcp::ServerSwitch;
use crate::vendors::customize::{self as cards, Base, HookShape, Kind, Shape, Spot};
use crate::vendors::{VendorId, VendorSpec};

/// The most bytes of a file that are read: what its head says is a name and a line.
pub const MOST_HEAD: usize = 4 * 1024;
/// The most things of one kind of one agent that are listed.
pub const MOST_PER_AGENT: usize = 500;
/// The most names that one folder is asked for before it is cut: a folder of a hundred thousand files is not listed.
const MOST_NAMES: usize = 5000;
/// The biggest JSON file that is parsed here (Claude Code's own list of plugins is a few KB).
const MOST_JSON: u64 = 4 * 1024 * 1024;
/// A line of what a thing says, in letters.
const MOST_ABOUT: usize = 100;
/// A name, in letters.
const MOST_NAME: usize = 64;

/// Where a thing was found, as a person says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// In the person's own folders.
    User,
    /// In the folder of the project the tab works in.
    Project,
    /// In the library, which keeps a thing once and gives it to agents as a link.
    Library,
    /// Where an agent's own installer put it: shown only when asked for.
    BuiltIn,
}

/// Who made a thing, as far as its place says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// Cursio's own: its server, its skill, its hooks, its extension.
    Cursio,
    /// A thing of the library, given to an agent as a link.
    Library,
    /// What an agent installed as a plugin.
    Plugin,
    /// A person's, or the agent's own.
    Own,
}

/// Whether a file could be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Read,
    /// It could not, and why, in words that fit after the name (`is not text`, `is not there`).
    Unreadable(String),
}

impl Reading {
    /// Whether it could not be read for a reason that can pass: the system would not give the file (another program has it open for a moment, a lock, a refusal
    /// that the person lifts). Nothing in the stamp of a file shows that one that was held can be read now, so a list that has such a row is stale at every look
    /// (`Customize::is_stale`). A file that is not text or not a plain file stays so until it is written, and one that is not there until it is: both show in the
    /// stamp (its size and time, which a file that is not there has none of).
    pub fn may_pass(&self) -> bool {
        match self {
            Reading::Read => false,
            Reading::Unreadable(why) => *why != tr!(NOT_TEXT) && *why != tr!(NOT_PLAIN) && *why != crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)),
        }
    }
}

/// One thing found in one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// What it is called: a skill's name, a rule's file as a person writes it (`AGENTS.md`, `~/.claude/CLAUDE.md`).
    pub name: String,
    /// One line of what it says of itself; empty when it says none.
    pub about: String,
    pub scope: Scope,
    pub source: Source,
    /// Whose place it was found in; none for the library's own copy and for a place that belongs to no agent.
    pub agent: Option<VendorId>,
    /// Every agent here that reads it from there: the marks of its row (`vendors::customize::readers_of`).
    pub readers: Vec<VendorId>,
    pub file: Option<PathBuf>,
    /// The size and time of its file when it was read; a change of either is a change of the entry.
    pub stamp: (u64, u128),
    pub reading: Reading,
    /// What one more line of it says: how many programs a hook event runs, an agent's state with Cursio's hooks, a plugin's version (`Off` when the
    /// agent does not have it on).
    pub note: String,
    /// For a server in an agent's own list: whether the agent's file has it on or off by the agent's own flag, and whether Cursio may turn it (`library_mcp::switch_server`); nothing for every other thing.
    pub switch: ServerSwitch,
}

/// A thing about a list that is not a row: a cut, a file that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub agent: Option<VendorId>,
    pub kind: Kind,
    pub text: String,
}

/// What the files and folders that were read looked like, so that a read is asked again only when they changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stamp(Vec<(PathBuf, u64, u128)>);

/// Where to look: the person's home, the project of the tab, the library and the agents' folders as the window knows them.
#[derive(Clone, Debug)]
pub struct World {
    pub home: PathBuf,
    pub project: Option<PathBuf>,
    pub library: Library,
    pub folders: Folders,
}

/// A hook of Codex's that it skips until it is trusted, as the open row of its event shows it to be looked at and trusted (`codex_hooks::Skipped`, and where it was found).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookToTrust {
    pub skipped: crate::codex_hooks::Skipped,
    /// The `hooks.json` it is in.
    pub file: PathBuf,
    /// Codex's own config, where what Codex is told to trust is kept.
    pub config: PathBuf,
}

/// Everything that was read.
#[derive(Clone, Debug, Default)]
pub struct Customize {
    /// The agents that were here, in the order of the registry.
    pub here: Vec<VendorId>,
    /// The entries of each kind, in the order of `Kind::ALL`.
    pub entries: [Vec<Entry>; 7],
    pub notes: Vec<Note>,
    pub stamp: Stamp,
    /// The programs of Codex's hook files that it skips until they are trusted, in the order they were read: the open row of an event draws those of its name.
    pub hooks_to_trust: Vec<HookToTrust>,
}

/// One row of a pill: the entries that are one thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub kind: Kind,
    pub name: String,
    pub about: String,
    /// In the order of `Scope`, each once.
    pub scopes: Vec<Scope>,
    /// The strongest: Cursio, then the library, then a plugin, then a person's.
    pub source: Source,
    /// The marks: every agent that reads it, in the order of the registry.
    pub agents: Vec<VendorId>,
    pub entries: Vec<&'a Entry>,
}

impl World {
    /// This person's: their home, their library, their agents where the environment has moved them.
    pub fn current(project: Option<PathBuf>) -> World {
        World { home: crate::procinfo::home().unwrap_or_default(), project, library: Library::current(), folders: Folders::current() }
    }

    /// A home that a test made: the usual layout in it, a library in `.cursio-library` beside the folders, and nothing of the real home.
    #[cfg(any(test, test_support))]
    pub fn under(home: &Path, project: Option<&Path>) -> World {
        World {
            home: home.to_path_buf(),
            project: project.map(Path::to_path_buf),
            library: Library::at(home.join(".cursio-library")),
            folders: Folders::under(home),
        }
    }

    fn is_the_process_home(&self) -> bool {
        crate::procinfo::home().as_deref() == Some(self.home.as_path())
    }

    /// The agent's own folder.
    fn folder_of(&self, card: &VendorSpec) -> PathBuf {
        match Agent::try_from(card.id) {
            Ok(agent) => self.folders.folder(agent).to_path_buf(),
            Err(()) if self.is_the_process_home() => card.current_home(),
            Err(()) => card.default_home_in(&self.home),
        }
    }

    /// The file that lists the agent's servers, when its card has one.
    fn mcp_file_of(&self, card: &VendorSpec) -> Option<PathBuf> {
        card.mcp_config_rel?;
        match Agent::try_from(card.id) {
            Ok(agent) => Some(self.folders.mcp_file(agent)),
            Err(()) if self.is_the_process_home() => card.current_mcp_file(),
            Err(()) => card.mcp_file_under_home(&self.home),
        }
    }

    /// Whether the agent has been here: its folder is (the library's own test for the agents it knows).
    fn here(&self, card: &VendorSpec) -> bool {
        match Agent::try_from(card.id) {
            Ok(agent) => self.folders.here(agent),
            Err(()) => self.folder_of(card).is_dir(),
        }
    }

    fn places_of(&self, card: &VendorSpec) -> Places {
        Places { home: self.home.clone(), folder: self.folder_of(card), user_servers: self.mcp_file_of(card) }
    }

    /// Where a spot of a card lies, or none when it is counted from a project and the tab has none.
    fn root_of(&self, card: Option<&VendorSpec>, spot: &Spot) -> Option<PathBuf> {
        let base = match spot.base {
            Base::Home => self.home.clone(),
            Base::Project => self.project.clone()?,
            Base::Agent | Base::BuiltIn => self.folder_of(card?),
        };
        Some(below(&base, spot.path))
    }

    /// A path as a person writes it, with `~` for the home folder.
    fn tilde(&self, path: &Path) -> String {
        crate::agent_sheet::tilde_in(&self.home, path)
    }
}

/// The agents that are here, in the order of the registry.
pub fn agents_here(world: &World) -> Vec<VendorId> {
    crate::vendors::all().iter().copied().filter(|id| world.here(id.spec())).collect()
}

// ---- finding ------------------------------------------------------------------------------------------------------------------------

/// One file that says what a thing is, before its head is read.
struct Found {
    kind: Kind,
    owner: Option<VendorId>,
    scope: Scope,
    /// The file whose head says what it is: a `SKILL.md`, a markdown file, the one file of a rule.
    file: PathBuf,
    /// What it is called when its head names nothing: the folder's name, the file's stem, a rule's file as a person writes it.
    name: String,
    /// Agents that were given it by the library, for what the library keeps (the links are found in their folders too, and are one entry).
    given_to: Vec<VendorId>,
}

/// Where the things are, found without reading one: the files, the folders that were looked in, and what was cut.
#[derive(Default)]
struct Finding {
    found: Vec<Found>,
    /// Every folder and file that was looked at, for the stamp.
    touched: Vec<PathBuf>,
    notes: Vec<Note>,
}

/// The names in a folder that are not hidden, sorted, with their paths. A name that is not text is left out.
fn names_in(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<(String, PathBuf)> = read
        .flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    names.sort();
    names.truncate(MOST_NAMES);
    names
}

/// Whether something is there to be read as a file: a file, or a link that is a file or is broken (a broken one is a row that says so), and not a
/// folder.
fn is_a_candidate(path: &Path) -> bool {
    path.symlink_metadata().is_ok() && !path.is_dir()
}

fn scope_of(base: Base) -> Scope {
    match base {
        Base::Project => Scope::Project,
        Base::BuiltIn => Scope::BuiltIn,
        Base::Home | Base::Agent => Scope::User,
    }
}

/// The folders and files of one place, found. `cap` counts what was listed of the kind for this owner, over all of its places.
struct Lister {
    kind: Kind,
    owner: Option<VendorId>,
    listed: usize,
    cut: bool,
}

impl Lister {
    fn push(&mut self, found: Found, out: &mut Finding) {
        if self.listed >= MOST_PER_AGENT {
            self.cut = true;
            return;
        }
        self.listed += 1;
        out.touched.push(found.file.clone());
        out.found.push(found);
    }

    fn skill_dirs(&mut self, dir: &Path, scope: Scope, out: &mut Finding) {
        for (name, folder) in names_in(dir) {
            let skill = folder.join("SKILL.md");
            if folder.is_dir() && is_a_candidate(&skill) {
                self.push(Found { kind: self.kind, owner: self.owner, scope, file: skill, name, given_to: Vec::new() }, out);
            }
        }
    }

    /// The skills of a place that has a level of categories (`Shape::SkillCategories`): the folders of the place that hold a `SKILL.md`, and the folders of each folder of the place that hold one. A category that
    /// holds none lists none, and nothing deeper is read. The walk stops where the cap of what is listed was reached, and enters at most `MOST_PER_AGENT` categories (the rest is told in the note of the cut), so
    /// a folder of thousands of categories is not read for nothing.
    fn skill_categories(&mut self, dir: &Path, scope: Scope, out: &mut Finding) {
        self.skill_dirs(dir, scope, out);
        for (at, (_, category)) in names_in(dir).into_iter().enumerate() {
            if self.cut {
                return;
            }
            if at >= MOST_PER_AGENT {
                self.cut = true;
                return;
            }
            if category.is_dir() {
                out.touched.push(category.clone());
                self.skill_dirs(&category, scope, out);
            }
        }
    }

    fn files(&mut self, dir: &Path, suffixes: &[&str], scope: Scope, label: &dyn Fn(&Path) -> String, out: &mut Finding) {
        for (file_name, file) in names_in(dir) {
            let Some(stem) = suffixes.iter().find_map(|suffix| file_name.strip_suffix(suffix)).filter(|stem| !stem.is_empty()) else { continue };
            if is_a_candidate(&file) {
                let name = if self.kind == Kind::Rules { label(&file) } else { stem.to_string() };
                self.push(Found { kind: self.kind, owner: self.owner, scope, file, name, given_to: Vec::new() }, out);
            }
        }
    }

    fn one_file(&mut self, file: &Path, scope: Scope, label: &dyn Fn(&Path) -> String, out: &mut Finding) {
        if is_a_candidate(file) {
            let name = label(file);
            self.push(Found { kind: self.kind, owner: self.owner, scope, file: file.to_path_buf(), name, given_to: Vec::new() }, out);
        }
    }
}

fn find_in(world: &World, card: Option<&VendorSpec>, kind: Kind, spots: &[Spot], out: &mut Finding) {
    let owner = card.map(|card| card.id);
    let mut lister = Lister { kind, owner, listed: 0, cut: false };
    for spot in spots {
        if !matches!(spot.shape, Shape::SkillDirs | Shape::SkillCategories | Shape::Files(_) | Shape::File) {
            continue;
        }
        let Some(path) = world.root_of(card, spot) else { continue };
        out.touched.push(path.clone());
        let scope = scope_of(spot.base);
        let label = |file: &Path| match spot.base {
            Base::Project => file.strip_prefix(world.project.as_deref().unwrap_or(Path::new(""))).unwrap_or(file).display().to_string(),
            _ => world.tilde(file),
        };
        match spot.shape {
            Shape::SkillDirs => lister.skill_dirs(&path, scope, out),
            Shape::SkillCategories => lister.skill_categories(&path, scope, out),
            Shape::Files(suffixes) => lister.files(&path, suffixes, scope, &label, out),
            Shape::File => lister.one_file(&path, scope, &label, out),
            _ => {}
        }
    }
    if lister.cut {
        let who = card.map_or("the folders that agents share", |card| card.display_name);
        out.notes.push(Note { agent: owner, kind, text: format!("Showing the first {MOST_PER_AGENT} of the {} of {who}", kind.title().to_lowercase()) });
    }
}

/// What the library keeps of a kind, found as files: its skills (`library/skills/<name>/SKILL.md`) and its prompts (`library/prompts/<name>.md`).
fn find_library(world: &World, here: &[VendorId], kind: Kind, out: &mut Finding) {
    let mut lister = Lister { kind, owner: None, listed: 0, cut: false };
    match kind {
        Kind::Skills => {
            let dir = world.library.skills_dir();
            out.touched.push(dir.clone());
            for (name, folder) in names_in(&dir) {
                let skill = folder.join("SKILL.md");
                if folder.is_dir() && is_a_candidate(&skill) {
                    let given_to = crate::library_skills::chips(&world.library, &world.folders, &name)
                        .into_iter()
                        .filter(|(_, state)| *state == State::Installed)
                        .map(|(agent, _)| agent.spec().id)
                        .filter(|id| here.contains(id))
                        .collect();
                    lister.push(Found { kind, owner: None, scope: Scope::Library, file: skill, name, given_to }, out);
                }
            }
        }
        Kind::Commands => {
            let dir = world.library.prompts_dir();
            out.touched.push(dir.clone());
            lister.files(&dir, &[".md"], Scope::Library, &|file| world.tilde(file), out);
        }
        _ => {}
    }
    if lister.cut {
        out.notes.push(Note { agent: None, kind, text: format!("Showing the first {MOST_PER_AGENT} of the {} of the library", kind.title().to_lowercase()) });
    }
}

fn find(world: &World, cards_here: &[&VendorSpec]) -> Finding {
    let here: Vec<VendorId> = cards_here.iter().map(|card| card.id).collect();
    let mut out = Finding::default();
    for kind in Kind::ALL {
        // The library's own first, so that a link in an agent's folder that points into it is one thing with it, under the library's name.
        find_library(world, &here, kind, &mut out);
        for card in cards_here {
            let Some(place) = card.customize.cell(kind).place() else { continue };
            find_in(world, Some(card), kind, place.spots, &mut out);
        }
        if cards_here.iter().any(|card| card.customize.cell(kind).place().is_some_and(|place| place.shared)) {
            find_in(world, None, kind, cards::SHARED.spots(kind), &mut out);
        }
    }
    out
}

// ---- reading a head -----------------------------------------------------------------------------------------------------------------

/// What `head` says of a file that is not a plain file and of one that holds a zero byte: it is said of the file, and not of the moment (`Reading::may_pass`).
/// The words are the window's, so that a reading is compared with them as they are said (`tr!` of the same constant).
const NOT_PLAIN: &str = tr_const!("is not a plain file");
const NOT_TEXT: &str = tr_const!("is not text");

/// The head of a file: at most `MOST_HEAD` bytes, as text. Only a plain file is opened (a pipe would be waited for), and a file that holds a zero
/// byte is no text.
fn head(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|error| crate::io_words::why(&error))?;
    if !meta.is_file() {
        return Err(tr!(NOT_PLAIN).to_string());
    }
    let mut bytes = Vec::with_capacity(MOST_HEAD);
    File::open(path).and_then(|file| file.take(MOST_HEAD as u64).read_to_end(&mut bytes)).map_err(|error| crate::io_words::why(&error))?;
    if bytes.contains(&0) {
        return Err(tr!(NOT_TEXT).to_string());
    }
    // A head that was cut inside a letter ends in the mark that says so; what is shown never does.
    Ok(String::from_utf8_lossy(&bytes).trim_end_matches('\u{fffd}').to_string())
}

fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str()).filter(|value| !value.trim().is_empty())
}

/// One line of what a thing says: no control characters, one space between words, cut at a whole letter. A cut shows: the last of the `most` letters is an
/// ellipsis, so that a line that stops in the middle of a sentence is not taken for all of it (b1888), and the line is never longer than `most`.
fn clean(line: &str, most: usize) -> String {
    let words: Vec<&str> = line.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect();
    let line = words.join(" ");
    if most == 0 {
        return String::new();
    }
    if crate::graphemes::head(&line, most).len() == line.len() {
        return line;
    }
    format!("{}\u{2026}", crate::graphemes::head(&line, most - 1).trim_end())
}

/// What a skill says in place of its description when its header opens with `---` and never closes: it is not described by the dashes that open it.
fn open_header_words() -> &'static str {
    tr!("Its header is not closed: the second --- line is missing")
}

/// Whether a text opens a header with a `---` line and never closes it. The line after the dashes is a `key: value` line, so that a rule of dashes at the top of a note is not taken for a header.
fn header_is_open(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else { return false };
    let keyed = rest.lines().next().and_then(|line| line.split_once(':')).is_some_and(|(key, _)| !key.trim().is_empty() && !key.trim().contains(' '));
    keyed && crate::library::split_matter(text).is_none()
}

/// What a head says of itself: the name it gives (a skill's `name:`), and one line.
fn describe(text: &str) -> (Option<String>, String) {
    let text = text.trim_start_matches('\u{feff}');
    if let Some((matter, rest)) = crate::library::split_matter(text) {
        let fields = crate::library::matter_fields(matter);
        let about = field(&fields, "description").map(str::to_string).unwrap_or_else(|| crate::library::first_line(rest));
        return (field(&fields, "name").map(str::to_string), clean(&about, MOST_ABOUT));
    }
    // A TOML command says it in a line of its own: `description = "..."`.
    for line in text.lines().take(20) {
        if let Some(value) = line.trim().strip_prefix("description").map(str::trim_start).and_then(|rest| rest.strip_prefix('=')) {
            let value = value.trim().trim_matches(['"', '\'']);
            if !value.is_empty() {
                return (None, clean(value, MOST_ABOUT));
            }
        }
    }
    // A script says it in the comment at its top; the line that marks Cursio's own extension says nothing of a person's.
    let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if let Some(comment) = first.strip_prefix("//").or_else(|| first.strip_prefix("/*")).or_else(|| first.strip_prefix("#!")) {
        let comment = comment.trim().trim_end_matches("*/").trim();
        return (None, if comment.starts_with("cursio-extension") { String::new() } else { clean(comment, MOST_ABOUT) });
    }
    (None, clean(&crate::library::first_line(text), MOST_ABOUT))
}

fn stat_of(path: &Path) -> (u64, u128) {
    match std::fs::metadata(path) {
        Ok(meta) => (meta.len(), meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_nanos())),
        Err(_) => (0, 0),
    }
}

/// A path that a card names (`.omp/mcp.json`) below a folder, a name at a time.
fn below(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').filter(|part| !part.is_empty()).fold(base.to_path_buf(), |path, part| path.join(part))
}

fn canonical(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Who made a thing, from where it really is and what its head says.
fn source_of(world: &World, kind: Kind, file: &Path, folder_name: &str, text: &str) -> Source {
    if kind == Kind::Skills {
        let kept = canonical(&world.library.skills_dir());
        if crate::os_fs::is_within(&canonical(file), &kept) {
            return if folder_name == crate::library::BUILTIN_CURSIO_SKILL_NAME { Source::Cursio } else { Source::Library };
        }
        if folder_name == crate::library::BUILTIN_CURSIO_SKILL_NAME && file.parent().is_some_and(|folder| folder.join(crate::library::MARKER).exists()) {
            return Source::Cursio;
        }
    }
    // The extension that Cursio writes for pi and OpenCode says so in its first lines.
    if kind == Kind::Plugins && text.lines().take(3).any(|line| line.contains("cursio-extension")) {
        return Source::Cursio;
    }
    Source::Own
}

fn readers_here(here: &[VendorId], kind: Kind, owner: Option<VendorId>) -> Vec<VendorId> {
    cards::readers_of(kind, owner).into_iter().filter(|id| here.contains(id)).collect()
}

/// What a thing is called: the name its head gives, as an agent would type it, or its folder's or file's own. A rule is called by its file as a
/// person writes it, and what the library keeps by its folder's name (a link into the library is one thing with it, so they must agree).
fn name_of(kind: Kind, scope: Scope, own: &str, given: Option<String>) -> String {
    if matches!(kind, Kind::Rules | Kind::Plugins | Kind::Hooks | Kind::Servers) {
        return clean(own, MOST_NAME);
    }
    let given = if scope == Scope::Library { None } else { given };
    [given.as_deref(), Some(own)]
        .into_iter()
        .flatten()
        .map(crate::library::sanitize_name)
        .find(|word| !word.is_empty())
        .unwrap_or_else(|| clean(own, MOST_NAME))
}

/// What a custom agent's TOML file says of itself, and nothing else of it: the `name` that Codex calls the agent by (its page calls that the source of truth, and the file's own name a
/// convention) and its `description`. A file that is not text, is not valid TOML or is not a plain file gives none, and the agent is listed by its file name; the instructions in it are
/// never read out.
fn toml_agent(file: &Path) -> Option<(Option<String>, String)> {
    let text = read_small_text(file).ok().flatten()?;
    let table: toml::Table = toml::from_str(&text).ok()?;
    let string = |key: &str| table.get(key).and_then(toml::Value::as_str).map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
    Some((string("name"), string("description").unwrap_or_default()))
}

fn entry_of(world: &World, here: &[VendorId], found: Found) -> Entry {
    let (reading, text) = match head(&found.file) {
        Ok(text) => (Reading::Read, text),
        Err(why) => (Reading::Unreadable(why), String::new()),
    };
    // A subagent that is a TOML file names itself: read as a TOML file and not by its head (the head of a long file is cut inside its instructions), and a file that does not parse says nothing.
    let in_toml = found.kind == Kind::Subagents && found.file.extension().is_some_and(|word| word == "toml");
    let (own, given, about) = if in_toml {
        let (name, about) = toml_agent(&found.file).unwrap_or_default();
        (name, None, clean(&about, MOST_ABOUT))
    } else {
        let (given, about) = describe(&text);
        // A skill whose header is never closed says so. Only a head that is the whole file is asked: the close of a long header may be past what is read.
        let open = found.kind == Kind::Skills && reading == Reading::Read && stat_of(&found.file).0 <= MOST_HEAD as u64 && header_is_open(&text);
        (None, given, if open { open_header_words().to_string() } else { about })
    };
    let source = source_of(world, found.kind, &found.file, &found.name, &text);
    // What `find_library` found is the library's, whatever its kind (a prompt has no marker in its head to say so).
    let source = if found.scope == Scope::Library && source == Source::Own { Source::Library } else { source };
    // A thing that the library keeps and an agent was given is the library's, whoever's folder the link is in.
    let scope = if matches!(source, Source::Library) || found.scope == Scope::Library { Scope::Library } else { found.scope };
    // The name that the file gives is the agent's as it is written (`pr_explorer`), not made over into a word of dashes as the name of a skill is.
    let name = own.map_or_else(|| name_of(found.kind, scope, &found.name, given), |own| clean(&own, MOST_NAME));
    // What the library keeps is read by the agents that were given it, not by the agents that read the shared folders.
    let mut readers = if found.owner.is_none() && found.scope == Scope::Library { Vec::new() } else { readers_here(here, found.kind, found.owner) };
    for id in &found.given_to {
        if !readers.contains(id) {
            readers.push(*id);
        }
    }
    Entry {
        kind: found.kind,
        name,
        about,
        scope,
        source,
        agent: found.owner,
        readers,
        stamp: stat_of(&found.file),
        file: Some(found.file),
        reading,
        note: String::new(),
        switch: ServerSwitch::None,
    }
}

// ---- the kinds that are not found by their files -----------------------------------------------------------------------------------------

/// The host of an address, with no user, port path or query.
fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit('@').next().unwrap_or_default().to_string()
}

/// What starts a server, in a word or two and with nothing in it that may be a secret: the program's name, or the host of an address. An
/// argument, a variable of the environment and a header are never read out.
fn how_it_runs(entry: &Value, url_key: &str) -> String {
    let program = match entry.get("command") {
        Some(Value::String(command)) => command.split_whitespace().find(|word| !word.contains('=')).map(str::to_string),
        Some(Value::Array(words)) => words.first().and_then(Value::as_str).map(str::to_string),
        _ => None,
    };
    if let Some(program) = program {
        return Path::new(&program).file_name().map_or(program.clone(), |name| name.to_string_lossy().into_owned());
    }
    ["url", url_key, "serverUrl", "httpUrl"].iter().find_map(|key| entry.get(*key).and_then(Value::as_str)).map(host_of).unwrap_or_default()
}

/// What a row says of a server whose program is not to be found, where the program's name would be.
fn missing_words(program: &str) -> String {
    crate::os_words::by_system(|| tr_f!("{program} is not found on this Mac", program = program), || tr_f!("{program} is not found on this PC", program = program))
}

/// Whether the program that a server of the library starts is not to be found: a way from the root that is no program, or a bare name that none of the places that programs are asked for
/// has (`agents::search_dirs`, which a window from the Dock shares with the folders of the installers and of Node). A way from a folder or from the home is not asked: nothing is known of where it starts.
fn program_is_missing(command: &str) -> bool {
    let word = command.trim();
    if word.is_empty() || word.starts_with('~') {
        return false;
    }
    if Path::new(word).is_absolute() {
        return crate::os_exec::way_is_no_program(word);
    }
    !word.contains(['/', '\\']) && crate::os_exec::find_in(word, &crate::agents::search_dirs()).is_none()
}

/// A small file's text, or none when the file is not there, or why it cannot be had.
fn read_small_text(path: &Path) -> Result<Option<String>, String> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(crate::io_words::why(&error)),
    };
    if !meta.is_file() {
        return Err(tr!(NOT_PLAIN).to_string());
    }
    if meta.len() > MOST_JSON {
        return Err(tr_f!("is bigger than {} MB", MOST_JSON / (1024 * 1024)));
    }
    crate::os_fs::read_text(path).map(Some).map_err(|error| crate::io_words::why(&error))
}

/// A JSON file's value, or none when the file is not there, or why it cannot be had.
fn read_json(path: &Path) -> Result<Option<Value>, String> {
    let Some(text) = read_small_text(path)? else { return Ok(None) };
    serde_json::from_str(&text).map(Some).map_err(|_| tr!("is not valid JSON").to_string())
}

/// The file's JSON, or a note that says why it is not read.
fn json_or_note(world: &World, card: &VendorSpec, kind: Kind, file: &Path, notes: &mut Vec<Note>) -> Option<Value> {
    match read_json(file) {
        Ok(value) => value,
        Err(why) => {
            notes.push(Note { agent: Some(card.id), kind, text: format!("{} {why}", world.tilde(file)) });
            None
        }
    }
}

/// One server of an agent as its file tells it, and where that file stands: what `server_entry` lists.
struct ServerRead {
    /// The key that the file has the server under.
    name: String,
    /// How it starts (`how_it_runs`).
    how: String,
    scope: Scope,
    /// The entry that `cursio mcp install` made.
    ours: bool,
    switch: ServerSwitch,
    file: Option<PathBuf>,
}

fn server_entry(here: &[VendorId], card: &VendorSpec, read: ServerRead) -> Entry {
    let ServerRead { name, how, scope, ours, switch, file } = read;
    // A name that is shown cut or cleaned is not the key in the file, and a switch that wrote by it would find no server: there is none for it.
    let switch = if clean(&name, MOST_NAME) == name { switch } else { ServerSwitch::None };
    Entry {
        kind: Kind::Servers,
        source: if ours || name == crate::mcp_setup::NAME { Source::Cursio } else { Source::Own },
        name: clean(&name, MOST_NAME),
        about: clean(&how, MOST_ABOUT),
        scope,
        agent: Some(card.id),
        readers: readers_here(here, Kind::Servers, Some(card.id)),
        stamp: file.as_deref().map_or((0, 0), stat_of),
        file,
        reading: Reading::Read,
        note: String::new(),
        switch,
    }
}

/// The files that an agent with no settings sheet (omp) keeps its servers in, each with whose it is: its own file first (`mcp_config_rel` in its
/// folder, which may have been moved), then the others that its card says it reads, the person's from the home folder and the project's from the
/// tab's folder, a file that is named twice once. A card with a sheet reads its own, as its settings window does.
fn server_files(world: &World, card: &VendorSpec) -> Vec<(PathBuf, Scope)> {
    let mut named: Vec<(PathBuf, Scope)> = world.mcp_file_of(card).into_iter().map(|file| (file, Scope::User)).collect();
    if card.settings_sheet.is_none() {
        named.extend(card.mcp_home_discovery_rels.iter().map(|rel| (below(&world.home, rel), Scope::User)));
        if let Some(project) = &world.project {
            named.extend(card.mcp_project_discovery_rels.iter().map(|rel| (below(project, rel), Scope::Project)));
        }
    }
    let mut files: Vec<(PathBuf, Scope)> = Vec::new();
    for (file, scope) in named {
        if !files.iter().any(|(known, _)| *known == file) {
            files.push((file, scope));
        }
    }
    files
}

fn servers_of(world: &World, card: &VendorSpec, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>) {
    let places = world.places_of(card);
    let project = world.project.clone().unwrap_or_else(|| PathBuf::from("/dev/null/no-project"));
    if let Some(facts) = Facts::read_in(card.id, &places, &project) {
        for server in facts.servers.into_iter().take(MOST_PER_AGENT) {
            let scope = if server.scope == "you" { Scope::User } else { Scope::Project };
            let file = if scope == Scope::User { places.user_servers.clone() } else { None };
            out.push(server_entry(here, card, ServerRead { name: server.name, how: server.how, scope, ours: server.ours, switch: server.switch, file }));
        }
        for text in facts.servers_notes {
            notes.push(Note { agent: Some(card.id), kind: Kind::Servers, text });
        }
        return;
    }
    // An agent with no settings sheet (omp): each file it reads as JSON, names and starts only. The cards that keep their servers in TOML (Codex, Grok Build) or in YAML (Hermes Agent) all have a sheet,
    // and their servers are read above.
    let mut listed = 0;
    for (file, scope) in server_files(world, card) {
        let room = MOST_PER_AGENT - listed;
        let Some(root) = json_or_note(world, card, Kind::Servers, &file, notes) else { continue };
        let Some(servers) = root.get(card.mcp_top_key()).and_then(Value::as_object) else { continue };
        for (name, entry) in servers.iter().take(room) {
            let how = how_it_runs(entry, card.mcp_remote_url_key);
            out.push(server_entry(here, card, ServerRead { name: name.clone(), how, scope, ours: false, switch: ServerSwitch::None, file: Some(file.clone()) }));
            listed += 1;
        }
    }
}

/// How many of an event's entries are programs of the person's: not Cursio's. An entry is `{ "command": ... }` (Cursor Agent's) or a group
/// `{ "matcher": ..., "hooks": [ { "command": ... } ] }` (Claude Code's).
fn programs_of(entries: &Value, shape: HookShape, agent: &str) -> usize {
    let Some(list) = entries.as_array() else { return 0 };
    let one = |hook: &Value| usize::from(hook.get("command").is_some() && !crate::install::is_ours(hook, agent));
    match shape {
        HookShape::Flat => list.iter().map(&one).sum(),
        HookShape::Nested => list.iter().map(|group| group.get("hooks").and_then(Value::as_array).map_or(0, |hooks| hooks.iter().map(&one).sum::<usize>())).sum(),
    }
}

/// The programs of a hook file that Codex skips: it runs only the hooks that it was told to trust in its own `/hooks`, a new or changed one is skipped, and a Thread says nothing of a skipped
/// one. Only Codex's folder has that rule; the config is read as its file stands, and one that cannot be read says nothing of trust.
fn skipped_by_codex(world: &World, card: &VendorSpec, file: &Path) -> Vec<HookToTrust> {
    if card.id != VendorId::Codex {
        return Vec::new();
    }
    let config = world.folder_of(card).join("config.toml");
    let (Ok(hooks), Ok(text)) = (read_small_text(file), read_small_text(&config)) else { return Vec::new() };
    let found = crate::codex_hooks::skipped_hooks(file, hooks.as_deref(), text.as_deref()).unwrap_or_default();
    found.into_iter().map(|skipped| HookToTrust { skipped, file: file.to_path_buf(), config: config.clone() }).collect()
}

/// What an event's note says of the programs that Codex skips among its `count`: none, the one, or the several.
fn skipped_words(count: usize, skipped: usize) -> String {
    match (count, skipped) {
        (_, 0) => String::new(),
        (1, _) => tr!("not trusted: Codex skips it until /hooks").to_string(),
        (_, 1) => tr!("1 not trusted: Codex skips it until /hooks").to_string(),
        (_, many) => tr_f!("{count} not trusted: Codex skips them until /hooks", count = many),
    }
}

/// The events of one hooks file that the person's own programs are set on, by name and count.
fn hook_events(world: &World, card: &VendorSpec, spot: &Spot, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>, to_trust: &mut Vec<HookToTrust>) {
    let Shape::HookEvents(shape) = spot.shape else { return };
    let Some(file) = world.root_of(Some(card), spot) else { return };
    let Some(root) = json_or_note(world, card, Kind::Hooks, &file, notes) else { return };
    let Some(events) = root.get("hooks").and_then(Value::as_object) else { return };
    let scope = scope_of(spot.base);
    let skipped = skipped_by_codex(world, card, &file);
    for (event, entries) in events.iter().take(MOST_PER_AGENT) {
        let count = programs_of(entries, shape, card.key);
        if count == 0 {
            continue;
        }
        let note = if count == 1 { "1 program of yours".to_string() } else { format!("{count} programs of yours") };
        let note = match skipped_words(count, skipped.iter().filter(|one| one.skipped.event == *event).count()) {
            words if words.is_empty() => note,
            words => format!("{note}, {words}"),
        };
        out.push(Entry {
            kind: Kind::Hooks,
            name: clean(event, MOST_NAME),
            about: String::new(),
            scope,
            source: Source::Own,
            agent: Some(card.id),
            readers: readers_here(here, Kind::Hooks, Some(card.id)),
            stamp: stat_of(&file),
            file: Some(file.clone()),
            reading: Reading::Read,
            note,
            switch: ServerSwitch::None,
        });
    }
    to_trust.extend(skipped);
}

/// How an agent stands with Cursio's hooks, in words: whether they are in, and the line.
fn hooked_line(hooked: &crate::install::Hooked) -> (bool, String) {
    use crate::install::Hooked;
    match hooked {
        Hooked::NotHere => (false, tr!("Not here").to_string()),
        Hooked::No => (false, tr!("Not set up").to_string()),
        Hooked::Partly(have, total) => (true, tr_n!(*total, "{have} of {n} event set up", "{have} of {n} events set up", have = have)),
        Hooked::Untrusted(count) => (true, tr_n!(*count, "{n} event set up, not trusted by the agent yet", "{n} events set up, not trusted by the agent yet")),
        // The table's one row for `Set up` is the act (the word of the button); the state needs a word of its own, and this line stays as it was written until the table has one.
        Hooked::Yes => (true, "Set up".to_string()),
        Hooked::Old => (true, tr!("An older Cursio's extension is there").to_string()),
        Hooked::Unreadable(_) => (false, tr!("Its settings cannot be read").to_string()),
    }
}

fn cursio_status(card: &VendorSpec, set: bool, note: String) -> Entry {
    Entry {
        kind: Kind::Hooks,
        name: tr!("Cursio status").to_string(),
        about: tr!("Tells the rail when an agent starts, asks or ends a turn").to_string(),
        scope: Scope::User,
        source: Source::Cursio,
        agent: Some(card.id),
        readers: if set { vec![card.id] } else { Vec::new() },
        file: None,
        stamp: (0, 0),
        reading: Reading::Read,
        note,
        switch: ServerSwitch::None,
    }
}

/// Cursio's own hooks, one entry for each agent here that has a card for them, and the person's own events where the agent's file says them.
fn hooks_of(world: &World, card: &VendorSpec, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>, to_trust: &mut Vec<HookToTrust>) {
    if let Some(hooks) = card.hooks {
        let (hooked, _place) = hooks.is_installed_in(&world.folder_of(card));
        let (set, line) = hooked_line(&hooked);
        out.push(cursio_status(card, set, line));
    } else if card.first_screen.tells_by_itself {
        // omp tells Cursio how it is by itself: it needs no hook.
        out.push(cursio_status(card, true, tr!("Needs none: it tells Cursio by itself").to_string()));
    }
    if let Some(place) = card.customize.hooks.place() {
        for spot in place.spots {
            hook_events(world, card, spot, here, out, notes, to_trust);
        }
    }
}

/// Whether Claude Code has a plugin on, by the settings it merges: each file's `enabledPlugins` is `{ "name@marketplace": true|false }`, the last file
/// that says a boolean of the plugin has the word, and a plugin that no file says `true` of is off, as `claude plugin list` has it (`disabled`).
fn plugin_is_on(settings: &[&Value], key: &str) -> bool {
    settings.iter().rev().find_map(|file| file.get("enabledPlugins")?.get(key)?.as_bool()).unwrap_or(false)
}

/// Claude Code's `plugins/installed_plugins.json`: `{ "plugins": { "name@marketplace": [ { "scope": ..., "projectPath": ..., "version": ... } ] } }`.
/// The file only says what was installed. A plugin is ON when the agent's settings say so (`plugin_is_on`): its own `settings.json`, and for a record
/// of a project or a local one also the two files of that project's `.claude` folder, the later file winning. A plugin that is not on says `Off` as its
/// note, and its version, which the note holds while it is on, goes into the line of what it says.
fn plugin_list(world: &World, card: &VendorSpec, spot: &Spot, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>) {
    let Some(file) = world.root_of(Some(card), spot) else { return };
    let Some(root) = json_or_note(world, card, Kind::Plugins, &file, notes) else { return };
    let Some(plugins) = root.get("plugins").and_then(Value::as_object).filter(|plugins| !plugins.is_empty()) else { return };
    // Each settings file is read once, whatever the number of plugins that name it, so that one that cannot be read is told once.
    let own = json_or_note(world, card, Kind::Plugins, &world.folder_of(card).join("settings.json"), notes);
    let mut projects: HashMap<PathBuf, [Option<Value>; 2]> = HashMap::new();
    for (key, installs) in plugins.iter().take(MOST_PER_AGENT) {
        let first = installs.as_array().and_then(|list| list.first());
        let scope = match first.and_then(|install| install.get("scope")).and_then(Value::as_str) {
            Some("project" | "local") => Scope::Project,
            _ => Scope::User,
        };
        let version = first.and_then(|install| install.get("version")).and_then(Value::as_str).unwrap_or_default();
        let (name, market) = key.split_once('@').unwrap_or((key.as_str(), ""));
        let mut settings: Vec<&Value> = own.iter().collect();
        // A path that is not absolute would be read from wherever the window was started: it is no project's.
        let project = first.and_then(|install| install.get("projectPath")).and_then(Value::as_str).map(PathBuf::from);
        if let Some(project) = project.filter(|path| scope == Scope::Project && path.is_absolute()) {
            let files = projects.entry(project.clone()).or_insert_with(|| {
                let folder = project.join(".claude");
                ["settings.json", "settings.local.json"].map(|name| json_or_note(world, card, Kind::Plugins, &folder.join(name), notes))
            });
            settings.extend(files.iter().flatten());
        }
        let on = plugin_is_on(&settings, key);
        let from = if market.is_empty() { String::new() } else { tr_f!("From {}", market) };
        let about = if on || version.is_empty() {
            from
        } else if from.is_empty() {
            version.to_string()
        } else {
            format!("{from} \u{b7} {version}")
        };
        out.push(Entry {
            kind: Kind::Plugins,
            name: clean(name, MOST_NAME),
            about: clean(&about, MOST_ABOUT),
            scope,
            source: Source::Plugin,
            agent: Some(card.id),
            readers: readers_here(here, Kind::Plugins, Some(card.id)),
            stamp: stat_of(&file),
            file: Some(file.clone()),
            reading: Reading::Read,
            note: if on { clean(version, 20) } else { "Off".to_string() },
            switch: ServerSwitch::None,
        });
    }
}

/// Cursor Agent's `plugins/cache/<marketplace>/<plugin>`.
fn plugin_cache(world: &World, card: &VendorSpec, spot: &Spot, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>) {
    let Some(root) = world.root_of(Some(card), spot) else { return };
    let mut listed = 0;
    for (market, market_dir) in names_in(&root) {
        if !market_dir.is_dir() {
            continue;
        }
        for (name, dir) in names_in(&market_dir) {
            if !dir.is_dir() {
                continue;
            }
            if listed >= MOST_PER_AGENT {
                notes.push(Note { agent: Some(card.id), kind: Kind::Plugins, text: format!("Showing the first {MOST_PER_AGENT} of the plugins of {}", card.display_name) });
                return;
            }
            listed += 1;
            out.push(Entry {
                kind: Kind::Plugins,
                name: clean(&name, MOST_NAME),
                about: clean(&tr_f!("From {}", market), MOST_ABOUT),
                scope: Scope::User,
                source: Source::Plugin,
                agent: Some(card.id),
                readers: readers_here(here, Kind::Plugins, Some(card.id)),
                stamp: stat_of(&dir),
                file: Some(dir),
                reading: Reading::Read,
                note: String::new(),
                switch: ServerSwitch::None,
            });
        }
    }
}

/// The library's servers, with the agents that were given each. Their file may hold a token: it is never offered to be opened.
fn library_servers(world: &World, here: &[VendorId], out: &mut Vec<Entry>, notes: &mut Vec<Note>) {
    let servers = match world.library.servers() {
        Ok(servers) => servers,
        Err(why) => {
            notes.push(Note { agent: None, kind: Kind::Servers, text: why });
            return;
        }
    };
    if servers.is_empty() {
        return;
    }
    let mut standing: Vec<(VendorId, Vec<(String, State)>)> = Vec::new();
    for agent in Agent::all().iter().copied().filter(|agent| agent.spec().mcp_config_rel.is_some() && here.contains(&agent.spec().id)) {
        match crate::library_mcp::states(&world.library, &world.folders, agent) {
            Ok(found) => standing.push((agent.spec().id, found)),
            Err(why) => notes.push(Note { agent: Some(agent.spec().id), kind: Kind::Servers, text: why }),
        }
    }
    for server in servers.into_iter().take(MOST_PER_AGENT) {
        let readers = standing
            .iter()
            .filter(|(_, found)| found.iter().any(|(name, state)| *name == server.name && *state == State::Installed))
            .map(|(id, _)| *id)
            .collect();
        let how = if server.url.is_empty() {
            Path::new(&server.command).file_name().map_or(server.command.clone(), |name| name.to_string_lossy().into_owned())
        } else {
            host_of(&server.url)
        };
        // A program that is not to be found is said in place of its name: the server cannot start, and the Remove of the library is on the row as on any other.
        let how = if server.url.is_empty() && program_is_missing(&server.command) { missing_words(&how) } else { how };
        out.push(Entry {
            kind: Kind::Servers,
            name: clean(&server.name, MOST_NAME),
            about: clean(&how, MOST_ABOUT),
            scope: Scope::Library,
            source: Source::Library,
            agent: None,
            readers,
            file: None,
            stamp: (0, 0),
            reading: Reading::Read,
            note: if server.enabled { String::new() } else { "Off".to_string() },
            switch: ServerSwitch::None,
        });
    }
}

// ---- the whole read -----------------------------------------------------------------------------------------------------------------

fn cards_of(here: &[VendorId]) -> Vec<&'static VendorSpec> {
    here.iter().map(|id| id.spec()).collect()
}

/// Reads everything that the Customize view lists: heads of files, never a whole one. Cheap in memory and meant for a thread that is not the
/// window's.
pub fn read(world: &World) -> Customize {
    let here = agents_here(world);
    let cards_here = cards_of(&here);
    let finding = find(world, &cards_here);
    let mut notes = finding.notes;
    let mut entries: [Vec<Entry>; 7] = Default::default();
    let mut hooks_to_trust = Vec::new();
    // Two places that name the same file (a skill linked into two folders, the AGENTS.md that five read) are one entry with all their marks.
    let mut by_file: HashMap<(Kind, PathBuf), usize> = HashMap::new();
    for found in finding.found {
        let kind = found.kind;
        let key = (kind, canonical(&found.file));
        let entry = entry_of(world, &here, found);
        match by_file.get(&key) {
            Some(at) => {
                let known = &mut entries[kind.index()][*at];
                for reader in entry.readers {
                    if !known.readers.contains(&reader) {
                        known.readers.push(reader);
                    }
                }
            }
            None => {
                by_file.insert(key, entries[kind.index()].len());
                entries[kind.index()].push(entry);
            }
        }
    }
    let registry: Vec<VendorId> = crate::vendors::all().to_vec();
    for entry in entries.iter_mut().flatten() {
        entry.readers.sort_by_key(|id| registry.iter().position(|each| each == id));
    }
    for card in &cards_here {
        if card.customize.servers.place().is_some() {
            servers_of(world, card, &here, &mut entries[Kind::Servers.index()], &mut notes);
        }
        hooks_of(world, card, &here, &mut entries[Kind::Hooks.index()], &mut notes, &mut hooks_to_trust);
        if let Some(place) = card.customize.plugins.place() {
            for spot in place.spots {
                match spot.shape {
                    Shape::PluginList => plugin_list(world, card, spot, &here, &mut entries[Kind::Plugins.index()], &mut notes),
                    Shape::PluginCache => plugin_cache(world, card, spot, &here, &mut entries[Kind::Plugins.index()], &mut notes),
                    // The places of an agent's own scripts (OpenCode's `plugins`, pi's `extensions`) are listed by their files, above.
                    _ => {}
                }
            }
        }
    }
    library_servers(world, &here, &mut entries[Kind::Servers.index()], &mut notes);
    let stamp = stamp_with(world, &cards_here, finding.touched);
    Customize { here, entries, notes, stamp, hooks_to_trust }
}

/// The stamp of what a read would look at, without reading a head or parsing a file.
pub fn stamp_of(world: &World) -> Stamp {
    let here = agents_here(world);
    let cards_here = cards_of(&here);
    let touched = find(world, &cards_here).touched;
    stamp_with(world, &cards_here, touched)
}

fn stamp_with(world: &World, cards_here: &[&VendorSpec], mut paths: Vec<PathBuf>) -> Stamp {
    for card in cards_here {
        let folder = world.folder_of(card);
        // The files directly in the agent's folder that say something (its settings, its hooks, its servers).
        paths.extend(
            names_in(&folder)
                .into_iter()
                .take(200)
                .map(|(_, path)| path)
                .filter(|path| path.extension().and_then(|word| word.to_str()).is_some_and(|word| matches!(word, "json" | "jsonc" | "toml"))),
        );
        paths.push(folder);
        // The files of the servers: a second one that the card names is hidden (`.mcp.json`) or in the project, and no listing above shows it.
        paths.extend(server_files(world, card).into_iter().map(|(file, _)| file));
        for kind in [Kind::Hooks, Kind::Plugins] {
            if let Some(place) = card.customize.cell(kind).place() {
                paths.extend(
                    place
                        .spots
                        .iter()
                        .filter(|spot| matches!(spot.shape, Shape::HookEvents(_) | Shape::PluginList | Shape::PluginCache))
                        .filter_map(|spot| world.root_of(Some(card), spot)),
                );
            }
        }
    }
    paths.extend([world.library.servers_file(), world.library.ledger_file()]);
    paths.sort();
    paths.dedup();
    Stamp(paths.into_iter().map(|path| (path.clone(), stat_of(&path))).map(|(path, (size, time))| (path, size, time)).collect())
}

impl Customize {
    /// Whether a read is worth asking for again: what it looked at is not what it is now, or a row could not be read for a reason that can pass
    /// (`Reading::may_pass`): a file that another program held for a moment has the same size and time after it is let go, so no stamp shows that it can be read
    /// now (b3109). Such a row is asked about at every look, until it is read or is gone.
    pub fn is_stale(&self, world: &World) -> bool {
        self.entries.iter().flatten().any(|entry| entry.reading.may_pass()) || self.stamp != stamp_of(world)
    }

    /// The rows of one pill: the entries that are one thing, by name.
    #[cfg(any(test, test_support))]
    pub fn rows(&self, kind: Kind) -> Vec<Row<'_>> {
        self.rows_where(kind, |_| true)
    }

    /// The same, of the entries that `keep` says yes to: a row has the marks and the places of the entries that are kept and no others, so that a
    /// pill narrowed to one agent or to some places says what is true of what it shows.
    pub fn rows_where(&self, kind: Kind, keep: impl Fn(&Entry) -> bool) -> Vec<Row<'_>> {
        let registry: Vec<VendorId> = crate::vendors::all().to_vec();
        let mut groups: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
        for entry in self.entries[kind.index()].iter().filter(|entry| keep(entry)) {
            groups.entry(entry.name.to_lowercase()).or_default().push(entry);
        }
        groups
            .into_values()
            .map(|group| {
                let mut scopes: Vec<Scope> = group.iter().map(|entry| entry.scope).collect();
                scopes.sort();
                scopes.dedup();
                let mut agents: Vec<VendorId> = group.iter().flat_map(|entry| entry.readers.iter().copied()).collect();
                agents.sort_by_key(|id| registry.iter().position(|each| each == id));
                agents.dedup();
                let source = group.iter().map(|entry| entry.source).min().unwrap_or(Source::Own);
                let about = group.iter().map(|entry| entry.about.as_str()).find(|about| !about.is_empty()).unwrap_or_default().to_string();
                Row { kind, name: group[0].name.clone(), about, scopes, source, agents, entries: group }
            })
            .collect()
    }

    /// How many rows the pill of a kind has.
    #[cfg(any(test, test_support))]
    pub fn count_of(&self, kind: Kind) -> usize {
        self.rows(kind).len()
    }
}

pub mod policy;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod omp_tests;
#[cfg(test)]
mod stale_rows_tests;
#[cfg(test)]
mod hermes_servers_tests;
#[cfg(test)]
mod cut_tests;
#[cfg(all(test, windows))]
mod deep_paths_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod read_json_tests;
#[cfg(test)]
mod library_link_tests;
#[cfg(all(test, windows))]
mod locked_file_tests;
#[cfg(test)]
mod toml_servers_tests;
// What the view lists of Grok's servers, read through its own card (b3781).
#[cfg(test)]
mod grok_servers_tests;
// What the view says of the hooks of Codex that it was never told to trust.
#[cfg(test)]
mod codex_trust_tests;
// What a row says of a server whose program cannot be found, and of a skill whose header is never closed.
#[cfg(test)]
mod broken_things_tests;
