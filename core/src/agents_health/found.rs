//! What `agents_health` finds out of a computer: files and folders only. No program of an agent is run and nothing asks the network: the
//! version is read from where the program lies, the sign-in from the files and variables that the card names, the hooks from the agent's
//! own settings, the adapter from Cursio's folder of adapters, the sessions by counting their files, and the feed from what the last check of
//! updates kept.
//!
//! The places to look in are a value (`Where`), so that a test gives a home of its own and what it finds does not depend on whose Mac it runs
//! on; `Where::here` is the person's computer.

use super::{AdapterFound, Another, Found, Newest, Place, Sessions};
use crate::adapters;
use crate::sessions::Homes;
use crate::update_check::agents::{AgentLook, installed_in};
use crate::update_check::give::can_give;
use crate::vendors::{VendorId, VendorSpec};
use crate::welcome;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// How many levels up from the program the places that name a version are looked at (`.../versions/2.1.310`, `.../node_modules/@openai/codex/bin`).
const LEVELS: usize = 6;

/// The most bytes read of a package's own file and of `update.json`: what is there is a few kilobytes, and a bigger file is not ours.
const MOST_READ: u64 = 256 * 1024;
/// The most of an npm shim that is read for the name of its package: what npm writes is a few hundred bytes.
const MOST_SHIM: u64 = 16 * 1024;

/// The most files of sessions that are counted, and the most entries of folders that are looked at to count them, and how deep: a person with
/// years of sessions is told `5000+`, and the walk takes a moment and no more.
const MOST_COUNTED: usize = 5_000;
const MOST_LOOKED_AT: usize = 40_000;
const DEEPEST: usize = 5;

/// The most folders of `npx`'s cache that are looked into for a package.
const MOST_CACHED: usize = 400;

/// The most other copies of a program that are told: a person has two, rarely three, and a longer list is not a help.
const MOST_COPIES: usize = 4;

/// Where to look.
#[derive(Clone, Debug)]
pub struct Where {
    /// The folders a program is looked for in (`agents::search_dirs`).
    pub dirs: Vec<PathBuf>,
    /// The person's home: the files that say an agent is signed in are under it.
    pub home: Option<PathBuf>,
    /// Where the agents that keep sessions in files keep them.
    pub homes: Option<Homes>,
    /// Where each agent keeps what is its own: None is as the environment says (`VendorSpec::current_home`), a folder is the home that a test
    /// made, with each agent's folder under it.
    pub agents_under: Option<PathBuf>,
    /// Cursio's own folder of adapters.
    pub adapters: PathBuf,
    /// npm's cache, where `npx` keeps what it fetched.
    pub npm_cache: Option<PathBuf>,
    /// The variables that are set, as a list; None is the environment of the process.
    pub vars: Option<Vec<String>>,
    /// What the last check of updates found of each agent that has a feed (empty where the check is off).
    pub looks: Vec<AgentLook>,
    /// The record that those looks were read from, for what is kept beside them: the way each copy came by and the newest that way is known to bring (`Record::way_of`), which say what can be given to
    /// a copy (`give::can_give`). Empty where the check is off.
    pub record: crate::update_check::Record,
}

impl Where {
    /// This person's computer. `updates` is whether the check of updates is on (`Config::check_updates`) and the look at the agents is made in this
    /// run (`update_check::agents_half_runs`: a build with an address to ask, or a person's own run): where it is not, what an old look left in
    /// `update.json` is not told.
    pub fn here(updates: bool) -> Where {
        let home = crate::procinfo::home();
        let record = if updates { kept_record(&crate::update_check::Record::path()) } else { crate::update_check::Record::default() };
        Where {
            dirs: crate::agents::search_dirs(),
            homes: Homes::here(),
            agents_under: None,
            adapters: adapters::home(),
            npm_cache: npm_cache(home.as_deref()),
            home,
            vars: None,
            looks: record.agents.clone(),
            record,
        }
    }

    /// A home of a test's own: programs in `bin`, each agent's folder under it, adapters in `adapters`, no variable set and no look kept.
    #[cfg(any(test, test_support))]
    pub fn under(home: &Path) -> Where {
        Where {
            dirs: vec![home.join("bin")],
            home: Some(home.to_path_buf()),
            homes: Some(Homes::of(home, None, None, None, None)),
            agents_under: Some(home.to_path_buf()),
            adapters: home.join("adapters"),
            npm_cache: Some(home.join(".npm")),
            vars: Some(Vec::new()),
            looks: Vec::new(),
            record: crate::update_check::Record::default(),
        }
    }

    /// These places as `adapters` takes them: where a test's page puts an adapter when `Move now` is pressed is the folder of adapters that it looks in, and
    /// npm and node are the ones in the folders that a program is looked for in.
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    pub fn for_adapters(&self) -> adapters::Where {
        adapters::Where { home: self.adapters.clone(), path: std::env::join_paths(&self.dirs).unwrap_or_default() }
    }

    fn folder_of(&self, card: &VendorSpec) -> PathBuf {
        match &self.agents_under {
            Some(home) => card.default_home_in(home),
            None => card.current_home(),
        }
    }

    fn var_is_set(&self, name: &str) -> bool {
        match &self.vars {
            Some(set) => set.iter().any(|each| each == name),
            None => std::env::var_os(name).is_some_and(|value| !value.is_empty()),
        }
    }
}

/// npm's cache folder: `~/.npm`, and on Windows its own folder under the profile's local data.
fn npm_cache(home: Option<&Path>) -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("npm-cache"));
    }
    home.map(|home| home.join(".npm"))
}

/// What `update.json` holds, read as it is and never mended: a file that cannot be read says nothing, and is not moved aside
/// (`Record::load` does that, and this is a look that changes nothing).
pub(super) fn kept_record(file: &Path) -> crate::update_check::Record {
    let mut bytes = Vec::new();
    let Some(mut open) = std::fs::File::open(file).ok() else { return crate::update_check::Record::default() };
    if open.by_ref().take(MOST_READ).read_to_end(&mut bytes).is_err() {
        return crate::update_check::Record::default();
    }
    serde_json::from_slice::<crate::update_check::Record>(&bytes).unwrap_or_default()
}

/// What is found of every card.
pub fn read_all(w: &Where) -> Vec<(VendorId, Found)> {
    crate::vendors::all().iter().map(|id| (*id, read(id.spec(), w))).collect()
}

/// What is found of one agent.
pub fn read(card: &VendorSpec, w: &Where) -> Found {
    // The copy that a start finds is the first folder's; the copies in the folders after it are told too (the owner's A741: Claude Code was on his Mac twice).
    let programs = crate::agents::find_all(card.tui_binary, &w.dirs);
    let program = programs.first();
    let here = program.is_some();
    let folder = w.folder_of(card);
    let place = program.and_then(|first| place_of(first, &programs[1..]));
    Found {
        here,
        // The look at the folders runs nothing: a program that cannot be run is found out by asking it (`firstrun::probe`).
        broken: None,
        version: program.map(PathBuf::as_path).and_then(version_at).or_else(|| ran_version(card, w, program, place.as_ref())),
        place,
        signed_in: if here { evidence(card, w, &folder) } else { None },
        // Only the agent says that none is needed, and it is not asked here.
        no_sign_in_needed: false,
        hooks: hooks_standing(card, &folder),
        adapter: super::adapter_of(card).map(|adapter| AdapterFound {
            disk: adapters::on_disk(&w.adapters, &adapter),
            cached: w.npm_cache.as_deref().and_then(|cache| in_npm_cache(cache, &adapter.package)),
        }),
        sessions: sessions_of(card, w),
        update: program.and_then(|program| update_for(card, w, program)),
        folder: Some(folder),
    }
}

/// A stored offer is for the copy that was checked. The selected file can change before the next
/// version check, even when the name stays the same. Older records have no file stamp.
fn update_for(card: &VendorSpec, w: &Where, program: &Path) -> Option<Newest> {
    let look = w.looks.iter().find(|look| look.key == card.key && !look.installed.is_empty() && !look.newest.is_empty())?;
    if w.record.file_of(card.key).is_some() && !w.record.keeps(card.key, &crate::update_check::reread::Stamp::of(program)?) {
        return None;
    }
    let (way, reach) = w.record.way_of(card.key);
    Some(Newest { installed: look.installed.clone(), newest: look.newest.clone(), give: can_give(card, way, &look.installed, &look.newest, reach) })
}

/// The version that the look at the updates read out of the copy that is read, for a copy whose own place says none, so that the page can tell which of two copies runs: nothing is run here, and the
/// version is taken only where the record kept it for this very file as it is now (`Record::keeps`: its place, its size and its time of change, as `reread` goes by) and the first other copy says a
/// version that is not the same.
fn ran_version(card: &VendorSpec, w: &Where, program: Option<&PathBuf>, place: Option<&Place>) -> Option<String> {
    let other = place?.others.first()?.version.as_deref()?;
    let look = w.looks.iter().find(|look| look.key == card.key && crate::update_version::is_version(&look.installed))?;
    let stamp = crate::update_check::reread::Stamp::of(program?)?;
    (w.record.keeps(card.key, &stamp) && look.installed != other).then(|| look.installed.clone())
}

/// The folder of the copy that is read and the folders of the other copies, each with the version that its own place says. None where a copy has no folder to name.
fn place_of(first: &Path, others: &[PathBuf]) -> Option<Place> {
    let others = others.iter().take(MOST_COPIES).filter_map(|copy| Some(Another { folder: copy.parent()?.to_path_buf(), version: version_at(copy) })).collect();
    Some(Place { folder: first.parent()?.to_path_buf(), others })
}

/// Whether a file or a variable of the card says that the agent is signed in. Nothing else says anything: the agent is not asked.
fn evidence(card: &VendorSpec, w: &Where, folder: &Path) -> Option<bool> {
    let var_set = |name: &str| w.var_is_set(name);
    // Where the agent reads its files from is the folder that its hooks and its sessions are read in (`folder_of`), so that the list says of an agent what the folder it really uses says.
    let file_there = |file: &str| crate::firstrun::sign_in_file_in(card, Some(folder), w.home.as_deref(), file);
    crate::firstrun::signed_in_from(&card.first_screen.signed_in, &var_set, &file_there, None)
}

/// How the agent's hooks stand, as the first run reads them: its card's own reader on the agent's folder; an agent that tells Cursio by
/// itself (omp) needs none, and one with no hooks and no such word has none to speak of. Whether the program is here is not asked: the folder is read as it is
/// for an agent that is here, and `judge` leaves the fact out where the program is not (`not_here`). The page may know better than this look at the programs'
/// folders (it asks the person's shell too), so what the files say has to be there for it to judge from (a folder that was never made reads as hooks not installed).
fn hooks_standing(card: &VendorSpec, folder: &Path) -> Option<welcome::Standing> {
    match card.hooks {
        Some(hooks) => {
            let (hooked, _) = hooks.is_installed_in(folder);
            Some(welcome::standing_of(&hooked, true))
        }
        None if super::tells_itself(card) => Some(welcome::Standing::Itself),
        None => None,
    }
}

/// The version that a program's own place says, with nothing run: the package that an npm shim on Windows names beside it, the nearest name along its
/// real path that reads as a version (`versions/2.1.310`, `Caskroom/codex/0.162.0`), or the nearest `package.json` above it (an npm install on a Unix).
/// None where none says. No package file is looked for above a script of Windows (`.cmd`, `.bat`): npm leaves one beside the package that it runs and not in it, so the file above it is
/// that of some project of the person's.
pub(super) fn version_at(program: &Path) -> Option<String> {
    if let Some(folder) = shim_package(program)
        && let Some(version) = package_version(&folder.join("package.json"))
    {
        return Some(version);
    }
    let real = std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf());
    let script = real.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("cmd") || ending.eq_ignore_ascii_case("bat"));
    let mut place = Some(real.as_path());
    for _ in 0..LEVELS {
        let here = place?;
        if let Some(version) = here.file_name().and_then(|name| name.to_str()).and_then(installed_in) {
            return Some(version);
        }
        if !script
            && here.is_dir()
            && let Some(version) = package_version(&here.join("package.json"))
        {
            return Some(version);
        }
        place = here.parent();
    }
    None
}

/// The folder of the package that an npm shim on Windows (`claude.cmd`) starts: `node_modules\<package>` beside the shim. The shim is a few lines that name the
/// file of the package that they start (`"%dp0%\node_modules\@anthropic-ai\claude-code\cli.js" %*`), and nothing links it to that folder, as a Unix has a link
/// to a file inside the package for the walk up from the real file. What is read of the shim is the name of the package and no more: a part that is no part of a
/// package's name (`..`, a drive, an empty one) says no package, so a shim cannot send the read out of `node_modules`.
fn shim_package(shim: &Path) -> Option<PathBuf> {
    if !shim.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("cmd")) {
        return None;
    }
    let mut text = Vec::new();
    std::fs::File::open(shim).ok()?.take(MOST_SHIM).read_to_end(&mut text).ok()?;
    let text = String::from_utf8_lossy(&text);
    let (_, after) = text.split_once("node_modules")?;
    let mut parts = after.strip_prefix(['\\', '/'])?.split(['\\', '/', '"', '\'', ' ', '\r', '\n']);
    let first = parts.next()?;
    let mut folder = shim.parent()?.join("node_modules");
    // A scope (`@anthropic-ai`) is a folder of its own, and the package is the next part.
    if let Some(scope) = first.strip_prefix('@') {
        let name = parts.next().filter(|name| is_name_part(name))?;
        if !is_name_part(scope) {
            return None;
        }
        folder.push(first);
        folder.push(name);
    } else {
        if !is_name_part(first) {
            return None;
        }
        folder.push(first);
    }
    Some(folder)
}

/// Whether `part` can be one part of a package's name: letters, digits, `-`, `_` and `.`, and not a dot first (`.` and `..` are no name).
fn is_name_part(part: &str) -> bool {
    !part.is_empty() && !part.starts_with('.') && part.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

/// The version that a package file says it is.
fn package_version(file: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(file).ok()?.take(MOST_READ).read_to_string(&mut text).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    installed_in(json.get("version")?.as_str()?)
}

/// The version of `package` that npm's cache of `npx` holds, the highest where it holds several.
pub(super) fn in_npm_cache(cache: &Path, package: &str) -> Option<String> {
    let mut best: Option<String> = None;
    for entry in std::fs::read_dir(cache.join("_npx")).ok()?.flatten().take(MOST_CACHED) {
        let root = package.split('/').fold(entry.path().join("node_modules"), |path, part| path.join(part));
        if let Some(version) = package_version(&root.join("package.json"))
            && best.as_deref().is_none_or(|held| crate::update_version::is_newer(held, &version))
        {
            best = Some(version);
        }
    }
    best
}

/// The sessions of an agent that keeps them in files, counted: None for an agent that does not (what it says it has is asked of it).
fn sessions_of(card: &VendorSpec, w: &Where) -> Option<Sessions> {
    let store = card.sessions?;
    let homes = w.homes.as_ref()?;
    Some(count_sessions(&store.profile_sessions_dir(store.home_in(homes))))
}

/// Whether a file is a session of an agent: a line of JSON for each event, or the same compressed (Codex puts the old ones away so).
fn is_session_file(name: &str) -> bool {
    name.ends_with(".jsonl") || name.ends_with(".jsonl.zst")
}

/// The files of sessions under `dir`, as many as are counted before the limits. A folder that is not there is no session; one that is there
/// and cannot be listed is told, in the words of `io_words::why`; a folder inside it that cannot be listed is left out. The helpers' own
/// folders (`subagents`) are not sessions of a person.
pub(super) fn count_sessions(dir: &Path) -> Sessions {
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let (mut n, mut looked) = (0usize, 0usize);
    while let Some((folder, depth)) = stack.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if folder == dir && error.kind() == std::io::ErrorKind::NotFound => return Sessions::Counted { n: 0, more: false },
            Err(error) if folder == dir => return Sessions::Unreadable { why: crate::io_words::why(&error), folder: dir.to_path_buf() },
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            looked += 1;
            if looked > MOST_LOOKED_AT {
                return Sessions::Counted { n, more: true };
            }
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if depth < DEEPEST && name != "subagents" {
                    stack.push((entry.path(), depth + 1));
                }
            } else if kind.is_file() && is_session_file(&name) {
                n += 1;
                if n >= MOST_COUNTED {
                    return Sessions::Counted { n, more: true };
                }
            }
        }
    }
    Sessions::Counted { n, more: false }
}

#[cfg(test)]
mod script_tests;
