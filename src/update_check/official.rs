//! Whether the build that runs is the one that was published: the checksum of the program file against the release's signed list (`signed.rs`).
//!
//! A release's `SHA256SUMS` can hold one line more than the files of the release: the checksum of the program inside the app (`program_name`). A build that holds the release key asks for the
//! list and its signature of its own release, checks the signature, and looks for that line: the program that runs has the checksum that was signed (`Verified`), has another (`Different`: a
//! build of the source, or a program that was changed after it was published), or the list names none for it (`NotCovered`, which is every release before the line was added).
//!
//! GitHub is told nothing of the version that a person runs: the files are asked for only when the version that runs IS the newest one that the daily look found (`due`), the one that a person who
//! downloads the newest release asks for too. A person on an older version is told that only the newest release is looked at. The answer is kept in `update.json` for the program file that it
//! was made for (`stamp`), so a start of the same build asks nothing, and a build that was replaced, or a file that changed, asks again.

use super::download::{self, Failure, System, Tools};
use super::signed::Sums;
use super::{DAY, Record};
use crate::io_words;
use std::path::Path;

/// What the release's signed list says of the program that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The list is signed by the release key and holds this program's checksum: it is the build that was published.
    Verified,
    /// The list is signed and gives the program another checksum: it is not the build that was published (a build of the source, or a file that was changed).
    Different,
    /// The list is signed and does not name the program: the release published no checksum of it, so nothing is said either way.
    NotCovered,
    /// The release has no signature at all, so there is nothing to check the program against.
    Unsigned,
    /// The release has a signature that does not hold, or none that has a list under it.
    Refused,
}

impl Verdict {
    /// How the record keeps it.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Verified => "verified",
            Verdict::Different => "different",
            Verdict::NotCovered => "not-covered",
            Verdict::Unsigned => "unsigned",
            Verdict::Refused => "refused",
        }
    }

    /// The verdict that a word of the record stands for; anything else is none.
    pub fn from_word(word: &str) -> Option<Verdict> {
        [Verdict::Verified, Verdict::Different, Verdict::NotCovered, Verdict::Unsigned, Verdict::Refused].into_iter().find(|verdict| verdict.word() == word)
    }
}

/// The name that a release's list gives to the program of `system` at `version`: where it stands in the file that the release holds, the app in a disk image (an Intel release has its own list) or,
/// in the zip of Windows, the folder named like the version. The line of it is `HASH  NAME`, as `shasum` writes it (`release/signing/README.md`).
pub fn program_name(system: System, version: &str) -> String {
    match system {
        System::Mac | System::MacIntel => "Cursio.app/Contents/MacOS/cursio".to_string(),
        System::Windows => format!("{version}/cursio.exe"),
    }
}

/// What a verdict is made for: the version and the size and time of the program file, so that a build that was put in its place, or a file that was changed, is asked about again and a start of the
/// same one is not. None where the file cannot be looked at.
pub fn stamp(version: &str, exe: &Path) -> Option<String> {
    let meta = std::fs::metadata(exe).ok()?;
    let seconds = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(format!("{version} {} {seconds}", meta.len()))
}

/// Whether a verdict is wanted now for the program that `stamp` stands for. Only when the version that runs is the newest that the look found, so that GitHub is asked for the files of a release
/// that anyone who downloads the newest one asks for, and never for the one that a person runs while an older one. With a verdict made for this very stamp it is not; a try for this stamp that
/// ended in no verdict (GitHub was not reached) is made again after a day, not at each start.
pub fn due(record: &Record, installed: &str, stamp: &str, now: u64) -> bool {
    if record.newest.trim() != installed.trim() {
        return false;
    }
    if record.official_for != stamp {
        return true;
    }
    Verdict::from_word(&record.official).is_none() && now.checked_sub(record.official_at).is_none_or(|age| age >= DAY)
}

/// The verdict for the program at `exe`, of the version `version` of `repo`, in the system `system`: the signed list of the release is asked for into `dir`, and what it says of the program is
/// told. `Ok(None)` is another window at it. Failures are the road's (GitHub not reached, a disk that would not take the files) and are no verdict; a release with no signature, one whose signature does
/// not hold and one whose list does not name the program are verdicts. `dir` holds nothing of it afterwards.
pub fn check(tools: &Tools, repo: &str, version: &str, system: System, exe: &Path, dir: &Path) -> Result<Option<Verdict>, Failure> {
    let Some(key) = tools.key else { return Err(Failure::Refused) };
    let Some(tag) = download::tag_for(version) else { return Err(Failure::Refused) };
    let lock = match download::take(dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => return Ok(None),
        Err(error) => return Err(Failure::Disk(io_words::why(&error))),
    };
    let (list_part, signature_part) = (dir.join("SHA256SUMS.part"), dir.join("SHA256SUMS.sig.part"));
    let list = download::signed_list(tools, key, repo, &tag, &list_part, &signature_part);
    let _ = std::fs::remove_file(&list_part);
    let _ = std::fs::remove_file(&signature_part);
    let verdict = match list {
        Ok(None) => Ok(Verdict::Unsigned),
        Err(Failure::Signature) => Ok(Verdict::Refused),
        Err(other) => Err(other),
        Ok(Some(list)) => {
            let sums = Sums::parse(&String::from_utf8_lossy(&list));
            let name = program_name(system, version);
            if sums.names(&name) {
                download::sum_of(exe).map_err(Failure::Unchecked).map(|have| if sums.vouches(&name, &have) { Verdict::Verified } else { Verdict::Different })
            } else {
                Ok(Verdict::NotCovered)
            }
        }
    };
    drop(lock);
    // Nothing of it stays: the folder goes too, when it holds nothing.
    let _ = std::fs::remove_dir(dir);
    verdict.map(Some)
}

/// What a try came to, in the record: a verdict is kept with the stamp it was made for; a failure leaves none, with the time, so that `due` waits a day; another window at it changes nothing.
pub fn learn(mut record: Record, stamp: &str, result: &Result<Option<Verdict>, Failure>, now: u64) -> Record {
    match result {
        Ok(Some(verdict)) => record.official = verdict.word().to_string(),
        Ok(None) => return record,
        Err(_) => record.official.clear(),
    }
    record.official_for = stamp.to_string();
    record.official_at = now;
    record
}

/// What About says of the build that runs, from what the record holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Standing {
    /// Nothing is asked: Look for updates is off.
    Off,
    /// This build holds no release key (a build of the source before a key was put in), so it cannot be checked.
    NoKey,
    /// The look has not found out yet which release is the newest, or no verdict has been made yet.
    #[default]
    Waiting,
    /// A try ended in no verdict (GitHub was not reached); it is made again after a day.
    Trouble,
    /// The version that runs is not the newest one, and only the newest is looked at.
    NotNewest,
    /// A verdict.
    Is(Verdict),
}

/// The standing of the build that runs: `installed` is its version, `stamp` the one of its program file (none where it cannot be looked at).
pub fn standing(record: &Record, installed: &str, stamp: Option<&str>, check_updates: bool, has_key: bool) -> Standing {
    if !check_updates {
        return Standing::Off;
    }
    if !has_key {
        return Standing::NoKey;
    }
    // A verdict made for this very program file stays true when a newer release comes out: it is about the file and the release that published it.
    if let (Some(verdict), Some(stamp)) = (Verdict::from_word(&record.official), stamp)
        && record.official_for == stamp
    {
        return Standing::Is(verdict);
    }
    if !record.newest.is_empty() && record.newest.trim() != installed.trim() {
        return Standing::NotNewest;
    }
    // No verdict for this program file: a try for it that ended in none is trouble, and anything else is a wait for the first one.
    if record.official_at != 0 && stamp.is_some_and(|stamp| record.official_for == stamp) { Standing::Trouble } else { Standing::Waiting }
}
