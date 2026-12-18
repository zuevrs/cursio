//! Whether an update that took on one copy of an agent is one for the program that the next Thread runs. The decision alone, in plain std: what looks at the disk is handed in, so that a test asks it
//! for any program and any version.
//!
//! `in_place` changes and reads the copy that was found before the line ran. A Thread does not start "the copy that was found before the line": it starts what its adapter is handed when the Thread
//! begins (`acp::cli::own_program_env`), which is the program that the person named in their own environment where they named one (`CLAUDE_CODE_EXECUTABLE`), and else the copy that `agents::find` says THEN,
//! with whatever the person's shell has told Cursio since the press. Where that is another file than the one that the line changed, and it says another version, "Updated to 2.1.9" would be told of a
//! program that no Thread runs.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The program that the next Thread runs, as far as it can be told here.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Next {
    /// The copy that Cursio hands the adapter where the person named none: the one that `agents::find` says now.
    Found(PathBuf),
    /// The program that the person named in their own environment: a Thread runs it as it is. Its place is the person's, so it is never put into a row, a notice or a log, and `Debug` leaves it out.
    Named(PathBuf),
    /// None is known: the agent has no such word, no copy is found, or the word is empty or no whole place (the adapter's own rules say what it runs then, and Cursio does not guess them).
    Unknown,
}

impl std::fmt::Debug for Next {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Next::Found(program) => write!(out, "Found({program:?})"),
            Next::Named(_) => out.write_str("Named(..)"),
            Next::Unknown => out.write_str("Unknown"),
        }
    }
}

/// What an update that took, on a copy that says `now`, comes to for the program that the next Thread runs.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Tie {
    /// The next Thread runs the copy that was changed, or a program that says the same version, or nothing is known of what it runs: the update took.
    Took,
    /// The next Thread runs a program that says `still`, and the line did not change it. `elsewhere` is the copy that runs and the copy that the line changed, where the program is a copy that Cursio
    /// found and the changed one is the newer; the program that the person named is never told back to them.
    Stayed { still: String, elsewhere: Option<(PathBuf, PathBuf)> },
    /// The program that the next Thread runs does not say its version, and why.
    Unread { why: String },
}

/// The program that the person's word names: a whole place and nothing else. An empty word names none (`claudeCliPath` of the adapter asks `if (process.env.CLAUDE_CODE_EXECUTABLE)`, and an empty
/// text is false there), and a bare name or a place that is relative is found by the adapter's own rules, which are not Cursio's to guess.
pub(super) fn named_program(word: &OsStr) -> Option<PathBuf> {
    let place = Path::new(word);
    (!word.is_empty() && place.is_absolute()).then(|| place.to_path_buf())
}

/// Whether the update that changed `updated` and left it on `now` is one for what the next Thread runs. `same` says whether two places are one file, `newer` whether the second version is a higher one
/// than the first, and `read` what a program says its version is: the program that the Thread runs is asked only where it is another file than the one that was changed.
pub(super) fn tie(
    now: &str,
    updated: &Path,
    next: &Next,
    same: impl Fn(&Path, &Path) -> bool,
    newer: impl Fn(&str, &str) -> bool,
    read: impl FnOnce(&Path) -> Result<String, String>,
) -> Tie {
    let (run, named) = match next {
        Next::Found(run) => (run, false),
        Next::Named(run) => (run, true),
        Next::Unknown => return Tie::Took,
    };
    if same(run, updated) {
        return Tie::Took;
    }
    match read(run) {
        Ok(said) if said == now => Tie::Took,
        Ok(said) => {
            let elsewhere = (!named && newer(&said, now)).then(|| (run.clone(), updated.to_path_buf()));
            Tie::Stayed { still: said, elsewhere }
        }
        Err(why) => Tie::Unread { why },
    }
}
