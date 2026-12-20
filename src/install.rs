//! Putting Cursio's hooks into the settings of Claude Code, Codex, Gemini CLI,
//! Cursor Agent and Grok, and taking them out again (and its extensions into pi,
//! OpenCode and dsh: see `plugins`).
//!
//! Those are files that people have written by hand and keep, so this is
//! careful: nothing is changed that is not Cursio's, an entry that is already
//! there is not added again, what cannot be read is left alone and said so,
//! the file as it was is kept beside it, and a file that is a link to
//! somewhere (a dotfiles repository) is written where it points.

use crate::limits;
use crate::procinfo;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub use crate::vendors::claude::claude_path;

#[cfg(all(test, unix))]
pub use crate::vendors::claude::claude_add;
#[cfg(test)]
pub use crate::vendors::cursor::cursor_add;
#[cfg(test)]
pub use crate::vendors::gemini::gemini_add;
#[cfg(test)]
pub use crate::vendors::grok::grok_add;

#[cfg(test)]
use crate::vendors::cursor::cursor_command_at;
#[cfg(test)]
use crate::vendors::gemini::gemini_command_at;
#[cfg(test)]
use crate::vendors::grok::grok_command_at;

pub(crate) fn agent_folder(variable: &str, default: &str) -> PathBuf {
    agent_folder_in(crate::moved_homes::var_os(variable), procinfo::home(), default)
}

/// `agent_folder` with the environment given: what the variable says (none, or empty, is no word), and the home.
pub(crate) fn agent_folder_in(variable: Option<std::ffi::OsString>, home: Option<PathBuf>, default: &str) -> PathBuf {
    variable.filter(|path| !path.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.unwrap_or_default().join(default))
}

/// Whether a hook command is Cursio's.
pub(crate) fn ours(command: &str, agent: &str) -> bool {
    // Hermes runs its hook with no shell, so its command is the program of Cursio and two words (`vendors::hermes_hooks`), with no `CURSIO_BIN` in it.
    (command.contains("CURSIO_BIN") && command.contains(&format!("hook {agent}"))) || (agent == "hermes" && crate::vendors::hermes_hooks::is_ours_command(command))
}

// ---- hooks in a JSON file ----------------------------------------------------------
//
// Claude Code's settings and Codex's `hooks.json` have them the same way:
// `"hooks": { "<event>": [ { "hooks": [ { "type": "command", "command": ... } ] } ] }`.

/// A JSON file's object, or what is wrong with it; none at all is an empty one.
pub(crate) fn parse_json(text: Option<&str>) -> Result<Map<String, Value>, String> {
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        return Ok(Map::new());
    };
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err("is not a JSON object".to_string()),
        Err(error) => Err(format!("is not valid JSON ({})", crate::io_words::json_place(&error))),
    }
}

pub(crate) fn pretty(settings: Map<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(&Value::Object(settings)).unwrap_or_default();
    text.push('\n');
    text
}

/// Whether a hook is Cursio's, for that agent.
pub(crate) fn is_ours(hook: &Value, agent: &str) -> bool {
    hook.get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| ours(command, agent))
}

/// Whether one entry of an event's list has a hook of Cursio's in it.
fn has_ours(entry: &Value, agent: &str) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hooks| hooks.iter().any(|hook| is_ours(hook, agent)))
}

/// Puts `hook` where an entry has a hook of Cursio's that is not it. Whether anything was changed.
fn refresh(entry: &mut Value, agent: &str, hook: &Value) -> bool {
    let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) else {
        return false;
    };
    let mut changed = false;
    for old in list.iter_mut().filter(|old| is_ours(old, agent) && *old != hook) {
        *old = hook.clone();
        changed = true;
    }
    changed
}

/// The settings with Cursio's hook in them for each of the events, and which
/// events it was added to (or brought up to date in). `None` when it was in
/// all of them already, as it is now.
pub(crate) fn hooks_add(
    text: Option<&str>,
    agent: &str,
    events: &[&'static str],
    hook: &Value,
) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add_matching(text, agent, events, hook, None)
}

/// The same, with the entries that are added saying what they match (Gemini CLI
/// is told it is everything).
pub(crate) fn hooks_add_matching(
    text: Option<&str>,
    agent: &str,
    events: &[&'static str],
    hook: &Value,
    matcher: Option<&str>,
) -> Result<Option<(String, Vec<&'static str>)>, String> {
    let mut settings = parse_json(text)?;
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("has a \"hooks\" that is not an object")?;
    let mut added = Vec::new();
    for &event in events {
        let entries = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        if let Some(entry) = entries.iter_mut().find(|entry| has_ours(entry, agent)) {
            // Cursio's hook is there. One that an earlier build wrote may say less than this one's does (it did not
            // reach an agent that runs outside a pane): it is brought up to date, and counts as added to.
            if refresh(entry, agent, hook) {
                added.push(event);
            }
            continue;
        }
        entries.push(match matcher {
            Some(matcher) => json!({ "matcher": matcher, "hooks": [hook] }),
            None => json!({ "hooks": [hook] }),
        });
        added.push(event);
    }
    Ok((!added.is_empty()).then(|| (pretty(settings), added)))
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub(crate) fn hooks_remove(text: Option<&str>, agent: &str) -> Result<Option<(String, Vec<String>)>, String> {
    let mut settings = parse_json(text)?;
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut removed = Vec::new();
    for (event, entries) in hooks.iter_mut() {
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        if !entries.iter().any(|entry| has_ours(entry, agent)) {
            continue;
        }
        let mut kept = Vec::new();
        for mut entry in std::mem::take(entries) {
            if has_ours(&entry, agent)
                && let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
                    list.retain(|hook| !is_ours(hook, agent));
                    // An entry that was nothing but Cursio's goes with it; one
                    // that has other hooks beside it keeps them.
                    if list.is_empty() {
                        continue;
                    }
                }
            kept.push(entry);
        }
        *entries = kept;
        removed.push(event.clone());
    }
    // A list that Cursio emptied is taken away, and so is `hooks` if that left
    // it with nothing.
    for event in &removed {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !removed.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok((!removed.is_empty()).then(|| (pretty(settings), removed)))
}

/// Which of the events the settings have a hook of Cursio's for.
pub(crate) fn hooks_has(text: Option<&str>, agent: &str, events: &[&'static str]) -> Result<Vec<&'static str>, String> {
    let settings = parse_json(text)?;
    Ok(events
        .iter()
        .copied()
        .filter(|event| {
            settings
                .get("hooks")
                .and_then(|hooks| hooks.get(*event))
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|entry| has_ours(entry, agent)))
        })
        .collect())
}

// ---- the files -----------------------------------------------------------------------

/// The last steps of a change of a file, over a disk that a test can refuse each step of.
mod replacement;

/// Where the copy of a file as it was is kept.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".cursio-backup");
    path.with_file_name(name)
}

/// What happened to a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    /// There was nothing to change.
    Nothing,
    /// The file was written; this is where the old one was kept, if there was one.
    Changed { backup: Option<PathBuf> },
}

/// Changes a file with `edit`, which is given what is in it (nothing, if
/// there is no file) and says what should be, or that nothing should. The old
/// file is kept beside it; the new one is written whole or not at all, and
/// where a link points rather than over the link. A change that is refused
/// leaves the file and the copy that was beside it as they were.
pub fn rewrite(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Wrote, String> {
    rewrite_with(path, edit, Backup::Each)
}

/// The same, but a copy that is already beside the file stays: it is the file
/// as it was before Cursio first changed it, and a window that changes a
/// setting at every click would otherwise keep nothing but the last one.
pub fn rewrite_keeping_first(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Wrote, String> {
    rewrite_with(path, edit, Backup::First)
}

/// When a copy of a file as it was is kept beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Backup {
    /// At every change.
    Each,
    /// At the first, and the copy that is there stays.
    First,
}

/// How long a writer waits for another that is changing a file of the same folder before it goes on without its turn.
const HOLD_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The turn to change the files of one folder, kept for as long as this lives. The lock is on the folder itself (on Windows, which cannot
/// lock a folder, on a file of Cursio's own that stands for it: `open_turn`), so that nothing is made in an agent's folder for it, and it
/// goes with the process that holds it, killed or not. It is the same for two threads of one Cursio and for two programs (two Cursios, or
/// Cursio and `cursio hooks`): both would read a file as it is, and the one that writes second would write over what the first changed.
///
/// A thread that has the turn of a folder and asks for it again (a writer that calls another writer of a file in the same folder) is
/// held by itself: each lock is on a descriptor of its own, so the second would be refused for the whole of `HOLD_WAIT` by the thread
/// that is asking, and then go on with no turn at all. It waits for nothing and gives nothing back: the turn is let go of when the
/// first hold is.
pub(crate) struct Held {
    _turn: Option<std::fs::File>,
    /// The folder that this put on the thread's list, to take off again.
    listed: Option<(u64, u64)>,
    #[cfg(test)]
    by_itself: bool,
    /// The wait for the turn ended with another program still holding it (`Taken::GaveUp`).
    gave_up: bool,
    /// The list is the thread's own: this is not for another thread to let go of.
    _one_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl Held {
    fn made(turn: Option<std::fs::File>, listed: Option<(u64, u64)>, _by_itself: bool) -> Held {
        Held {
            _turn: turn,
            listed,
            #[cfg(test)]
            by_itself: _by_itself,
            gave_up: false,
            _one_thread: std::marker::PhantomData,
        }
    }

    /// Whether the thread had the turn already and this waited for nothing.
    #[cfg(test)]
    pub(crate) fn by_itself(&self) -> bool {
        self.by_itself
    }

    /// Whether the wait ended with another program still holding the turn, so that a change made now would be made without it. A folder that cannot be locked at all is not that: nobody has its turn.
    pub(crate) fn gave_up(&self) -> bool {
        self.gave_up
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // Windows lets go of the lock of a file that is closed later than the next writer may ask (`os_socket::unlock`), so it is let go of by name.
        #[cfg(windows)]
        if let Some(turn) = &self._turn {
            crate::os_socket::unlock(turn);
        }
        if let Some(folder) = self.listed {
            HELD_HERE.with(|held| held.borrow_mut().retain(|here| *here != folder));
        }
    }
}

std::thread_local! {
    /// The folders (by `turn_id`) whose turn this thread has now: how `hold` knows that it is asked for one of them again.
    static HELD_HERE: std::cell::RefCell<Vec<(u64, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Waits for the turn to change the files in the folder of `file`: the file itself need not be there, nor the folder (then it is
/// nobody's turn and the check in `rewrite_with` is all there is). The turn of a folder that this thread has is not waited for again. A hold that
/// gave up after `HOLD_WAIT` goes on with no turn, and says so once in the window's log (b959).
pub(crate) fn hold(file: &Path) -> Held {
    hold_for(file, HOLD_WAIT, crate::window_log::note)
}

/// `hold`, with the time to wait and the way to say that the wait ended with no turn given. A writer that goes on with no turn may write over what the one
/// that has it changed (a record of the usage of a Thread was lost so, when many were written at once: the lock is asked for every 2 ms and is not given in
/// the order that it was asked for), and nothing said that it had: `say` is told it, once, in words that name no file and no folder of a person's. A fair
/// queue for the turn is a larger change, and is not made here.
pub(crate) fn hold_for(file: &Path, wait: std::time::Duration, say: impl FnOnce(&str)) -> Held {
    let Some(folder) = file.parent() else {
        return Held::made(None, None, false);
    };
    // The folder as the system knows it, so that two names of one folder (a link) are one turn.
    let id = turn_id(folder);
    if id.is_some_and(|id| HELD_HERE.with(|held| held.borrow().contains(&id))) {
        return Held::made(None, None, true);
    }
    let mut gave_up = false;
    let turn = match take_turn(folder, wait) {
        Taken::Had(turn) => Some(turn),
        Taken::GaveUp => {
            gave_up = true;
            say(&gave_up_words(wait));
            None
        }
        Taken::NoTurn => None,
    };
    // Listed only when it was got: a hold that gave up has no turn to be asked for again.
    let listed = id.filter(|_| turn.is_some());
    if let Some(id) = listed {
        HELD_HERE.with(|held| held.borrow_mut().push(id));
    }
    let mut held = Held::made(turn, listed, false);
    held.gave_up = gave_up;
    held
}

/// What the log says of a hold that gave up. It names no file and no folder: the log is read by a person and may be sent in a report.
fn gave_up_words(wait: std::time::Duration) -> String {
    format!(
        "a change to a file waited {:.1} s for its turn and went on without it: another program held the folder, so it may have written over what that program changed",
        wait.as_secs_f32()
    )
}

/// How a wait for the turn of a folder ended.
enum Taken {
    /// The turn: it is this one's for as long as the file is open.
    Had(std::fs::File),
    /// The wait was over and another still had the turn.
    GaveUp,
    /// There was no turn to wait for: the folder cannot be opened, or cannot be locked at all (some network disks).
    NoTurn,
}

/// What a folder is for the turn, whatever it is called (a link, a `..`, a trailing slash): the device and the inode of a Unix. A Windows has
/// no such number in the standard library, so it is the FNV-1a hash of the folder's whole real path in lower case (a hash that is the same in
/// every run and build, for two programs must agree on it) and the length of that path. None for a folder that is not there.
fn turn_id(folder: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        crate::os_fs::file_identity(&std::fs::metadata(folder).ok()?)
    }
    #[cfg(windows)]
    {
        let real = crate::os_fs::canonical(folder).ok()?.to_string_lossy().to_lowercase();
        let bytes = real.encode_utf16().flat_map(u16::to_le_bytes);
        let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
        Some((hash, real.len() as u64))
    }
}

/// The open file whose lock is the turn of `folder`, None when there is none to wait for. On a Unix it is the folder itself, so that nothing
/// is made in an agent's folder for it. A Windows cannot open a folder as a file with `File::open`, and a folder opened with
/// `FILE_FLAG_BACKUP_SEMANTICS` is refused every `LockFileEx` (`ERROR_INVALID_PARAMETER`, 87), so there the turn is a lock on a file that holds
/// nothing, one for each folder, in Cursio's own data folder and named by `turn_id`: never a file in the folder of a person, which may be an agent's own.
fn open_turn(folder: &Path) -> Option<std::fs::File> {
    #[cfg(unix)]
    {
        std::fs::File::open(folder).ok()
    }
    #[cfg(windows)]
    {
        let (hash, length) = turn_id(folder)?;
        open_turn_file(&crate::config::data_dir().join("turns"), hash, length)
    }
}

/// The file in `turns` that stands for the folder that `turn_id` gave `hash` and `length` for, made if it is not there. The files of folders that nobody has changed for a long time
/// are taken away first (`sweep_idle_turn_files`), once in a run of the program for each folder of `turns`, and the time of this one is set to now, which is what the sweep goes by:
/// a folder that is changed is never one that nobody has.
#[cfg(any(windows, test))]
fn open_turn_file(turns: &Path, hash: u64, length: u64) -> Option<std::fs::File> {
    static SWEPT: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    std::fs::create_dir_all(turns).ok()?;
    let first = {
        let mut swept = SWEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let first = !swept.iter().any(|done| done == turns);
        if first {
            swept.push(turns.to_path_buf());
        }
        first
    };
    if first {
        sweep_idle_turn_files(turns, std::time::SystemTime::now());
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(turns.join(format!("{hash:016x}-{length:x}.lock"))).ok()?;
    let _ = file.set_modified(std::time::SystemTime::now());
    Some(file)
}

/// How long the file of a turn is left alone when nobody uses it: a folder that has had no change for this long has its file taken away, so that `turns` does not keep a file
/// for every folder that was ever changed in (a project that had hooks put in it once, a folder of a test).
#[cfg(any(windows, test))]
const TURN_FILE_IDLE: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 60 * 60);

/// Whether `name` is one that `open_turn` makes: sixteen hex digits, a dash, the length in hex and `.lock`.
#[cfg(any(windows, test))]
fn is_turn_file_name(name: &str) -> bool {
    let Some((hash, length)) = name.strip_suffix(".lock").and_then(|stem| stem.split_once('-')) else { return false };
    hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) && !length.is_empty() && length.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Takes away the files of turns in `turns` that nobody has used for `TURN_FILE_IDLE` by `now` (`open_turn` sets the time of a file each time it is used), and says how many went.
/// Only a name that `is_turn_file_name` says is looked at. A file is taken away only when its lock is got, which holds it while it goes: one that a program holds is a turn in use, and
/// one that cannot be locked is left. The time is looked at again once the lock is held, so that a file that was opened for a turn in the moment between is not taken from under it.
#[cfg(any(windows, test))]
fn sweep_idle_turn_files(turns: &Path, now: std::time::SystemTime) -> usize {
    use crate::os_socket::{Lock, try_lock};
    let idle = |file: &std::fs::File| file.metadata().and_then(|metadata| metadata.modified()).is_ok_and(|used| now.duration_since(used).is_ok_and(|ago| ago > TURN_FILE_IDLE));
    let Ok(entries) = std::fs::read_dir(turns) else { return 0 };
    let mut gone = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(is_turn_file_name) || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let Ok(file) = std::fs::OpenOptions::new().write(true).open(entry.path()) else { continue };
        if idle(&file) && matches!(try_lock(&file), Lock::Taken) && idle(&file) && std::fs::remove_file(entry.path()).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// The turn is a lock on the open folder, asked for with no waiting every 2 ms (`os_socket::try_lock`: `flock` on a Unix; see `open_turn` for
/// what it is on a Windows). A folder that is not there, or a place that cannot lock, has no turn to wait for, and the writers go on with none.
fn take_turn(folder: &Path, wait: std::time::Duration) -> Taken {
    use crate::os_socket::{Lock, try_lock};
    let Some(handle) = open_turn(folder) else {
        return Taken::NoTurn;
    };
    let started = std::time::Instant::now();
    loop {
        match try_lock(&handle) {
            Lock::Taken => return Taken::Had(handle),
            Lock::Unknown => return Taken::NoTurn,
            Lock::Busy => {}
        }
        if started.elapsed() >= wait {
            return Taken::GaveUp;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The turn, or nothing when `wait` has gone by and another still has it, or when the folder cannot be locked at all (some network
/// disks): a writer that waits for ever on one that hung is worse than one that goes on. The writers take `hold`, which says when it gave up; the
/// tests that need the turn without that ask for it so.
#[cfg(test)]
fn hold_within(folder: &Path, wait: std::time::Duration) -> Option<std::fs::File> {
    match take_turn(folder, wait) {
        Taken::Had(turn) => Some(turn),
        Taken::GaveUp | Taken::NoTurn => None,
    }
}

/// The attributes of a file of Windows that stay with it when it is written again: Hidden and System (`C:\Users\me\.claude\settings.json` that a person hid so that it stays out of
/// the way), which a new file has not unless it is made with them. The others (Archive, which every new file has, and Read-only, which is refused before the write) are not carried.
#[cfg(windows)]
const KEPT_ATTRIBUTES: u32 = 0x2 | 0x4;

/// A new, empty file for what `target` is to say next, made with the mode that `target` has from its first moment. One made with
/// the default mode and given the old one after the writing is readable by others for as long as the writing takes, and that
/// is a config with a token in it. What a crash left at `staging` is taken away, not written into. On Windows it is made with the Hidden and System attributes that `target`
/// has (a file replaced by it would have lost them: `KEPT_ATTRIBUTES`).
pub(crate) fn staging_file(staging: &Path, target: &Path) -> std::io::Result<std::fs::File> {
    use crate::os_fs::{OpenOptionsExt as _, PermissionsExt as _};
    let mode = std::fs::metadata(target).ok().map(|metadata| metadata.permissions().mode() & 0o7777);
    let _ = std::fs::remove_file(staging);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    if let Some(mode) = mode {
        options.mode(mode);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        let kept = std::fs::metadata(target).map_or(0, |metadata| metadata.file_attributes() & KEPT_ATTRIBUTES);
        if kept != 0 {
            std::os::windows::fs::OpenOptionsExt::attributes(&mut options, kept);
        }
    }
    let file = options.open(staging)?;
    // The mask of the process takes bits off the mode that a file is made with; the old file's own are what this one has.
    if let Some(mode) = mode {
        crate::os_fs::set_file_mode(&file, mode)?;
    }
    Ok(file)
}

/// Where a change to `path` goes: the file itself, or where a link at its place points. A link to nowhere is somebody's, and a file made
/// in its place would end the link, so there is no place for it.
fn target_of(path: &Path) -> Result<PathBuf, String> {
    match crate::os_fs::canonical(path) {
        Ok(resolved) => Ok(resolved),
        Err(_) if std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) => {
            Err(format!("{} is a link to a file that is not there, so nothing is written to it", path.display()))
        }
        Err(_) => Ok(path.to_path_buf()),
    }
}

/// A file that someone made read only (maybe to keep the agent from changing it) is theirs: the rename would take its place, with the
/// mode, and a copy would be kept beside it, and nobody asked. It is refused before anything is made, and what to do first is said.
fn refuse_read_only(path: &Path, target: &Path) -> Result<(), String> {
    if std::fs::metadata(target).is_ok_and(|metadata| metadata.permissions().readonly()) {
        return Err(format!("{} is read only, so nothing was changed; make it writable, then try again", path.display()));
    }
    Ok(())
}

/// Whether `path` is a device that the system has under a name in every folder, and so no file to write into or to read a text from: on Windows `NUL` and `CON` (`C:\any\folder\NUL` is
/// the null device). They open, but have no metadata ("Incorrect function"), so the question `is_file` comes back as an error and a guard of the form `metadata(path)` and `is_file` let them
/// by, and the open that followed failed in the system's words. A path that is not there is none (a config is made from the template then), and nor is a path that cannot be opened for another
/// reason: the open that follows says why.
pub(crate) fn is_a_device_without_metadata(path: &Path) -> bool {
    use crate::os_fs::OpenOptionsExt as _;
    let Err(error) = std::fs::metadata(path) else { return false };
    if error.kind() == std::io::ErrorKind::NotFound {
        return false;
    }
    std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path).is_ok_and(|file| file.metadata().is_err())
}

/// Whether the file at `path` is JSON by its name, which is what the agents' settings files are (`settings.json`, `hooks.json`, `.claude.json`).
fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// The number of a JSON text (the digits as the file has them) that would not come back as it is when the text is read and written again here, if there is one; strings are not looked in. The
/// reader keeps a number as an `i64`, a `u64` or an `f64` and writes it from there (`serde_json` is not built with `arbitrary_precision`), so an integer of more than 19 digits would be written
/// `1.2345678901234568e29` and a decimal of more than 17 digits with its last ones changed, with nothing said.
fn first_lossy_number(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut in_string = false;
    while at < bytes.len() {
        let byte = bytes[at];
        if in_string {
            match byte {
                b'\\' => at += 1,
                b'"' => in_string = false,
                _ => {}
            }
            at += 1;
            continue;
        }
        match byte {
            b'"' => {
                in_string = true;
                at += 1;
            }
            b'-' | b'0'..=b'9' => {
                let end = at + bytes[at..].iter().take_while(|byte| matches!(**byte, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')).count();
                let token = &text[at..end];
                if !number_is_kept(token) {
                    return Some(token.to_string());
                }
                at = end;
            }
            _ => at += 1,
        }
    }
    None
}

/// Whether a number of a JSON text, as the file has it, is written back with the same value and the same kind: an integer that an `i64` or a `u64` holds, or a decimal whose digits are the digits
/// of the `f64` it is read as (`decimal_of`).
fn number_is_kept(token: &str) -> bool {
    if !token.contains(['.', 'e', 'E']) {
        return token.parse::<i64>().is_ok() || token.parse::<u64>().is_ok();
    }
    let Ok(value) = token.parse::<f64>() else { return false };
    let Some(written) = serde_json::Number::from_f64(value) else { return false };
    decimal_of(token).is_some_and(|read| decimal_of(&written.to_string()) == Some(read))
}

/// A JSON number as its sign, its digits with no zero at either end, and the power of ten they are multiplied by: two spellings of one value come out the same (`1.5e3` and `1500.0`), and
/// zero has no sign.
fn decimal_of(token: &str) -> Option<(bool, String, i64)> {
    let (negative, rest) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let (mantissa, power) = match rest.split_once(['e', 'E']) {
        Some((mantissa, power)) => (mantissa, power.parse::<i64>().ok()?),
        None => (rest, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let power = power - i64::try_from(fraction.len()).ok()?;
    let from_first = digits.trim_start_matches('0');
    let kept = from_first.trim_end_matches('0');
    if kept.is_empty() {
        return Some((false, String::new(), 0));
    }
    Some((negative, kept.to_string(), power + i64::try_from(from_first.len() - kept.len()).ok()?))
}

fn rewrite_with(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    keep: Backup,
) -> Result<Wrote, String> {
    rewrite_pausing(path, edit, keep, &mut || {})
}

/// `rewrite_with`, and `copied` is what is done once the copy beside the file is made and before the file is looked at for the last time: nothing in the program, and in a test the agent
/// that saves its own settings at that moment.
fn rewrite_pausing(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    keep: Backup,
    copied: &mut dyn FnMut(),
) -> Result<Wrote, String> {
    rewrite_staging(path, edit, keep, copied, None)
}

/// `rewrite_keeping_first` for a caller that puts something of its own in place before the file is, and has to give it back when the file is not: the record that a settings transfer keeps of how to take itself back,
/// which takes the place of the record of the transfer before it. `staged` is made last, once the new file is whole on the disk, the copy beside the file is kept and the file has been looked at for the last time, and
/// it is given the text that is about to take the file's place. Every refusal that is known before the replacement (a file that is read only, a disk that fills, a folder where the copy is kept, a file that moved) therefore
/// comes before it, and what it puts in place is never put in place for a change that was known to be refused. What it refuses is said after the name of the file, as what `edit` refuses is, and leaves the file and the copy as
/// they were. The file is looked at once more after it. What is refused after it (a program that holds the file longer than it is waited for) is the caller's to give back: the step was made. It runs under the same turn as
/// `edit`, and for a file that is not there as for one that is.
///
/// Only a test asks for it until a settings transfer does (an item that only tests call stands behind `cfg(test)`: `dead_rules`), and the transfer that asks takes that attribute off.
#[cfg(test)]
pub fn rewrite_keeping_first_staged(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    staged: impl FnOnce(&str) -> Result<(), String>,
) -> Result<Wrote, String> {
    let mut staged = Some(staged);
    rewrite_staging(path, edit, Backup::First, &mut || {}, Some(&mut |after: &str| staged.take().map_or(Ok(()), |staged| staged(after))))
}

/// `rewrite_pausing`, and `staged` is the caller's own step before the file is replaced (`rewrite_keeping_first_staged`), given the text that takes the file's place.
fn rewrite_staging(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    keep: Backup,
    copied: &mut dyn FnMut(),
    staged: Option<&mut dyn FnMut(&str) -> Result<(), String>>,
) -> Result<Wrote, String> {
    // A device is no file: refused before a turn is taken (a lock is made in its folder) or anything is read from it.
    if is_a_device_without_metadata(path) {
        return Err(tr_f!("{path} is not a file, so nothing is written to it", path = path.display()));
    }
    let target = target_of(path)?;
    let _held = hold(&target);
    let before = match crate::os_fs::read_their_text(&target) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !crate::io_words::through_a_file(path) => None,
        Err(error) => return Err(crate::io_words::cannot_at("read", path, &error)),
    };
    let Some(after) = edit(before.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))? else {
        return Ok(Wrote::Nothing);
    };
    // The text that was read is written again from what was made of it, and a number that is not kept in that is not the person's number any more: the file is left as it is.
    if is_json(path)
        && let Some(number) = before.as_deref().and_then(first_lossy_number)
    {
        return Err(tr_f!(
            "{path} has a number that cannot be written back as it is ({number}), so nothing was changed; make it a string, or give it fewer digits, then try again",
            path = path.display(),
            number = number
        ));
    }
    refuse_read_only(path, &target)?;
    // Whatever fails below, the file that was there is still as it was: the new one is made beside it and takes its place last.
    let io_at = |at: &Path, error: std::io::Error| format!("{}; nothing was changed", crate::io_words::cannot("write", at.display(), &error));
    let io = |error: std::io::Error| io_at(path, error);
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(|error| io(crate::atomic_file::folder_cause(folder, error)))?;
    }
    // A name of its own for each write, as the shared writer has (`atomic_file::staging_beside`): a writer that goes on with no turn (its
    // wait is over, or the folder cannot be locked) is in the folder with another, and one name for both let each take the other's new
    // file away or put it in place: a change said to be written was not, and one said not to be written was.
    crate::atomic_file::clean_after_crashes(&target);
    let staging = crate::atomic_file::staging_beside(&target);
    // The new file is on the disk before it takes the old one's place: a rename that came first and a power cut after it leave an
    // empty file where the settings were.
    let written = staging_file(&staging, &target).and_then(|mut file| {
        use std::io::Write as _;
        file.write_all(after.as_bytes())?;
        #[cfg(test)]
        crate::atomic_file::kit::cut_here(&mut file)?;
        file.sync_all()
    });
    // The last steps: a last look at the file, the copy of it as it is, and the new file in its place, which `replacement::replace` makes through `OnDisk`. A step that is refused leaves the file as it was and the copy that was
    // beside it at its own name; where that cannot be done (a program holds the file for the replacement and the copy for the put-back) the older copy stays under a second name, and the words say where.
    let backup = backup_path(&target);
    let job = replacement::Replacing { path, target: &target, staging: &staging, backup: &backup, before: before.as_deref(), each: keep == Backup::Each };
    let mut step = staged.map(|staged| {
        let after = after.as_str();
        move || staged(after).map_err(|problem| format!("{} {problem}", path.display()))
    });
    let step = step.as_mut().map(|step| step as &mut dyn FnMut() -> Result<(), String>);
    let done = written.map_err(io).and_then(|()| replacement::replace(&OnDisk, &job, &io_at, copied, step).map_err(told));
    if done.is_err() {
        // A program that holds the new file (a virus scanner on Windows) keeps it from being taken away: it is asked for again at the next write.
        crate::atomic_file::take_away(&staging);
    }
    done.map(|backup| Wrote::Changed { backup })
}

/// What a change that was refused says: the refusal as it was said, and where the older copy of the file is when it is not at its own name (`replacement::Failed`).
fn told(failed: replacement::Failed) -> String {
    let Some(left) = failed.left else { return failed.words };
    let place = left.place.display();
    match left.why {
        Some(why) => format!(
            "{}. The older copy of the file that this try had to write over could not be put back ({}); it is kept whole at {place}.",
            failed.words,
            crate::io_words::why(&why)
        ),
        None => format!("{}. The older copy of the file that this try had to write over stays at {place}, for the copy beside the file is another change's.", failed.words),
    }
}

/// What the last steps of a change ask of the file system (`replacement`): the program's own, with the writers of `atomic_file` and `os_fs`.
struct OnDisk;

impl replacement::Disk for OnDisk {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn text_of(&self, path: &Path) -> Option<String> {
        crate::os_fs::read_their_text(path).ok()
    }

    fn is_taken(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok()
    }

    fn is_a_file(&self, path: &Path) -> bool {
        is_a_copy(path)
    }

    fn is_a_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn keep_copy(&self, like: &Path, copy: &Path, bytes: &[u8]) -> std::io::Result<()> {
        crate::atomic_file::keep_copy(like, copy, bytes)
    }

    fn replace(&self, staging: &Path, file: &Path) -> std::io::Result<()> {
        crate::os_fs::rename_over(staging, file)
    }

    fn take_away(&self, path: &Path) {
        replacement::remove_waiting(path);
    }
}

/// Whether the name of the copy that is kept beside a file has a file at it. A folder, a pipe or a link to a device that stands there is no copy of anything, though it is "there":
/// the copy is made over it where one can be (a pipe is taken away), and where it cannot (a folder) the change is refused, so that "as it was, it is kept in" is never said of a name
/// that holds nothing of the file.
fn is_a_copy(backup: &Path) -> bool {
    std::fs::metadata(backup).is_ok_and(|meta| meta.is_file())
}

// ---- the commands ------------------------------------------------------------------------

/// A place as a person reads it: with the home written as `~` on a Mac or Linux, and named by its folder (`%USERPROFILE%`) on Windows.
pub(crate) fn shown(path: &Path) -> String {
    crate::os_paths::shown(path)
}

/// What was done to a file, in words.
pub(crate) fn said(path: &Path, wrote: &Wrote, did: &str, nothing: &str) -> String {
    match wrote {
        Wrote::Nothing => format!("{} {nothing}", shown(path)),
        Wrote::Changed { backup: Some(backup) } => {
            format!("{did} {} (as it was, it is kept in {})", shown(path), shown(backup))
        }
        Wrote::Changed { backup: None } => format!("{did} {} (a new file)", shown(path)),
    }
}

/// What was done to an agent's settings, line by line, and what went wrong if
/// something did.
pub(crate) type Told = (Vec<String>, Option<String>);

/// The key of the agent that a word names when the word is the name of the agent's program and not its key (`cursor-agent` for `cursor`); any
/// other word as it is.
pub(crate) fn key_of_word(word: &str) -> &str {
    crate::vendors::all()
        .iter()
        .map(|vendor| vendor.spec())
        .find(|spec| spec.tui_binary == word && spec.key != word)
        .map_or(word, |spec| spec.key)
}

/// The cards that have hooks to install, in the order `cursio hooks install|uninstall|status` goes through them and says them in its usage: the
/// order the first agents had, then every other card that has hooks, in the order of the registry.
fn hooked_cards() -> Vec<&'static crate::vendors::VendorSpec> {
    const ORDER: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "dsh"];
    crate::vendors::views::ordered(crate::vendors::all(), ORDER, |spec| spec.hooks.is_some(), |vendor| vendor.spec())
}

/// `cursio hooks install|uninstall|status [claude|codex|gemini|cursor|grok|droid|antigravity|pi|opencode|dsh|devin|hermes]`.
/// Without an agent named, the ones that are installed on this computer.
pub fn command(verb: &str, args: &[String]) -> i32 {
    let which = args.iter().find(|arg| !arg.starts_with('-')).map(String::as_str);
    // Cursor is also called by the name of its program.
    let which = which.map(key_of_word);
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    // The limits of Claude Code are a setting of their own, not one of the hooks: `--usage` is never implied.
    if flag("--usage") {
        return usage_flag(verb, args, which);
    }
    // So is the extension that hands a Thread the parts of omp's context: put in only when it is asked for by name, and shown first by `--dry-run`.
    if flag("--context") {
        return context_flag(verb, args, which);
    }
    let (dry, trust) = (flag("--dry-run"), !flag("--no-trust"));
    let known = |arg: &str| arg == "--dry-run" || (arg == "--no-trust" && verb == "install");
    // omp is not in the usage: it has no hooks to be given, which is said if it is named, with the one optional thing that it can be given (`--context`, above).
    let understood = which.is_none_or(|word| {
        crate::hooks::card_named(word).is_some_and(|spec| spec.hooks.is_some() || spec.first_screen.tells_by_itself)
    });
    // One agent at a time: a second word is none that is understood, and the first agent was done with nothing said of it (`hooks install claude codex` set up Claude Code only).
    let named = args.iter().filter(|arg| !arg.starts_with('-')).count();
    if !understood || named > 1 || args.iter().any(|arg| arg.starts_with('-') && !known(arg)) {
        let flags = match verb {
            "status" => "",
            "install" => " [--dry-run] [--no-trust]",
            _ => " [--dry-run]",
        };
        let keys: Vec<&str> = hooked_cards().iter().map(|spec| spec.key).collect();
        eprintln!("usage: cursio hooks {verb} [{}]{flags}", keys.join("|"));
        return 2;
    }
    let mut failed = false;
    for spec in hooked_cards() {
        if which.is_some_and(|wanted| wanted != spec.key) {
            continue;
        }
        let Some(hooks) = spec.hooks else { continue };
        let name = spec.display_name;
        let folder = hooks.folder();
        // An agent that was not asked for by name, and is not here, is not
        // given a file to be created. (Cursor's folder is the editor's too:
        // there it is the program that says whether the agent is here.)
        if which.is_none() {
            let program = spec.first_screen.needs_its_program.then(|| {
                (spec.tui_binary, crate::agents::installed(&[spec.tui_binary], &crate::agents::search_dirs()).contains(spec.tui_binary))
            });
            if let Some(words) = not_here(name, &shown(&folder), folder.exists(), program) {
                println!("{words}");
                continue;
            }
        }
        let (lines, problem) = hooks.install_or_remove(verb, dry, trust);
        let lines = if writes_the_hook_line(spec.key) { with_pane_note(verb, dry, lines, &silent_places()) } else { lines };
        failed |= tell(name, lines, problem);
    }
    if let Some(word) = which
        && crate::hooks::card_named(word).is_some_and(|spec| spec.hooks.is_none() && spec.first_screen.tells_by_itself)
    {
        println!("{word}: `{verb}` has no hooks to work on: {word} tells Cursio how it is by itself, in a pane of Cursio");
        // The one thing that omp can be given is its own and optional, and a plain `install` never puts it in: a person who has not seen the flag is told it here.
        if word == "omp" {
            println!("{}", crate::plugins::omp_context::optional_words(Some(verb)));
        }
    }
    i32::from(failed)
}

/// What `cursio hooks` says of an agent that it leaves alone because it is not here, or none when it is. An agent is here when its folder is, and, where the
/// folder is another program's too (Cursor's is the editor's) and the card asks for the agent's own program (`program`: its name, and whether it is found), when
/// that is too. `folder` is as a person is told it. What is said is what is not there: the folder when it is not, and when it is, the program (the folder of
/// Cursor Agent is there for a person who has the editor and not the agent, and `.cursor does not exist` was not true of them).
fn not_here(name: &str, folder: &str, folder_is_there: bool, program: Option<(&str, bool)>) -> Option<String> {
    match (folder_is_there, program) {
        (false, _) => Some(format!("{name}: not found ({folder} does not exist)")),
        (true, Some((binary, false))) => Some(format!("{name}: not found ({binary} is not on this computer)")),
        (true, _) => None,
    }
}

/// What `cursio hooks install` (or `uninstall`) comes to for one agent, for the
/// window to do on a click: what was said of it, line by line, and what went
/// wrong if something did. An agent that is named is given its file even if it
/// has not been used here yet.
pub fn change_for(verb: &str, agent: &str) -> (Vec<String>, Option<String>) {
    let key = key_of_word(agent);
    match crate::vendors::by_key(key).and_then(|v| v.spec().hooks) {
        Some(hooks) => {
            let (lines, problem) = hooks.install_or_remove(verb, false, true);
            (if writes_the_hook_line(key) { with_pane_note(verb, false, lines, &silent_places()) } else { lines }, problem)
        }
        None => (Vec::new(), Some(format!("{agent} has nothing to {verb}"))),
    }
}

/// What `change_for` would come to, said and not done: the lines of a dry run, for the window to show before a click that takes Cursio out.
pub fn would_change_for(verb: &str, agent: &str) -> (Vec<String>, Option<String>) {
    match crate::vendors::by_key(key_of_word(agent)).and_then(|v| v.spec().hooks) {
        Some(hooks) => hooks.install_or_remove(verb, true, true),
        None => (Vec::new(), Some(format!("{agent} has nothing to {verb}"))),
    }
}

/// What the line that says that the hooks are in (`added Cursio's hooks to ...`, `... already has Cursio's hooks`, `installed in ...`) says besides, where the line that is written
/// for the agent is for panes only: a character in the place of this program or of the server's socket is one that a shell reads by its own rules (`hooks::silent_places`, which
/// `cursio doctor` reads too). The settings are written all the same and the hooks work in a pane of Cursio, but an agent that is started outside one is told nothing by them, and the
/// person was told that they were added.
const FOR_PANES_ONLY: &str = "for panes only: a character of the path cannot be written in the line";

/// `lines`, as `verb` came to them, with `FOR_PANES_ONLY` at the end of the first that says the hooks are in, where `silent` (the places that the line is not written with) has
/// one. A dry run says what would be changed and not what was written, taking the hooks out says they are gone, and a line that says they are not all there says that.
fn with_pane_note(verb: &str, dry: bool, mut lines: Vec<String>, silent: &[String]) -> Vec<String> {
    if silent.is_empty() || dry || !matches!(verb, "install" | "status") {
        return lines;
    }
    let says_they_are_in = |line: &str| line.starts_with(ADDED) || line.starts_with("installed in ") || line.contains(HAS);
    if let Some(line) = lines.iter_mut().find(|line| says_they_are_in(line)) {
        line.push_str("; ");
        line.push_str(FOR_PANES_ONLY);
    }
    lines
}

/// The places that make the line of a hook for panes only on this computer, none where the line is whole. Only Windows has them to tell (a Mac or a Linux writes the line with a
/// quote of its own, whatever the places have in them).
fn silent_places() -> Vec<String> {
    #[cfg(windows)]
    {
        crate::hooks::silent_places()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Whether what is written for the agent `key` is the line of a hook that a shell runs, and not a plugin or an extension that the agent loads (pi, OpenCode and dsh) or a line
/// that is split into words and run with no shell (Hermes: `hermes_hooks.rs`): only the line for a shell has places in it that a shell reads.
fn writes_the_hook_line(key: &str) -> bool {
    !matches!(key, "pi" | "opencode" | "dsh" | "hermes")
}

/// What was done to an agent, as it is said; whether something went wrong.
fn tell(name: &str, lines: Vec<String>, problem: Option<String>) -> bool {
    for line in lines {
        println!("{name}: {line}");
    }
    if let Some(problem) = problem {
        eprintln!("cursio: {name}: {problem}");
        return true;
    }
    false
}

/// What was done to a file, as the settings of an agent have it done.
pub(crate) enum Done {
    Told(String),
    Wrote(Wrote),
    /// What would be done, as the lines of the file before and after; none
    /// when it would be left as it is.
    Would(Option<(usize, usize)>),
}

impl Done {
    /// Whether nothing was, or would have been, changed.
    pub(crate) fn nothing(&self) -> bool {
        matches!(self, Done::Wrote(Wrote::Nothing) | Done::Would(None))
    }

    /// In words, for the file it was done to.
    pub(crate) fn says(&self, path: &Path, did: &str, nothing: &str) -> String {
        match self {
            Done::Told(text) => text.clone(),
            Done::Wrote(wrote) => said(path, wrote, did, nothing),
            Done::Would(Some((before, after))) => {
                // The verb stands by the count before it: `1 line becomes 3`, `3 lines become 12`.
                let (lines, turns) = if *before == 1 { ("line", "becomes") } else { ("lines", "become") };
                format!("would change {}: {before} {lines} {turns} {after} (nothing was written)", shown(path))
            }
            Done::Would(None) => format!("would change {}: nothing, it is as wanted", shown(path)),
        }
    }
}

/// Only the tests of the writers ask for this one (`agent_files_tests/dry_run_tests.rs`, `install/words_tests.rs`): the app's own writers pick `change_with` or `change_keeping_first`.
#[cfg(test)]
pub(crate) fn change(
    path: &Path,
    dry: bool,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Done, String> {
    change_with(path, dry, Backup::Each, edit)
}

/// `change` for the hooks that an agent reads from a JSON file (`json_command`): the copy that stays beside the file is the file as the person had it before Cursio first
/// changed it, and it stays through the uninstall that follows and the install after that. The hooks are written in Cursio's own layout (two spaces, line feeds, no mark), so the
/// copy is the one place where the person's layout (the mark, the line ends and the tabs of a Windows editor, an empty `hooks` object) is kept.
pub(crate) fn change_keeping_first(
    path: &Path,
    dry: bool,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Done, String> {
    change_with(path, dry, Backup::First, edit)
}

fn change_with(
    path: &Path,
    dry: bool,
    keep: Backup,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Done, String> {
    if dry {
        // The refusals of the real run, so that "would change" is never said of a file that the real run will not touch.
        let target = target_of(path)?;
        let before = match crate::os_fs::read_their_text(&target) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !crate::io_words::through_a_file(path) => None,
            Err(error) => return Err(crate::io_words::cannot_at("read", path, &error)),
        };
        let after = edit(before.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
        if after.is_some() {
            refuse_read_only(path, &target)?;
        }
        return Ok(Done::Would(
            after.map(|after| (before.as_deref().map_or(0, |text| text.lines().count()), after.lines().count())),
        ));
    }
    rewrite_with(path, edit, keep).map(Done::Wrote)
}

pub(crate) fn read_for_status(path: &Path) -> Result<Option<String>, String> {
    match crate::os_fs::read_their_text(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !crate::io_words::through_a_file(path) => Ok(None),
        Err(error) => Err(crate::io_words::cannot_at("read", path, &error)),
    }
}

/// What the verb comes to for an agent whose hooks are in one JSON file: what
/// is said of the file, or what went wrong.
pub(crate) fn json_command(
    path: &Path,
    verb: &str,
    dry: bool,
    status: impl FnOnce(&Path) -> Result<Done, String>,
    add: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    remove: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Told {
    let done = match verb {
        "status" => status(path),
        "install" => change_keeping_first(path, dry, add),
        _ => change_keeping_first(path, dry, remove),
    };
    let (did, nothing) = words_of(verb);
    match done {
        Ok(done) => (vec![done.says(path, did, nothing)], None),
        Err(problem) => (Vec::new(), Some(problem)),
    }
}

pub(crate) const ADDED: &str = "added Cursio's hooks to";
pub(crate) const HAS: &str = "already has Cursio's hooks";
pub(crate) const TOOK: &str = "took Cursio's hooks out of";
pub(crate) const HAS_NONE: &str = "has none of Cursio's hooks";

/// What is said of a file that was changed, and of one that was not, by the
/// verb that changed it (or would have: `status` says it itself).
pub(crate) fn words_of(verb: &str) -> (&'static str, &'static str) {
    if verb == "install" { (ADDED, HAS) } else { (TOOK, HAS_NONE) }
}

// ---- how an agent stands, without printing -------------------------------------------

/// How an agent stands with Cursio's hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hooked {
    /// Its folder is not on this computer.
    NotHere,
    /// None of Cursio's hooks are in its settings.
    No,
    /// Some of them are (`have` of `total`).
    Partly(usize, usize),
    /// Codex has them, and has not been told to trust so many of them, which
    /// it does not run until it is.
    Untrusted(usize),
    Yes,
    /// What is there is an older Cursio's extension (of pi or OpenCode).
    Old,
    /// The settings cannot be read; what is wrong with them.
    Unreadable(String),
}

/// Whether Claude Code (`"claude"`) or Codex has Cursio's hooks, and where
/// they are, as it is shown. Changes nothing.
pub fn hooked(agent: &str) -> (Hooked, String) {
    // An agent whose hooks run `cursio hook` is asked as its card says; any other word is asked as Codex was, as it always was.
    let key = if crate::hooks::runs_hook_command(agent).is_some() { agent } else { "codex" };
    crate::vendors::by_key(key)
        .and_then(|v| v.spec().hooks)
        .map_or((Hooked::NotHere, String::new()), |h| h.is_installed())
}

/// How `agent` stands with Cursio's hooks inside `folder`, without changing anything.
pub fn hooked_in_folder(agent: &str, folder: &Path) -> (Hooked, String) {
    hooked_in(agent, folder)
}

/// Installs or uninstalls Cursio's hooks for `agent` inside `folder`, backing up any existing settings file.
pub fn change_in_folder(verb: &str, agent: &str, folder: &Path) -> (Vec<String>, Option<String>) {
    let key = key_of_word(agent);
    match crate::hooks::runs_hook_command(key).and_then(|spec| spec.hooks) {
        Some(hooks) => {
            let (lines, problem) = hooks.install_or_remove_in(folder, verb, false, true);
            (if writes_the_hook_line(key) { with_pane_note(verb, false, lines, &silent_places()) } else { lines }, problem)
        }
        None => (Vec::new(), Some(format!("{key} has nothing to {verb}"))),
    }
}

/// What `change_in_folder` would come to, said and not done.
pub fn would_change_in_folder(verb: &str, agent: &str, folder: &Path) -> (Vec<String>, Option<String>) {
    let key = key_of_word(agent);
    match crate::hooks::runs_hook_command(key).and_then(|spec| spec.hooks) {
        Some(hooks) => hooks.install_or_remove_in(folder, verb, true, true),
        None => (Vec::new(), Some(format!("{key} has nothing to {verb}"))),
    }
}

pub(crate) fn hooked_in(agent: &str, folder: &Path) -> (Hooked, String) {
    let key = if crate::hooks::runs_hook_command(agent).is_some() { agent } else { "codex" };
    crate::vendors::by_key(key)
        .and_then(|v| v.spec().hooks)
        .map_or((Hooked::NotHere, String::new()), |h| h.is_installed_in(folder))
}

pub(crate) fn status_json(
    path: &Path,
    word: &str,
    total: &usize,
    has: impl FnOnce(Option<&str>) -> Result<Vec<&'static str>, String>,
) -> Result<Done, String> {
    let text = read_for_status(path)?;
    let have = has(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
    Ok(Done::Told(match have.len() {
        0 => format!("no hooks in {}", shown(path)),
        n if n == *total => format!("installed in {}", shown(path)),
        _ => format!("only some hooks in {} ({}); `cursio hooks install {word}` adds the rest", shown(path), have.join(", ")),
    }))
}

// ---- Claude Code's limits ------------------------------------------------------------------
//
// Claude Code tells how much of its 5-hour and weekly limits is used to one program only: the status line, on its
// standard input. So that Cursio can show them, `cursio hooks install claude --usage` has Claude Code run `cursio
// statusline` there, which keeps what it is told and runs the status line that the user had inside it, printing what
// that prints. The status line as it was is set aside in a file of Cursio's, and `uninstall` puts it back.

/// How the settings of Claude Code have its status line.
#[derive(Debug, PartialEq)]
enum Line {
    /// There is none.
    Nothing,
    /// Cursio's (`cursio statusline`).
    Cursio,
    /// The user's own: the `statusLine` as it is.
    Own(Value),
}

fn line_of(settings: &Map<String, Value>) -> Line {
    match settings.get("statusLine") {
        None => Line::Nothing,
        Some(line) if line.get("command").and_then(Value::as_str).is_some_and(limits::is_ours) => Line::Cursio,
        Some(line) => Line::Own(line.clone()),
    }
}

fn usage_line(text: Option<&str>) -> Result<Line, String> {
    Ok(line_of(&parse_json(text)?))
}

/// The command of a status line, for a line that says it.
fn command_of(line: &Value) -> String {
    line.get("command").and_then(Value::as_str).map_or_else(|| "which is not a command".to_string(), |command| format!("`{command}`"))
}

/// The command that has Claude Code run Cursio's status line, for the program of Cursio at `program`: quoted for the
/// shell when it has to be.
fn statusline_for(program: &str) -> String {
    let plain = !program.is_empty() && program.chars().all(|ch| ch.is_ascii_alphanumeric() || "/._-+@%:=,".contains(ch));
    if plain { format!("{program} statusline") } else { format!("'{}' statusline", program.replace('\'', r"'\''")) }
}

/// The settings with Cursio's status line in them, and the status line of the user's that it takes the place of (to be
/// set aside: it is run inside Cursio's, and put back by `usage_remove`). `None` when Cursio's is there already. What
/// else the user set for their status line (its `padding`) stays, so that it looks as it did.
pub(crate) fn usage_add(text: Option<&str>, program: &str) -> Result<Option<(String, Option<Value>)>, String> {
    let mut settings = parse_json(text)?;
    let ours = statusline_for(program);
    // A status line that Cursio does not know for its own would be run inside itself.
    if !limits::is_ours(&ours) {
        return Err(format!("cannot be given Cursio's status line, which is known by the program being called cursio ({program} is not)"));
    }
    let kept = match line_of(&settings) {
        Line::Cursio => return Ok(None),
        Line::Nothing => None,
        Line::Own(line) => {
            let command = line.get("command").and_then(Value::as_str).is_some_and(|command| !command.trim().is_empty());
            if !command || line.get("type").and_then(Value::as_str).is_some_and(|kind| kind != "command") {
                return Err("has a status line that is not a command, which Cursio could not run inside its own: it is left as it is".to_string());
            }
            Some(line)
        }
    };
    let mut line = kept.clone().unwrap_or_else(|| json!({}));
    line["type"] = json!("command");
    line["command"] = json!(ours);
    settings.insert("statusLine".to_string(), line);
    Ok(Some((pretty(settings), kept)))
}

/// The settings with the status line of the user's where Cursio's is (given by `kept`, which is asked only then), or with
/// none if they had none, and what was put back. `None` when Cursio's is not what they have.
pub(crate) fn usage_remove(
    text: Option<&str>,
    kept: impl FnOnce() -> Result<Option<Value>, String>,
) -> Result<Option<(String, Option<Value>)>, String> {
    let mut settings = parse_json(text)?;
    if line_of(&settings) != Line::Cursio {
        return Ok(None);
    }
    let line = kept()?;
    match &line {
        Some(line) => {
            settings.insert("statusLine".to_string(), line.clone());
        }
        None => {
            settings.shift_remove("statusLine");
        }
    }
    Ok(Some((pretty(settings), line)))
}

/// The status line of the user's that was set aside, if one was.
fn kept_line(original: &Path) -> Result<Option<Value>, String> {
    match crate::os_fs::read_their_text(original) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| {
                format!("cannot put your status line back: what was set aside in {} is not valid JSON ({})", shown(original), crate::io_words::json_place(&error))
            }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !crate::io_words::through_a_file(original) => Ok(None),
        Err(error) => Err(format!("cannot read {}: {}", shown(original), crate::io_words::why_at(original, &error))),
    }
}

/// Sets the status line of the user's aside (and no file at all when there is none, so that one from before is not run).
fn keep_line(original: &Path, line: Option<&Value>) -> Result<(), String> {
    let io = |error: std::io::Error| crate::io_words::cannot("write", shown(original), &error);
    match line {
        Some(line) => limits::write_private(original, &format!("{}\n", serde_json::to_string_pretty(line).unwrap_or_default())).map_err(io),
        None => match std::fs::remove_file(original) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io(error)),
            _ => Ok(()),
        },
    }
}

fn usage_status(path: &Path, original: &Path) -> Result<String, String> {
    let text = read_for_status(path)?;
    let line = usage_line(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
    Ok(match line {
        Line::Cursio => {
            let inside = match kept_line(original) {
                Ok(Some(line)) => format!("; yours runs inside it: {}", command_of(&line)),
                Ok(None) => "; you had no status line of your own".to_string(),
                Err(problem) => format!("; {problem}"),
            };
            format!("Cursio's status line is in {}, and Cursio shows Claude Code's limits{inside}", shown(path))
        }
        Line::Own(line) => format!(
            "the status line in {} is your own ({}): Cursio does not show Claude Code's limits; \
             `cursio hooks install claude --usage` has Cursio's run it, and yours inside it",
            shown(path),
            command_of(&line)
        ),
        Line::Nothing => format!(
            "no status line in {}: Cursio does not show Claude Code's limits; `cursio hooks install claude --usage` sets one",
            shown(path)
        ),
    })
}

/// What the verb comes to for the status line of Claude Code's settings in `path`, with the status line of the user's set
/// aside in `original`, and `program` for Cursio's.
pub(crate) fn usage_command_at(path: &Path, original: &Path, program: &str, verb: &str, dry: bool) -> Told {
    let problem = |problem: String| (Vec::new(), Some(problem));
    match verb {
        "status" => usage_status(path, original).map_or_else(problem, |line| (vec![line], None)),
        "install" => {
            let mut set_aside = None;
            // The copy beside the settings is the file as the person had it before Cursio first changed it, which the hooks keep through every later change (`change_keeping_first`):
            // the status line is in the same file and shares that copy's name, and one that was made again at every change (b4549) held the file as the hooks had left it.
            let done = change_keeping_first(path, dry, |text| {
                let Some((after, kept)) = usage_add(text, program)? else { return Ok(None) };
                // Set aside before the settings change: if that fails, they are as they were.
                if !dry {
                    keep_line(original, kept.as_ref())?;
                }
                set_aside = Some(kept);
                Ok(Some(after))
            });
            match done {
                Err(wrong) => problem(wrong),
                Ok(done) => {
                    let nothing = "already has Cursio's status line, which shows Claude Code's limits";
                    let mut lines = vec![done.says(path, "set Cursio's status line, which shows Claude Code's limits, in", nothing)];
                    if let Some(kept) = set_aside {
                        lines.push(match kept {
                            Some(line) => format!(
                                "yours, {}, runs inside it and shows what it showed; `cursio hooks uninstall claude --usage` puts it back",
                                command_of(&line)
                            ),
                            None => "it shows one short line of the limits (5h 24% \u{b7} 7d 41%); `cursio hooks uninstall claude --usage` takes it out"
                                .to_string(),
                        });
                    }
                    (lines, None)
                }
            }
        }
        _ => {
            let mut put_back = None;
            let done = change_keeping_first(path, dry, |text| {
                Ok(usage_remove(text, || kept_line(original))?.map(|(after, line)| {
                    put_back = Some(line);
                    after
                }))
            });
            // What was set aside is of no use once the settings no longer have Cursio's status line.
            if done.is_ok() && !dry {
                let _ = std::fs::remove_file(original);
            }
            match done {
                Err(wrong) => problem(wrong),
                Ok(done) => {
                    let mut lines = vec![done.says(path, "took Cursio's status line out of", "has no status line of Cursio's")];
                    if let Some(line) = put_back {
                        lines.push(match line {
                            Some(line) => format!("yours, {}, is back as it was", command_of(&line)),
                            None => "you had none before it, and have none now".to_string(),
                        });
                    }
                    (lines, None)
                }
            }
        }
    }
}

/// What a Windows install keeps beside the folders of its builds (`win_install::LAUNCHER` and `win_install::CURRENT`) and the program in each folder
/// (`win_install::EXE`). `win_install` is the window's and this place is every build's, so the three names are written here too, and a test says
/// that they are the install's.
const LAUNCHER: &str = "cursio.cmd";
const POINTER: &str = "current";
const BUILD_FILE: &str = "cursio.exe";

/// The program that Claude Code's status line is to run, for the Cursio that runs as `exe`. A Computer that Cursio updated runs
/// `~/.cursio/bin/cursio-<build>` (Linux tells a program the file that the link `current` points at, not the link), and the updates after
/// it take that file away; a line that named it would fail one day, and every later `install` would still take it for Cursio's own
/// (`Line::Cursio`, "already has") and not mend it. So when `exe` is the file of a build (`remote_update::is_cursio_program`, not the
/// bare `cursio`) and `current` beside it, in the folder an update makes (`remote_update::CURRENT`, which `limits::is_ours` knows by
/// that path), points at it, the link is what is written: it names whichever build is run. Anything else is written as it is: the
/// `cursio` of an app or of a cargo build, a build that `current` does not name, a folder that no update made, and the link itself, which
/// is what `exe` is on a Mac Computer (`current_exe` does not follow it there). That is why this place asks the NAME rule and not
/// `remote_update::is_cursio_path`: the link is the stable name already, and it is no file of a build to be put in the place of.
///
/// A Windows install has no link. It runs the file `cursio.exe` of a folder of its own for each build, which is what `exe` is whoever started it
/// (`current_exe` is the file even when the launcher did), an update takes the folders of the old builds away, and what stays is the launcher
/// beside them (`launcher_of`).
pub(crate) fn stable_program(exe: &Path) -> PathBuf {
    let as_is = || exe.to_path_buf();
    let Some(name) = exe.file_name().map(|name| name.to_string_lossy()) else { return as_is() };
    if name.eq_ignore_ascii_case(BUILD_FILE) {
        return launcher_of(exe).unwrap_or_else(as_is);
    }
    if name == "cursio" || !crate::remote_update::is_cursio_program(&name) {
        return as_is();
    }
    let Some(current) = exe.parent().map(|dir| dir.join("current")) else { return as_is() };
    // A link that is not there, or is a file of its own, or points elsewhere, does not name `exe`.
    let names_exe = current.ends_with(crate::remote_update::CURRENT)
        && crate::os_fs::canonical(&current).ok().is_some_and(|link| crate::os_fs::canonical(exe).is_ok_and(|file| link == file));
    if names_exe { current } else { as_is() }
}

/// The launcher of the Windows install that `exe` (`<root>\<build>\cursio.exe`) is the program of: the `cursio.cmd` in `<root>`, when the file `current` there names the
/// folder of `exe`. The launcher runs the build that `current` names, so it is the stable name of `exe` only for that build; a program of another build (it began before an
/// update) is written as it is, as is a launcher that is not there and a `current` that names nothing. `current` is read as the launcher reads it: its first line, past the
/// mark of a text saved as UTF-8 with one, and a folder is the same folder in either case.
fn launcher_of(exe: &Path) -> Option<PathBuf> {
    let build = exe.parent()?;
    let launcher = build.parent()?.join(LAUNCHER);
    let pointer = std::fs::read(launcher.with_file_name(POINTER)).ok()?;
    let pointer = String::from_utf8_lossy(&pointer);
    let named = pointer.trim_start_matches('\u{feff}').lines().next()?.trim();
    (!named.is_empty() && named.eq_ignore_ascii_case(&build.file_name()?.to_string_lossy()) && launcher.is_file()).then_some(launcher)
}

/// The same for the settings of Claude Code on this computer, with the program that is running as Cursio's.
fn usage_command(verb: &str, dry: bool) -> Told {
    let program = match std::env::current_exe() {
        Ok(program) => stable_program(&program).display().to_string(),
        Err(error) if verb == "install" => return (Vec::new(), Some(format!("cannot tell where Cursio is: {}", crate::io_words::why(&error)))),
        Err(_) => String::new(),
    };
    usage_command_at(&claude_path(), &limits::usage_dir().join(limits::ORIGINAL_FILE), &program, verb, dry)
}

/// `cursio hooks install|uninstall|status claude --usage [--dry-run]`.
fn usage_flag(verb: &str, args: &[String], which: Option<&str>) -> i32 {
    let fine = args.iter().all(|arg| matches!(arg.as_str(), "claude" | "--usage" | "--dry-run"));
    if which != Some("claude") || !fine {
        let flags = if verb == "status" { "" } else { " [--dry-run]" };
        eprintln!("usage: cursio hooks {verb} claude --usage{flags}");
        return 2;
    }
    let (lines, problem) = usage_command(verb, args.iter().any(|arg| arg == "--dry-run"));
    i32::from(tell("Claude Code", lines, problem))
}

/// `cursio hooks install|uninstall|status omp --context [--dry-run]`.
fn context_flag(verb: &str, args: &[String], which: Option<&str>) -> i32 {
    let fine = args.iter().all(|arg| matches!(arg.as_str(), "omp" | "--context" | "--dry-run"));
    if which != Some("omp") || !fine {
        let flags = if verb == "status" { "" } else { " [--dry-run]" };
        eprintln!("usage: cursio hooks {verb} omp --context{flags}");
        return 2;
    }
    let (lines, problem) = crate::plugins::omp_context::command(verb, args.iter().any(|arg| arg == "--dry-run"));
    i32::from(tell("omp", lines, problem))
}

/// Whether Claude Code's status line is Cursio's, which is what tells Cursio its limits. Changes nothing.
pub fn usage_on() -> bool {
    usage_on_at(&claude_path())
}

fn usage_on_at(path: &Path) -> bool {
    matches!(read_for_status(path).and_then(|text| usage_line(text.as_deref())), Ok(Line::Cursio))
}

/// What `cursio hooks install claude --usage` (or `uninstall`) comes to, for the window to do on a click: what was said
/// of it, line by line, and what went wrong if something did.
pub fn usage_change(verb: &str) -> (Vec<String>, Option<String>) {
    usage_command(verb, false)
}

/// How the limits of Claude Code stand here, as the line `cursio hooks look claude --usage` prints for a window on another
/// computer to read: `claude-limits`, `on` (Cursio's status line is in the settings), `off`, `own` (the user's is) or
/// `trouble` and what it is, and the file, with a tab between. Changes nothing.
pub fn usage_look() -> String {
    usage_look_at(&claude_path())
}

fn usage_look_at(path: &Path) -> String {
    let state = match read_for_status(path).and_then(|text| usage_line(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))) {
        Ok(Line::Cursio) => "on".to_string(),
        Ok(Line::Own(_)) => "own".to_string(),
        Ok(Line::Nothing) => "off".to_string(),
        Err(problem) => format!("trouble {}", problem.replace(['\t', '\n'], " ")),
    };
    format!("claude-limits\t{state}\t{}\n", shown(path))
}

#[cfg(test)]
mod files_tests;

#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod first_copy_tests;
#[cfg(test)]
mod usage_link_tests;
/// The settings files of the agents, read with a hostile eye (fix102 s3).
#[cfg(test)]
mod doors_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(all(test, windows))]
mod windows_text_tests;
/// The status line of Claude Code where the program that runs is `cursio.exe` and the launcher `cursio.cmd` stands beside the folders of the builds (b1549).
#[cfg(test)]
mod windows_usage_tests;
/// Where the config of Cursio is on Windows, and what is said of an agent that is not found (b1553).
#[cfg(test)]
mod windows_config_tests;
#[cfg(all(test, windows))]
mod disk_failure_windows_tests;
#[cfg(test)]
mod disk_failure_line_ends_tests;
#[cfg(test)]
mod hooks_first_copy_tests;
#[cfg(test)]
mod codex_first_copy_tests;
#[cfg(test)]
mod pane_note_tests;
/// The files that stand for the folders whose turn is asked for on Windows, and the sweep that takes away the ones nobody uses (b2825).
#[cfg(test)]
mod turn_files_tests;
/// The last look at a file before its new one takes its place: the agent that saves its settings while the copy beside it is made.
#[cfg(test)]
mod last_look_tests;
/// A write that a full disk cuts short at the new file or at the copy beside it, on every system: the settings that were there stay whole and nothing is left beside them.
#[cfg(test)]
mod cut_write_tests;
/// A write that is refused after the copy beside the file was made again (a program holds the file on Windows, or the agent saved it in the moment between): the copy of an earlier change stays as it was.
#[cfg(test)]
mod refused_write_tests;
/// The last steps of a change on a disk that refuses each of them, with files that are made up: a replacement and then the put-back of the older copy both refused, a stop between the copy and the rename, and
/// another writer in between. Both copies and the file stay on the disk, the refusal says where the older copy is, and the change said again goes through.
#[cfg(test)]
mod replacement_tests;
/// The step that a change makes right before its file is replaced (a settings transfer keeps how to take itself back there), on real files: every refusal that comes before the replacement leaves the way back of the transfer before
/// it whole where it is kept last, and costs it where it is kept first and a program has the new one open; a replacement that is refused after the step, a file that a program holds, and a change said again.
#[cfg(test)]
mod staged_step_tests;
/// A writer that is killed, and writers that run at once, in processes of their own: what is left of the first at the next start, and what none of the second may lose.
#[cfg(test)]
pub(crate) mod other_process_tests;
/// What a person typed in `config.toml` stays through a save: letters that are not ASCII, a key and a table that this build does not know, line ends of either kind, and a file that is broken is left as it is.
#[cfg(test)]
mod config_keeps_theirs_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_file_is_said_for_the_verb_that_changed_it() {
        // Uninstalling is not adding: the words of the one are not the other's.
        assert_eq!(words_of("install"), (ADDED, HAS));
        assert_eq!(words_of("uninstall"), (TOOK, HAS_NONE));
        let path = Path::new("/home/nobody/.claude/settings.json");
        let changed = Wrote::Changed { backup: None };
        assert!(said(path, &changed, TOOK, HAS_NONE).starts_with("took Cursio's hooks out of "));
        assert!(said(path, &Wrote::Nothing, TOOK, HAS_NONE).ends_with("has none of Cursio's hooks"));
        assert!(said(path, &changed, ADDED, HAS).starts_with("added Cursio's hooks to "));
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn the_new_file_has_the_mode_of_the_old_one_from_its_first_moment() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        let dir = folder("staging");
        let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        let target = dir.join("config.toml");
        std::fs::write(&target, "token = \"x\"\n").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
        let staging = dir.join("config.toml.cursio-new");
        // Looked at while it is still empty: nothing is written to it yet, so this is its mode for all the time that it has text.
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(file.metadata().unwrap().len(), 0);
        assert_eq!(mode_of(&staging), 0o600, "the file that is to take a mode-600 one's place is readable by others at first");
        drop(file);
        // What a crash left, at a mode that is wider, is not written into as it is.
        std::fs::write(&staging, "left").unwrap();
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o644)).unwrap();
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(mode_of(&staging), 0o600);
        assert_eq!(file.metadata().unwrap().len(), 0, "what a crash left is not kept");
        drop(file);
        // The mode is the old file's own and not what the mask of the process lets through: 664 stays 664.
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o664)).unwrap();
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(mode_of(&staging), 0o664);
        drop(file);
        // With no old file there is nothing to keep, and the file is made as any is.
        let fresh = staging_file(&dir.join("new.cursio-new"), &dir.join("new")).unwrap();
        assert_eq!(fresh.metadata().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_kept_beside_the_new_one_and_a_link_is_followed() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        use crate::os_fs::symlink;
        let dir = folder("files");
        // A new file: nothing to keep.
        let fresh = dir.join("fresh/settings.json");
        let wrote = rewrite(&fresh, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert_eq!(wrote, Wrote::Changed { backup: None });
        assert!(std::fs::read_to_string(&fresh).unwrap().contains("UserPromptSubmit"));
        // Again: nothing is written, and nothing is kept.
        let before = std::fs::metadata(&fresh).unwrap().modified().unwrap();
        let wrote = rewrite(&fresh, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert_eq!(wrote, Wrote::Nothing);
        assert_eq!(std::fs::metadata(&fresh).unwrap().modified().unwrap(), before);
        assert!(!backup_path(&fresh).exists());

        // A file that was there is kept as it was, and its permissions stay.
        let mine = dir.join("settings.json");
        std::fs::write(&mine, "{\"model\": \"opus\"}\n").unwrap();
        std::fs::set_permissions(&mine, std::fs::Permissions::from_mode(0o600)).unwrap();
        let wrote = rewrite(&mine, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        // (Where the folder is, as the system spells it.)
        let spelled = crate::os_fs::canonical(&mine).unwrap();
        assert_eq!(wrote, Wrote::Changed { backup: Some(backup_path(&spelled)) });
        assert_eq!(std::fs::read_to_string(backup_path(&mine)).unwrap(), "{\"model\": \"opus\"}\n");
        assert_eq!(std::fs::metadata(&mine).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(std::fs::read_to_string(&mine).unwrap().contains("\"model\": \"opus\""));
        // No staging file is left behind.
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(".cursio-new") || name.ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");

        // A link (a dotfiles repository) stays a link: the file it points at changes.
        let real = dir.join("dotfiles/settings.json");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "{}").unwrap();
        let link = dir.join("linked.json");
        symlink(&real, &link).unwrap();
        rewrite(&link, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains("hooks"));
        assert_eq!(std::fs::read_to_string(backup_path(&real)).unwrap(), "{}");

        // A file that cannot be understood is not touched, and not kept.
        let broken = dir.join("broken.json");
        std::fs::write(&broken, "{ nope").unwrap();
        let error = rewrite(&broken, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap_err();
        assert!(error.contains("broken.json") && error.contains("not valid JSON"), "{error}");
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), "{ nope");
        assert!(!backup_path(&broken).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- Gemini CLI, Cursor Agent and Grok ---------------------------------------------

    #[test]
    fn how_gemini_cursor_and_grok_stand_is_told_without_changing_anything() {
        type Adding = fn(Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String>;
        let cases: [(&str, &[&str], Adding); 3] = [
            ("gemini", &["settings.json"], gemini_add),
            ("cursor", &["hooks.json"], cursor_add),
            ("grok", &["hooks", "cursio.json"], grok_add),
        ];
        for (agent, parts, add) in cases {
            let dir = folder(agent);
            let path = parts.iter().fold(dir.clone(), |path, part| path.join(part));
            assert_eq!(hooked_in(agent, &dir.join("nowhere")).0, Hooked::NotHere, "{agent}");
            // Mended to the new fact (b2804): a folder of Gemini CLI's that holds no file of its own (`home_marks`: tmp, oauth_creds.json, settings.json) is not its home, for Antigravity keeps
            // its folder in the same place, so it is not here; the folders of Cursor and of Grok are, with no file in them.
            let bare = if agent == "gemini" { Hooked::NotHere } else { Hooked::No };
            assert_eq!(hooked_in(agent, &dir).0, bare, "{agent}: a folder and no file");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let (text, added) = add(None).unwrap().unwrap();
            std::fs::write(&path, &text).unwrap();
            assert_eq!(hooked_in(agent, &dir).0, Hooked::Yes, "{agent}");
            let mut value: Value = serde_json::from_str(&text).unwrap();
            value["hooks"].as_object_mut().unwrap().shift_remove(added[0]);
            std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
            assert_eq!(hooked_in(agent, &dir).0, Hooked::Partly(added.len() - 1, added.len()), "{agent}");
            std::fs::write(&path, "{ not json").unwrap();
            let (state, place) = hooked_in(agent, &dir);
            assert!(matches!(&state, Hooked::Unreadable(problem) if problem.contains("not valid JSON")), "{agent}: {state:?}");
            assert!(place.ends_with(parts.last().unwrap()), "{place}");
            // Looking left it as it was.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json", "{agent}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_verbs_set_the_three_up_and_take_them_out_in_a_folder_of_their_own() {
        let dir = folder("verbs3");
        let gemini = dir.join("gemini").join("settings.json");
        let cursor = dir.join("cursor").join("hooks.json");
        let grok = dir.join("grok").join("hooks").join("cursio.json");
        // The files he has are kept as they were beside the new ones.
        std::fs::create_dir_all(gemini.parent().unwrap()).unwrap();
        std::fs::write(&gemini, "{\n  \"ui\": {\"theme\": \"dark\"}\n}\n").unwrap();
        for (verb, dry) in [("install", true), ("status", false), ("install", false), ("status", false)] {
            for told in [gemini_command_at(&gemini, verb, dry), cursor_command_at(&cursor, verb, dry), grok_command_at(&grok, verb, dry)] {
                assert!(told.1.is_none(), "{verb}: {:?}", told.1);
                assert_eq!(told.0.len(), 1);
                assert!(!told.0[0].is_empty());
            }
            if dry {
                assert!(!cursor.exists() && !grok.exists(), "a dry run writes nothing");
            }
        }
        assert!(cursor.exists() && grok.exists());
        assert_eq!(gemini_command_at(&gemini, "status", false).0[0].split(' ').next(), Some("installed"));
        assert!(backup_path(&gemini).exists(), "the file as it was is kept");
        assert!(std::fs::read_to_string(backup_path(&gemini)).unwrap().contains("dark"));
        assert!(gemini_command_at(&gemini, "install", false).0[0].contains("already has"), "the second time is no change");
        // Taken out: his own settings stay, the file of Grok that was only ours goes.
        for told in [gemini_command_at(&gemini, "uninstall", false), cursor_command_at(&cursor, "uninstall", false), grok_command_at(&grok, "uninstall", false)] {
            assert!(told.1.is_none() && told.0[0].starts_with("took Cursio's hooks out of"), "{told:?}");
        }
        assert!(!grok.exists(), "Cursio's file is gone with what was in it");
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&gemini).unwrap()).unwrap();
        assert_eq!(kept["ui"]["theme"], "dark");
        assert!(kept.get("hooks").is_none());
        // What cannot be read is left alone, and it is said.
        std::fs::write(&cursor, "{ not json").unwrap();
        let told = cursor_command_at(&cursor, "install", false);
        assert!(told.1.is_some_and(|problem| problem.contains("not valid JSON")));
        assert_eq!(std::fs::read_to_string(&cursor).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- Claude Code's limits ---------------------------------------------------------------
    //
    // (All of these are about copies of a settings file in a folder of their own: not the settings of anybody.)

    const CURSIO: &str = "/Applications/Cursio.app/Contents/MacOS/cursio";
    const OURS: &str = "/Applications/Cursio.app/Contents/MacOS/cursio statusline";

    /// A copy of a settings file for Claude Code (none, if no text), and where the status line of the user's is set aside.
    fn claude_copy(name: &str, text: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
        let dir = folder(name);
        let settings = dir.join("claude/settings.json");
        if let Some(text) = text {
            std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
            std::fs::write(&settings, text).unwrap();
        }
        let original = dir.join("cursio/usage").join(limits::ORIGINAL_FILE);
        (dir, settings, original)
    }

    fn put(settings: &Path, original: &Path, verb: &str) -> Told {
        usage_command_at(settings, original, CURSIO, verb, false)
    }

    fn keys(value: &Value) -> Vec<&str> {
        value.as_object().unwrap().keys().map(String::as_str).collect()
    }

    #[test]
    fn the_status_line_of_the_user_is_set_aside_and_put_back_byte_for_byte() {
        let before = "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"~/.claude/statusline.sh\",\n    \"padding\": 0\n  },\n  \"permissions\": {\n    \"allow\": [\n      \"Bash(ls:*)\"\n    ]\n  }\n}\n";
        let (dir, settings, original) = claude_copy("usage-own", Some(before));
        let told = put(&settings, &original, "install");
        assert!(told.1.is_none(), "{told:?}");
        assert!(told.0[0].starts_with("set Cursio's status line") && told.0[1].contains("`~/.claude/statusline.sh`"), "{told:?}");
        let value: Value = serde_json::from_str(&read(&settings)).unwrap();
        // What else he set for it stays, and so does everything else, in its place.
        assert_eq!(value["statusLine"], json!({"type": "command", "command": OURS, "padding": 0}));
        assert_eq!(value["permissions"]["allow"][0], "Bash(ls:*)");
        assert_eq!(keys(&value), ["model", "statusLine", "permissions"]);
        // His is set aside as the value it was, for him alone to read.
        let kept: Value = serde_json::from_str(&read(&original)).unwrap();
        assert_eq!(kept, json!({"type": "command", "command": "~/.claude/statusline.sh", "padding": 0}));
        // (A Windows file has no mode but its read-only mark.)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&original).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // The file as it was is kept beside the new one.
        assert_eq!(read(&backup_path(&settings)), before);
        // Back: the same bytes, and nothing of Cursio's left of it.
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none(), "{told:?}");
        assert!(told.0[0].starts_with("took Cursio's status line out of") && told.0[1].contains("is back as it was"), "{told:?}");
        assert_eq!(read(&settings), before);
        assert!(!original.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_no_status_line_of_his_there_is_none_to_set_aside_and_none_is_left_after() {
        let before = "{\n  \"model\": \"opus\"\n}\n";
        let (dir, settings, original) = claude_copy("usage-none", Some(before));
        // One that an earlier install set aside is not run for a status line that is not there.
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        std::fs::write(&original, r#"{"type":"command","command":"./old.sh"}"#).unwrap();
        let told = put(&settings, &original, "install");
        assert!(told.1.is_none() && told.0[1].contains("one short line"), "{told:?}");
        assert!(!original.exists());
        let value: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(value["statusLine"], json!({"type": "command", "command": OURS}));
        assert_eq!(keys(&value), ["model", "statusLine"]);
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0[1].contains("none before it"), "{told:?}");
        assert_eq!(read(&settings), before);
        // No file at all: one is made, and what is in it goes again.
        let (dir2, fresh, original2) = claude_copy("usage-new", None);
        let told = put(&fresh, &original2, "install");
        assert!(told.1.is_none() && told.0[0].ends_with("(a new file)"), "{told:?}");
        assert!(read(&fresh).contains(OURS));
        assert!(put(&fresh, &original2, "uninstall").1.is_none());
        assert_eq!(read(&fresh), "{}\n");
        let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(&dir2));
    }

    #[test]
    fn a_file_in_a_format_of_its_own_comes_back_the_same_in_every_value_and_in_its_order() {
        // Tabs, a CRLF, an odd comma, a key that is a comment of sorts, an escape, a float and a big number.
        let before = "{\t\"//\": \"a note to myself\",\n\"model\":   \"opus\" ,\n\n \"env\": {\"A\": \"caf\\u00e9\", \"N\": 1.50, \"BIG\": 12345678901},\r\n\"statusLine\":{\"type\":\"command\",\"command\":\"bash -c 'echo hi'\"}   }";
        let (dir, settings, original) = claude_copy("usage-odd", Some(before));
        assert!(put(&settings, &original, "install").1.is_none());
        assert!(read(&original).contains("bash -c 'echo hi'"));
        let between: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(between["statusLine"]["command"], OURS);
        assert_eq!(keys(&between), ["//", "model", "env", "statusLine"]);
        assert!(put(&settings, &original, "uninstall").1.is_none());
        let after: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(after, serde_json::from_str::<Value>(before).unwrap());
        assert_eq!(keys(&after), ["//", "model", "env", "statusLine"]);
        // What is kept beside it is the file as it was before the FIRST change, as it is for the hooks (b4549: it was the file as it was before the last change, the one with Cursio's in it).
        assert_eq!(read(&backup_path(&settings)), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_that_cannot_be_understood_are_not_touched_by_any_verb() {
        for before in ["// my settings\n{\n  \"model\": \"opus\"\n}\n", "/* c */ {}", "{ \"model\": \"opus\", }", "[1, 2]"] {
            let (dir, settings, original) = claude_copy("usage-broken", Some(before));
            for verb in ["install", "uninstall", "status"] {
                let told = put(&settings, &original, verb);
                let said = told.1.unwrap_or_default();
                assert!(told.0.is_empty() && said.contains("settings.json") && (said.contains("not valid JSON") || said.contains("not a JSON object")), "{verb}: {said}");
                assert_eq!(read(&settings), before);
            }
            assert!(!original.exists() && !backup_path(&settings).exists(), "{before}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_status_line_that_is_not_a_command_is_left_as_it_is() {
        for before in [
            r#"{"statusLine": "echo hi"}"#,
            r#"{"statusLine": {"type": "static", "text": "hi"}}"#,
            r#"{"statusLine": {"type": "command"}}"#,
            r#"{"statusLine": {"type": "command", "command": "  "}}"#,
            r#"{"statusLine": null}"#,
        ] {
            let (dir, settings, original) = claude_copy("usage-static", Some(before));
            let told = put(&settings, &original, "install");
            let said = told.1.clone().unwrap_or_default();
            assert!(told.0.is_empty() && said.contains("not a command") && said.contains("left as it is"), "{before}: {told:?}");
            assert_eq!(read(&settings), before);
            assert!(!original.exists() && !backup_path(&settings).exists(), "{before}");
            assert!(put(&settings, &original, "status").0[0].contains("is your own"), "{before}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn installing_twice_changes_nothing_and_what_was_set_aside_stays_the_users() {
        let before = r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#;
        let (dir, settings, original) = claude_copy("usage-twice", Some(before));
        assert!(put(&settings, &original, "install").1.is_none());
        let (once, kept) = (read(&settings), read(&original));
        let again = put(&settings, &original, "install");
        assert!(again.1.is_none() && again.0.len() == 1 && again.0[0].contains("already has Cursio's status line"), "{again:?}");
        assert_eq!(read(&settings), once);
        assert_eq!(read(&original), kept);
        assert!(kept.contains("./mine.sh") && !kept.contains("statusline"), "{kept}");
        // And one uninstall brings his back, however many installs there were.
        assert!(put(&settings, &original, "uninstall").1.is_none());
        assert_eq!(serde_json::from_str::<Value>(&read(&settings)).unwrap(), serde_json::from_str::<Value>(before).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_says_which_status_line_is_in_place() {
        let (dir, settings, original) = claude_copy("usage-status", None);
        let told = put(&settings, &original, "status");
        assert!(told.1.is_none() && told.0[0].starts_with("no status line in"), "{told:?}");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"statusLine": {"type": "command", "command": "~/s.sh"}}"#).unwrap();
        let told = put(&settings, &original, "status");
        assert!(told.0[0].contains("is your own (`~/s.sh`)") && told.0[0].contains("does not show"), "{told:?}");
        assert!(!original.exists(), "asking changes nothing");
        assert!(put(&settings, &original, "install").1.is_none());
        let told = put(&settings, &original, "status");
        assert!(
            told.0[0].contains("Cursio's status line is in") && told.0[0].contains("shows Claude Code's limits") && told.0[0].contains("yours runs inside it: `~/s.sh`"),
            "{told:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dry_run_changes_nothing_and_sets_nothing_aside() {
        let before = r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#;
        let (dir, settings, original) = claude_copy("usage-dry", Some(before));
        let told = usage_command_at(&settings, &original, CURSIO, "install", true);
        assert!(told.1.is_none() && told.0[0].starts_with("would change"), "{told:?}");
        assert_eq!(read(&settings), before);
        assert!(!original.exists() && !backup_path(&settings).exists());
        assert!(put(&settings, &original, "install").1.is_none());
        let (after, kept) = (read(&settings), read(&original));
        let told = usage_command_at(&settings, &original, CURSIO, "uninstall", true);
        assert!(told.1.is_none() && told.0[0].starts_with("would change"), "{told:?}");
        assert_eq!(read(&settings), after);
        assert_eq!(read(&original), kept, "what was set aside is still there");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cursios_status_line_with_nothing_set_aside_is_taken_out_and_the_rest_stays() {
        let before = format!("{{\n  \"model\": \"opus\",\n  \"statusLine\": {{\n    \"type\": \"command\",\n    \"command\": \"{OURS}\"\n  }},\n  \"env\": {{}}\n}}\n");
        let (dir, settings, original) = claude_copy("usage-bare", Some(&before));
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0[1].contains("none before it"), "{told:?}");
        assert_eq!(read(&settings), "{\n  \"model\": \"opus\",\n  \"env\": {}\n}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_status_line_he_has_put_there_since_is_left_and_what_was_set_aside_goes() {
        let (dir, settings, original) = claude_copy("usage-since", Some(r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#));
        assert!(put(&settings, &original, "install").1.is_none());
        let newer = r#"{"statusLine": {"type": "command", "command": "./newer.sh"}}"#;
        std::fs::write(&settings, newer).unwrap();
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0.len() == 1 && told.0[0].ends_with("has no status line of Cursio's"), "{told:?}");
        assert_eq!(read(&settings), newer);
        assert!(!original.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_status_line_that_was_set_aside_and_cannot_be_read_is_not_thrown_away() {
        let (dir, settings, original) = claude_copy("usage-lost", Some(r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#));
        assert!(put(&settings, &original, "install").1.is_none());
        std::fs::write(&original, "{ not json").unwrap();
        let installed = read(&settings);
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_some_and(|problem| problem.contains("cannot put your status line back")));
        assert_eq!(read(&settings), installed);
        assert_eq!(read(&original), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_is_not_called_cursio_is_not_made_a_status_line() {
        let (dir, settings, original) = claude_copy("usage-name", Some("{}"));
        let told = usage_command_at(&settings, &original, "/work/target/release/deps/cursio-585a734bdabb9712", "install", false);
        assert!(told.1.is_some_and(|problem| problem.contains("called cursio")));
        assert_eq!(read(&settings), "{}");
        assert!(!original.exists());
        // A path that has to be quoted is, and is still known for Cursio's.
        assert_eq!(statusline_for(CURSIO), OURS);
        let spaced = statusline_for("/Users/me/My Apps/cursio");
        assert_eq!(spaced, "'/Users/me/My Apps/cursio' statusline");
        assert!(limits::is_ours(&spaced));
        let apostrophe = statusline_for("/Users/o'neil/cursio");
        assert_eq!(apostrophe, r"'/Users/o'\''neil/cursio' statusline");
        assert!(limits::is_ours(&apostrophe));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_is_the_file_of_a_build_is_made_a_status_line_and_known_for_one() {
        // A Computer that Cursio updated runs `~/.cursio/bin/cursio-<build>` (`remote_update::file_of`), where `--usage` was refused for
        // what that file is called: the one place on that Computer where the limits of Claude Code could not be turned on.
        let before = "{\n  \"model\": \"opus\"\n}\n";
        let (dir, settings, original) = claude_copy("usage-build-name", Some(before));
        let program = "/home/me/.cursio/bin/cursio-9d8b40f12";
        let told = usage_command_at(&settings, &original, program, "install", false);
        assert!(told.1.is_none(), "{told:?}");
        let value: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(value["statusLine"], json!({"type": "command", "command": format!("{program} statusline")}));
        assert!(usage_on_at(&settings), "the line that was set is not known for Cursio's");
        // The line of another build, which is another file, is Cursio's too: it is not the user's own, to be run inside this one's.
        let told = usage_command_at(&settings, &original, "/home/me/.cursio/bin/cursio-0123456789", "install", false);
        assert!(told.1.is_none() && told.0[0].contains("already has Cursio's status line"), "{told:?}");
        let told = usage_command_at(&settings, &original, program, "uninstall", false);
        assert!(told.1.is_none(), "{told:?}");
        assert_eq!(read(&settings), before);
        // A program of the person's own that starts as a build's file does, and cargo's test binary, are still not made one.
        for name in ["/home/me/bin/cursio-notes", "/work/target/release/deps/cursio-585a734bdabb9712"] {
            let told = usage_command_at(&settings, &original, name, "install", false);
            assert!(told.1.is_some_and(|problem| problem.contains("called cursio")), "{name}");
            assert_eq!(read(&settings), before, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn how_the_limits_stand_is_told_in_a_line_and_changes_nothing() {
        let (dir, settings, original) = claude_copy("usage-look", None);
        let line = usage_look_at;
        assert!(line(&settings).starts_with("claude-limits\toff\t"), "no file is no status line");
        assert!(!usage_on_at(&settings));
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"statusLine": {"type": "command", "command": "~/s.sh"}}"#).unwrap();
        assert!(line(&settings).starts_with("claude-limits\town\t"));
        assert!(!usage_on_at(&settings));
        assert!(put(&settings, &original, "install").1.is_none());
        assert!(line(&settings).starts_with("claude-limits\ton\t"));
        assert!(usage_on_at(&settings));
        std::fs::write(&settings, "{ not json\n\t").unwrap();
        let trouble = line(&settings);
        assert!(trouble.starts_with("claude-limits\ttrouble ") && trouble.ends_with('\n'), "{trouble:?}");
        assert_eq!(trouble.trim_end().split('\t').count(), 3, "a line of three, whatever the trouble: {trouble:?}");
        assert!(!usage_on_at(&settings));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_limits_are_asked_for_by_name_and_only_for_claude() {
        let words = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        // Each of these is refused before anything is read.
        for args in [
            words(&["--usage"]),
            words(&["codex", "--usage"]),
            words(&["claude", "--usage", "--no-trust"]),
            words(&["claude", "grok", "--usage"]),
            words(&["--usage", "--bogus", "claude"]),
        ] {
            for verb in ["install", "uninstall", "status"] {
                assert_eq!(command(verb, &args), 2, "{verb} {args:?}");
            }
        }
    }
}
