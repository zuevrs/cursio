//! The models of an agent that no Thread of this window has run (build322). The first menu's tab of ANOTHER agent lists that agent's models at once, and this is where
//! they are read: the plan of a read as data (`plan`, from the card's slice `model_list`), the readers of what a command prints (`parse`), and the read itself, on a
//! thread of its own, with a limit, and ended whatever comes of it.
//!
//! What is read leaves nothing behind, but for the one thing that a person chose to leave (`ModelList::OneShotOnce`, below). A command starts no session. A one-shot connection is made
//! only for an agent whose card says that it makes none that stays, and it lets go of the one it made. Both run in a folder of Cursio's own that is taken away, in a group of processes that
//! is ended, and the one file that is written is the list itself (`small_jobs::read`, through `atomic_file`). A read is asked once for an agent in a run, only for an agent whose tab is
//! lit, and only where there is no list or the list is older than a week; a list that is older is shown at once and asked again behind it. A read that cannot be read is no list: the tab
//! keeps its one row that goes on with the agent (`Continue with`) and says why in one plain line (`why::Why`, kept in `Failure`); the window's log gets one line of it as well (`why::log_line`).
//!
//! The exception is an agent that can close a session and not delete one (dsh): its read leaves ONE empty session in the agent's own history, and nothing else. It is asked once for a home,
//! only where no list is known at all (never to refresh one: a Thread of the agent keeps the list fresh), and a note beside the lists (`small_jobs::probe_noted`) says that it was made, so that
//! a later run does not make a second session where the first gave no list. A read that ended before the agent had answered `session/new` made no session and does not use the ask up.
//!
//! An agent that lists its models in its answer to `initialize` (Grok CLI, `ModelList::Initialize`) is read over the same kind of connection, which goes no further than that answer: no session is made, so
//! nothing is left in the agent's history and no note is kept, and a list that is old is asked again behind itself as for the others.
//!
//! What the answer of `session/new` says of the levels of effort that the agent has is heard with the models (`Heard`, `small_jobs::heard`): the foot of the agent's tab in the first menu is made of it.
//! A list that an earlier version kept, with no word of the levels, is read once more for a card whose read opens a session (`known_for_reads`), so that the tab has its foot without a Thread.
//!
//! The window is what asks, so the whole module is of the window's build (the session server of a computer far away never reads a list).

use crate::acp::Heard;
use crate::vendors::VendorSpec;
use crate::vendors::model_list::{ModelList, Parse};
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant, SystemTime};

/// How long a command is given to print the models.
pub const COMMAND_WITHIN: Duration = Duration::from_secs(10);
/// How long a one-shot connection is given, all in all: a program that starts an agent cold took 12.5, 10.1 and 7.8 seconds to answer `session/new` where it was recorded.
pub const ONE_SHOT_WITHIN: Duration = Duration::from_secs(30);
/// How long a command is given where this is the FIRST read for the agent (no list is known): a program that has not run for a while takes longer than one that has.
pub const COLD_COMMAND_WITHIN: Duration = Duration::from_secs(25);
/// How long a one-shot connection is given where this is the first read for the agent: an adapter that is started cold (its package unpacked, a login read) answered `session/new` in 12.5 seconds where it was
/// recorded, and a person's computer that has just woken is slower than the one that recorded it.
pub const COLD_ONE_SHOT_WITHIN: Duration = Duration::from_secs(90);
/// How old a list may be before it is read again, in the background.
pub const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// The most that is read of what a command prints: more is no list of models.
const MOST_OUTPUT: usize = 4 << 20;
/// The most that is kept of what a command says on its error output, for the line that tells why a read failed.
const MOST_ERROR: usize = 8 << 10;
/// The most models of a list, and the longest id and name that are kept.
const MOST_MODELS: usize = 1_000;
const MOST_ID: usize = 200;
const MOST_NAME: usize = 120;

/// How an agent is asked, as data: what the card says, and where the program that is asked is. Made by `plan`; nothing is run to make it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// The agent's own program (`program`, a name looked for in the places programs are) with `argv`, and what it prints read as `parse` says.
    Command { program: &'static str, argv: &'static [&'static str], parse: Parse, within: Duration },
    /// The agent is started as a Thread starts it (`command` is its start line, split) and asked over a connection of its own.
    OneShot { command: Vec<String>, within: Duration },
    /// The same connection for an agent that cannot delete the session it makes: it is asked once for a home (`ask`), and the note that it was asked is kept (`Job::run`).
    OneShotOnce { command: Vec<String>, within: Duration },
    /// No way is known that leaves nothing behind: the card says why.
    Nothing { why: &'static str },
    /// The agent is started as a Thread starts it and asked `initialize` and nothing more: its models are in that answer, so no session is made and nothing is left behind.
    Initialize { command: Vec<String>, within: Duration },
}

impl Plan {
    /// The same plan with the longer limit of a read that is the first for the agent (`COLD_COMMAND_WITHIN`, `COLD_ONE_SHOT_WITHIN`).
    pub fn cold(self) -> Plan {
        match self {
            Plan::Command { program, argv, parse, .. } => Plan::Command { program, argv, parse, within: COLD_COMMAND_WITHIN },
            Plan::OneShot { command, .. } => Plan::OneShot { command, within: COLD_ONE_SHOT_WITHIN },
            Plan::OneShotOnce { command, .. } => Plan::OneShotOnce { command, within: COLD_ONE_SHOT_WITHIN },
            Plan::Initialize { command, .. } => Plan::Initialize { command, within: COLD_ONE_SHOT_WITHIN },
            nothing @ Plan::Nothing { .. } => nothing,
        }
    }

    /// How long the read is given: none for a plan that reads nothing.
    pub fn within(&self) -> Duration {
        match self {
            Plan::Command { within, .. } | Plan::OneShot { within, .. } | Plan::OneShotOnce { within, .. } | Plan::Initialize { within, .. } => *within,
            Plan::Nothing { .. } => Duration::ZERO,
        }
    }
}

/// What the card of an agent says about how its models are read, with the line that starts it (empty for an agent that cannot start: it has no row in the tabs either).
pub fn plan(card: &VendorSpec, start: &[String]) -> Plan {
    // The way of the program that is on this computer: Cursor Agent has two (`vendors::cursor::kind`), and every other card says the one.
    match card.model_list_here() {
        ModelList::Command { argv, parse } => Plan::Command { program: card.tui_binary, argv, parse, within: COMMAND_WITHIN },
        ModelList::OneShot | ModelList::OneShotOnce { .. } | ModelList::Initialize if start.is_empty() => Plan::Nothing { why: "no line is known that starts the agent" },
        ModelList::OneShot => Plan::OneShot { command: start.to_vec(), within: ONE_SHOT_WITHIN },
        ModelList::OneShotOnce { .. } => Plan::OneShotOnce { command: start.to_vec(), within: ONE_SHOT_WITHIN },
        ModelList::Initialize => Plan::Initialize { command: start.to_vec(), within: ONE_SHOT_WITHIN },
        ModelList::None { why } => Plan::Nothing { why },
    }
}

// ---- reading what a command prints ---------------------------------------------------------------

/// What a command printed, as the models of an agent: a value and a title each, in the order it printed them, each value once. A text that is not what the reader of
/// this format takes gives no model at all, never a part of one: an agent's output that changes makes the tab say `Continue with` and not list something that is not a model.
pub fn parse(kind: Parse, said: &str) -> Vec<(String, String)> {
    let said = plain(said);
    let rows = match kind {
        Parse::OmpJson => omp_json(&said),
        Parse::PiTable => pi_table(&said),
        Parse::Slugs => slugs(&said),
        Parse::IdDashName => id_dash_name(&said),
    };
    let mut seen = std::collections::HashSet::new();
    rows.into_iter().filter(|(value, _)| seen.insert(value.clone())).take(MOST_MODELS).collect()
}

/// The text with no colour or cursor escape and no carriage return: what a program prints where it believes there is a terminal, and what a person's own settings can make it print.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    // A sequence ends at a character between `@` and `~`.
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}

/// Whether a word can be the value of a model: no blank, no control character and none that turns the text round, no longer than an id is.
fn is_id(word: &str) -> bool {
    !word.is_empty() && word.chars().count() <= MOST_ID && !word.chars().any(|ch| ch.is_whitespace() || ch.is_control() || crate::wire::is_turning(ch))
}

/// A name as one short line: the blanks are one, nothing that acts on the screen is kept.
fn clean(name: &str) -> String {
    let line = crate::wire::without_turning(name).split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&line, MOST_NAME).to_string()
}

/// omp's `models --json`: one line, `{"models":[{"selector":"provider/id","name":"Name",...}]}`. The selector is the value (it is what omp's `--model` takes and what its
/// session lists); a model with none is no model.
fn omp_json(said: &str) -> Vec<(String, String)> {
    let doc = serde_json::from_str::<serde_json::Value>(said.trim()).ok().or_else(|| said.lines().rev().find_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok()));
    let Some(models) = doc.as_ref().and_then(|doc| doc.get("models")).and_then(|models| models.as_array()) else { return Vec::new() };
    models
        .iter()
        .filter_map(|model| {
            let value = model.get("selector")?.as_str()?;
            if !is_id(value) {
                return None;
            }
            let name = model.get("name").and_then(|name| name.as_str()).map(clean).filter(|name| !name.is_empty()).unwrap_or_else(|| value.to_string());
            Some((value.to_string(), name))
        })
        .collect()
}

/// pi's `--list-models`: a header of six words (`provider model context max-out thinking images`) and a row for each model of as many columns. The value is `provider/model`,
/// as pi's own `--model` takes it, and the title is the model's name. Nothing is read where the header is not there.
fn pi_table(said: &str) -> Vec<(String, String)> {
    let mut lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(header) = lines.next() else { return Vec::new() };
    let columns: Vec<&str> = header.split_whitespace().collect();
    if columns.len() < 6 || columns[0] != "provider" || columns[1] != "model" {
        return Vec::new();
    }
    lines
        .filter_map(|line| {
            let cells: Vec<&str> = line.split_whitespace().collect();
            // A row has as many columns as the header, and no more: a word that holds a blank is no row of this table.
            if cells.len() != columns.len() || !is_id(cells[0]) || !is_id(cells[1]) {
                return None;
            }
            Some((format!("{}/{}", cells[0], cells[1]), cells[1].to_string()))
        })
        .collect()
}

/// OpenCode's `models`: one `provider/model` on each line, and nothing else. A line that is not one word with a slash in it is no model (a table or a sentence is not read).
fn slugs(said: &str) -> Vec<(String, String)> {
    said.lines()
        .map(str::trim)
        .filter(|line| is_id(line) && line.contains('/') && !line.starts_with('/') && !line.ends_with('/'))
        .map(|line| (line.to_string(), line.to_string()))
        .collect()
}

/// Cursor Agent's `--list-models`: `id - Name` on each line, where the name may end with `(default)` or `(current)`, which is what the agent says about the model and not part of
/// its name. A line that has no ` - ` between two words, or an id that is not one word, is no model: a heading and a sentence are not read.
fn id_dash_name(said: &str) -> Vec<(String, String)> {
    said.lines()
        .filter_map(|line| {
            let (id, name) = line.trim().split_once(" - ")?;
            let id = id.trim();
            if !is_id(id) {
                return None;
            }
            let mut name = clean(name);
            for mark in [" (default)", " (current)", " (current, default)", " (default, current)"] {
                if let Some(bare) = name.strip_suffix(mark) {
                    name = bare.trim_end().to_string();
                }
            }
            Some((id.to_string(), if name.is_empty() { id.to_string() } else { name }))
        })
        .collect()
}

// ---- running it ------------------------------------------------------------------------------------

/// A folder of Cursio's own that a read runs in and that is taken away when the read is over: the same place where a one-off question runs, so that anything that an agent
/// writes there for a session is hidden from every list Cursio makes (`sessions::one_off`).
struct Folder(PathBuf);

/// What a read says where it could not make its folder: it was not started, so it made no session (`may_have_left_a_session`).
const NO_FOLDER: &str = "cannot make a folder to read in";

/// What a read says of an agent that is not on this computer yet (an adapter that `npx` would fetch): it was not started either.
fn not_here_yet(who: &str) -> String {
    format!("{who} is not on this computer yet: its first Thread puts it there")
}

impl Folder {
    fn new() -> Result<Folder, String> {
        crate::atomic_file::fresh_private_folder(&std::env::temp_dir(), crate::sessions::one_off::FOLDER)
            .map(Folder)
            .map_err(|error| format!("{NO_FOLDER}: {}", crate::io_words::why(&error)))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A program that has just ended may still hold its folder for a moment on Windows: asked again for a little while.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// How the run of a command ended.
enum End {
    Exited,
    TimedOut,
    TooLong,
}

/// Runs `program` with `argv` in `cwd`, with no terminal, in a group of its own that is ended whatever happens, and gives what it printed: no more than `MOST_OUTPUT` bytes, and
/// only when it ended well within `within`. Where it did not, why, in a line.
pub fn run_command(program: &Path, argv: &[&str], cwd: &Path, within: Duration) -> Result<String, String> {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(program);
    command
        .args(argv)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env("PATH", crate::catalogue::path_for_agents())
        .env_remove("CURSIO_PANE");
    crate::os_process::lead_session(&mut command);
    let mut child = crate::catalogue::spawn_until(&mut command, deadline).map_err(|error| format!("cannot run {}: {}", program.display(), crate::io_words::why_not_run(program.display(), &error)))?;
    let pid = child.id() as crate::os_process::Pid;
    let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = crate::os_process::kill_hard_group(pid);
        let _ = child.kill();
        let _ = child.wait();
        return Err("it has no output to read".to_string());
    };
    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        // One byte more than is taken says that there was more.
        let _ = stdout.take(MOST_OUTPUT as u64 + 1).read_to_end(&mut bytes);
        let _ = out_tx.send(bytes);
    });
    let (err_tx, err_rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut stderr).take(MOST_ERROR as u64).read_to_end(&mut bytes);
        // What is left is read and dropped, so that a program that says more than is kept is not stopped by a full pipe.
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        let _ = err_tx.send(bytes);
    });
    let mut output: Option<Vec<u8>> = None;
    let end = loop {
        if output.is_none() {
            output = match out_rx.recv_timeout(Duration::from_millis(15)) {
                Ok(bytes) => Some(bytes),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => Some(Vec::new()),
            };
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
        if output.as_ref().is_some_and(|bytes| bytes.len() > MOST_OUTPUT) {
            break End::TooLong;
        }
        if crate::catalogue::has_exited_unreaped(pid) {
            break End::Exited;
        }
        if Instant::now() >= deadline {
            break End::TimedOut;
        }
    };
    // `child` has not been waited on yet, so `pid` is still the number of its process group: what the program left running is not left.
    let _ = crate::os_process::kill_hard_group(pid);
    if !matches!(end, End::Exited) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(match end {
            End::TooLong => format!("it printed more than {} MiB", MOST_OUTPUT >> 20),
            _ => format!("it did not answer in {}", crate::elapsed::span(within.as_secs())),
        });
    }
    let status = child.wait().map_err(|error| format!("cannot wait for it: {}", crate::io_words::why(&error)))?;
    let drain = Duration::from_secs(2);
    let printed = match output {
        Some(bytes) => bytes,
        None => out_rx.recv_timeout(drain).unwrap_or_default(),
    };
    if printed.len() > MOST_OUTPUT {
        return Err(format!("it printed more than {} MiB", MOST_OUTPUT >> 20));
    }
    if !status.success() {
        let said = err_rx.recv_timeout(drain).unwrap_or_default();
        return Err(ended_badly(status.code(), &said));
    }
    Ok(String::from_utf8_lossy(&printed).into_owned())
}

/// The shell and the words that run `program` with `args` through the person's login shell, where that shell finds the program and the places that programs are looked for do
/// not: a version manager puts `node` and what `npm` installed on the PATH of a terminal and of nothing else, in a profile script, and a window that was opened from the Dock
/// has none of it (a Thread starts in a terminal and has it). It is the way that the handshake of Settings runs an agent that it found like this (`catalogue::launch_of`).
/// None where the places have the program (the read goes as it always did), where it is a path, where no shell is given or it is not of the POSIX words (`exec "$0" "$@"` is
/// theirs), and where the shell has none of it.
fn by_login_shell(program: &str, args: &[String], dirs: &[PathBuf], shell: Option<&Path>) -> Option<(PathBuf, Vec<String>)> {
    let shell = shell?;
    if !shell.file_name().and_then(|name| name.to_str()).is_some_and(|name| matches!(name, "zsh" | "bash" | "sh" | "ksh" | "dash")) {
        return None;
    }
    if program.contains('/') || crate::agents::find(program, dirs).is_some() {
        return None;
    }
    if !crate::agents::shell_has(shell, program) {
        return None;
    }
    Some((shell.to_path_buf(), crate::os_shell::command_line(shell, program, args)))
}

/// The login shell that a read may ask for a program that the places do not have: the person's own. A scripted run says that only its own PATH counts (`CURSIO_PATH_ONLY`), so that
/// it finds the stand-ins that it made and never an agent that the Mac under it has; a unit test never asks the shell of whoever runs it (it gives `read_in` a stand-in of its own).
fn login_shell() -> Option<PathBuf> {
    if cfg!(any(test, test_support)) || std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty()) {
        return None;
    }
    crate::os_paths::login_shell_path()
}

/// Why a command that ended with an error is told to have: its exit code, and the last line it printed on its error output, cut at a whole cluster and without the
/// characters that turn a line round (`wire::without_turning`): a line of nothing else is no line.
fn ended_badly(code: Option<i32>, stderr: &[u8]) -> String {
    let said = String::from_utf8_lossy(stderr);
    let last = said
        .lines()
        .rev()
        .map(|line| crate::wire::without_turning(line).trim().to_string())
        .find(|line| !line.is_empty())
        .map(|line| crate::graphemes::head(&line, 200).to_string());
    match (code, last) {
        (Some(code), Some(last)) => format!("it ended with code {}: {last}", crate::acp::exit_words(code)),
        (Some(code), None) => format!("it ended with code {}", crate::acp::exit_words(code)),
        (None, _) => "it was ended before it printed the models".to_string(),
    }
}

/// Reads the models by `plan`, where the programs are looked for in `dirs` and, for one that is not in them, in the PATH of `shell` (the person's login shell, `by_login_shell`): a command
/// is run, a one-shot connection is made. The models, or why there are none. The folder that is run in is made for this and taken away after it. The window reads with `read_heard_in`, which says
/// more; the tests of the places where a read ends ask for no more than the models.
#[cfg(any(test, test_support))]
pub fn read_in(plan: &Plan, who: &str, dirs: &[PathBuf], shell: Option<&Path>) -> Result<Vec<(String, String)>, String> {
    read_heard_in(plan, who, dirs, shell).map(|heard| heard.models)
}

/// `read_in` with what the answer of `session/new` said of the agent's levels as well (`Heard::levels`), which the foot of the agent's tab is made of: a read over a one-shot connection hears them, a
/// command and a read that stops at `initialize` hear none.
pub fn read_heard_in(plan: &Plan, who: &str, dirs: &[PathBuf], shell: Option<&Path>) -> Result<Heard, String> {
    let heard = match plan {
        Plan::Nothing { why } => return Err((*why).to_string()),
        Plan::Command { program, argv, parse: kind, within } => {
            let args: Vec<String> = argv.iter().map(|word| (*word).to_string()).collect();
            let (path, args) = match by_login_shell(program, &args, dirs, shell) {
                Some(way) => way,
                None => match crate::agents::find(program, dirs) {
                    Some(path) => (path, args),
                    None => return Err(format!("{program} was not found where programs are looked for")),
                },
            };
            let words: Vec<&str> = args.iter().map(String::as_str).collect();
            let folder = Folder::new()?;
            let said = run_command(&path, &words, &folder.0, *within)?;
            Heard { models: parse(*kind, &said), levels: None }
        }
        Plan::OneShot { command, within } | Plan::OneShotOnce { command, within } | Plan::Initialize { command, within } => {
            // An adapter that is not on this computer yet is fetched by `npx` at its first start: that is a download, and a list of models is no reason for one. Its first Thread puts it
            // there, and the tab keeps its one row until then.
            if crate::adapters::adapter_for(command).is_some() && !matches!(crate::adapters::start_of(command), crate::adapters::Start::Direct { .. }) {
                return Err(not_here_yet(who));
            }
            let folder = Folder::new()?;
            let command = match command.split_first().and_then(|(first, rest)| by_login_shell(first, rest, dirs, shell)) {
                Some((program, args)) => std::iter::once(program.to_string_lossy().into_owned()).chain(args).collect(),
                None => command.clone(),
            };
            // An agent that lists its models in `initialize` is read as far as that answer and no further: no session is made.
            if matches!(plan, Plan::Initialize { .. }) {
                Heard { models: crate::acp::read_models_from_initialize_within(&command, &folder.0, who, *within)?, levels: None }
            } else {
                crate::acp::read_models_heard_within(&command, &folder.0, who, *within)?
            }
        }
    };
    if heard.models.is_empty() { Err("it listed no model that could be read".to_string()) } else { Ok(heard) }
}

// ---- what a run knows --------------------------------------------------------------------------------

/// What this run knows of the read of one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// Asked, and not answered yet: this is the `tries`th ask of the run for the agent.
    Reading { tries: u8 },
    /// Answered with a list (`small_jobs::read` has it).
    Done,
    /// Answered with no list, and why. It is not asked again in this run.
    Failed(Failure),
}

/// A read that gave no list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The line that the place that failed said (what the tests of those places pin).
    pub raw: String,
    /// The reason in the shape that the tab and the log are made from.
    pub why: Why,
    /// How many seconds the read took.
    pub secs: u64,
    /// How many times the agent was asked in this run, this ask included.
    pub tries: u8,
    /// When it failed.
    pub at: Instant,
}

/// The agents that were asked in this run, by the key of the card: an agent is asked once.
static READS: Mutex<BTreeMap<&'static str, Read>> = Mutex::new(BTreeMap::new());

fn held<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|gone| gone.into_inner())
}

/// Whether the read of this agent is going on: its tab says `Reading the models`. The tab asks `pending`, which also waits for the second try; the tests ask this one.
#[cfg(any(test, test_support))]
pub fn reading(key: &str) -> bool {
    matches!(held(&READS).get(key), Some(Read::Reading { .. }))
}

/// Whether a list of this agent is to come without anybody asking: its read is going on, or it failed fewer times than the window tries by itself (`schedule::MOST_TRIES`) and is asked once more
/// after the pause. Its tab says `Reading the models` until then, and not why the first try failed.
pub fn pending(key: &str) -> bool {
    match held(&READS).get(key) {
        Some(Read::Reading { .. }) => true,
        Some(Read::Failed(failure)) => failure.tries < schedule::MOST_TRIES,
        _ => false,
    }
}

/// How long since the last read of any agent ended, where one has: the timetable leaves a gap (`schedule::GAP`).
pub fn since_last_end() -> Option<Duration> {
    last_end().map(|at| at.elapsed())
}

/// When the last read ended.
#[cfg(not(any(test, test_support)))]
static LAST_END: Mutex<Option<Instant>> = Mutex::new(None);

#[cfg(not(any(test, test_support)))]
fn last_end() -> Option<Instant> {
    *held(&LAST_END)
}

#[cfg(not(any(test, test_support)))]
fn ended_now() {
    *held(&LAST_END) = Some(Instant::now());
}

// The tests of a binary run beside each other, and the gap that the timetable leaves after a read must not be the one that a test next to this one made: the time is kept for each test, as the
// leave to read is (`ALLOWED`).
#[cfg(any(test, test_support))]
thread_local! {
    static LAST_END_HERE: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

#[cfg(any(test, test_support))]
fn last_end() -> Option<Instant> {
    LAST_END_HERE.with(|at| at.get())
}

#[cfg(any(test, test_support))]
fn ended_now() {
    LAST_END_HERE.with(|at| at.set(Some(Instant::now())));
}

/// How the last read of this agent failed, where it did: the tab says it (`Failure::why`).
pub fn failure(key: &str) -> Option<Failure> {
    match held(&READS).get(key) {
        Some(Read::Failed(failure)) => Some(failure.clone()),
        _ => None,
    }
}

/// The line that the last read of this agent failed with, where it did.
#[cfg(any(test, test_support))]
pub fn failed(key: &str) -> Option<String> {
    failure(key).map(|failure| failure.raw)
}

/// Whether a read may be asked at all in this process. The window of a person does; a unit test and a scripted run do not unless they say so (a window test that lights a tab
/// must not start the program of an agent, and a picture must not depend on how long a program takes): a test says it with `allow_in_test`, a script with
/// `CURSIO_MODEL_READ=1`.
pub fn enabled() -> bool {
    #[cfg(any(test, test_support))]
    {
        ALLOWED.with(|allowed| allowed.get())
    }
    #[cfg(not(any(test, test_support)))]
    {
        !crate::flavour::offscreen() || std::env::var_os("CURSIO_MODEL_READ").is_some_and(|value| !value.is_empty() && value != "0")
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    static ALLOWED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test lets a read be asked until the guard is dropped, and finds no read of an agent made before it.
#[cfg(any(test, test_support))]
pub struct Allowed;

#[cfg(any(test, test_support))]
pub fn allow_in_test() -> Allowed {
    forget_the_cards();
    ALLOWED.with(|allowed| allowed.set(true));
    Allowed
}

/// What the run knows of the reads of the agents' own cards is let go. The unit tests of this module ask with cards of their own, whose keys are not these, so a window test
/// that runs beside them does not undo what they have just asked.
#[cfg(any(test, test_support))]
fn forget_the_cards() {
    let mut asked = held(&READS);
    for vendor in crate::vendors::all() {
        asked.remove(vendor.spec().key);
    }
}

#[cfg(any(test, test_support))]
impl Drop for Allowed {
    fn drop(&mut self) {
        ALLOWED.with(|allowed| allowed.set(false));
        forget_the_cards();
    }
}

/// A read that was asked for and is to be run: `run` is for a thread of its own.
pub struct Job {
    key: &'static str,
    who: String,
    plan: Plan,
    dirs: Vec<PathBuf>,
    /// Which ask of this run it is (the first is 1).
    tries: u8,
}

/// Which ask of the run it is for an agent.
#[derive(Clone, Copy, Debug)]
pub enum Turn {
    /// The first: the agent was never asked in this run.
    First,
    /// The window's own second try, at `now`: only where the first failed and the pause (`schedule::RETRY_PAUSE`) has passed by then.
    Retry { now: Instant },
    /// A person pressed `Try again`: whenever the last read failed, with no pause and however many times it has.
    Press,
}

/// Asks for the read of the agent with this card key, called `who` in the window and started by `start_line`: the job that is to be run, or none where none is to be run. None
/// where reads are not allowed here, where the agent has no card, where it was asked in this run already, where a list that is no older than a week is known, and where the card
/// knows no way that leaves nothing behind. For a card whose read makes a session that stays (`ModelList::OneShotOnce`) it is also none where ANY list is known, however old, and where the
/// note says that the read was made in this home. Where there is one, the agent is marked as being read now (`reading`), at once.
pub fn begin(key: &str, who: &str, start_line: &str, now: SystemTime) -> Option<Job> {
    begin_turn(key, who, start_line, now, Turn::First)
}

/// `begin` for any ask of the run: the first, the window's second try, or a person's `Try again`.
pub fn begin_turn(key: &str, who: &str, start_line: &str, now: SystemTime, turn: Turn) -> Option<Job> {
    if !enabled() {
        return None;
    }
    let spec = crate::vendors::by_key(key)?.spec();
    ask_turn(spec, who, start_line, known_for_reads(spec, now), crate::agents::search_dirs(), turn)
}

/// How old what the window knows of the agent is, for the question whether to read it: the age of its list, and, for a card whose read opens a session and so hears the agent's levels
/// (`ModelList::OneShot`), a list that neither a read nor a Thread has said the levels with (one that an earlier version kept) is as old as a week, so that the read is made once more and the tab
/// has its foot without a Thread (`small_jobs::levels_of`).
fn known_for_reads(spec: &VendorSpec, now: SystemTime) -> Option<Duration> {
    let age = crate::small_jobs::age_of(spec.key, now)?;
    let owes_the_levels = matches!(spec.model_list, ModelList::OneShot) && crate::small_jobs::levels_of(spec.key).is_none();
    Some(if owes_the_levels { age.max(STALE_AFTER) } else { age })
}

/// `begin` for the card `spec`, where how old the list that is known is (`small_jobs::age_of`) and the places programs are looked for are given: the part that needs no window and
/// no clock, which a test asks with a card of its own (the window asks `begin_turn`).
#[cfg(any(test, test_support))]
pub fn ask(spec: &'static VendorSpec, who: &str, start_line: &str, age: Option<Duration>, dirs: Vec<PathBuf>) -> Option<Job> {
    ask_turn(spec, who, start_line, age, dirs, Turn::First)
}

/// `ask` for any ask of the run (`Turn`). The first read of an agent that no list is known of is given the longer limit of a cold program (`Plan::cold`).
pub fn ask_turn(spec: &'static VendorSpec, who: &str, start_line: &str, age: Option<Duration>, dirs: Vec<PathBuf>, turn: Turn) -> Option<Job> {
    let start = crate::catalogue::split_command_line(start_line).unwrap_or_default();
    let plan = plan(spec, &start);
    if matches!(plan, Plan::Nothing { .. }) {
        return None;
    }
    // A read that makes a session in the agent's own history is asked only where NO list is known, never to refresh an old one (a Thread of the agent keeps it fresh), and at most once for a
    // home: each ask costs the person a session in the agent's own history, so the note that one was made (`small_jobs::probe_made`, in the file beside the lists) holds whatever the first gave.
    let once = matches!(plan, Plan::OneShotOnce { .. });
    if age.is_some_and(|age| once || age < STALE_AFTER) {
        return None;
    }
    if once && crate::small_jobs::probe_made(spec.key) {
        return None;
    }
    let mut asked = held(&READS);
    let tries = match (asked.get(spec.key), turn) {
        (None, Turn::First) => 1,
        (Some(Read::Failed(failure)), Turn::Press) => failure.tries.saturating_add(1),
        (Some(Read::Failed(failure)), Turn::Retry { now }) if failure.tries < schedule::MOST_TRIES && now.saturating_duration_since(failure.at) >= retry_pause() => failure.tries + 1,
        _ => return None,
    };
    asked.insert(spec.key, Read::Reading { tries });
    let plan = if age.is_none() { plan.cold() } else { plan };
    Some(Job { key: spec.key, who: who.to_string(), plan, dirs, tries })
}

/// How long after a read failed the window asks once more (`schedule::RETRY_PAUSE`; a window test of the retry says a shorter one, `retry_after_in_test`).
fn retry_pause() -> Duration {
    #[cfg(any(test, test_support))]
    if let Some(pause) = RETRY_AFTER.with(|pause| pause.get()) {
        return pause;
    }
    schedule::RETRY_PAUSE
}

#[cfg(any(test, test_support))]
thread_local! {
    static RETRY_AFTER: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// A test says how long the pause before the second try is, until the guard is dropped.
#[cfg(any(test, test_support))]
pub struct RetryAfter;

#[cfg(any(test, test_support))]
pub fn retry_after_in_test(pause: Duration) -> RetryAfter {
    RETRY_AFTER.with(|after| after.set(Some(pause)));
    RetryAfter
}

#[cfg(any(test, test_support))]
impl Drop for RetryAfter {
    fn drop(&mut self) {
        RETRY_AFTER.with(|after| after.set(None));
    }
}

/// What the timetable (`schedule`) knows of the agent with this card key, started by `start_line`, at `now` by the wall clock and `at` by the monotonic one.
pub fn state_of(key: &str, start_line: &str, now: SystemTime, at: Instant) -> schedule::State {
    let Some(vendor) = crate::vendors::by_key(key) else { return schedule::State::Settled };
    let spec = vendor.spec();
    standing(spec, start_line, known_for_reads(spec, now), at)
}

/// `state_of` for the card `spec`, where how old the list that is known is (`small_jobs::age_of`) is given. A read that makes a session in the agent's own history (`ModelList::OneShotOnce`) is a person's to light:
/// it is never one that the window starts by itself. A list that is no older than a week leaves nothing to ask, as `ask_turn` has it.
pub fn standing(spec: &'static VendorSpec, start_line: &str, age: Option<Duration>, at: Instant) -> schedule::State {
    use schedule::State;
    let fresh = age.is_some_and(|age| age < STALE_AFTER);
    match held(&READS).get(spec.key) {
        Some(Read::Reading { .. }) => State::Reading,
        Some(Read::Done) => State::Settled,
        Some(Read::Failed(failure)) if fresh || failure.tries >= schedule::MOST_TRIES => State::Settled,
        Some(Read::Failed(failure)) => State::Failed { tries: failure.tries, ago: at.saturating_duration_since(failure.at) },
        None => {
            let start = crate::catalogue::split_command_line(start_line).unwrap_or_default();
            if fresh || matches!(plan(spec, &start), Plan::Nothing { .. } | Plan::OneShotOnce { .. }) { State::Settled } else { State::Unasked }
        }
    }
}

/// Whether a read of the kind that makes a session (`Plan::OneShotOnce`) that came to `read` may have left one in the agent's own history, so that the note of it is written. It did not where it
/// ended before the agent had answered `session/new`: the program was not started (no folder to run in, not on this computer yet, not found, missing), it would not start (`initialize` was refused or
/// spoke another version of the protocol), it ended, or it did not answer in time. A list is a session that was made, and so is any other end that follows the answer (no model in it, a refusal of
/// it). The words are those of `read_in` and of `acp::read_models_within`, and a test runs each through a program that stands in; a reason that is not named here counts as a session that may be
/// there: a wrong guess that way is a list that is not asked for again, and a wrong guess the other way is one more session in the person's own history at each run.
fn may_have_left_a_session<T>(read: &Result<T, String>, who: &str) -> bool {
    const BEFORE_THE_ANSWER: [&str; 8] = [
        NO_FOLDER,
        "cannot run ",
        "missing agent command",
        "it would not start",
        "the agent speaks version",
        "the agent did not say which version",
        "the agent ended",
        "the agent did not answer in",
    ];
    match read {
        Ok(_) => true,
        Err(why) => *why != not_here_yet(who) && !BEFORE_THE_ANSWER.iter().any(|words| why.starts_with(words)),
    }
}

impl Job {
    /// Runs the read and tells the store what it came to. It ends the read in every way, a panic included: an agent is never left marked as being read. A read that fails says so in ONE line of
    /// the window's log (`why::log_line`).
    pub fn run(self) {
        struct Settle(&'static str, u8, Option<Read>);
        impl Drop for Settle {
            fn drop(&mut self) {
                let said = self.2.take().unwrap_or_else(|| {
                    let raw = "the read was stopped".to_string();
                    Read::Failed(Failure { why: Why::Other { said: raw.clone() }, raw, secs: 0, tries: self.1, at: Instant::now() })
                });
                held(&READS).insert(self.0, said);
                ended_now();
            }
        }
        let mut settle = Settle(self.key, self.tries, None);
        let began = Instant::now();
        let read = read_heard_in(&self.plan, &self.who, &self.dirs, login_shell().as_deref());
        let secs = began.elapsed().as_secs();
        // The note comes before the list: a list that cannot be kept must not let a second session be made.
        if matches!(self.plan, Plan::OneShotOnce { .. }) && may_have_left_a_session(&read, &self.who) {
            crate::small_jobs::probe_noted(self.key);
        }
        match read {
            Ok(heard) => {
                crate::small_jobs::read(self.key, heard.models);
                // What the session said of the levels is the foot of the agent's tab; a read that made no session heard none and leaves what was kept.
                if let Some(levels) = heard.levels {
                    crate::small_jobs::heard(self.key, levels);
                }
                settle.2 = Some(Read::Done);
            }
            Err(raw) => {
                let why = Why::of(&raw, &self.who, self.plan.within());
                say(&log_line(self.key, secs, self.tries, &why));
                settle.2 = Some(Read::Failed(Failure { raw, why, secs, tries: self.tries, at: Instant::now() }));
            }
        }
    }
}

/// One line for the window's log. A unit test keeps it for the test (`logged`) and never writes the log of whoever runs it.
fn say(line: &str) {
    #[cfg(not(any(test, test_support)))]
    crate::window_log::note(line);
    #[cfg(any(test, test_support))]
    LOGGED.with(|logged| logged.borrow_mut().push(line.to_string()));
}

#[cfg(any(test, test_support))]
thread_local! {
    static LOGGED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines that this thread's reads gave the log, oldest first, and none after.
#[cfg(any(test, test_support))]
pub fn logged() -> Vec<String> {
    LOGGED.with(|logged| std::mem::take(&mut *logged.borrow_mut()))
}

/// What the tab of an agent that has no way to be asked for its models says (the five cards with `ModelList::None`): when they come. A tab never shows this where the read of its agent failed (`Entry::Failed`
/// says why and has `Try again`) or goes on (`Entry::Reading`); a test that wants this entry asks for the sentence here and never writes it out.
pub fn no_list_words() -> String {
    tr!("Models appear when a Thread opens.").to_string()
}

pub mod schedule;
mod why;
pub use why::{Why, log_line};
#[cfg(test)]
mod schedule_tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod why_tests;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod once_tests;
#[cfg(test)]
mod initialize_tests;
#[cfg(all(test, windows))]
mod windows_tests;
