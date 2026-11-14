//! Cursor Agent's persistent sessions: the one list of what runs that Cursor Agent keeps and that a program which only looks can ask for (build272).
//!
//! `cursor-agent persist` runs a session inside a tmux server of its own (named `cursor-agent`, its socket in `/tmp`), so that the session lives on when the
//! terminal that began it is closed; `cursor-agent persist list` is `tmux list-sessions` on that server, one line for each session with what Cursor Agent
//! put on it (`@cursor_managed`, the chat's id in `@cursor_chat_id`, the folder in `session_path`, the task's title as the pane's title, how many terminals
//! are attached). This asks tmux the same question in the same words and reads the answer, and that is all it does: `list-sessions` starts no server (with
//! none there it says so and ends), nothing is attached, and nothing is written. The Cursor Agent's own screen is how a row is gone back to, as for every
//! agent (`Product::resume` with the chat's id: its own `--resume` finds the chat in the persistent session and attaches, asking before it takes a terminal
//! that another one holds).
//!
//! The decision of what an answer means is plain data (`reading_of`), and so is what a line says (`persistent_of`), so a test hands them literals; the
//! one function that starts a program is `ask`, and a test gives it a stand-in `tmux`, never a real one.

use super::running::{Doing, Known, Look, Reading, Running};
use super::*;
use std::process::Stdio;

/// What the tmux server of Cursor Agent is called, as its own program names it when it is told no other.
const SERVER: &str = "cursor-agent";

/// The folder its program tells tmux to keep the socket in (`TMUX_TMPDIR`), so that its server is the one that this asks.
const SOCKET_FOLDER: &str = "/tmp";

/// How long tmux is given to answer: it answers at once, and a server that does not is one that is stopped or stuck.
pub const ASK_WITHIN: Duration = Duration::from_secs(5);

/// The line tmux is asked to write for each session: what Cursor Agent's own list reads, in its order, and the two clocks of the session before the title
/// and the folder (which come last because they are the ones that are text). Written with a tab between, as its own program does.
pub(super) const FORMAT: &str = "#{session_name}\t#{session_attached}\t#{@cursor_managed}\t#{@cursor_workspace_hash}\t#{@cursor_session_version}\t#{@cursor_chat_id}\t#{session_created}\t#{session_activity}\t#{pane_title}\t#{session_path}";

/// How many fields a line of the list has.
pub(super) const FIELDS: usize = 10;

/// A persistent session, as tmux's line says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Persistent {
    /// The tmux session's name.
    pub name: String,
    /// How many terminals are attached to it.
    pub attached: u32,
    /// The id of the chat that runs in it, which is what going back to it types (empty for one with no chat yet).
    pub chat: String,
    pub created: Option<SystemTime>,
    pub active: Option<SystemTime>,
    /// The task's title, as the pane's title says it.
    pub title: String,
    pub folder: PathBuf,
}

/// Whether a name is one that Cursor Agent gives a persistent session (its own pattern: a letter or a digit and up to 79 more of those, `.`, `_` and `-`).
fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphanumeric()) && name.len() <= 80 && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// A time that tmux writes as a number of seconds, none for what it leaves empty or what no calendar has.
fn tmux_time(text: &str) -> Option<SystemTime> {
    let secs: u64 = text.trim().parse().ok()?;
    let at = crate::asked::time_of(secs);
    (at > UNIX_EPOCH).then_some(at)
}

/// The sessions that tmux's answer lists and that Cursor Agent made: those with its mark (`@cursor_managed` is `1`, with a workspace and the version of its
/// own list: `1`) and a name of its pattern. A line with fewer fields than the format has, or another kind of session on the server, is left out. The
/// title is cleaned of what cannot be shown, and the folder is what is left of the line (it may have a tab in it).
pub fn persistent_of(text: &str) -> Vec<Persistent> {
    let mut found = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < FIELDS {
            continue;
        }
        let (name, attached, managed, hash, version, chat) = (parts[0], parts[1], parts[2], parts[3], parts[4], parts[5]);
        if managed != "1" || version != "1" || hash.is_empty() || !valid_name(name) {
            continue;
        }
        found.push(Persistent {
            name: name.to_string(),
            attached: attached.trim().parse().unwrap_or(0),
            chat: chat.trim().to_string(),
            created: tmux_time(parts[6]),
            active: tmux_time(parts[7]),
            title: words_of(parts[8]),
            folder: PathBuf::from(parts[9..].join("\t")),
        });
    }
    found
}

/// The persistent sessions as the sessions that run: a session of a chat that has an id that can be typed after `--resume` and a folder that is a place
/// (a persistent session that no chat has begun in is not one a person goes back to from here). Open in a terminal where one is attached, and in the
/// background where none is: the two words of Cursor Agent's own list. It began when tmux says the session did.
pub fn persistent_running(list: &[Persistent]) -> Vec<Running> {
    list.iter()
        .filter(|one| valid_session_id(&one.chat) && one.folder.is_absolute())
        .map(|one| Running {
            product: Product::Cursor,
            id: one.chat.clone(),
            folder: one.folder.clone(),
            title: shorten(&one.title, TITLE),
            since: one.created,
            at: one.active.or(one.created).unwrap_or(UNIX_EPOCH),
            known: Known::Listed,
            file: None,
            doing: Some(if one.attached > 0 { Doing::Open } else { Doing::Background }),
        })
        .collect()
}

/// What came of asking tmux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// There is no tmux to ask, or no Cursor Agent to ask it for.
    Missing,
    /// It ended: whether it said yes, and what it wrote.
    Ran { ok: bool, stdout: String, stderr: String },
    /// It was not done within the time it is given: it was ended.
    TimedOut,
    /// It could not be started, or its answer could not be read, in the words of the system.
    Failed(String),
}

/// What tmux says when there is no server of that name, which is the answer of an agent that has no persistent session and no failure (its own program
/// reads the same three, and a server that is up with no session says the fourth).
fn no_server(stderr: &str) -> bool {
    let said = stderr.to_lowercase();
    ["no server running", "failed to connect to server", "error connecting to", "no sessions"].iter().any(|words| said.contains(words))
}

/// What an answer means: a list (there may be none), nothing to ask, or a list that could not be had.
pub fn reading_of(outcome: Outcome) -> Reading {
    match outcome {
        Outcome::Missing => Reading::Absent,
        Outcome::TimedOut => Reading::Unreadable("it did not answer in time".to_string()),
        Outcome::Failed(why) => Reading::Unreadable(why),
        Outcome::Ran { ok: true, stdout, .. } => Reading::Said(persistent_running(&persistent_of(&stdout))),
        Outcome::Ran { ok: false, stderr, .. } if no_server(&stderr) => Reading::Said(Vec::new()),
        Outcome::Ran { ok: false, stderr, .. } => {
            let words = shorten(&words_of(&stderr), 80);
            Reading::Unreadable(if words.is_empty() { "it ended with an error".to_string() } else { words })
        }
    }
}

/// Asks the tmux at `program` for the list of Cursor Agent's server, and ends it when `within` is over. Nothing is attached and nothing is written: the
/// environment is only where the socket is (and the home), so that it asks the server of this person and no other.
pub fn ask(program: &Path, within: Duration) -> Outcome {
    let mut command = crate::os_exec::command(program);
    command.args(["-u", "-L", SERVER, "-f", "/dev/null", "list-sessions", "-F", FORMAT]).env_clear().env("TMUX_TMPDIR", SOCKET_FOLDER);
    if let Some(home) = crate::os_paths::home_var() {
        command.env("HOME", home);
    }
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Outcome::Missing,
        Err(error) => return Outcome::Failed(crate::io_words::why(&error)),
    };
    // Both pipes are read while it runs, so that an answer longer than a pipe holds does not stop it.
    fn drain(pipe: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let until = std::time::Instant::now() + within;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => break None,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Outcome::Failed(crate::io_words::why(&error));
            }
        }
    };
    let Some(status) = ended else {
        let _ = child.kill();
        let _ = child.wait();
        return Outcome::TimedOut;
    };
    Outcome::Ran { ok: status.success(), stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() }
}

/// What asking for Cursor Agent's persistent sessions gives, when the programs are looked for in `dirs`: nothing to read if Cursor Agent or tmux is not in
/// them, else what tmux says.
pub fn persistent_in(dirs: &[PathBuf], within: Duration) -> Reading {
    let installed = crate::agents::find(Product::Cursor.spec().tui_binary, dirs).is_some();
    match crate::agents::find("tmux", dirs) {
        Some(program) if installed => reading_of(ask(&program, within)),
        _ => Reading::Absent,
    }
}

/// Cursor Agent's reader (`Way::Command`): its persistent sessions, asked of tmux, which is looked for where the window finds agents. Nothing to read on a
/// computer that has no tmux (a Windows is given its own reader by `sessions.rs`, which says so at once).
pub fn cursor_persistent(_look: &Look) -> Reading {
    persistent_in(&crate::agents::search_dirs(), ASK_WITHIN)
}

/// What an answer of tmux means for a second screen onto the chat `chat` (`Join a session...`, build273): the name of the session that runs it, from which the
/// agent's own `persist attach` goes to it, or that none does any more. Where `reading_of` says what runs, this says where one session is, at the press.
pub fn attach_of(outcome: Outcome, chat: &str, program: &str) -> join::Asked {
    match outcome {
        Outcome::Missing => join::Asked::NotHere,
        Outcome::TimedOut => join::Asked::Unsaid("it did not answer in time".to_string()),
        Outcome::Failed(why) => join::Asked::Unsaid(why),
        Outcome::Ran { ok: true, stdout, .. } => join::attach_answer(persistent_of(&stdout).into_iter().map(|one| (one.name, one.chat)).collect(), chat, program),
        Outcome::Ran { ok: false, stderr, .. } if no_server(&stderr) => join::Asked::Ended,
        Outcome::Ran { ok: false, stderr, .. } => {
            let words = shorten(&words_of(&stderr), 80);
            join::Asked::Unsaid(if words.is_empty() { "it ended with an error".to_string() } else { words })
        }
    }
}

/// The same asked of the tmux that is looked for in `dirs`: where the session of `chat` is gone to, or why there is nowhere to go. Nothing is attached, and nothing is
/// started (`list-sessions` starts no server). Waits for tmux, so the window asks it off its own thread.
pub fn attach_in(dirs: &[PathBuf], within: Duration, product: Product, chat: &str) -> join::Asked {
    let installed = crate::agents::find(product.spec().tui_binary, dirs).is_some();
    match crate::agents::find("tmux", dirs) {
        Some(program) if installed => attach_of(ask(&program, within), chat, product.binary()),
        _ => join::Asked::NotHere,
    }
}
