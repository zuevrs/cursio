//! What a build says of itself when it is asked (build238, item 3): `cursio --version` says which release it is, and `cursio --wire` says which language it speaks to a
//! session server (`wire::VERSION`). A window that is to restart into the build that it has put beside the one that runs asks the NEW program both, and compares the second
//! with its own number: a window and a session server that speak other languages cannot serve one another (the server refuses the first word, `Hello`, and says to end
//! it and start again), so a build with another number is never started over the panes that run, and the person is asked first (`Language`). The update of a Mac (`mac_install`) asks the app that it copied out the
//! same two questions in the same way and compares them with the same words: `ask`, `compare` and `Language` are the one copy that both use.
//!
//! The program is asked as the scripts that put a build on another computer ask it (`remote_update`, `remote_windows`): it is run with one flag and what it printed last is
//! the answer, so that a line before it (a banner, a warning of the system) is of no matter. It is given half a minute, and then it is stopped: a program that cannot say
//! which build it is has no place beside the others.

use crate::io_words;
use std::io::Read as _;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// How long the program may take to answer: its first start on a disk that has just been written to can be slow (a program of the system that scans new files looks at it first).
const ANSWER: Duration = Duration::from_secs(30);
/// The most of its output that is read: an answer is a line.
const MOST_SAID: u64 = 4096;

/// What a new build that did not start is told as: it is not there, or the system says why it was not run (`io_words::not_started` with the noun of this sentence in the language of the window).
fn did_not_start(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        return tr!("the new build was not found").to_string();
    }
    tr_f!("the new build did not start: {why}", why = io_words::why_not_run(tr!("the new build"), error))
}

/// Runs `program` with `flag` and gives the last line it printed, or in words why there is none.
fn says(program: &Path, flag: &str) -> Result<String, String> {
    let spawned = crate::os_exec::command(program).arg(flag).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let mut child = spawned.map_err(|error| did_not_start(&error))?;
    let until = Instant::now() + ANSWER;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(tr_f!("the new build did not answer in {seconds} seconds", seconds = ANSWER.as_secs()));
            }
            Err(error) => return Err(io_words::why(&error)),
        }
    };
    let mut said = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(MOST_SAID).read_to_end(&mut said);
    }
    if !status.success() {
        return Err(tr_f!("the new build ended with an error when it was asked {flag}", flag = flag));
    }
    String::from_utf8_lossy(&said).lines().map(str::trim).rev().find(|line| !line.is_empty()).map(str::to_string).ok_or_else(|| tr_f!("the new build said nothing when it was asked {flag}", flag = flag))
}

/// The number of the language that the program at `program` speaks (`--wire`).
pub fn wire_of(program: &Path) -> Result<u32, String> {
    let said = says(program, "--wire")?;
    said.parse().map_err(|_| not_a_number(&said))
}

/// The sentence for a program that said something that is no number when it was asked its language.
pub(super) fn not_a_number(said: &str) -> String {
    // Cut between the clusters of its letters (`graphemes::head`), as every line of a program's own words is.
    tr_f!("the new build said {said} for its language, which is no number", said = format!("{:?}", crate::graphemes::head(said, 40)))
}

/// The version that the program at `program` says it is (`--version`: `cursio 0.1.0-alpha.4`), without the name.
pub fn version_of(program: &Path) -> Result<String, String> {
    let said = says(program, "--version")?;
    Ok(said.strip_prefix("cursio ").unwrap_or(&said).trim().to_string())
}

/// What the program at `program` says to `--resume-formats`: the one line of JSON that a session server asks of the build that it turns into (`server_swap::formats_line`).
pub fn formats_of(program: &Path) -> Result<String, String> {
    says(program, "--resume-formats")
}

/// What a build says of itself: which version it is, and the number of the language it speaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub version: String,
    pub wire: u32,
}

/// Asks the build at `program` both questions, the version first.
pub fn ask(program: &Path) -> Result<Said, String> {
    Ok(Said { version: version_of(program)?, wire: wire_of(program)? })
}

/// Whether a build that speaks `theirs` can take over the panes of a session server that speaks `ours`, or has to end them first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// The same number: the window may be replaced and the panes and agents run on.
    Same,
    /// Another: the panes must end before the new build starts, and the person is asked.
    Another { theirs: u32 },
}

/// How the language of the new build stands to the one that is spoken now.
pub fn compare(theirs: u32, ours: u32) -> Language {
    if theirs == ours { Language::Same } else { Language::Another { theirs } }
}
