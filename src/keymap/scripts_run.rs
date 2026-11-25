//! The run of the program of a key (k3 of `build184`; `scripts.rs` says which and `workspace/key_run.rs` when): started out of sight, with no input, in the
//! folder it was given and the environment of this program plus three names (`CURSIO_PANE`, `CURSIO_FOLDER`, `CURSIO_PROJECT`; nothing secret is added),
//! as the leader of a session of its own, so that nothing of it can ask a person on a terminal and none of it is reached by a signal meant for the window.
//!
//! It is blocking, and is made to be called away from the window's thread (`Workspace::start_key_script` gives it to the background executor). What the
//! program says is read, a little of it: each of its two outputs is read at once, the standard output is thrown away as it comes and only the first
//! `READ_MOST` bytes of the error output are kept, so a program that says a great deal is never held up by a full pipe and nothing grows without a limit.
//! A program that leaves a child behind that keeps the pipe open is not waited for past `GRACE`: its status is what is told.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// How many bytes of the error output are kept: the first line is all that is told, and a long one is cut.
pub const READ_MOST: usize = 16 * 1024;

/// How long the error output is waited for after the program has ended: a child that it left with the pipe in its hands does not hold the answer up.
const GRACE: Duration = Duration::from_secs(2);

/// How many letters of the first line of the error output are told.
const SAID_MOST: usize = 160;

/// What to run, where, and with what added to the environment.
pub struct Job {
    /// The program and its arguments, the program first (`scripts::words_of`, the home folder made).
    pub argv: Vec<String>,
    /// The folder it runs in; none is the folder of this program.
    pub folder: Option<PathBuf>,
    /// The names that are added to the environment, with their values.
    pub env: Vec<(String, String)>,
}

/// How the run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It ended with status 0.
    Fine,
    /// It could not be started: why, as words that go after `did not start:` (`~/bin/thing is not there`, `permission was denied`, in the words of `io_words`).
    NotStarted(String),
    /// It ended with another status (none: a signal ended it), and said this first on its error output (nothing, when it said nothing).
    Failed { status: Option<i32>, said: String },
}

impl Outcome {
    /// The one quiet line that tells a run that did not go well, with the name of the entry in it; none for a run that did.
    pub fn words(&self, name: &str) -> Option<String> {
        match self {
            Outcome::Fine => None,
            Outcome::NotStarted(why) => Some(tr_f!("{name} did not start: {why}", name = name, why = why)),
            Outcome::Failed { status, said } => {
                let ended = match status {
                    Some(code) => tr_f!("{name} ended with status {code}", name = name, code = code),
                    None => tr_f!("{name} was stopped before it ended", name = name),
                };
                Some(if said.is_empty() { ended } else { format!("{ended}: {said}") })
            }
        }
    }
}

/// Runs the job and waits for it to end. Never blocks on what the program says, and says nothing of its own. A program that is a bare name is looked for
/// where an agent is (`agents::search_dirs`): the PATH of an app opened from the Dock is bare, and tools install to other places.
pub fn run(job: &Job) -> Outcome {
    run_in(job, &crate::agents::search_dirs())
}

/// `run`, looking for a program that is a bare name, or a path that does not begin at the root (from the job's folder), in `dirs`; a path from the root
/// is started as it stands, and what is wrong with it is what the system says.
pub fn run_in(job: &Job, dirs: &[PathBuf]) -> Outcome {
    let Some((program, args)) = job.argv.split_first() else {
        return Outcome::NotStarted(tr!("the line has no program in it").to_string());
    };
    // A folder that is gone would make the start fail with the words of a program that is gone: it is told as what it is.
    if let Some(folder) = job.folder.as_ref().filter(|folder| !folder.is_dir()) {
        return Outcome::NotStarted(tr_f!("its folder {} is not there", folder.display()));
    }
    let found = if Path::new(program).is_absolute() {
        PathBuf::from(program)
    } else {
        match crate::terminal_command::resolve(program, job.folder.as_deref(), dirs) {
            Ok(path) => path,
            Err(_) => return not_there(program),
        }
    };
    let mut command = crate::os_exec::command(&found);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(folder) = &job.folder {
        command.current_dir(folder);
    }
    for (name, value) in &job.env {
        command.env(name, value);
    }
    crate::os_process::lead_session(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return not_there(program),
        Err(error) => return Outcome::NotStarted(crate::io_words::why(&error)),
    };
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut out, &mut std::io::sink());
        });
    }
    let said = child.stderr.take().map(|mut err| {
        let (tell, hear) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tell.send(read_bounded(&mut err));
        });
        hear
    });
    let status = child.wait();
    let said = said.and_then(|hear| hear.recv_timeout(GRACE).ok()).unwrap_or_default();
    match status {
        Ok(status) if status.success() => Outcome::Fine,
        Ok(status) => Outcome::Failed { status: status.code(), said: first_line(&said) },
        Err(error) => Outcome::NotStarted(crate::io_words::why(&error)),
    }
}

/// A program that is not where the line says: told once for the search and once for the start, in the same words.
fn not_there(program: &str) -> Outcome {
    Outcome::NotStarted(tr_f!("{program} is not there", program = program))
}

/// Reads `source` to its end and keeps the first `READ_MOST` bytes of it: the rest is read and thrown away, so that the one who writes is never held up.
pub fn read_bounded(source: &mut impl Read) -> Vec<u8> {
    let mut kept: Vec<u8> = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        match source.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                let room = READ_MOST.saturating_sub(kept.len());
                kept.extend_from_slice(&chunk[..count.min(room)]);
            }
        }
    }
    kept
}

/// The first line of what a program said that is not empty, with no control character in it, cut at `SAID_MOST` letters on a whole cluster; empty when
/// there is none. Bytes that are not text are read as the replacement sign, so that a program that says nothing readable still says something short.
pub fn first_line(said: &[u8]) -> String {
    let text = String::from_utf8_lossy(said);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let clean: String = line.chars().filter(|letter| !letter.is_control()).collect();
    crate::graphemes::head(&clean, SAID_MOST).to_string()
}
