//! The files that a plugin's `run` line names inside its folder, and one digest of what they hold.
//!
//! An approval pins the program as well as the manifest (fix108 `o2`): the person turned on `run = ["sh", "run.sh"]` AND the `run.sh` that
//! was there, so a `run.sh` that is edited, or a binary that a build writes anew, is `Needs approval` as a changed `plugin.toml` is. Only the
//! files that the words of `run` name are pinned, not what they load (a script that `source`s another one, a program's own libraries).
//!
//! The digest is asked for every two seconds for every plugin (`discover_one` runs at each look of the host), and a built program is
//! megabytes, so a file that has been left alone is not read again: what was read is kept with the file's stamp (device, inode, size,
//! times of writing and of change). A person can set the time of writing back, but not the time of change, so a file that was written
//! again is read again whatever its times say. A file that changed less than two seconds ago is never kept, so that a write that comes
//! in the same tick as the read cannot hide behind the stamp of the read.

use std::collections::BTreeMap;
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
struct Stamp {
    dev: u64,
    inode: u64,
    len: u64,
    written: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    fn of(meta: &std::fs::Metadata) -> Stamp {
        Stamp {
            dev: meta.dev(),
            inode: meta.ino(),
            len: meta.size(),
            written: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }

    /// Whether the file was left alone for `AT_REST_SECS` before `now`, by the later of its two times (a time ahead of the clock is not rest).
    fn at_rest(&self, now: SystemTime) -> bool {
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

/// One digest of what the files that `run` names hold, or `None` when it names none that is there. The word goes into it with the file's
/// own digest, so that the same bytes under another name are another program.
pub fn digest(run: &[String], dir: &Path) -> Option<String> {
    digest_at(run, dir, SystemTime::now(), MAX_READ)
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
    let Ok(meta) = std::fs::metadata(path) else {
        return "gone".to_string();
    };
    let stamp = Stamp::of(&meta);
    if let Some((_, digest)) = kept().get(path).filter(|(seen, _)| *seen == stamp) {
        return digest.clone();
    }
    let digest = if stamp.len > max_read { stamp.words() } else { read_digest(path).unwrap_or_else(|| "unreadable".to_string()) };
    if stamp.at_rest(now) {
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

    #[cfg_attr(windows, ignore = "a file written again with its old time of writing put back is taken for the same file on Windows")]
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
        assert_eq!(READS.with(|reads| reads.get()) - before, 3, "and once it has been left alone for two seconds it is read once more and kept");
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
