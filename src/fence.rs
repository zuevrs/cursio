//! A fence for the start of the agents that have none of their own (b1702).
//!
//! OpenCode, omp and Pi have no sandbox: omp and Pi have no permission step at all and OpenCode's only asks, so a start of one of them at `Full` writes
//! wherever the person can. On a Mac a profile of Seatbelt, which `sandbox-exec` applies, takes that away: the program starts inside it and so does
//! everything it starts, however it starts it (a child, a program run with an empty environment, one left running after the start). What stays
//! writable is the project (the folder the agent was started in, or the git project that holds it), the git folder that a commit in a linked
//! Worktree writes (the hooks and the config of a repository, a clone's or a Worktree's, stay read-only: they would hand the agent the person's next `git` command), the agent's own folders, the
//! temporary folders and the terminal. Four folders that hold keys cannot be read (`~/.ssh`, `~/.aws`, `~/.gnupg`, the keychains). Nothing else is
//! changed: the network stays open, so a `git push` over ssh (which needs `~/.ssh`) and the tools that keep a cache in the home folder (`gh`, `npm`,
//! `cargo`) can fail inside it. The profile is `fence/agent.sb`: allow everything, take writes away, give them back for a short list. A profile that names every service a tool might need
//! breaks one tool silently, and this one only ever refuses a write. Apple marks `sandbox-exec` deprecated. It still runs, and no other command line applies a profile.
//!
//! The other agents are left alone: Codex fences itself, and macOS refuses a second fence inside the first; Claude Code, Gemini CLI and Cursor Agent have a
//! sandbox of their own that a person turns on in the agent's own settings.
//!
//! IT IS OFF unless the person turns on `fence_agents` (Settings, Agents, More), it is read by the computer that starts the agent (so each Computer says
//! it in its own file), and it is for a Mac only: a Computer that is not one starts the agent as it always did, and so does a Mac whose process is
//! already inside a fence (a second one is refused and the agent would not start at all) or that has no `sandbox-exec`.
//!
//! A fenced start is still the start that its words ask for. The cap on a helper's power (`server_power`) reads the line BEFORE it is changed here, and
//! `vendors::power` takes any word of a line that names an agent for the agent and the words after it for its flags, so a fence in front of the program
//! changes neither: a start that asks for `Full` is `Full` fenced, and a helper is never given more than its Manager because it is fenced.
//!
//! TWO places start these agents, and each asks here once, where the start is made and no sooner:
//! - a Terminal pane (the Terminal, a helper, an Automation, a resume): the line that is typed into the shell has the fence put in front of the program
//!   (`guarded`), at the same last moment as the other changes to a start line (`vendors::auto_nudge`). Only a line that is plainly one start is changed: one
//!   simple command, any `NAME=value` words, then the program; a line with a pipe, a list or `cd` in front of it, or that begins with another program
//!   (`env`, `npx`, Cursio's own `acp`), is left as it is;
//! - the program that a Thread's engine starts (`acp::cli::agent_command`): the engine itself is not fenced, only the agent it starts (`thread_prefix`).

use crate::vendors::VendorId;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The program of macOS that applies a profile and runs a program under it.
pub(crate) const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// The profile: one text for every start. Where a start may write is what it is given in `-D` words.
const PROFILE: &str = include_str!("fence/agent.sb");

/// How many of the agent's own folders a start may name: the most that any of the three has is five (OpenCode's four and the folder that a variable names).
const OWN_SLOTS: usize = 6;

/// What stands for a place that is not used: a path that is no folder, so that what the profile allows there is nothing.
const NOWHERE: &str = "/dev/null";

/// The agents that have a fence of their own: none. Codex fences itself and the three others turn a sandbox on in their own settings.
const AGENTS: [VendorId; 3] = [VendorId::OpenCode, VendorId::Omp, VendorId::Pi];

/// Whether the fence is for this agent.
pub(crate) fn is_for(vendor: VendorId) -> bool {
    AGENTS.contains(&vendor)
}

/// Whether a start is fenced, from the four facts that decide it: the setting, the system, the tool that applies a profile and whether this process is
/// already inside a fence. Each can say no, and then the agent is started as it always was.
pub(crate) fn fenced_when(setting: bool, mac: bool, tool_is_there: bool, inside_a_fence: bool) -> bool {
    setting && mac && tool_is_there && !inside_a_fence
}

/// What a fenced start is given on this computer: the person's home and the file of the profile.
#[derive(Clone, Debug)]
pub(crate) struct Ground {
    pub(crate) home: PathBuf,
    pub(crate) profile: PathBuf,
}

/// The ground of this computer when a start is to be fenced, none when it is not (`fenced_when`). In a test it is what the test says (`ground_in_test`) and else
/// none: the file of the settings and the system are not the test's to read.
fn ground() -> Option<Ground> {
    #[cfg(test)]
    {
        GROUND_IN_TEST.with(|said| said.borrow().clone())
    }
    #[cfg(not(test))]
    {
        let mac = cfg!(target_os = "macos");
        let tool = mac && Path::new(SANDBOX_EXEC).is_file();
        #[cfg(unix)]
        let inside = mac && crate::browser_protocol::already_sandboxed();
        #[cfg(not(unix))]
        let inside = false;
        if !fenced_when(crate::config::Config::load().0.fence_agents, mac, tool, inside) {
            return None;
        }
        Some(Ground { home: crate::os_paths::home_dir(), profile: profile_file()? })
    }
}

#[cfg(test)]
thread_local! {
    /// What `ground` says on the thread of a test in place of the machine's: the environment and the file of the settings are the whole process's, and tests run side by side.
    static GROUND_IN_TEST: std::cell::RefCell<Option<Ground>> = const { std::cell::RefCell::new(None) };
}

/// Makes `ground` say this on the thread of the test until the guard is dropped (a pass or a panic alike).
#[cfg(test)]
pub(crate) fn ground_in_test(ground: Ground) -> GroundInTest {
    GROUND_IN_TEST.with(|said| *said.borrow_mut() = Some(ground));
    GroundInTest
}

#[cfg(test)]
pub(crate) struct GroundInTest;

#[cfg(test)]
impl Drop for GroundInTest {
    fn drop(&mut self) {
        GROUND_IN_TEST.with(|said| *said.borrow_mut() = None);
    }
}

/// The file of Cursio's own that holds the profile (`fence/agent.sb` in the data folder), made when it is wanted and left as it is while it holds the same text.
/// Nothing of the person's is written. None where it cannot be made.
fn profile_file() -> Option<PathBuf> {
    let path = crate::config::data_dir().join("fence").join("agent.sb");
    let holds_it = || std::fs::read(&path).ok().as_deref() == Some(PROFILE.as_bytes());
    if !holds_it() {
        std::fs::create_dir_all(path.parent()?).ok()?;
        // Another start that wants the same file may be writing it at this moment: the file is what is wanted when it holds the text, whoever wrote it.
        if crate::atomic_file::write(&path, PROFILE.as_bytes(), crate::atomic_file::PRIVATE).is_err() && !holds_it() {
            return None;
        }
    }
    Some(path)
}

/// Where a fenced start may write besides the temporary folders and the terminal, and what it may not read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Places {
    /// The project: the git project that holds the folder of the start, or the folder itself where it holds none, or where the git project is the whole of the home folder.
    pub(crate) project: PathBuf,
    /// The git folder that a commit in the project writes, where it is not the project's own `.git` folder inside it: the clone's, for a linked Worktree.
    pub(crate) git: Option<PathBuf>,
    /// The person's home, whose folders of keys are not read.
    pub(crate) home: PathBuf,
    /// The agent's own folders: where it keeps its sign-in, its sessions and its caches.
    pub(crate) own: Vec<PathBuf>,
}

/// The folders under the home that the agent keeps files in and that its card does not list, because nothing else reads them: OpenCode's cache and state.
fn more_places(vendor: VendorId) -> &'static [&'static str] {
    match vendor {
        VendorId::OpenCode => &[".cache/opencode", ".local/state/opencode"],
        _ => &[],
    }
}

/// The agent's own folders: its card's folder of settings (the folder above it for an agent that keeps more files there, `~/.omp` and `~/.pi`), its other
/// places, and the folder that a variable of the card names where the environment has one (an account that has a folder of its own is put in the environment).
fn own_places(vendor: VendorId, home: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let card = vendor.spec();
    let settings = home.join(card.default_home_rel);
    let settings = match settings.parent() {
        Some(above) if card.parent_dir_marks_presence && above != home => above.to_path_buf(),
        _ => settings,
    };
    let mut places = vec![settings];
    places.extend(card.own_places.iter().chain(more_places(vendor)).map(|rel| home.join(rel)));
    // A `~` that the agent takes as the home folder (pi does, for `PI_CODING_AGENT_DIR`) is the folder it writes to, so it is that folder here, and not a path that is nobody's.
    places.extend(
        card.config_env_vars
            .iter()
            .filter_map(|name| env(name).map(|value| crate::moved_homes::as_taken(name, value, home)))
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute()),
    );
    let mut places: Vec<PathBuf> = places.iter().map(|place| resolved(place)).collect();
    let mut seen = std::collections::HashSet::new();
    places.retain(|place| seen.insert(place.clone()));
    places.truncate(OWN_SLOTS);
    places
}

/// The real path of `path`, which is how the system names a place and compares it (`/tmp` is `/private/tmp`). A folder that is not made yet, as the agent's
/// own is before its first run, is the real path of its nearest parent that is there with its own name after it.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(real) = crate::os_fs::canonical(path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if parent != path => resolved(parent).join(name),
        _ => path.to_path_buf(),
    }
}

/// The project that holds `folder` and its git folder, looked up as git does, from the folder up. A git project that is the whole of the home folder, or holds
/// it (a person's dotfiles kept in git there), would let the agent write all that the person has: the folder of the start is the project then.
fn project_of(folder: &Path, home: &Path) -> (PathBuf, Option<PathBuf>) {
    let folder = resolved(folder);
    for top in folder.ancestors() {
        let dot = top.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dot) else { continue };
        if top == home || home.starts_with(top) {
            return (folder, None);
        }
        let git = if meta.is_dir() { Some(dot) } else { crate::acp::git_roots::of(top).pop() };
        return (top.to_path_buf(), git);
    }
    (folder, None)
}

/// Where a start of `vendor` in `folder` may write, with `env` saying what the variables of the agent's folders hold.
pub(crate) fn places(vendor: VendorId, folder: &Path, home: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Places {
    let home = resolved(home);
    let (project, git) = project_of(folder, &home);
    Places { own: own_places(vendor, &home, env), project, git, home }
}

/// The words that put a program under the fence, in front of it: `sandbox-exec -f PROFILE -D NAME=VALUE ...`. None where a place has no spelling that a
/// command line can carry (a name that is not text).
pub(crate) fn prefix(profile: &Path, places: &Places) -> Option<Vec<String>> {
    let mut words = vec![SANDBOX_EXEC.to_string(), "-f".to_string(), profile.to_str()?.to_string()];
    let mut define = |name: String, place: Option<&Path>| -> Option<()> {
        words.push("-D".to_string());
        words.push(format!("{name}={}", place.map_or(Some(NOWHERE), Path::to_str)?));
        Some(())
    };
    define("WORKTREE".to_string(), Some(places.project.as_path()))?;
    define("GITDIR".to_string(), places.git.as_deref())?;
    define("HOME".to_string(), Some(places.home.as_path()))?;
    for slot in 0..OWN_SLOTS {
        define(format!("OWN{slot}"), places.own.get(slot).map(PathBuf::as_path))?;
    }
    Some(words)
}

/// The words for a Thread's agent: the fence in front of its program, or none where it is not to be fenced (it is not one of the three, or `ground` says no).
/// `env` says what the environment of the agent holds, which is where an account's own folder is.
pub(crate) fn thread_prefix(vendor: Option<VendorId>, folder: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Option<Vec<String>> {
    let vendor = vendor.filter(|vendor| is_for(*vendor))?;
    let ground = ground()?;
    prefix(&ground.profile, &places(vendor, folder, &ground.home, env))
}

/// A start line that is plainly one start of OpenCode, omp or Pi.
#[derive(Debug, PartialEq, Eq)]
struct Start {
    /// The byte where the program's word begins: what the fence goes in front of.
    at: usize,
    vendor: VendorId,
    /// The `NAME=value` words in front of the program, the value as the shell reads it where that is plain (`plain_value`).
    assignments: Vec<(String, Option<String>)>,
}

/// What `body` (a start line without its end of line) starts, when it is plainly one start of an agent that the fence is for: one simple command (no pipe,
/// list, redirection, group or background), `NAME=value` words, and then the program, by its name or a path to it.
fn start_of(body: &str) -> Option<Start> {
    if !crate::agents::one_simple_command(body) {
        return None;
    }
    let mut assignments = Vec::new();
    let mut from = 0;
    while let Some((begin, end)) = next_word(body, from) {
        let word = &body[begin..end];
        if let Some((name, value)) = assignment(word) {
            assignments.push((name.to_string(), plain_value(value)));
            from = end;
            continue;
        }
        let vendor = crate::vendors::by_binary(word).filter(|vendor| is_for(*vendor))?;
        return Some(Start { at: begin, vendor, assignments });
    }
    None
}

/// The word of `text` that begins at or after `from`: where it begins and where it ends. White space outside quotes ends a word.
fn next_word(text: &str, from: usize) -> Option<(usize, usize)> {
    let begin = from + (text[from..].len() - text[from..].trim_start().len());
    if begin >= text.len() {
        return None;
    }
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (offset, ch) in text[begin..].char_indices() {
        match (quote, ch) {
            _ if escaped => escaped = false,
            (None | Some('"'), '\\') => escaped = true,
            (Some(open), _) if ch == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, _) if ch.is_whitespace() => return Some((begin, begin + offset)),
            (None, _) => {}
        }
    }
    Some((begin, text.len()))
}

/// `NAME=value` as the shell takes a word before the program: a name of letters, digits and `_` that does not begin with a digit.
fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let name_is_one = !name.is_empty() && !name.starts_with(|ch: char| ch.is_ascii_digit()) && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    name_is_one.then_some((name, value))
}

/// The value of an assignment as the shell reads it, where it is plain: one word, or one quoted word, with nothing in it that the shell would expand or take
/// away (`$`, a backtick, a backslash, a `~`, a quote inside). None for any other, which is not known here.
fn plain_value(value: &str) -> Option<String> {
    let inside = ['\'', '"'].iter().find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote)).unwrap_or(value);
    let odd = |ch: char| matches!(ch, '$' | '`' | '\\' | '\'' | '"') || ch.is_control();
    (!inside.contains(odd) && !inside.starts_with('~')).then(|| inside.to_string())
}

/// `word` as ONE word of a POSIX shell: as it is where every sign of it is plain, else in single quotes with a quote inside written `'\''`. None for a word with a
/// control character, which no quoting makes safe for the line editor of a shell.
fn quote(word: &str) -> Option<String> {
    if word.chars().any(|ch| ch.is_ascii_control()) {
        return None;
    }
    let plain = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '+' | ',' | ':' | '@' | '%' | '='));
    Some(if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) })
}

/// `line`, the text that is typed to start a pane's program, as it goes out: with the fence in front of the program when it is plainly one start of OpenCode,
/// omp or Pi that is to be fenced, else as it is. `folder` is where the pane starts (none: not known, which is never fenced).
pub(crate) fn guarded(line: String, folder: Option<&str>) -> String {
    // The line is looked at first: the settings are asked only for a line that names one of the three.
    if start_of(line.trim_end_matches(['\r', '\n'])).is_none() {
        return line;
    }
    match ground() {
        Some(ground) => guarded_in(line, folder, &ground, &|name| std::env::var_os(name)),
        None => line,
    }
}

/// `guarded` for a ground that is given, and for the variables that the environment of this process holds as `env` says.
fn guarded_in(line: String, folder: Option<&str>, ground: &Ground, env: &dyn Fn(&str) -> Option<OsString>) -> String {
    let body = line.trim_end_matches(['\r', '\n']);
    let tail = &line[body.len()..];
    let Some(start) = start_of(body) else {
        return line;
    };
    let Some(folder) = folder.map(Path::new).filter(|folder| folder.is_absolute()) else {
        return line;
    };
    match fenced_line(body, &start, folder, ground, env) {
        Some(fenced) => format!("{fenced}{tail}"),
        None => line,
    }
}

/// The line `body` with the fence in front of the program that `start` found, for a start in `folder`. None where something it needs is not known: a variable
/// that names the agent's folder with a value that the shell would expand, or a word that cannot be said in a line.
fn fenced_line(body: &str, start: &Start, folder: &Path, ground: &Ground, process_env: &dyn Fn(&str) -> Option<OsString>) -> Option<String> {
    let names = start.vendor.spec().config_env_vars;
    if start.assignments.iter().any(|(name, value)| value.is_none() && names.contains(&name.as_str())) {
        return None;
    }
    // What the line itself sets is what the agent runs with; what it does not set is what this process has.
    let env = |name: &str| -> Option<OsString> {
        match start.assignments.iter().rev().find(|(set, _)| set == name) {
            Some((_, value)) => value.as_deref().map(OsString::from),
            None => process_env(name),
        }
    };
    let words = prefix(&ground.profile, &places(start.vendor, folder, &ground.home, &env))?;
    let words: Option<Vec<String>> = words.iter().map(|word| quote(word)).collect();
    Some(format!("{}{} {}", &body[..start.at], words?.join(" "), &body[start.at..]))
}

#[cfg(test)]
mod tests;
