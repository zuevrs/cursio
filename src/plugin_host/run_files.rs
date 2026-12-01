//! The files that a plugin's `run` line names inside its folder, and one digest of what they hold.
//!
//! An approval pins the program as well as the manifest (fix108 `o2`): the person turned on `run = ["sh", "run.sh"]` AND the `run.sh` that
//! was there, so a `run.sh` that is edited, or a binary that a build writes anew, is `Needs approval` as a changed `plugin.toml` is. Only the
//! files that the words of `run` name are pinned, not what they load (a script that `source`s another one, a program's own libraries), with ONE
//! exception: a Python or a Node program is its script files, and `cursio plugin new --python` and `--node` copy the SDK in as a file BESIDE the program
//! (`src/main.py` loads `src/cursio_plugin.py`), so the script files of the language that stand in the folder of a named script, and in the folders below it,
//! are pinned with it (`pin`, `script_files`): an edit of the SDK's copy, or of any module, is `Needs approval` as an edit of the program is. What a script loads
//! from `node_modules`, a virtual environment or a folder that is not its own is not pinned.
//!
//! The digest is asked for every two seconds for every plugin (`discover_one` runs at each look of the host), and a built program is
//! megabytes, so a file that has been left alone is not read again: what was read is kept with the file's stamp (device, inode, size,
//! times of writing and of change). A person can set the time of writing back, but not the time of change, so a file that was written
//! again is read again whatever its times say, where the system names its files (a Unix). Where it does not (Windows: `os_fs` has no device and no inode, and its time of change is its time
//! of writing, which can be put back) the stamp stands for nothing, and the file is read at each look (`Stamp::names_a_file`). A file that changed less than two seconds ago is never kept, so that a write that comes
//! in the same tick as the read cannot hide behind the stamp of the read.

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use crate::os_fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// How much of a file is read into one hash: a program is not held whole in memory to be looked at.
const CHUNK: u64 = 1 << 20;

/// The size above which a file is not read: it is known by its size and its times instead (a plugin that names a file of this size is
/// either a very large program, which is hashed once and does not change, or somebody making the host read for minutes).
pub(super) const MAX_READ: u64 = 256 << 20;

/// How long a file must have been left alone before what was read of it is kept.
const AT_REST_SECS: i64 = 2;

/// How many files are kept at most: a host sees a few dozen, a run of tests many folders.
const KEPT_AT_MOST: usize = 256;

/// What a file looked like when it was read: the things that a write cannot leave as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    dev: u64,
    inode: u64,
    len: u64,
    written: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    pub(super) fn of(meta: &std::fs::Metadata) -> Stamp {
        Stamp {
            dev: meta.dev(),
            inode: meta.ino(),
            len: meta.size(),
            written: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }

    /// Whether the system says which file this is: a Unix gives the device and the inode, which are the same through a link and are another when a file is made anew. Windows gives neither (`os_fs` has both as 0) and
    /// its time of change is its time of writing, so there is nothing in the stamp that a person cannot put back, and what was read of a file cannot be kept by it.
    pub(super) fn names_a_file(&self) -> bool {
        self.inode != 0
    }

    /// What a Windows tells of the same file, for the tests of a place that keeps what it read by the stamp (`manifest_memo`): the size and the time of writing, which is also the time of change.
    #[cfg(test)]
    pub(super) fn windows_tells(meta: &std::fs::Metadata) -> Stamp {
        let written = Stamp::of(meta).written;
        Stamp { dev: 0, inode: 0, len: meta.len(), written, changed: written }
    }

    /// Whether the file was left alone for `AT_REST_SECS` before `now`, by the later of its two times (a time ahead of the clock is not rest).
    pub(super) fn at_rest(&self, now: SystemTime) -> bool {
        let Ok(since) = now.duration_since(UNIX_EPOCH) else {
            return false;
        };
        let last = self.written.0.max(self.changed.0);
        i64::try_from(since.as_secs()).is_ok_and(|secs| secs - last >= AT_REST_SECS)
    }

    /// What stands for a file that is too big to read.
    fn words(&self) -> String {
        format!("big:{}:{}.{}:{}.{}", self.len, self.written.0, self.written.1, self.changed.0, self.changed.1)
    }
}

/// What was read of the files that were left alone.
fn kept() -> MutexGuard<'static, BTreeMap<PathBuf, (Stamp, String)>> {
    static KEPT: Mutex<BTreeMap<PathBuf, (Stamp, String)>> = Mutex::new(BTreeMap::new());
    KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
thread_local! {
    /// How many files this thread has read whole (a test says whether a file was read again).
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The words of `run` that are files inside `dir`, each with where it is: a word that is a relative path (no root, no `..`) and is a
/// regular file there once links are followed (`run.sh`, `./bin/tool`), or is one with the ending that a program has on this system
/// (`target/release/demo` is `demo.exe` where cargo builds that: `run_names::file_in`). An interpreter (`sh`, `python3`), a flag and a program
/// that is not built yet are not.
pub fn named_files(run: &[String], dir: &Path) -> Vec<(String, PathBuf)> {
    run.iter()
        .filter(|word| {
            let path = Path::new(word.as_str());
            !word.is_empty() && path.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        })
        .filter_map(|word| super::run_names::file_in(dir, word).map(|path| (word.clone(), path)))
        .collect()
}

/// The script languages whose files that stand together are one program: a Python program is its `.py` files, a Node one its `.mjs`, `.cjs` and `.js` files
/// (and the TypeScript files that a runtime of it reads).
const SCRIPT_FAMILIES: [&[&str]; 2] = [&["py"], &["mjs", "cjs", "js", "mts", "cts", "ts"]];

/// The folders that hold no script of the program: what a package manager or an interpreter puts there, and the folders that begin with a dot (a repository, a cache).
const NOT_THE_PROGRAMS: [&str; 5] = ["node_modules", "__pycache__", "site-packages", "venv", "target"];

/// What the script files of a program may be: the files, their bytes together, and the entries of the folders looked at to find them. A program is a few files; a folder over a cap
/// is not pinned in part (the part that was not looked at could be what runs), so `pin` says why in words and the discovery makes the manifest invalid with them.
#[derive(Clone, Copy, Debug)]
struct Caps {
    files: usize,
    bytes: u64,
    entries: usize,
}

const SCRIPT_CAPS: Caps = Caps { files: 512, bytes: 16 << 20, entries: 8192 };

/// The extensions of the family that a file belongs to: the one of its ending in any case of letters, if it has one.
fn family_of(path: &Path) -> Option<&'static [&'static str]> {
    let ending = path.extension()?.to_str()?.to_ascii_lowercase();
    SCRIPT_FAMILIES.iter().copied().find(|family| family.contains(&ending.as_str()))
}

/// The script files that stand with the scripts that `run` names: for each named file that is a script of a family, the files of that family in its folder and below it, each with the name
/// it has below `dir` (with `/`) and where it is, in the order of the names, and without the named file itself (it is pinned as `named_files` pins it). A link to a file is a file and one to
/// a folder is looked into once, as `luau_files` does. The words that say why the folder holds too much.
fn script_files(run: &[String], dir: &Path, caps: Caps) -> Result<Vec<(String, PathBuf)>, String> {
    let named = named_files(run, dir);
    let mut roots: Vec<(PathBuf, &'static [&'static str])> = Vec::new();
    for (word, path) in &named {
        let (Some(family), Some(root)) = (family_of(path), dir.join(word).parent().map(Path::to_path_buf)) else { continue };
        if !roots.iter().any(|(seen, kind)| *seen == root && *kind == family) {
            roots.push((root, family));
        }
    }
    let skip: HashSet<&Path> = named.iter().map(|(_, path)| path.as_path()).collect();
    let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
    let (mut bytes, mut looked_at) = (0u64, 0usize);
    for (root, family) in roots {
        // The folders that were looked into, by where they really are: a link that leads back is no loop.
        let mut led_into: HashSet<PathBuf> = HashSet::new();
        let mut pending: Vec<PathBuf> = vec![root];
        while let Some(folder) = pending.pop() {
            if !std::fs::canonicalize(&folder).is_ok_and(|real| led_into.insert(real)) {
                continue;
            }
            let unread = |err: std::io::Error| format!("a script plugin's folder cannot be read ({})", crate::io_words::why(&err));
            let mut entries = std::fs::read_dir(&folder).map_err(unread)?.collect::<Result<Vec<_>, _>>().map_err(unread)?;
            entries.sort_by_key(|entry| entry.file_name());
            for entry in entries {
                looked_at += 1;
                if looked_at > caps.entries {
                    return Err(format!("a script plugin's folder holds more than {} files and folders (a plugin is a few files)", caps.entries));
                }
                let name = entry.file_name();
                let path = entry.path();
                let Ok(kind) = entry.file_type() else { continue };
                // What the entry is once a link is followed: a link that leads nowhere is neither.
                let meta = if kind.is_symlink() { std::fs::metadata(&path).ok() } else { entry.metadata().ok() };
                let Some(meta) = meta else { continue };
                if meta.is_dir() {
                    let lower = name.to_string_lossy().to_ascii_lowercase();
                    if !lower.starts_with('.') && !NOT_THE_PROGRAMS.contains(&lower.as_str()) {
                        pending.push(path);
                    }
                } else if meta.is_file() && family_of(&path).is_some_and(|kind| kind == family) && !skip.contains(path.as_path()) {
                    bytes = bytes.saturating_add(meta.len());
                    if bytes > caps.bytes {
                        return Err(format!("a script plugin's script files weigh at most {} MiB together, and its folder has more", caps.bytes >> 20));
                    }
                    let rel = path.strip_prefix(dir).unwrap_or(&path).components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                    found.insert(rel, path);
                    if found.len() > caps.files {
                        return Err(format!("a script plugin holds at most {} script files beside its program, and its folder has more", caps.files));
                    }
                }
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// What an approval pins of the program that `run` names: one digest of the files that it names (`digest_at`), joined, for a Python or a Node program, by the script files that
/// stand with them (`script_files`). A program with no such files has the digest of its named files and no other, as it always had, so an approval that was given before is
/// still the approval. `None` when `run` names no file that is there; the words that say why where the folder holds more script files than a program is.
pub fn pin(run: &[String], dir: &Path) -> Result<Option<String>, String> {
    pin_at(run, dir, SystemTime::now(), MAX_READ, SCRIPT_CAPS)
}

fn pin_at(run: &[String], dir: &Path, now: SystemTime, max_read: u64, caps: Caps) -> Result<Option<String>, String> {
    let Some(named) = digest_at(run, dir, now, max_read) else {
        return Ok(None);
    };
    let beside = script_files(run, dir, caps)?;
    if beside.is_empty() {
        return Ok(Some(named));
    }
    // A version of the way it is written, so that a later way is another digest and not a half-read one.
    let mut lines = format!("run-files scripts 1\n{named}\n");
    for (rel, path) in &beside {
        lines.push_str(rel);
        lines.push('\0');
        lines.push_str(&file_digest(path, now, max_read));
        lines.push('\n');
    }
    Ok(Some(crate::sha256::hex(lines.as_bytes())))
}

/// One digest of what the files that `run` names hold, or `None` when it names none that is there. The word goes into it with the file's
/// own digest, so that the same bytes under another name are another program. What the tests of a plain program read: `pin` is the one that an approval takes.
#[cfg(test)]
pub fn digest(run: &[String], dir: &Path) -> Option<String> {
    pin(run, dir).ok().flatten()
}

fn digest_at(run: &[String], dir: &Path, now: SystemTime, max_read: u64) -> Option<String> {
    let files = named_files(run, dir);
    if files.is_empty() {
        return None;
    }
    let mut lines = String::new();
    for (word, path) in &files {
        lines.push_str(word);
        lines.push('\0');
        lines.push_str(&file_digest(path, now, max_read));
        lines.push('\n');
    }
    Some(crate::sha256::hex(lines.as_bytes()))
}

/// The digest of one file: of its bytes, or of its size and times when it is over `max_read`, or a word when it is gone or cannot be read
/// (each of those is a change from what it was). The files of a Luau plugin are pinned with it too (`luau_files`), so that one cache holds what was read.
pub(super) fn file_digest(path: &Path, now: SystemTime, max_read: u64) -> String {
    file_digest_by(path, now, max_read, Stamp::of)
}

/// `file_digest` with the stamp that a system gives a file, as a function: a test says what a Windows gives (`Stamp::of` is this system's own).
fn file_digest_by(path: &Path, now: SystemTime, max_read: u64, stamp_of: fn(&std::fs::Metadata) -> Stamp) -> String {
    let Ok(meta) = std::fs::metadata(path) else {
        return "gone".to_string();
    };
    let stamp = stamp_of(&meta);
    // What was read stands for the file only where the stamp names it. Elsewhere a file that is written again with its time of writing put back has the same stamp (b4314), so it is read at each look.
    let remembered = if stamp.names_a_file() { kept().get(path).filter(|(seen, _)| *seen == stamp).map(|(_, digest)| digest.clone()) } else { None };
    if let Some(digest) = remembered {
        return digest;
    }
    let digest = if stamp.len > max_read { stamp.words() } else { read_digest(path).unwrap_or_else(|| "unreadable".to_string()) };
    if stamp.names_a_file() && stamp.at_rest(now) {
        let mut kept = kept();
        if kept.len() >= KEPT_AT_MOST {
            kept.clear();
        }
        kept.insert(path.to_path_buf(), (stamp, digest.clone()));
    }
    digest
}

/// The digest of bytes that are held in memory: what `read_digest` says of a file that holds these bytes, so that code that was read once is judged by the very bytes that it
/// runs (`luau_files::Bundle`) and an approval that was pinned from the disk (`file_digest`) agrees with it.
#[cfg(any(feature = "luau", test))]
pub(super) fn bytes_digest(bytes: &[u8]) -> String {
    let mut hashes = String::new();
    // A file that holds nothing has one chunk, the empty one, as `read_digest` finds it.
    let mut chunks: Vec<&[u8]> = bytes.chunks(CHUNK as usize).collect();
    if chunks.is_empty() {
        chunks.push(&[]);
    }
    for chunk in chunks {
        hashes.push_str(&crate::sha256::hex(chunk));
        hashes.push('\n');
    }
    crate::sha256::hex(hashes.as_bytes())
}

/// The digest of a file's bytes, taken a megabyte at a time: the hash of the list of the hashes of its chunks.
fn read_digest(path: &Path) -> Option<String> {
    #[cfg(test)]
    READS.with(|reads| reads.set(reads.get() + 1));
    let mut file = std::fs::File::open(path).ok()?;
    let mut chunk = Vec::new();
    let mut hashes = String::new();
    loop {
        chunk.clear();
        let read = (&mut file).take(CHUNK).read_to_end(&mut chunk).ok()?;
        if read == 0 && !hashes.is_empty() {
            break;
        }
        hashes.push_str(&crate::sha256::hex(&chunk));
        hashes.push('\n');
        if read == 0 {
            break;
        }
    }
    Some(crate::sha256::hex(hashes.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::time::Duration;

    /// A folder of the test's own, made.
    fn folder(name: &str) -> Scratch {
        let dir = Scratch::new(name);
        dir.create();
        dir
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    /// A moment far enough on for every file of a test to count as left alone.
    fn later() -> SystemTime {
        SystemTime::now() + Duration::from_secs(3600)
    }

    #[test]
    fn only_the_words_of_run_that_are_files_in_the_folder_are_named() {
        let dir = folder("run-files-named");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("run.sh"), "x").unwrap();
        std::fs::write(dir.join("bin/tool"), "x").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let run = words(&["sh", "run.sh", "--flag", "./bin/tool", "sub", "../up.sh", "/etc/hosts", "missing.sh", ""]);
        let named: Vec<String> = named_files(&run, &dir).into_iter().map(|(word, _)| word).collect();
        assert_eq!(named, words(&["run.sh", "./bin/tool"]), "an interpreter, a flag, a folder, a path out of the folder, an absolute path and a file that is not there name nothing");
    }

    #[test]
    fn nothing_named_that_is_there_is_no_digest() {
        let dir = folder("run-files-none");
        assert_eq!(digest(&words(&["python3", "-m", "tool"]), &dir), None);
        assert_eq!(digest(&words(&["target/release/not-built-yet"]), &dir), None, "a program that is not built has nothing to pin");
        assert_eq!(digest(&[], &dir), None);
    }

    #[test]
    fn the_digest_follows_what_a_named_file_holds_and_nothing_else() {
        let dir = folder("run-files-follow");
        std::fs::write(dir.join("run.sh"), "echo one\n").unwrap();
        std::fs::write(dir.join("other.sh"), "echo other\n").unwrap();
        let run = words(&["sh", "run.sh"]);
        let first = digest(&run, &dir).expect("run.sh is named");
        assert_eq!(digest(&run, &dir), Some(first.clone()), "the same bytes are the same digest");
        std::fs::write(dir.join("other.sh"), "echo changed\n").unwrap();
        assert_eq!(digest(&run, &dir), Some(first.clone()), "a file that run does not name is not pinned");
        std::fs::write(dir.join("run.sh"), "echo two\n").unwrap();
        let second = digest(&run, &dir).unwrap();
        assert_ne!(second, first, "a named file that was written again is another program");
        std::fs::remove_file(dir.join("run.sh")).unwrap();
        assert_eq!(digest(&run, &dir), None, "a program that was taken away is no digest, which is not the one that was approved");
        assert_ne!(digest(&words(&["sh", "run.sh", "other.sh"]), &dir), Some(first), "a second file named is a second part of the program");
    }

    #[test]
    fn the_same_bytes_under_another_name_are_another_program() {
        let dir = folder("run-files-name");
        std::fs::write(dir.join("a.sh"), "echo\n").unwrap();
        std::fs::write(dir.join("b.sh"), "echo\n").unwrap();
        assert_ne!(digest(&words(&["sh", "a.sh"]), &dir), digest(&words(&["sh", "b.sh"]), &dir));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_to_the_file_that_would_run() {
        let dir = folder("run-files-link");
        let outside = folder("run-files-link-target");
        std::fs::write(outside.join("real.sh"), "echo one\n").unwrap();
        crate::os_fs::symlink(outside.join("real.sh"), dir.join("run.sh")).unwrap();
        let run = words(&["sh", "run.sh"]);
        let first = digest(&run, &dir).expect("a link to a file is a file");
        std::fs::write(outside.join("real.sh"), "echo two\n").unwrap();
        assert_ne!(digest(&run, &dir), Some(first), "what the link leads to is what runs, so what it leads to is what is pinned");
    }

    /// A file written again with the same size and the time of writing put back (b4314), as a Windows tells it: nothing in what the system says of the file tells the two apart, so what was
    /// read of it cannot stand for it, and the file is read at each look.
    #[test]
    fn where_the_system_names_no_file_one_that_was_written_again_with_its_time_put_back_is_read_again() {
        let dir = folder("run-files-unnamed");
        let path = dir.join("run.sh");
        std::fs::write(&path, "echo one\n").unwrap();
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        let before = READS.with(|reads| reads.get());
        let now = later();
        let first = file_digest_by(&path, now, MAX_READ, Stamp::windows_tells);
        std::fs::write(&path, "echo two\n").unwrap();
        std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_modified(written).unwrap();
        let second = file_digest_by(&path, now, MAX_READ, Stamp::windows_tells);
        assert_ne!(second, first, "a file that was written again is another program whatever its time of writing says");
        assert_eq!(READS.with(|reads| reads.get()) - before, 2, "it was read at the second look and not remembered");
    }

    /// A Windows names no file, so what was read is not kept there (the test above, and the one below that reads the file as this system tells it): this one is of a system that does.
    #[cfg(unix)]
    #[test]
    fn a_file_that_was_left_alone_is_read_once_and_one_that_was_written_again_is_read_again_with_its_old_times_put_back() {
        let dir = folder("run-files-kept");
        let path = dir.join("run.sh");
        std::fs::write(&path, "echo one\n").unwrap();
        let run = words(&["sh", "run.sh"]);
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        let reads = || READS.with(|reads| reads.get());
        let before = reads();

        let now = later();
        let first = digest_at(&run, &dir, now, MAX_READ).unwrap();
        assert_eq!(reads() - before, 1);
        assert_eq!(digest_at(&run, &dir, now, MAX_READ), Some(first.clone()));
        assert_eq!(digest_at(&run, &dir, now, MAX_READ), Some(first.clone()));
        assert_eq!(reads() - before, 1, "a file that was left alone is not read again");

        // The same size, the time of writing put back: only the time of change, which nobody can set, tells.
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&path, "echo two\n").unwrap();
        std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_modified(written).unwrap();
        let second = digest_at(&run, &dir, now, MAX_READ).unwrap();
        assert_ne!(second, first, "a file that was written again is another program whatever its time of writing says");
        assert_eq!(reads() - before, 2);
    }

    /// The same fault as this system really tells a file: written again with the same size and its time of writing put back, a file is read again (a Unix has the time of change to tell it by, a
    /// Windows reads at each look), so that an approval is never kept for a program that is not the one that was approved.
    #[test]
    fn a_file_that_was_written_again_with_its_time_put_back_is_read_again_on_every_system() {
        let dir = folder("run-files-put-back");
        let path = dir.join("run.sh");
        std::fs::write(&path, "echo one\n").unwrap();
        let run = words(&["sh", "run.sh"]);
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        let now = later();
        let first = digest_at(&run, &dir, now, MAX_READ).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&path, "echo two\n").unwrap();
        std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_modified(written).unwrap();
        let second = digest_at(&run, &dir, now, MAX_READ).unwrap();
        assert_ne!(second, first, "a file that was written again is another program whatever its time of writing says");
    }

    #[test]
    fn a_file_that_changed_a_moment_ago_is_never_kept() {
        let dir = folder("run-files-racy");
        std::fs::write(dir.join("run.sh"), "echo one\n").unwrap();
        let run = words(&["sh", "run.sh"]);
        // The moment of the looks is the moment of the write, whatever the machine's load is, so that the test does not wait for a clock.
        let moment = std::fs::metadata(dir.join("run.sh")).unwrap().modified().unwrap();
        let before = READS.with(|reads| reads.get());
        let _ = digest_at(&run, &dir, moment, MAX_READ);
        let _ = digest_at(&run, &dir, moment + Duration::from_secs(1), MAX_READ);
        assert_eq!(READS.with(|reads| reads.get()) - before, 2, "what was written in the last two seconds is read each time");
        let _ = digest_at(&run, &dir, moment + Duration::from_secs(3), MAX_READ);
        let _ = digest_at(&run, &dir, moment + Duration::from_secs(3), MAX_READ);
        // Where the system names its files the second of these looks finds what the first read kept; where it does not (`Stamp::names_a_file`) nothing is kept and each look reads.
        let names_files = Stamp::of(&std::fs::metadata(dir.join("run.sh")).unwrap()).names_a_file();
        assert_eq!(READS.with(|reads| reads.get()) - before, if names_files { 3 } else { 4 }, "and once it has been left alone for two seconds it is read once more and, where files are named, kept");
    }

    #[test]
    fn a_file_over_the_cap_is_known_by_its_size_and_its_times_and_is_not_read() {
        let dir = folder("run-files-big");
        let path = dir.join("big.bin");
        std::fs::write(&path, vec![7u8; 64]).unwrap();
        let run = words(&["./big.bin"]);
        let before = READS.with(|reads| reads.get());
        let first = digest_at(&run, &dir, later(), 16).unwrap();
        assert_eq!(READS.with(|reads| reads.get()) - before, 0, "a file over the cap is not read");
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&path, vec![9u8; 64]).unwrap();
        assert_ne!(digest_at(&run, &dir, later(), 16), Some(first), "a write changes its time of change");
    }

    #[test]
    fn a_file_of_several_chunks_is_read_whole_and_an_empty_one_has_a_digest() {
        let dir = folder("run-files-chunks");
        let size = (CHUNK as usize) * 2 + 5;
        let mut bytes = vec![1u8; size];
        std::fs::write(dir.join("big.bin"), &bytes).unwrap();
        std::fs::write(dir.join("empty"), b"").unwrap();
        let big = words(&["./big.bin"]);
        let first = digest(&big, &dir).unwrap();
        *bytes.last_mut().unwrap() = 2;
        std::fs::write(dir.join("big.bin"), &bytes).unwrap();
        assert_ne!(digest(&big, &dir), Some(first), "a byte in the last chunk is a change");
        assert!(digest(&words(&["./empty"]), &dir).is_some(), "an empty file is there, and is named");
    }

    #[test]
    fn the_digest_of_bytes_in_memory_is_what_a_file_that_holds_them_has() {
        let dir = folder("run-files-bytes");
        let chunk = CHUNK as usize;
        // Nothing, one byte, a chunk less one, a chunk, a chunk and one, two chunks, and two chunks and a few bytes: where `read_digest` ends a file's list of hashes changes at each.
        for size in [0, 1, chunk - 1, chunk, chunk + 1, chunk * 2, chunk * 2 + 5] {
            let bytes: Vec<u8> = (0..size).map(|at| (at % 251) as u8).collect();
            let path = dir.join(format!("f{size}"));
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(Some(bytes_digest(&bytes)), read_digest(&path), "{size} bytes");
        }
        assert_ne!(bytes_digest(b"one"), bytes_digest(b"two"));
    }
}

// What an approval pins of a script plugin: the program, and the script files of its language that stand with it.
#[cfg(test)]
#[path = "script_pin_tests.rs"]
mod script_pin_tests;
