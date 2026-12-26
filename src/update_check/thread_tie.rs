//! Whether an update that took on one copy of an agent is one for the program that the next Thread runs. The decision alone, in plain std: what looks at the disk, the person's words and the places is handed
//! in, so that a test asks it for any program, any word and any version.
//!
//! An update changes and reads one copy: the one that was found before the line ran (`agent_update_run::in_place`) or the one that is found when a tab's line is over (`agents::read_after_update`). A Thread does
//! not start "the copy that was found": it starts what its adapter is handed when the Thread begins (`acp::cli::own_program_env`), which is the program that the person named in their own environment where
//! they named one (`CLAUDE_CODE_EXECUTABLE`; for Codex `CODEX_PATH` or `CURSIO_CODEX`, `codex_next`), and else the copy that `agents::find` says THEN, with whatever the person's shell has told Cursio since the
//! press. Where that is another file than the one that the line changed, and it says another version, "Updated to 2.1.9" would be told of a program that no Thread runs. What the program is and how it is read
//! is `update_check/thread_program.rs`; whether it is the same program is decided here.
//!
//! Where the person's setup starts the agent by a line of its own (`[agent_program]`, an `[[acp_agent]]` of the agent's name), the rules above are those of the card's line and no more: each is kept for the
//! line that the card knows (`claude_next`, `codex_line_next`), a place that the line names is the program that runs where it is the card's own program (`program_next`), and any other line is not known.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The program that the next Thread runs, as far as it can be told here.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Next {
    /// The copy that Cursio hands the adapter where the person named none: the one that `agents::find` says now.
    Found(PathBuf),
    /// The program that the person named in their own environment: a Thread runs it as it is. Its place is the person's, so it is never put into a row, a notice or a log, and `Debug` leaves it out.
    Named(PathBuf),
    /// None is known: the agent has no such word, no copy is found, the word is empty or no whole place, or the line that starts the Thread is one that the card does not know (the adapter's own rules say
    /// what it runs then, and Cursio does not guess them).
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
pub(crate) enum Tie {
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
pub(crate) fn named_program(word: &OsStr) -> Option<PathBuf> {
    let place = Path::new(word);
    (!word.is_empty() && place.is_absolute()).then(|| place.to_path_buf())
}

/// The `codex` that the next Thread of Codex's adapter runs, from the two words of the person's environment, whether this file is Cursio's own, and the `codex` that the places have (`found`).
/// `acp::cli::agent_command` makes the rule, and this is its order, nothing guessed past it:
/// 1. `CODEX_PATH`, whatever it holds, is the adapter's own word. Cursio puts no relay in front of it, so the adapter runs it as it is and `CURSIO_CODEX` and the places are never asked: a word that is
///    no whole place (empty, a bare name, a relative place) is for the adapter's rules to find, and what it runs then is not known here.
/// 2. Without it the relay stands in the adapter's place only where this file is Cursio's own (a test build, or any build not named `cursio`, leaves the adapter to the program that its package brings).
/// 3. The relay runs `CURSIO_CODEX` where that names a program (an empty word names none, and a word that is not text is read as none, `codex_bridge::named_codex`), by its whole place; a word that is no whole
///    place is looked up by the relay in the adapter's own folders, where the answer is not known here.
/// 4. Else the relay runs the copy that the places have (`codex_bridge::codex_program_in`, which leaves a place that is not text to the bare name), and where there is none it runs the bare `codex` of the
///    adapter's own folder, which is not known here either.
pub(crate) fn codex_next(adapter_word: Option<&OsStr>, relay_word: Option<&OsStr>, is_cursio: bool, found: Option<PathBuf>) -> Next {
    if let Some(word) = adapter_word {
        return named_program(word).map_or(Next::Unknown, Next::Named);
    }
    if !is_cursio {
        return Next::Unknown;
    }
    match relay_word.and_then(OsStr::to_str).filter(|word| !word.is_empty()) {
        Some(word) => named_program(OsStr::new(word)).map_or(Next::Unknown, Next::Named),
        None => found.filter(|program| program.to_str().is_some()).map_or(Next::Unknown, Next::Found),
    }
}

/// The program that the next Thread of Claude Code's adapter runs. Only an adapter that the card knows by the line that starts it (`recognised`) is handed the copy that Cursio finds (`handed`) and reads the
/// person's word (`word`, what their environment holds under the name that it reads): any other line is run by rules that are not Cursio's, and what it runs is not known here. That is true of the card's own
/// line too, so the card's line and a line of the person's own that the card knows are told alike.
pub(crate) fn claude_next(recognised: bool, handed: Option<PathBuf>, word: Option<&OsStr>) -> Next {
    if !recognised {
        return Next::Unknown;
    }
    match handed {
        Some(program) => Next::Found(program),
        None => word.and_then(named_program).map_or(Next::Unknown, Next::Named),
    }
}

/// The `codex` that the next Thread runs where the line that starts it is the person's own. Cursio puts its relay in front of the adapter of the npm package and of no other program
/// (`registry`, `acp::cli::agent_command`), so `codex_next` is the rule only for a line that runs that package; a fork, a wrapper or a binary of the adapter's own reads its own words and runs what
/// it carries, and what it runs is not known here, whatever the person's environment holds.
pub(crate) fn codex_line_next(registry: bool, adapter_word: Option<&OsStr>, relay_word: Option<&OsStr>, is_cursio: bool, found: Option<PathBuf>) -> Next {
    if registry { codex_next(adapter_word, relay_word, is_cursio, found) } else { Next::Unknown }
}

/// The program that the person's own line starts where the line starts the card's program itself (`/opt/tools/gemini --acp`): the place that the line names, where it is a whole place and the file is the card's
/// program (`is_card_program`, by its name), whatever adapter the agent's card has between a Thread and its program otherwise. A bare name is looked up by the Thread's own PATH, which is the card's own line's
/// case and is not known here, a relative place is not a place that can be told apart from another folder's, and a file that is another program's (a launcher such as `npx`, a wrapper) runs what it was written to run.
pub(crate) fn program_next(first: Option<&OsStr>, is_card_program: bool) -> Next {
    first.filter(|_| is_card_program).and_then(named_program).map_or(Next::Unknown, Next::Named)
}

/// Whether the update that changed `updated` and left it on `now` is one for what the next Thread runs. `same` says whether two places are one file, `newer` whether the second version is a higher one
/// than the first, and `read` what a program says its version is: the program that the Thread runs is asked only where it is another file than the one that was changed.
pub(crate) fn tie(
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

/// Rank only programs already eligible for launch. A saved path is a preference
/// among those answers and can never add a directory to the search.
pub(crate) fn best_copy(
    current: &Path,
    version: &str,
    copies: &[PathBuf],
    read: impl Fn(&Path) -> Result<String, String>,
    newer: impl Fn(&str, &str) -> bool,
) -> Option<(PathBuf, String)> {
    let mut best = None;
    for copy in copies {
        if copy == current {
            continue;
        }
        let Ok(found) = read(copy) else { continue };
        let highest = best.as_ref().map_or(version, |(_, value): &(PathBuf, String)| value.as_str());
        if newer(highest, &found) {
            best = Some((copy.clone(), found));
        }
    }
    best
}

/// An npm shim may share its folder with a native binary. Ignore the
/// extensionless Unix script and unrelated files allowed by a custom PATHEXT.
pub(crate) fn launch_name(binary: &str, name: &str, windows: bool) -> bool {
    if !windows {
        return name == binary;
    }
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        stem.eq_ignore_ascii_case(binary) && ["exe", "com", "cmd", "bat", "ps1"].iter().any(|ending| ext.eq_ignore_ascii_case(ending))
    })
}

/// Rebuild the command from today's search folders and program extensions.
/// Ignore a missing copy or a record that tries to introduce a new command.
pub(crate) fn eligible(
    binary: &str,
    saved: &Path,
    dirs: &[PathBuf],
    names: Vec<String>,
    windows: bool,
    runs: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let dir = dirs.iter().find(|dir| dir.is_absolute() && Some(dir.as_path()) == saved.parent())?;
    names.into_iter()
        .filter(|name| launch_name(binary, name, windows))
        .map(|name| dir.join(name))
        .find(|path| path == saved && runs(path))
}
