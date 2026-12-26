//! What a program said when it was asked for its version, kept between two runs of `cursio agent list` (fix131 r6).
//!
//! An agent's program takes from a fraction of a second to a few seconds to say `--version` (it is often a script that starts a runtime, and
//! the system's security software looks at every start), and the answer does not change until the program does. So the answer is kept by what
//! the program IS on the disk: its path, its size and the time it was last changed. An upgrade changes the file, and the next list asks again.
//! Two things that the key cannot see are why an answer is also trusted for a day only: a shim (mise, volta, pyenv) keeps its own size and time
//! when the program under it is upgraded, and a program that is taken away and put back by a copy that keeps the time.
//!
//! Only an answer is kept: a program that did not say its version in time, or said it with an error, is asked again at the next list, for
//! it may have been slow because the Mac was busy. The file is Cursio's own and is written by `atomic_file`, whole or not at all; one that
//! cannot be read or written is no error, the list is asked for as it was before the file was thought of.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a kept answer is trusted at the most.
const TRUSTED_FOR: Duration = Duration::from_secs(24 * 60 * 60);

/// The most programs that the file holds: the oldest answers go first. The agents Cursio knows, each found in a few places, fit well under it, so this is
/// room for every Mac and a bound for the file of one that has moved its programs about for years.
const MOST_KEPT: usize = 64;

/// The most bytes of the file that are read: what one of ours is is a few kilobytes, and a file of another kind in its place is not read to the end.
const MOST_READ: u64 = 256 * 1024;

// Serialize the read/merge/write of overlapping catalogue scans. No program runs under this lock.
static SAVING: Mutex<()> = Mutex::new(());

/// What has been let go of in this process (`Versions::forget`): each program with the moment of it, counted by a clock that goes up at every one. A list that opened the file, or that began to ask a program,
/// before that moment does not know of it, and would believe the answer that an update has made old, or put it back in the file: it asks `gone_since` before it does either.
static LET_GO: Mutex<LetGo> = Mutex::new(LetGo { clock: 0, at: BTreeMap::new() });

struct LetGo {
    clock: u64,
    at: BTreeMap<String, u64>,
}

/// The moment it is now, as `gone_since` counts it. A clock that cannot be read (a panic held it) says the beginning: nothing is then known to have been let go of, as before.
fn clock() -> u64 {
    LET_GO.lock().map_or(0, |gone| gone.clock)
}

/// Notes that `key` is let go of now. Only the latest `MOST_KEPT` are remembered: a list that began before an older one is long over.
fn let_go(key: &str) {
    let Ok(mut gone) = LET_GO.lock() else { return };
    gone.clock += 1;
    let now = gone.clock;
    gone.at.insert(key.to_string(), now);
    while gone.at.len() > MOST_KEPT {
        let oldest = gone.at.iter().min_by_key(|(_, at)| **at).map(|(key, _)| key.clone());
        match oldest {
            Some(oldest) => gone.at.remove(&oldest),
            None => break,
        };
    }
}

/// Whether `key` was let go of after the moment `since`.
fn gone_since(key: &str, since: u64) -> bool {
    LET_GO.lock().is_ok_and(|gone| gone.at.get(key).is_some_and(|at| *at > since))
}

/// What a program was when it said its version, and what it said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    size: u64,
    /// The time the file was last changed, in nanoseconds since 1970.
    changed: u128,
    /// When it was asked, in seconds since 1970.
    asked_at: u64,
    version: String,
}

/// The file as it is written.
#[derive(Default, Serialize, Deserialize)]
struct Book {
    #[serde(default)]
    programs: BTreeMap<String, Kept>,
}

/// The answers that are known now and the file that they come from and go back to.
pub(super) struct Versions {
    file: PathBuf,
    /// Local answers and the generation of each pending write or removal.
    known: Mutex<(Book, BTreeMap<String, u64>)>,
    /// The moment the file was read (`clock`): what was let go of after it is not in what is known.
    opened: u64,
}

impl Versions {
    /// What the file at `file` holds, or nothing where it is not there or is not ours to read.
    pub(super) fn open(file: &Path) -> Versions {
        let opened = clock();
        let book = read_book(file).unwrap_or_default();
        Versions { file: file.to_path_buf(), known: Mutex::new((book, BTreeMap::new())), opened }
    }

    /// The version that `program` says: what was kept of it while it is still the file that said it, else what `ask` finds out (and keeps).
    /// `ask` is run with nothing held, so that the programs of one list are asked together.
    pub(super) fn version_of(&self, program: &Path, ask: impl FnOnce() -> Option<String>) -> Option<String> {
        let asked = clock();
        let stamp = stamp_of(program);
        let key = key_of(program);
        let now = seconds_now();
        if let Some((size, changed)) = stamp
            // What was let go of after the file was read is not believed, whatever it held: an update has ended since.
            && !gone_since(&key, self.opened)
            && let Ok(held) = self.known.lock()
            && let Some(kept) = held.0.programs.get(&key)
            && kept.size == size
            && kept.changed == changed
            // An answer that says it was asked after now was stamped by a clock that was ahead and has been put right: it is asked again, not believed until the clock catches up.
            && now.checked_sub(kept.asked_at).is_some_and(|age| age < TRUSTED_FOR.as_secs())
        {
            return Some(kept.version.clone());
        }
        let version = ask();
        // An update that ended while the program was asked may have been asked before it: the answer is told to this list and is not kept, so the next one asks again.
        if let (Some(version), Some((size, changed))) = (&version, stamp)
            && !gone_since(&key, asked)
            && let Ok(mut held) = self.known.lock()
        {
            held.1.insert(key.clone(), asked);
            held.0.programs.insert(key, Kept { size, changed, asked_at: now, version: version.clone() });
        }
        version
    }

    /// Forgets what was kept of `program`: an update that ended may have changed what the program says without changing what the file looks like (a shim, or a launcher that npm unpacks with the
    /// size and the time that every version of it has), and the answer that was kept would be believed for a day.
    pub(super) fn forget(&self, program: &Path) {
        let key = key_of(program);
        let Ok(_saving) = SAVING.lock() else { return };
        let_go(&key);
        if let Ok(mut held) = self.known.lock() {
            held.0.programs.remove(&key);
            held.1.insert(key, clock());
        }
    }

    /// Puts what is known in the file when it is more than the file holds. A file that cannot be written is left as it is: the list that was
    /// just made is no worse for it.
    pub(super) fn save(&self) {
        let Ok(_saving) = SAVING.lock() else { return };
        let Ok(mut held) = self.known.lock() else { return };
        if held.1.is_empty() {
            return;
        }
        // Another scan may have learned about a different copy, even one
        // with the same name. Only commit paths this scan actually touched.
        let mut book = read_book(&self.file).unwrap_or_default();
        let mut changed = false;
        for (key, since) in &held.1 {
            if gone_since(key, *since) {
                continue;
            }
            if let Some(answer) = held.0.programs.get(key) {
                book.programs.insert(key.clone(), answer.clone());
                changed = true;
            } else {
                changed |= book.programs.remove(key).is_some();
            }
        }
        if !changed {
            held.1.clear();
            return;
        }
        while book.programs.len() > MOST_KEPT {
            let oldest = book.programs.iter().min_by_key(|(_, kept)| kept.asked_at).map(|(key, _)| key.clone());
            match oldest {
                Some(oldest) => book.programs.remove(&oldest),
                None => break,
            };
        }
        let Ok(bytes) = serde_json::to_vec(&book) else { return };
        if crate::atomic_file::write(&self.file, &bytes, crate::atomic_file::PRIVATE).is_ok() {
            held.1.clear();
        }
    }
}

/// What an answer is filed under for `program`: its place, spelled so that every spelling of one place is one key (`os_fs::place_text`; on a PC `C:\Ann\npm\codex.cmd` and `c:/ann/NPM/codex.cmd` are one file). An update that
/// ended lets go of the answer by the spelling that it found the program by, and a list that reads the version by another spelling of it must not believe what was kept before the update.
fn key_of(program: &Path) -> String {
    crate::os_fs::place_text(program)
}

/// The size and the time of change of the file that `program` stands for (a link is followed: it is the file that is run), or nothing where
/// it cannot be looked at, which keeps nothing and asks every time.
fn stamp_of(program: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(program).ok()?;
    let changed = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some((meta.len(), changed))
}

fn seconds_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The file's answers, or none when it is not there, is too big, or is not what `save` writes.
fn read_book(file: &Path) -> Option<Book> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(file).ok()?.take(MOST_READ + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST_READ {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Where the answers are kept: in Cursio's own folder (`CURSIO_HOME` moves it, as it moves every file of ours).
pub(super) fn file() -> PathBuf {
    crate::config::data_dir().join("program-versions.json")
}

#[cfg(test)]
#[path = "catalogue_versions_clock_tests.rs"]
mod clock_tests;

#[cfg(test)]
#[path = "catalogue_versions_forget_tests.rs"]
mod forget_tests;

#[cfg(all(test, windows))]
#[path = "catalogue_versions_shim_tests.rs"]
mod shim_tests;

#[cfg(all(test, windows))]
#[path = "catalogue_versions_alias_tests.rs"]
mod alias_tests;

#[cfg(test)]
mod overlapping_scans {
    use super::*;

    #[test]
    fn background_save_preserves_the_refreshed_copy_and_another_agent() {
        let scratch = crate::testkit::scratch::Scratch::new("versions-overlap");
        let dir = scratch.create();
        let file = dir.join("versions.json");
        let active = dir.join("user").join("cli");
        let other = dir.join("system").join("cli");
        let second = dir.join("another");
        for path in [&active, &other, &second] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"shim").unwrap();
        }
        let old = Versions::open(&file);
        old.version_of(&active, || Some("1".into()));
        old.version_of(&other, || Some("3".into()));
        old.save();
        let background = Versions::open(&file);
        let update = Versions::open(&file);
        update.forget(&active);
        update.save();
        assert_eq!(background.version_of(&active, || None), None);
        let retry = Versions::open(&file);
        retry.version_of(&active, || Some("2".into()));
        retry.save();
        background.version_of(&second, || Some("4".into()));
        background.save();
        let reopened = Versions::open(&file);
        for (path, expected) in [(&active, "2"), (&other, "3"), (&second, "4")] {
            assert_eq!(reopened.version_of(path, || None).as_deref(), Some(expected));
        }
    }
}
