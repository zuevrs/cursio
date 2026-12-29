//! Cursor Agent keeps one conversation in two stores that do not see each other, and this file is the bridge between them.
//!
//! A Thread runs `cursor-agent acp`, which files its session in `<base>/acp-sessions/<id>/`: `meta.json` (`schemaVersion`, `cwd`, `title`)
//! and the SQLite store (`store.db`, `store.db-wal`, `store.db-shm`). The agent's own screen, `cursor-agent --resume <id>`, looks in
//! `<base>/chats/<hash>/<id>/` instead: `<hash>` is the md5 of the REAL path of the folder it runs in, `meta.json` there says `schemaVersion`,
//! `createdAtMs`, `hasConversation`, `updatedAtMs` and `cwd`, and the three store files are the same. An id that the screen does not find is no
//! error to it: it opens an empty chat under that id, which is what a person saw when a Thread was switched to the screen. And a session that
//! only the screen has is `Session "..." not found` to the Thread. `<base>` is `$CURSOR_CONFIG_DIR`, else `~/.cursor`.
//!
//! The bridge puts the conversation where the form that is about to open it will look, under the SAME id, so a pane that goes from the
//! Thread to the screen and back keeps one session. It is file work and nothing else: no agent is run, and nothing is read out of the store
//! (Cursio has no SQLite). The rules, each of which a test pins:
//!
//! - The three store files travel together, and as one thing: they are copied into a folder beside the target and the folder takes the
//!   target's place by a rename, so a target is never half of one session and half of another (a `-wal` that belongs to another `store.db`
//!   would be applied to it), and a crash leaves the old target or the new one, never a mix. The `meta.json` is made new in the shape the
//!   target side reads, with what the target already said of itself kept (the Thread's title, a chat's `createdAtMs`).
//! - The side that was written last wins: the latest time of `store.db` and `store.db-wal` (the `-shm` is touched by anyone who only reads
//!   it, so it says nothing). A copy keeps those times, so the two sides then say the same and the next call copies nothing.
//! - A side that holds a conversation is never replaced by one that holds less: the other side being empty, damaged or older leaves it as it
//!   is. A chat that says `hasConversation: false`, a folder with no store and a `meta.json` that cannot be read are all of no weight.
//! - Nothing is copied while the source is being written to (its files must stay as they are for a moment before and during the copy).
//! - What cannot be done says so in plain words (`Outcome::Refused`) and leaves the target as it was.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

/// What a bridge did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The session's files were put where the other form reads them.
    Copied,
    /// The other form already has this conversation, as new as the source's or newer: nothing was written.
    AlreadyThere,
    /// Neither side holds a conversation: there is nothing to bring, and the form that opens begins a new one.
    NothingToCopy,
    /// It could not be done, and why, as a sentence a person can read. The target is as it was.
    Refused(String),
}

/// Which way a session goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the Thread's store to the agent's own screen's.
    ToScreen,
    /// From the screen's store to the Thread's.
    ToThread,
}

/// Whether a side has anything said in it, as far as its files can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Has {
    /// Its own `meta.json` says so: a chat with `hasConversation: true`, a Thread session that has a title (Cursor names it after the first
    /// answer).
    Yes,
    /// A store is there and nothing says that it is empty. Taken as holding something wherever a conversation is not to be lost.
    Maybe,
    /// No store, or a chat that says `hasConversation: false`.
    No,
}

/// The two kinds of side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Thread,
    Chat,
}

/// The folder of the Thread's sessions in a base.
const THREADS: &str = "acp-sessions";
/// The folder of the screen's chats in a base.
const CHATS: &str = "chats";
/// The files of a session's store, which travel together. The first is the one without which there is no session.
const STORE: [&str; 3] = ["store.db", "store.db-wal", "store.db-shm"];
const META: &str = "meta.json";
/// How long the files of the side that is copied from must stay as they are for the copy to be of one moment, and how many times that is
/// looked at before a source that never stays is given up (about a second and a half: a program that was told to end may still be flushing).
const QUIET: Duration = Duration::from_millis(120);
const QUIET_TRIES: u32 = 12;
/// A folder that a copy left beside its target when it was cut short is cleared when it is this old, so that a copy that runs now in another
/// window is never taken from.
const STALE: Duration = Duration::from_secs(60);
/// The most that a `meta.json` is read of: what Cursor writes there is a few hundred bytes.
const META_MOST: u64 = 1 << 20;
/// How many folders of the chats are looked into for the one that Cursor made for a folder, and how many sessions of each (one says what the
/// whole folder is for).
const HASHES_MOST: usize = 4_000;
const SESSIONS_LOOKED_AT: usize = 8;
/// What a Thread's session is called when neither side said a title: the agent's own name, which is what the Thread's head says without one.
const DEFAULT_TITLE: &str = "Cursor Agent";

/// The two folders Cursor Agent's files are in for a pane of this computer: where a Thread's agent keeps its sessions and where the agent's
/// own screen keeps its chats. They are the same folder unless the person has an account's folder in use for the Thread only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bases {
    pub thread: PathBuf,
    pub screen: PathBuf,
}

impl Bases {
    /// Both in one folder (a test names one place for the two).
    #[cfg(any(test, test_support))]
    pub fn one(base: &Path) -> Bases {
        Bases { thread: base.to_path_buf(), screen: base.to_path_buf() }
    }

    /// Where they are for this window: none where there is no home folder to say. A test names its places (`cursor_live::bases_for_test`) and
    /// never reads the person's own, so only the app asks.
    #[cfg(not(any(test, test_support)))]
    pub fn here() -> Option<Bases> {
        Some(Bases { thread: thread_base()?, screen: base()? })
    }
}

/// Where the agent's own screen keeps its files: the folder that `CURSOR_CONFIG_DIR` names where Cursio runs, else `.cursor` in the home
/// folder. None where there is neither.
#[cfg(not(any(test, test_support)))]
pub fn base() -> Option<PathBuf> {
    base_of(own_folder(), crate::procinfo::home())
}

/// What `CURSOR_CONFIG_DIR` says where Cursio runs: the process's own word, else the one that the person's login shell exports (a window that was opened from the Dock has none of its own, `moved_homes`).
pub fn own_folder() -> Option<std::ffi::OsString> {
    crate::moved_homes::var_os("CURSOR_CONFIG_DIR")
}

pub fn base_of(own: Option<std::ffi::OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    own.filter(|own| !own.is_empty()).map(PathBuf::from).or_else(|| home.map(|home| home.join(".cursor")))
}

/// Where a Thread's agent keeps its sessions: what `cursio acp` gives it, which is the folder of the account in use unless the person has set
/// the variable where Cursio runs, and `base` otherwise. The screen is never given the account's folder, so the two can be apart.
#[cfg(not(any(test, test_support)))]
pub fn thread_base() -> Option<PathBuf> {
    let own = own_folder().filter(|own| !own.is_empty());
    let account = own.is_none().then(|| crate::accounts::active_dir(crate::sessions::Product::Cursor)).flatten();
    thread_base_of(account, base())
}

pub fn thread_base_of(account: Option<PathBuf>, base: Option<PathBuf>) -> Option<PathBuf> {
    account.or(base)
}

/// The folder of a Thread's session.
pub fn thread_dir(base: &Path, id: &str) -> PathBuf {
    base.join(THREADS).join(id)
}

/// The folder of a screen's chat: `hash` is `chat_hash` of the folder the screen runs in.
pub fn chat_dir(base: &Path, hash: &str, id: &str) -> PathBuf {
    base.join(CHATS).join(hash).join(id)
}

/// Whether the folder that a session of `way` is brought FROM is there in `bases` at all: the folder of a Thread's sessions for one that goes
/// to the screen, the folder of the screen's chats for one that comes back. An agent that keeps its files somewhere else (another version of
/// it, a custom server that is named after it, a stand-in) has neither, and what cannot be seen is left alone: the caller does then what it did
/// before there was a bridge. Where the folder is there and the session is not in it, that is a fact about the session.
pub fn layout_there(way: Way, bases: &Bases) -> bool {
    match way {
        Way::ToScreen => bases.thread.join(THREADS).is_dir(),
        Way::ToThread => bases.screen.join(CHATS).is_dir(),
    }
}

/// What the Thread's session `id` holds, for the question of whether there is a conversation to go back to.
pub fn thread_holds(base: &Path, id: &str) -> Has {
    if !crate::sessions::valid_session_id(id) {
        return Has::No;
    }
    look(&thread_dir(base, id), Kind::Thread).has
}

/// The folder name that the agent's own screen files the chats of `folder` under: the folder Cursor itself made for it when there is one
/// (a chat there says this folder as its `cwd`), else the md5 of the folder's real path, which is how the screen's names are made. The
/// real path is where the symbolic links are followed, as `getcwd` gives it to the program that runs there. The copy asks `chat_place`, which
/// says the `cwd` too; only the tests ask for the name alone.
#[cfg(any(test, test_support))]
pub fn chat_hash(base: &Path, folder: &Path) -> String {
    chat_place(base, folder).0
}

/// `chat_hash` and the `cwd` that a chat of that folder says of itself.
fn chat_place(base: &Path, folder: &Path) -> (String, String) {
    let real = real_path(folder);
    let real = real.to_string_lossy().into_owned();
    let given = folder.to_string_lossy().into_owned();
    if let Some(known) = known_place(&base.join(CHATS), &[&real, &given]) {
        return known;
    }
    (md5_hex(real.as_bytes()), real)
}

/// The folder as the program that runs in it sees it. A folder that is not there is taken as it was given, with the working folder put in
/// front of one that is not whole.
fn real_path(folder: &Path) -> PathBuf {
    crate::os_fs::canonical(folder).unwrap_or_else(|_| match std::env::current_dir() {
        Ok(here) if folder.is_relative() => here.join(folder),
        _ => folder.to_path_buf(),
    })
}

/// The folder of the chats that Cursor made for one of `wanted`, and what its chats say their folder is.
fn known_place(chats: &Path, wanted: &[&str]) -> Option<(String, String)> {
    for hashed in fs::read_dir(chats).ok()?.flatten().take(HASHES_MOST) {
        let Some(name) = hashed.file_name().to_str().filter(|name| is_hash(name)).map(str::to_string) else {
            continue;
        };
        let Ok(sessions) = fs::read_dir(hashed.path()) else {
            continue;
        };
        for session in sessions.flatten().take(SESSIONS_LOOKED_AT) {
            let Some(meta) = read_json(&session.path().join(META)) else {
                continue;
            };
            let Some(cwd) = meta.get("cwd").and_then(Value::as_str) else {
                continue;
            };
            if wanted.iter().any(|wanted| same_folder(wanted, cwd)) {
                return Some((name, cwd.to_string()));
            }
            // One session says what the whole folder is for.
            break;
        }
    }
    None
}

/// The chat that has the id `id`, in whatever folder of the screen's chats it is filed, and the folder it says it is of. Only the folders that
/// are named as the screen names them are looked in, and not more than `HASHES_MOST` of them.
fn chat_by_id(base: &Path, id: &str) -> Option<(PathBuf, Option<String>)> {
    for hashed in fs::read_dir(base.join(CHATS)).ok()?.flatten().take(HASHES_MOST) {
        if !hashed.file_name().to_str().is_some_and(is_hash) {
            continue;
        }
        let dir = hashed.path().join(id);
        if is_store(&dir) {
            let said = read_json(&dir.join(META)).and_then(|meta| meta.get("cwd").and_then(Value::as_str).map(str::to_string));
            return Some((dir, said));
        }
    }
    None
}

/// The folder where the agent's own screen keeps the chat `id` of `folder`: under the name it files that folder by (`chat_place`), else wherever a chat of that id is filed
/// (`chat_by_id`). None where the id is not a session id or the screen has no such chat. For a reader of what the chat says of itself: nothing is written.
pub fn chat_folder(base: &Path, folder: &Path, id: &str) -> Option<PathBuf> {
    if !crate::sessions::valid_session_id(id) {
        return None;
    }
    let own = chat_dir(base, &chat_place(base, folder).0, id);
    if is_store(&own) {
        return Some(own);
    }
    chat_by_id(base, id).map(|(dir, _)| dir)
}

/// Whether `dir` has a store (a file: a folder of that name is no store).
fn is_store(dir: &Path) -> bool {
    fs::metadata(dir.join(STORE[0])).is_ok_and(|store| store.is_file())
}

fn is_hash(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn same_folder(a: &str, b: &str) -> bool {
    let (shown, said) = (a.trim_end_matches(crate::os_paths::separators()), b.trim_end_matches(crate::os_paths::separators()));
    // On Windows the spelling of a place is not told apart (`C:\Work\App` and `c:/work/app`): the drive letter is as the terminal that Cursor Agent ran in gave it.
    shown == said || (cfg!(windows) && crate::os_fs::same_place(Path::new(shown), Path::new(said)))
}

/// Brings the Thread's session `id` to the agent's own screen, in the folder `folder` that the screen will run in.
#[cfg(any(test, test_support))]
pub fn to_screen(base: &Path, folder: &Path, id: &str) -> Outcome {
    carry(Way::ToScreen, &Bases::one(base), folder, id)
}

/// Brings the chat `id` that the agent's own screen has for `folder` to the Thread's store.
#[cfg(any(test, test_support))]
pub fn to_thread(base: &Path, folder: &Path, id: &str) -> Outcome {
    carry(Way::ToThread, &Bases::one(base), folder, id)
}

/// `to_screen` and `to_thread` for a Thread and a screen that keep their files in two bases (`Bases`).
#[cfg(any(test, test_support))]
pub fn carry(way: Way, bases: &Bases, folder: &Path, id: &str) -> Outcome {
    carry_in(way, bases, Some(folder), id)
}

/// `carry` where the folder may not be known (a pane's look at the program in it can fail, and tells no folder then). A session's id is made
/// once, for one folder, so a chat that comes back to a Thread is found by its id wherever the screen filed it, and needs no folder; a Thread
/// that goes to the screen does, since the screen's folder for it is named after it.
pub fn carry_in(way: Way, bases: &Bases, folder: Option<&Path>, id: &str) -> Outcome {
    if !crate::sessions::valid_session_id(id) {
        return refused(way, "the session's id is not one that Cursor Agent writes");
    }
    let thread = thread_dir(&bases.thread, id);
    let (chat, cwd) = match (folder, way) {
        (Some(folder), _) => {
            let (hash, cwd) = chat_place(&bases.screen, folder);
            let chat = chat_dir(&bases.screen, &hash, id);
            // The folder that the pane said may be another than the one the screen filed the chat under; the chat is then where its id is.
            match chat_by_id(&bases.screen, id).filter(|_| way == Way::ToThread && !is_store(&chat)) {
                Some((found, said)) => (found, said.unwrap_or(cwd)),
                None => (chat, cwd),
            }
        }
        (None, Way::ToThread) => match chat_by_id(&bases.screen, id) {
            Some((found, said)) => (found, said.unwrap_or_default()),
            None => return Outcome::NothingToCopy,
        },
        (None, Way::ToScreen) => return refused(way, "the folder it runs in is not known"),
    };
    let ((from, from_kind), (to, to_kind)) = match way {
        Way::ToScreen => ((&thread, Kind::Thread), (&chat, Kind::Chat)),
        Way::ToThread => ((&chat, Kind::Chat), (&thread, Kind::Thread)),
    };
    // What a copy that was cut short left on either side is put right first, whatever the call then does.
    for side in [from, to] {
        if let Some(parent) = side.parent() {
            tidy(parent, id, side);
        }
    }
    let source = look(from, from_kind);
    let target = look(to, to_kind);
    // What there is to bring, and what the other side keeps: a side that holds a conversation is not replaced by one that holds less.
    let brings = source.sound && source.has != Has::No;
    let holds = target.sound && target.has != Has::No;
    match (brings, holds) {
        (false, true) => return Outcome::AlreadyThere,
        (false, false) => return Outcome::NothingToCopy,
        (true, true) if source.stamp <= target.stamp => return Outcome::AlreadyThere,
        _ => {}
    }
    let Some(signed) = settled(from) else {
        return refused(way, "Cursor Agent is still writing to it");
    };
    // Said again now that the source has stood still: what it says of itself is what is brought.
    let source = look(from, from_kind);
    let created = ms(source.made.unwrap_or(source.stamp));
    let meta = match way {
        Way::ToScreen => chat_meta(target.meta.as_ref(), &cwd, created, ms(source.stamp)),
        Way::ToThread => thread_meta(target.meta.as_ref(), source.meta.as_ref(), &cwd),
    };
    match bring(from, to, id, &meta, source.stamp, &signed) {
        Ok(()) => Outcome::Copied,
        Err(cause) => refused(way, cause),
    }
}

fn refused(way: Way, cause: impl Display) -> Outcome {
    Outcome::Refused(match way {
        Way::ToScreen => format!("Cursor Agent's screen cannot be given the earlier messages of this Thread: {cause}."),
        Way::ToThread => format!("Cursor Agent cannot open its earlier messages in a Thread: {cause}."),
    })
}

/// What one side of the bridge is.
struct Look {
    /// There is a store and a `meta.json` that says what a side of this kind says. A side that is not sound is replaced, and brings nothing.
    sound: bool,
    has: Has,
    /// When it was last written to: the latest of its store and its log.
    stamp: SystemTime,
    /// When its store was made, where the system says.
    made: Option<SystemTime>,
    meta: Option<Value>,
}

fn look(dir: &Path, kind: Kind) -> Look {
    let none = Look { sound: false, has: Has::No, stamp: UNIX_EPOCH, made: None, meta: None };
    let Ok(store) = fs::metadata(dir.join(STORE[0])) else {
        return none;
    };
    if !store.is_file() {
        return none;
    }
    let meta = read_json(&dir.join(META));
    let stamp = STORE[..2]
        .iter()
        .filter_map(|name| fs::metadata(dir.join(name)).ok()?.modified().ok())
        .max()
        .unwrap_or(UNIX_EPOCH);
    let (sound, has) = match (kind, meta.as_ref().and_then(Value::as_object)) {
        (_, None) => (false, Has::Maybe),
        (Kind::Chat, Some(chat)) => match chat.get("hasConversation").and_then(Value::as_bool) {
            Some(true) => (true, Has::Yes),
            Some(false) => (true, Has::No),
            None => (false, Has::Maybe),
        },
        (Kind::Thread, Some(thread)) => {
            let titled = thread.get("title").and_then(Value::as_str).is_some_and(|title| !title.trim().is_empty());
            (true, if titled { Has::Yes } else { Has::Maybe })
        }
    };
    Look { sound, has, stamp, made: store.created().ok(), meta }
}

fn read_json(path: &Path) -> Option<Value> {
    if fs::metadata(path).ok()?.len() > META_MOST {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// The size and the time of each store file, for knowing whether anyone is writing to them. A file that is not there is told apart from one
/// that is empty.
fn signature(dir: &Path) -> Vec<(u64, SystemTime)> {
    STORE
        .iter()
        .map(|name| match fs::metadata(dir.join(name)) {
            Ok(file) => (file.len(), file.modified().unwrap_or(UNIX_EPOCH)),
            Err(_) => (u64::MAX, UNIX_EPOCH),
        })
        .collect()
}

/// The signature of a folder whose files stay as they are for `QUIET`, none if they never do.
fn settled(dir: &Path) -> Option<Vec<(u64, SystemTime)>> {
    let mut last = signature(dir);
    for _ in 0..QUIET_TRIES {
        std::thread::sleep(QUIET);
        let now = signature(dir);
        if now == last {
            return Some(now);
        }
        last = now;
    }
    None
}

fn ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).ok().and_then(|since| u64::try_from(since.as_millis()).ok()).unwrap_or(0)
}

/// The `meta.json` of a chat of the agent's own screen, as that side writes it. What the chat already said of itself is kept (the screen may
/// know more than Cursio does); the conversation, its last time and its folder are what the bridge says.
fn chat_meta(old: Option<&Value>, cwd: &str, created: u64, updated: u64) -> Vec<u8> {
    let mut meta: Map<String, Value> = old.and_then(Value::as_object).cloned().unwrap_or_default();
    meta.entry("schemaVersion").or_insert(json!(1));
    meta.entry("createdAtMs").or_insert(json!(created));
    meta.insert("hasConversation".into(), json!(true));
    meta.insert("updatedAtMs".into(), json!(updated));
    meta.insert("cwd".into(), json!(cwd));
    bytes_of(meta)
}

/// The `meta.json` of a Thread's session: the folder, and a title that is the Thread's own where it has one (it keeps it through the trip
/// out and back), else the chat's, else the agent's name.
fn thread_meta(old: Option<&Value>, from: Option<&Value>, cwd: &str) -> Vec<u8> {
    let mut meta: Map<String, Value> = old.and_then(Value::as_object).cloned().unwrap_or_default();
    meta.entry("schemaVersion").or_insert(json!(1));
    if !cwd.is_empty() {
        meta.insert("cwd".into(), json!(cwd));
    }
    let said = |from: Option<&Value>, key: &str| {
        from.and_then(|meta| meta.get(key)).and_then(Value::as_str).map(str::trim).filter(|title| !title.is_empty()).map(str::to_string)
    };
    let title = said(old, "title").or_else(|| said(from, "title")).or_else(|| said(from, "name")).unwrap_or_else(|| DEFAULT_TITLE.to_string());
    meta.insert("title".into(), json!(title));
    bytes_of(meta)
}

fn bytes_of(meta: Map<String, Value>) -> Vec<u8> {
    serde_json::to_vec(&Value::Object(meta)).unwrap_or_default()
}

/// Puts the store files of `from` and `meta` in `to` as one thing: made beside it and put in its place by a rename.
fn bring(from: &Path, to: &Path, id: &str, meta: &[u8], stamp: SystemTime, signed: &[(u64, SystemTime)]) -> Result<(), String> {
    let Some(parent) = to.parent() else {
        return Err("its folder has no place to be made in".to_string());
    };
    private_dir(parent, true).map_err(|error| format!("its folder cannot be made: {}", crate::io_words::why(&error)))?;
    if fs::symlink_metadata(to).is_ok_and(|found| found.file_type().is_symlink()) {
        return Err("its folder is a link, which is left alone".to_string());
    }
    let unique = unique();
    let temp = parent.join(format!(".{id}.cursio-new-{unique}"));
    private_dir(&temp, false).map_err(|error| format!("its folder cannot be written to: {}", crate::io_words::why(&error)))?;
    let made = fill(from, &temp, meta, stamp).and_then(|()| {
        // The store may have been written to while it was copied, and what was copied is then of two moments.
        if signature(from) == signed { Ok(()) } else { Err("Cursor Agent is still writing to it".to_string()) }
    });
    if let Err(cause) = made {
        clear(&temp);
        return Err(cause);
    }
    let set_aside = parent.join(format!(".{id}.cursio-old-{unique}"));
    let had = fs::symlink_metadata(to).is_ok();
    if had && let Err(error) = crate::os_fs::rename_over(to, &set_aside) {
        clear(&temp);
        return Err(format!("its folder cannot be replaced: {}", crate::io_words::why(&error)));
    }
    if let Err(error) = crate::os_fs::rename_over(&temp, to) {
        if had {
            let _ = crate::os_fs::rename_over(&set_aside, to);
        }
        clear(&temp);
        return Err(format!("its folder cannot be replaced: {}", crate::io_words::why(&error)));
    }
    if had {
        clear(&set_aside);
    }
    Ok(())
}

/// The store files that `from` has, and `meta`, into `temp`; each with the time of the file it came from.
fn fill(from: &Path, temp: &Path, meta: &[u8], stamp: SystemTime) -> Result<(), String> {
    let cannot = |error: std::io::Error| format!("its files cannot be copied: {}", crate::io_words::why(&error));
    for name in STORE {
        let source = from.join(name);
        let Ok(found) = fs::metadata(&source) else {
            continue;
        };
        let copy = temp.join(name);
        fs::copy(&source, &copy).map_err(cannot)?;
        set_time(&copy, found.modified().unwrap_or(stamp)).map_err(cannot)?;
    }
    let file = temp.join(META);
    write_private(&file, meta).map_err(cannot)?;
    set_time(&file, stamp).map_err(cannot)
}

/// Gives a file the time it should say and puts it on the disk. The file is opened to be read, so that a store that Cursor made read-only
/// is copied all the same: the time of a file that is one's own is set through any way of holding it. Windows sets it through the right to
/// write the attributes, which a file that is read-only gives, and a handle that was opened to read cannot.
fn set_time(file: &Path, time: SystemTime) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let file = fs::File::open(file)?;
        file.set_modified(time)?;
        file.sync_all()
    }
    #[cfg(windows)]
    {
        crate::os_fs::set_modified(file, time)?;
        // Windows asks for the right to write a file before it puts it on the disk, which a store that Cursor made read-only does not give;
        // a copy that cannot be put there by hand is whole all the same.
        match fs::OpenOptions::new().write(true).open(file) {
            Ok(handle) => handle.sync_all(),
            Err(_) => Ok(()),
        }
    }
}

/// A folder that only the person can enter: a session is what was said to an agent. Made with its parents when `recursive`, and left as it is
/// where it is there already.
fn private_dir(path: &Path, recursive: bool) -> std::io::Result<()> {
    let mut made = fs::DirBuilder::new();
    made.recursive(recursive);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        made.mode(0o700);
    }
    made.create(path)
}

/// A new file that only the person can read, with its bytes on the disk.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Takes a folder, or what is there in its place, away. What cannot be taken is left: nothing waits for it.
fn clear(path: &Path) {
    if fs::symlink_metadata(path).is_ok_and(|found| found.is_dir()) {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}

fn unique() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))
}

/// What a copy that was cut short left beside `to`, once it is old enough not to be one that is still running: the folder that was made
/// for the new session is taken away, and the folder that the old one was set aside in is put back where the target is gone (the crash
/// came between the two renames) and taken away where it is not.
fn tidy(parent: &Path, id: &str, to: &Path) {
    let Ok(left) = fs::read_dir(parent) else {
        return;
    };
    let new = format!(".{id}.cursio-new-");
    let old = format!(".{id}.cursio-old-");
    for entry in left.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&new) && !name.starts_with(&old) {
            continue;
        }
        let aged = entry.metadata().and_then(|found| found.modified()).ok().and_then(|made| made.elapsed().ok()).is_some_and(|age| age >= STALE);
        if !aged {
            continue;
        }
        if name.starts_with(&old) && fs::symlink_metadata(to).is_err() {
            let _ = crate::os_fs::rename_over(entry.path(), to);
        } else {
            clear(&entry.path());
        }
    }
}

/// The md5 of `data` as 32 lower-case hexadecimal digits (RFC 1321). It is the name that Cursor's screen files a folder's chats under, and
/// is written out here for that alone: nothing is kept secret by it.
pub fn md5_hex(data: &[u8]) -> String {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, //
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, //
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, //
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    // The integer part of 2^32 times the sine of 1, 2 ... 64 radians.
    const SINES: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, //
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, //
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, //
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, //
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, //
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, //
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1, //
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let mut state: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_le_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let [mut a, mut b, mut c, mut d] = state;
        for step in 0..64 {
            let (mixed, at) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), (7 * step) % 16),
            };
            let rotated = mixed.wrapping_add(a).wrapping_add(SINES[step]).wrapping_add(words[at]).rotate_left(SHIFTS[step]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        for (kept, added) in state.iter_mut().zip([a, b, c, d]) {
            *kept = kept.wrapping_add(added);
        }
    }
    state.iter().flat_map(|word| word.to_le_bytes()).map(|byte| format!("{byte:02x}")).collect()
}
