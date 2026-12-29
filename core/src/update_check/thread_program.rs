//! What the next Thread of an agent runs, asked of the cards, the places and the person's own words, and whether an update that took on one copy is one for it (`thread_tie` decides that).
//!
//! Two ends of an update ask it: the press of `Update`, which runs the line itself (`agent_update_run::in_place`), and the end of a line that was typed into a tab (`agents::read_after_update`, which the
//! window runs once when the tab's line is over and again every `follow::POLL_EVERY` after it). Both say a version for the agent, and both must say it of the program that a Thread will start: the copy that
//! the places have then, or what the person's environment names (Claude Code: `CLAUDE_CODE_EXECUTABLE`; Codex: `CODEX_PATH`, then `CURSIO_CODEX`). A Thread starts the line that the person's setup gives the agent
//! where it has one of its own (`line_of`: `[agent_program]`, an `[[acp_agent]]` of the agent's name), so the rules above are asked of THAT line: the ones of the card hold for a line that the card knows, and
//! for any other line nothing is known and the update stands as it was told.
//!
//! The person's words are asked by name and never kept (`person_says`), the program that they name is only asked its version, and nothing is run, moved or written. A test hands in the words of its own
//! (`hear`, or the argument of the function that takes them): no test is given the environment of the computer that runs it. Only this window's environment is asked. The pane that hosts a Thread, and the
//! session server that began it, have an environment of their own that is not read from here: a word that only they hold is not known, and a Thread that it sends to another program than the one that is found
//! is not told apart from one that runs the found copy. Nor is the shared Codex server of a session that is gone back to (`codex_bridge`): it runs the process that it began with, and what version that is
//! is not asked.

use super::agents;
use super::thread_tie::{self, Next, Tie};
use crate::catalogue;
use crate::config::Config;
use crate::vendors::VendorId;
use crate::vendors::npm_spec::Reach;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The word of the person's environment that Codex's adapter runs as its `codex`, which is also what keeps Cursio's relay out of the way (`acp::cli::agent_command`).
const ADAPTER_WORD: &str = "CODEX_PATH";

/// The word of the person's environment that the relay runs as its `codex` where there is no `ADAPTER_WORD` (`codex_bridge::named_codex`).
const RELAY_WORD: &str = "CURSIO_CODEX";

/// What the person's environment holds under `name`, as a Thread that begins now would find it. A test is never given the environment of the computer that runs it
/// (`adapters_own::own_of` is the same): it hears what it says it hears (`hear`), and nothing else.
pub fn person_says(name: &str) -> Option<OsString> {
    #[cfg(any(test, test_support))]
    return HEARD.with(|heard| heard.borrow().iter().find(|(word, _)| word == name).map(|(_, value)| value.clone()));
    #[cfg(not(any(test, test_support)))]
    std::env::var_os(name)
}

#[cfg(any(test, test_support))]
thread_local! {
    static HEARD: std::cell::RefCell<Vec<(OsString, OsString)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What a test holds while it says, for its own thread, what the person's environment holds: what it heard before comes back when this is let go of.
#[cfg(any(test, test_support))]
pub struct Hearing(Vec<(OsString, OsString)>);

/// Says, for this thread until what comes back is let go of, what the person's environment holds under each name (`person_says`): nothing else is held.
#[cfg(any(test, test_support))]
pub fn hear(words: &[(&str, &std::ffi::OsStr)]) -> Hearing {
    let said = words.iter().map(|(name, value)| (OsString::from(name), value.to_os_string())).collect();
    Hearing(HEARD.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), said)))
}

#[cfg(any(test, test_support))]
impl Drop for Hearing {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        HEARD.with(|heard| *heard.borrow_mut() = before);
    }
}

/// The words that start a Thread of `vendor`'s agent where the person's setup gives it a line of its own (`[agent_program]` by the agent's key, an `[[acp_agent]]` of the agent's name), as the catalogue merges them
/// (`catalogue::merged`: the words that the palette starts a Thread with). Empty where the card's own line starts it: the person has none, theirs is the card's, or it is not a line that the catalogue takes (the agent
/// starts as it did). The update asks the card's line then, as it always did. A Thread on another computer is no concern of this window's rows (`agent_update_says`).
pub fn line_of(vendor: VendorId, config: &Config) -> Vec<String> {
    let of_the_card = |entry: &catalogue::Entry| entry.kind == catalogue::Kind::Acp && crate::vendors::by_name(&entry.name) == Some(vendor);
    let Some(known) = catalogue::builtin().into_iter().find(of_the_card) else { return Vec::new() };
    match catalogue::merged(config).entries.into_iter().find(|entry| entry.id == known.id) {
        Some(entry) if entry.command != known.command => entry.command,
        _ => Vec::new(),
    }
}

/// Whether the file that `word` names is the card's own program, by its name with the ending of a program taken off (`gemini.exe`): the way that `codex_bridge::is_codex_adapter` names a program.
fn is_card_program(binary: &str, word: &str) -> bool {
    crate::vendors::without_program_extension(crate::os_paths::last_part(word)).eq_ignore_ascii_case(binary)
}

/// What the next Thread of `vendor`'s agent runs, as the line that starts it hands its adapter the program when the Thread begins. `line` is the person's own line for the agent (`line_of`), empty where the card's
/// own line starts it. A line of the person's own that starts the card's program itself by a whole place runs that file, whatever the agent's adapter would have been given (`thread_tie::program_next`). Else, Claude
/// Code: the copy that `dirs` have where the person's environment names no program of its own (`acp::cli::own_program_env`), else the program that the person named, which the adapter runs as it is
/// (`thread_tie::claude_next`); Codex: the order of `thread_tie::codex_next` for the npm package's adapter. Those rules are the card's, so only a line that the card knows has them: any other line is not known, and
/// neither is any agent that has no program handed to an adapter. `says` is what the person's environment holds under a name, `is_cursio` whether this file is Cursio's own (the relay of Codex stands in the
/// adapter's place only then).
pub fn next_thread(vendor: VendorId, dirs: &[PathBuf], line: &[String], says: &dyn Fn(&str) -> Option<OsString>, is_cursio: bool) -> Next {
    let spec = vendor.spec();
    if let Some(first) = line.first() {
        let own = thread_tie::program_next(Some(OsStr::new(first)), is_card_program(spec.tui_binary, first));
        if own != Next::Unknown {
            return resolve_ending(own);
        }
    }
    if direct(vendor, line) {
        return crate::agents::find(spec.tui_binary, dirs).map_or(Next::Unknown, Next::Found);
    }
    let words: Option<Vec<String>> = if line.is_empty() {
        spec.default_acp_command.map(|command| command.split_whitespace().map(str::to_string).collect())
    } else {
        Some(line.to_vec())
    };
    match spec.acp_quirks.own_program().map(|own| own.reach) {
        Some(Reach::Variable(name)) => {
            let Some(command) = words else { return Next::Unknown };
            let recognised = crate::vendors::acp_vendor(&command, "", false).is_some_and(|card| card.id == vendor);
            let handed = crate::acp::cli::own_program_env(&command, false, &|word| says(word).is_some(), dirs).map(|(_, program)| program);
            resolve_ending(thread_tie::claude_next(recognised, handed, says(name).as_deref()))
        }
        Some(Reach::Relay) if vendor == VendorId::Codex => {
            let Some(command) = words else { return Next::Unknown };
            let found = crate::agents::find(spec.tui_binary, dirs);
            resolve_ending(thread_tie::codex_line_next(crate::codex_bridge::is_registry_adapter(&command), says(ADAPTER_WORD).as_deref(), says(RELAY_WORD).as_deref(), is_cursio, found))
        }
        _ => Next::Unknown,
    }
}

/// What an update that left the copy `updated` on `now` comes to for the program that the next Thread runs (`next_thread`, asked among `dirs` and what the person's shell has told Cursio since, for the line `line`).
/// Only a program that is another file than `updated` is started, and only for the version that it says.
pub fn tie_to_thread(vendor: VendorId, dirs: &[PathBuf], line: &[String], says: &dyn Fn(&str) -> Option<OsString>, is_cursio: bool, updated: &Path, now: &str) -> Tie {
    let next = next_thread(vendor, &crate::agents::with_shell_dirs(dirs), line, says, is_cursio);
    thread_tie::tie(now, updated, &next, crate::agents::copies::same_file, crate::update_version::is_newer, |run| agents::read_exactly(vendor, run))
}

/// `read`, the version that the agent's copy says after a line that was typed into a tab (`agents::read_after_update`), as it stands for the program that the next Thread runs. The copy that was read is the
/// one that the places have (`agents::find`). Where the next Thread runs another file than that (`next_thread`), a version that the program says too is the version that the row may say, and one that it
/// does not say is a version that nothing proves for it: what that program said before the line was never read, so whether the line changed it is not known, and the end is neither an update that took nor one
/// that did not (`agents::OTHER_COPY`), which a poll reads as nothing. A program that does not say its version is told as it is, and so is a read that failed. Where nothing is known of what a Thread
/// runs, or it is the copy that was read, the read stands. `line` is the person's own line for the agent (`line_of`), empty where the card's starts it.
pub fn tied_read(vendor: VendorId, dirs: &[PathBuf], line: &[String], read: Result<String, String>) -> Result<String, String> {
    tied_read_with(vendor, dirs, line, read, &person_says, crate::codex_bridge::is_cursio_itself())
}

/// `tied_read` with the person's words and the fact that this file is Cursio's own handed in.
pub(super) fn tied_read_with(
    vendor: VendorId,
    dirs: &[PathBuf],
    line: &[String],
    read: Result<String, String>,
    says: &dyn Fn(&str) -> Option<OsString>,
    is_cursio: bool,
) -> Result<String, String> {
    let Ok(now) = &read else { return read };
    let Some(updated) = crate::agents::find(vendor.spec().tui_binary, dirs) else { return read };
    match tie_to_thread(vendor, dirs, line, says, is_cursio, &updated, now) {
        Tie::Took => read,
        Tie::Stayed { .. } => Err(agents::OTHER_COPY.to_string()),
        Tie::Unread { why } => Err(why),
    }
}

/// Only a card that starts its binary directly can change the default this way.
/// An adapter, a wrapper and a configured command keep their own launch rules.
fn direct(vendor: VendorId, line: &[String]) -> bool {
    let spec = vendor.spec();
    line.is_empty() && spec.default_acp_command.and_then(|command| command.split_whitespace().next()) == Some(spec.tui_binary)
}

#[cfg(any(test, test_support))]
thread_local! {
    pub static CHOICE_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

static SELECTION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Include a change of launcher in caches keyed by the shell lookup.
pub fn selection_generation() -> u64 {
    SELECTION.load(std::sync::atomic::Ordering::Acquire)
}

fn choice_file(binary: &str) -> Option<PathBuf> {
    if binary.is_empty() || !binary.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')) {
        return None;
    }
    #[cfg(any(test, test_support))]
    let root = CHOICE_DIR.with(|dir| dir.borrow().clone())?;
    #[cfg(not(any(test, test_support)))]
    let root = crate::config::data_dir();
    Some(root.join(format!("updated-{binary}.json")))
}

/// Called off the drawing thread by both the launch lookup and the program
/// table. Never execute a path supplied by the state file.
pub fn preferred(binary: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if !crate::vendors::all().iter().any(|id| id.spec().tui_binary == binary && direct(*id, &[])) {
        return None;
    }
    let file = choice_file(binary)?;
    if std::fs::metadata(&file).ok()?.len() > 32768 {
        return None;
    }
    let saved: PathBuf = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    thread_tie::eligible(binary, &saved, dirs, crate::os_exec::program_names(binary), cfg!(windows), crate::os_fs::is_executable)
}

/// A successful updater can leave its original launcher untouched. Probe
/// alternatives only on an unchanged read, never on a redraw or normal spawn.
pub fn recover(vendor: VendorId, dirs: &[PathBuf], line: &[String], current: &Path, still: &str) -> Option<String> {
    recover_for_offer(vendor, dirs, line, current, still, |_, _| true, |_, _| true)
}

pub fn recover_for_offer(
    vendor: VendorId, dirs: &[PathBuf], line: &[String], current: &Path, still: &str,
    accept: impl Fn(&Path, &str) -> bool, confirm: impl FnOnce(&Path, &str) -> bool,
) -> Option<String> {
    if !direct(vendor, line) || !current.is_absolute() {
        return None;
    }
    let binary = vendor.spec().tui_binary;
    let file = choice_file(binary)?;
    let dirs = crate::agents::with_shell_dirs(dirs);
    let mut copies = Vec::new();
    for dir in dirs.iter().filter(|dir| dir.is_absolute()) {
        for name in crate::os_exec::program_names(binary) {
            if !thread_tie::launch_name(binary, &name, cfg!(windows)) {
                continue;
            }
            let path = dir.join(name);
            if crate::os_fs::is_executable(&path) && !crate::agents::copies::same_file(current, &path)
                && !copies.iter().any(|other: &PathBuf| crate::agents::copies::same_file(other, &path))
            {
                copies.push(path);
            }
        }
    }
    let read = |path: &Path| {
        crate::catalogue::forget_version_of(path);
        agents::read_exactly(vendor, path)
    };
    let (path, version) = thread_tie::best_copy(current, still, &copies, |file| {
        let version = read(file)?;
        if accept(file, &version) { Ok(version) } else { Err(agents::OTHER_COPY.to_owned()) }
    }, crate::update_version::is_newer)?;
    if read(&path).ok()? != version {
        return None;
    }
    crate::catalogue::forget_version_of(current);
    let bytes = serde_json::to_vec(&path).ok()?;
    // Serialize selection and its final probe. A failed launch must not
    // become the default for the next Thread or the next retry.
    static SELECTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = SELECTING.lock().ok()?;
    let previous = match std::fs::symlink_metadata(&file) {
        Ok(info) if info.is_file() && info.len() <= 32768 => Some(std::fs::read(&file).ok()?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        _ => return None,
    };
    let invalidate = || {
        SELECTION.fetch_add(1, std::sync::atomic::Ordering::Release);
        crate::agents::kept_programs::kept_ask_again();
    };
    crate::atomic_file::write(&file, &bytes, crate::atomic_file::PRIVATE).ok()?;
    invalidate();
    if crate::agents::find(binary, &dirs).as_deref() == Some(path.as_path()) && read(&path).ok().as_ref() == Some(&version)
        && confirm(&path, &version)
    {
        return Some(version);
    }
    // Preserve a different selection made by another window meanwhile.
    if std::fs::read(&file).ok().as_ref() == Some(&bytes) {
        if let Some(previous) = previous {
            let _ = crate::atomic_file::write(&file, &previous, crate::atomic_file::PRIVATE);
        } else {
            let _ = std::fs::remove_file(&file);
        }
        invalidate();
    }
    None
}

fn resolve_ending(next: Next) -> Next {
    match next {
        Next::Named(path) => Next::Named(crate::os_exec::way_with_ending(&path)),
        other => other,
    }
}

pub(super) fn verified_read(vendor: VendorId, dirs: &[PathBuf], before: Option<&str>, line: &[String], read: Result<String, String>) -> Result<String, String> {
    if direct(vendor, line) && let Ok(now) = &read {
        let dirs = crate::agents::with_shell_dirs(dirs);
        let program = crate::agents::find(vendor.spec().tui_binary, &dirs).ok_or_else(|| agents::OTHER_COPY.to_string())?;
        let actual = agents::read_exactly(vendor, &program)?;
        if actual != *now {
            return Err(agents::OTHER_COPY.to_string());
        }
        if before == Some(now.as_str()) && let Some(version) = recover(vendor, &dirs, line, &program, now) {
            return Ok(version);
        }
        return Ok(actual);
    }
    tied_read(vendor, dirs, line, read)
}

/// Reconcile a previously verified version if an older launcher reappears
/// before the window can stamp its replacement. Ordinary rereads do no scans.
pub fn repair_reread(record: &crate::update_check::Record, dirs: &[PathBuf], skip: &[&str], line: &[String]) {
    let vendor = VendorId::Omp;
    let spec = vendor.spec();
    if !direct(vendor, line) || skip.contains(&spec.key) {
        return;
    }
    let Some(known) = record.agents.iter().find(|look| look.key == spec.key) else { return };
    let Some(current) = crate::agents::find(spec.tui_binary, dirs) else { return };
    let Some(stamp) = crate::update_check::reread::Stamp::of(&current) else { return };
    if !record.keeps(spec.key, &stamp)
        && let Ok(version) = agents::read_exactly(vendor, &current)
        && crate::update_version::is_newer(&version, &known.installed)
    {
        recover(vendor, dirs, line, &current, &version);
    }
}
