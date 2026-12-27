//! An agent is updated where `Update` is pressed, and no Terminal opens for it.
//!
//! The agent's own update line (`VendorSpec::update_line`: `claude update`) runs as a program of the person's login shell, so that its PATH is the one a
//! Terminal has (a version manager, a global npm), with its standard input closed and no pseudo-terminal: a line that wants an answer finds the end of
//! its input and says so, which is how the row learns that the person is needed. The end of what it printed (`KEEP` bytes) is kept in memory to tell why it
//! failed, never shown whole and never written anywhere. Nothing is run but the card's line, never under `sudo`, and no variable of Cursio's is passed on.
//!
//! This file has no window in it (it is plain std, so a test of any shape builds it; only the window starts an update): `Way` runs one line, `State` is what a row shows
//! (`Idle`, `Running`, `Done`, `Failed`, `NeedsTerminal`), and `Batch` is `Update all`, one agent after the other. `workspace/agent_update.rs` is where
//! the window starts a run, and where `Open in Terminal` (the Terminal tab that types the line for the person) stays as the way for what a row cannot do.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::update_check::follow;
// How a copy came, and the line that updates a copy of that way, are told where the check is (`update_check/way.rs`): the check says which copies are offered an update at all.
pub use crate::update_check::way::line_for;
// Asked by the window (`workspace/agent_update.rs`) and by a test of links that only Unix runs: a server alone on Windows has neither.
#[cfg(any(feature = "gui", unix))]
pub use crate::update_check::way::came_of;
use crate::update_check::way::{came_by, Came};

/// How long one update may run before it is ended. An update fetches and unpacks one program, so a line that is still going after ten minutes is
/// waiting for something, and a Terminal is the place to see what.
pub const WITHIN: Duration = Duration::from_secs(10 * 60);

/// How much of the end of what a line printed is kept, in bytes. It is only read to tell why a line failed.
pub const KEEP: usize = 4096;

/// How long after a line that ended well and left the agent on the version it was on the version is read once more, before it is said that the line changed nothing: a link that is moved when the
/// program that ran the line has gone, or an installer that finishes in the background, puts the new version in place a moment after the line's end.
/// A test gives its own way (`Way::stand_in`), so this is not built for one.
#[cfg(not(test))]
pub const LATER: Duration = Duration::from_secs(3);

/// How long a row says what its update came to before it is a row of the list again (or gone from it).
pub const DONE_SHOWN: Duration = Duration::from_secs(3);

/// How long `Done` is said for in the window that runs: `DONE_SHOWN`, and in a scripted run long enough for a picture to be taken of it (a script cannot be quicker than three seconds
/// on a busy machine, and what it draws is how the row says it, not how soon the row is gone).
pub fn done_shown() -> Duration {
    if scripted() { Duration::from_secs(120) } else { DONE_SHOWN }
}

/// How long a line is looked at often: one that ends in a moment is noticed in a moment, and after this it is looked at less often.
const QUICK: Duration = Duration::from_secs(2);

/// How often a line is looked at while it is young (`QUICK`), and how often after: one that goes on is not looked at fifty times a second for ten minutes.
const YOUNG_STEP: Duration = Duration::from_millis(15);
const OLD_STEP: Duration = Duration::from_millis(100);

/// How long what a line started is given to go after the hang-up, before it is ended by force.
const STOP_GRACE: Duration = Duration::from_millis(1500);

/// How long the readers of the two pipes are waited for once the line has ended: a program that it left running holds a pipe open, and that
/// is no reason for a row to wait.
const DRAIN_GRACE: Duration = Duration::from_millis(500);

/// How an update is run: the person's own shell, or the one a test gives. Cheap to clone; the shell is looked for when a line runs, never at the start of the window.
#[derive(Clone, Debug)]
pub struct Way {
    shell: Option<(PathBuf, Vec<&'static str>)>,
    /// The PATH that the line is given, where a test gives one of its own; the person's is none.
    path: Option<OsString>,
    within: Duration,
    /// The moment before the second reading of a version that did not change (`LATER`; a test gives none).
    later: Duration,
    /// What the person's environment holds, where a test gives its own words (`says`); the window's is none, and its own environment is asked when a word is needed, never kept.
    words: Option<Vec<(OsString, OsString)>>,
    /// The line of the person's own that starts a Thread of the agent (`thread_program::line_of`), empty where the card's starts it: what the next Thread runs is asked of this line (`in_place::tied_to_thread`).
    line: Vec<String>,
    /// The card's last measurement is a constraint, never an executable path.
    measured: Option<String>,
}

impl Default for Way {
    fn default() -> Way {
        Way::system()
    }
}

impl Way {
    /// The person's own login shell and the ten minutes of `WITHIN`.
    #[cfg(not(test))]
    pub fn system() -> Way {
        Way { shell: None, path: None, within: WITHIN, later: LATER, words: None, line: Vec::new(), measured: None }
    }

    /// The moment to wait before the second reading of a version that a line left as it was (`LATER`).
    pub fn later(&self) -> Duration {
        self.later
    }

    /// The same, for an agent that the person's setup starts by a line of its own (`thread_program::line_of`): what the next Thread runs is asked of that line when an update that took is tied to it.
    pub fn with_line(mut self, line: Vec<String>) -> Way {
        self.line = line;
        self
    }

    pub(crate) fn with_measurement(mut self, file: Option<String>) -> Way {
        self.measured = file;
        self
    }

    /// The line of the person's own that starts a Thread of the agent: empty where the card's starts it.
    pub fn line(&self) -> &[String] {
        &self.line
    }

    /// What the person's environment holds under `name`, as a Thread that begins now would find it. A test gives the words of its own (`with_words`, none by default), so that what it finds does not
    /// depend on the environment of whoever runs it.
    pub fn says(&self, name: &str) -> Option<OsString> {
        match &self.words {
            Some(words) => words.iter().find(|(word, _)| word == name).map(|(_, value)| value.clone()),
            None => crate::update_check::thread_program::person_says(name),
        }
    }

    /// In a test the way refuses every program (a plain shell whose PATH holds nothing), so that no window of a test can reach an agent of whoever runs it: a test that wants a
    /// program gives its own way (`stand_in`, `with_path`).
    #[cfg(test)]
    pub fn system() -> Way {
        Way::stand_in("/bin/sh", &["-c"], WITHIN).with_path(Path::new("/var/empty"))
    }

    /// A shell that a test names, with what goes before the line and the time it has: no rc file of whoever runs the test is read.
    #[cfg(test)]
    pub fn stand_in(shell: &str, flags: &[&'static str], within: Duration) -> Way {
        Way { shell: Some((PathBuf::from(shell), flags.to_vec())), path: None, within, later: Duration::ZERO, words: Some(Vec::new()), line: Vec::new(), measured: None }
    }

    /// The same, with the environment's words that a test gives (a name and what it holds) in place of the person's.
    #[cfg(test)]
    pub fn with_words(mut self, words: &[(&str, &std::ffi::OsStr)]) -> Way {
        self.words = Some(words.iter().map(|(name, value)| (OsString::from(name), value.to_os_string())).collect());
        self
    }

    /// The same, with the folder of the test's own first on the PATH and the system's two after it, which is all that a stand-in needs to run; `/var/empty` stands alone.
    #[cfg(test)]
    pub fn with_path(mut self, first: &Path) -> Way {
        let mut path = first.as_os_str().to_os_string();
        if first != Path::new("/var/empty") {
            path.push(":/usr/bin:/bin");
        }
        self.path = Some(path);
        self
    }

    /// Runs `line` and says how it ended.
    pub fn run(&self, line: &str) -> Ended {
        self.run_with(line, None)
    }

    fn run_with(&self, line: &str, selected: Option<&Path>) -> Ended {
        let (shell, flags) = self.shell.clone().unwrap_or_else(|| login_shell(scripted()));
        let mut process = match process_for_copy(&shell, &flags, line, selected) {
            Ok(process) => process,
            Err(why) => return Ended::NotStarted { why },
        };
        scrub(&mut process, std::env::vars_os().map(|(name, _)| name));
        #[cfg(unix)]
        if let Some(path) = selected {
            process.env("CURSIO_UPDATE_PROGRAM", path);
        }
        if let Some(path) = &self.path {
            process.env("PATH", path);
        }
        // The shell has a session of its own: no terminal that a program of it could ask a person on, and all that it starts is ended with it.
        crate::os_process::lead_session(&mut process);
        let mut child = match process.spawn() {
            Ok(child) => child,
            Err(error) => return Ended::NotStarted { why: tr_f!("cannot run {}: {}", shell.display(), crate::io_words::why_not_run(shell.display(), &error)) },
        };
        let group = child.id() as crate::os_process::Pid;
        let tail = Arc::new(Mutex::new(Tail::default()));
        let (done, readers) = mpsc::channel();
        let mut count = 0;
        if let Some(out) = child.stdout.take() {
            read_into(out, &tail, &done);
            count += 1;
        }
        if let Some(err) = child.stderr.take() {
            read_into(err, &tail, &done);
            count += 1;
        }
        drop(done);
        let deadline = Instant::now() + self.within;
        let polled = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(if polled.elapsed() < QUICK { YOUNG_STEP } else { OLD_STEP });
                }
                _ => break None,
            }
        };
        if status.is_none() {
            end_group(&mut child, group);
        } else {
            // Whatever the line left running goes with it: the group of the shell, which is its own session.
            let _ = crate::os_process::kill_hard_group(group);
        }
        // The readers end when the pipes close; one that a stray program holds open is not waited for past `DRAIN_GRACE`.
        let until = Instant::now() + DRAIN_GRACE;
        for _ in 0..count {
            let _ = readers.recv_timeout(until.saturating_duration_since(Instant::now()));
        }
        let tail = tail.lock().unwrap_or_else(PoisonError::into_inner).text();
        match status {
            Some(status) => Ended::Exited { code: status.code(), tail },
            None => Ended::TookTooLong { tail },
        }
    }
}

/// The shell that runs the line, and how it is asked to: the person's own zsh or bash as a Terminal starts it (a login shell that is interactive too, so that the
/// file a version manager is put in is read), a plain shell for any other. A SCRIPTED run (the pictures, the scripts of the suite) never reaches the person's shell
/// or the agents that it finds: it runs the line with a plain `sh` and the PATH of the app, so that what a scene has put there is all that the line can reach.
fn login_shell(scripted: bool) -> (PathBuf, Vec<&'static str>) {
    #[cfg(unix)]
    if scripted {
        return (PathBuf::from("/bin/sh"), vec!["-c"]);
    }
    let _ = scripted;
    let own = crate::os_paths::login_shell_path()
        .filter(|shell| shell.is_absolute() && matches!(shell.file_name().and_then(|name| name.to_str()), Some("zsh" | "bash")));
    match own {
        Some(shell) => {
            let flags = crate::os_shell::login_args(&shell);
            (shell, flags)
        }
        None => {
            let shell = crate::os_shell::plain_shell();
            let flags = crate::os_shell::command_args(&shell);
            (shell, flags)
        }
    }
}

fn scripted() -> bool {
    std::env::var_os("CURSIO_SCRIPT").is_some()
}

/// The line as the shell that is to read it needs it said (see `worktree::setup_line`): a Windows shim of npm goes through `cmd /c`, a PowerShell reads a line that
/// begins in quotes as a string; a Unix reads it as it is. The line begins in the folder `home`, and a program of an agent's name that this folder holds is not the one that a `cmd` would run for the bare
/// name (`os_shell::launch_line_for_c`): the file that was chosen, by its path, and an error (the words of it) where none was or its path has no spelling for `cmd`.
#[cfg(windows)]
fn spelt(shell: &Path, line: &str, home: Option<&Path>) -> Result<String, String> {
    spelt_in(shell, line, |name| crate::agents::find(name, &crate::agents::search_dirs()), crate::os_shell::held_in(home))
}

#[cfg(not(windows))]
fn spelt(shell: &Path, line: &str, home: Option<&Path>) -> Result<String, String> {
    let _ = home;
    Ok(crate::limits::spelt_for(shell, line))
}

/// `spelt` where `found` says where a bare name is and `held` whether the folder that the line begins in has a program of a name.
#[cfg(any(windows, test))]
fn spelt_in(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> Result<String, String> {
    crate::os_shell::launch_line_for_c(shell, line, found, held).map_err(|refused| refused.why())
}

// A bare name can be shadowed even when the working directory is empty.
// Native programs take argv directly. Batch shims need cmd's outer quotes
// and delayed expansion disabled, including for names containing '!'.
#[cfg(any(windows, test))]
fn batch_line(path: &Path, args: &str) -> Result<String, String> {
    let path = crate::os_shell::path_for_cmd(path).map_err(|error| error.why())?;
    Ok(format!(r#"""{path}" {args}""#))
}

#[cfg(windows)]
fn selected_command(shell: &Path, path: &Path, args: &str) -> Result<Command, String> {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
    if extension.eq_ignore_ascii_case("exe") || extension.eq_ignore_ascii_case("com") {
        let mut process = crate::os_exec::command(path);
        process.args(args.split_ascii_whitespace());
        return Ok(process);
    }
    if extension.eq_ignore_ascii_case("ps1") && crate::os_shell::dialect_of(shell) == crate::os_shell::Dialect::PowerShell {
        let mut process = crate::os_exec::command(shell);
        process.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"]).arg(path).args(args.split_ascii_whitespace());
        return Ok(process);
    }
    if extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat") {
        let shell = crate::os_shell::cmd_program();
        let mut process = crate::os_exec::command(&shell);
        process.args(["/D", "/V:OFF", "/S", "/C"]);
        crate::os_shell::push_line(&mut process, &shell, &batch_line(path, args)?);
        return Ok(process);
    }
    Err(crate::update_check::agents::OTHER_COPY.into())
}

/// Run the selected self-updater or the card's package command in the home
/// folder, outside any project's version-manager settings.
#[cfg(test)]
fn process_for(shell: &Path, flags: &[&str], line: &str) -> Result<Command, String> {
    process_for_copy(shell, flags, line, None)
}

fn process_for_copy(shell: &Path, flags: &[&str], line: &str, selected: Option<&Path>) -> Result<Command, String> {
    let home = crate::os_paths::home_dir();
    // The folder that the line begins in: the home, and where there is none the folder of this process, which a program that is started with no folder of its own begins in.
    let begins_in = if home.is_dir() { Some(home.clone()) } else { std::env::current_dir().ok() };
    // A login shell can put the old copy back at the front. Pass the
    // selected file as data, including spaces and shell metacharacters.
    let mut process = if let Some(selected_path) = selected {
        if !selected_path.is_absolute() {
            return Err(crate::update_check::agents::OTHER_COPY.into());
        }
        let args = update_args(line).ok_or_else(|| crate::update_check::agents::OTHER_COPY.to_string())?;
        #[cfg(unix)]
        {
            let mut process = crate::os_exec::command(shell);
            process.args(flags);
            crate::os_shell::push_line(&mut process, shell, &format!(r#""$CURSIO_UPDATE_PROGRAM" {args}"#));
            process
        }
        #[cfg(windows)]
        {
            selected_command(shell, selected_path, args)?
        }
    } else {
        let line = spelt(shell, line, begins_in.as_deref())?;
        let mut process = crate::os_exec::command(shell);
        process.args(flags);
        crate::os_shell::push_line(&mut process, shell, &line);
        process
    };
    if home.is_dir() {
        process.current_dir(home);
    }
    // A line that is to ask a question finds the end of its input, and a program of it that is to ask on a terminal finds none.
    process.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    process.env("TERM", "dumb").env("GIT_TERMINAL_PROMPT", "0");
    Ok(process)
}

/// Whether a variable of this name goes on to the line: none of Cursio's own (`CURSIO_`), and none that an outer session of an agent left (a session of Claude Code
/// that started Cursio makes a Claude Code that is started under its names take itself for a nested one), the two that a new Terminal's shell is not given either.
fn passes(name: &str) -> bool {
    !name.starts_with("CURSIO_") && !crate::vendors::outer_session::is_left_by_an_outer_session(name)
}

/// Takes out of what `process` will be started with every variable of `names` that does not pass.
fn scrub(process: &mut Command, names: impl IntoIterator<Item = OsString>) {
    for name in names {
        if name.to_str().is_some_and(|name| !passes(name)) {
            process.env_remove(&name);
        }
    }
}

/// The end of what a line printed: at most `KEEP` bytes, kept in memory and nowhere else.
#[derive(Default)]
struct Tail {
    bytes: Vec<u8>,
}

impl Tail {
    fn push(&mut self, chunk: &[u8]) {
        self.bytes.extend_from_slice(chunk);
        if self.bytes.len() > KEEP {
            let cut = self.bytes.len() - KEEP;
            self.bytes.drain(..cut);
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

/// Reads one pipe to its end into `tail` on a thread of its own, and says on `done` that it has.
fn read_into(mut from: impl std::io::Read + Send + 'static, tail: &Arc<Mutex<Tail>>, done: &mpsc::Sender<()>) {
    let (tail, done) = (Arc::clone(tail), done.clone());
    let spawned = std::thread::Builder::new().name("agent-update-output".into()).spawn(move || {
        let mut buffer = [0u8; 2048];
        loop {
            match from.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => tail.lock().unwrap_or_else(PoisonError::into_inner).push(&buffer[..read]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = done.send(());
    });
    // A thread that could not be made reads nothing, and its end is not waited for.
    drop(spawned);
}

/// Ends the group that the line was started as, as closing a Terminal ends what runs in it: a hang-up for a program that tidies up when it gets one (an install
/// that takes its lock away), a moment for it to go, and then the kill for what is left. The leader is waited for, so that its number is not another's while the
/// group is signalled.
fn end_group(child: &mut Child, group: crate::os_process::Pid) {
    // A Windows has no hang-up to say to a group, so no moment is given there.
    let until = Instant::now() + if cfg!(windows) { Duration::ZERO } else { STOP_GRACE };
    let _ = crate::os_process::hang_up_group(group);
    while Instant::now() < until {
        let _ = child.try_wait();
        if !crate::os_process::is_group_alive(group) {
            let _ = child.wait();
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = crate::os_process::kill_hard_group(group);
    #[cfg(windows)]
    let _ = child.kill();
    let _ = child.wait();
}

/// How a line ended, as the runner saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The line ended by itself: the code it left (none where a signal ended it) and the end of what it printed.
    Exited { code: Option<i32>, tail: String },
    /// The deadline came and the line, with all that it had started, was ended; the end of what it had printed.
    TookTooLong { tail: String },
    /// The shell that was to run it did not start: why, in the words of a failed program.
    NotStarted { why: String },
}

/// What a Terminal can do for an update that a row cannot: the reason a row sends the person there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// It asked for a password or a passphrase.
    Password,
    /// It asked a question that wants an answer.
    Question,
    /// It was not allowed to write where the agent is installed.
    Permission,
    /// It was still going when the time was up.
    Time,
    /// The shell did not know the program of the line.
    Program,
    /// The copy was put where it stands by a way that no line of the agent's card updates (`line_for`): nothing was run, for a line that is not the copy's own would change another copy.
    Way,
}

impl Needs {
    /// What the row says, as a sentence that stands in the place of the versions.
    pub fn words(self) -> String {
        match self {
            Needs::Password => tr!("Update asks for your password").to_string(),
            Needs::Question => tr!("Update asks you a question").to_string(),
            Needs::Permission => tr!("Update is not allowed to write where it is installed").to_string(),
            Needs::Time => tr_f!("Update took more than {}", crate::elapsed::span(WITHIN.as_secs())),
            Needs::Program => tr!("Update could not find the agent in your shell").to_string(),
            Needs::Way => tr!(crate::update_check::give::NO_LINE).to_string(),
        }
    }
}

/// A copy of the agent other than the one that runs, found on a newer version after a line left the one that runs where it was: where a line of the agent's own installer was run for a copy of another
/// kind, or a copy that an old install left in front of the new one, the new version is in a place that the window does not start. Cursio says where, and changes nothing: no file is moved
/// and the PATH of the person is not touched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elsewhere {
    /// The copy that runs (the one that the Thread starts), which the line did not change.
    pub first: PathBuf,
    /// The other copy and the version that it says.
    pub at: PathBuf,
    pub now: String,
}

/// What a row shows of an update: how it stands now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing is happening: the row has its `Update`.
    #[default]
    Idle,
    /// The line is running.
    Running,
    /// The line ended well and the agent says it is on `now`.
    Done { now: String },
    /// The line failed; `why` is the reason, in the words of the line or of `io_words`.
    Failed { why: String },
    /// The line ended well and the agent is still on `still`, the version it was on: the line cannot take it further, so the window keeps that and does not offer the same newest version
    /// again (`Record::stick`). The row says it the way a failure is said, and offers the Terminal. `elsewhere` is set where another copy of the agent is on a newer version than the
    /// one that runs: the line put the new version there (or it was there before), and the row says so instead of saying that nothing changed (`Elsewhere`).
    Stayed { still: String, elsewhere: Option<Elsewhere> },
    /// The line needs the person: a Terminal is what the row offers.
    NeedsTerminal(Needs),
}

impl State {
    /// Whether the line is running.
    pub fn is_running(&self) -> bool {
        matches!(self, State::Running)
    }

    /// Whether the run has come to an end, well or not.
    pub fn is_over(&self) -> bool {
        matches!(self, State::Done { .. } | State::Failed { .. } | State::Stayed { .. } | State::NeedsTerminal(_))
    }

    /// Whether the row sends the person to a Terminal (`Open in Terminal`): the update failed or changed nothing, or it needs them.
    pub fn needs_the_person(&self) -> bool {
        self.status() == Some(follow::Status::NeedsYou)
    }

    /// How the row stands in this state, for the pages that are told it (`follow::Status`); none where nothing is happening.
    pub fn status(&self) -> Option<follow::Status> {
        match self {
            State::Idle => None,
            State::Running => Some(follow::Status::Going),
            State::Done { .. } => Some(follow::Status::Took),
            State::Failed { .. } | State::Stayed { .. } | State::NeedsTerminal(_) => Some(follow::Status::NeedsYou),
        }
    }

    /// Begins a run. False where one is going already: a second press does nothing.
    pub fn begin(&mut self) -> bool {
        if self.is_running() {
            return false;
        }
        *self = State::Running;
        true
    }

    /// What a run came to. False where none was going (a word that came late, after the row was let go of): it changes nothing.
    pub fn ended(&mut self, came: State) -> bool {
        if !self.is_running() || came == State::Idle || came == State::Running {
            return false;
        }
        *self = came;
        true
    }

    /// The sentence that says it, where a state has one: the words of the page of an agent, and of the row once the run is over.
    pub fn sentence(&self) -> Option<String> {
        match self {
            State::Idle => None,
            State::Running => Some(tr!(follow::UPDATING).to_string()),
            State::Done { now } => Some(tr_f!("Updated to {}", now)),
            // One clause, with the door beside it (`Open in Terminal`, b5345): it read `Update failed: its version could not be read: it ended with an error`, a reason inside a reason that a person
            // had to take apart to find that nothing was wrong with them. The reason stays in the state and in the detail of the notice (`workspace/agent_update.rs`), where there is room for it.
            State::Failed { .. } => Some(tr!("Could not update automatically").to_string()),
            // One plain sentence of a fact that a person can read at a glance: the line ended well and the agent is where it was. The page says the same of an agent whose newest version was tried
            // (`still_on`), so that the row reads the same after the run was let go of as it did while the run was there.
            State::Stayed { still, elsewhere: None } => Some(still_on(still)),
            State::Stayed { still, elsewhere: Some(other) } => Some(elsewhere_words(still, other)),
            State::NeedsTerminal(needs) => Some(needs.words()),
        }
    }
}

/// What a row says of an agent that an update line left on the version it was on: where it stands, and that the line did not move it. The row's button is `Open in Terminal`, where the agent's
/// own words are read.
pub fn still_on(version: &str) -> String {
    tr_f!("Still on {}: the update did not change it", version)
}

/// What a row says of an agent whose copy that runs was left on `still` while another copy of it is on a newer version: the line was not for nothing, and the copy that it changed is not the one that
/// a Thread starts. Where the copies stand is for the notice (`elsewhere_details`), which has the room.
pub fn elsewhere_words(still: &str, other: &Elsewhere) -> String {
    tr_f!("Another copy is on {}: the one that runs is still on {}", other.now, still)
}

/// What the notice of that says: the two copies by their places and what a person can do about it. Cursio only says it: no file is moved or taken away, and the PATH is the person's.
pub fn elsewhere_details(still: &str, other: &Elsewhere) -> String {
    tr_f!(
        "{first} still runs {still}. Check the version at {at} for {now}. If you set a custom CLI path, change it to {at}. Otherwise put its folder first in PATH and restart Cursio.",
        at = other.at.display(),
        now = other.now,
        first = other.first.display(),
        still = still
    )
}

/// What a version that could not be read after a line that ended well comes to: the update is not told of, since nothing says what it did.
pub fn unread(why: &str) -> State {
    State::Failed { why: tr_f!("its version could not be read: {}", why) }
}

/// What a line that was run came to: after one that ended well the version is read again with `read`, since an update that changed nothing is no update.
pub fn came_to(ended: Ended, before: Option<&str>, read: impl FnOnce() -> Result<String, String>) -> State {
    match ended {
        Ended::NotStarted { why } => State::Failed { why },
        Ended::TookTooLong { .. } => State::NeedsTerminal(Needs::Time),
        Ended::Exited { code, tail } => {
            if code != Some(0) {
                return match needs_of(code, &tail) {
                    Some(needs) => State::NeedsTerminal(needs),
                    None => State::Failed { why: reason_of(code, &tail) },
                };
            }
            match read() {
                Err(why) => unread(&why),
                // A version that is another one is an update, whichever way it moved; a row that did not know its version never says that the update did not take.
                Ok(now) if before.is_none_or(|before| before != now) => State::Done { now },
                Ok(still) => match asks_of(&tail) {
                    // It asked, found no answer and ended as if the answer were no: the Terminal is where it can be answered.
                    Some(needs) => State::NeedsTerminal(needs),
                    None => State::Stayed { still, elsewhere: None },
                },
            }
        }
    }
}

/// Runs `line` the way `way` says and says what it came to.
pub fn update(way: &Way, line: &str, before: Option<&str>, read: impl FnOnce() -> Result<String, String>) -> State {
    came_to(way.run(line), before, read)
}

/// Whether `line` is a card's npm way of getting an agent (`npm install -g PACKAGE`): the one kind of line that puts a copy of its own on the computer beside the one that runs, where the
/// agent's own `update` would have changed the copy that runs.
pub fn is_npm_line(line: &str) -> bool {
    line.trim_start().starts_with("npm install -g ")
}

/// Whether `program` is a copy that Homebrew put on the computer: the place it stands in, with every link followed, says that it came that way (`came_by`, the one rule of what a copy of Homebrew's is). A
/// program that cannot be looked at is not taken for one.
pub fn is_from_brew(program: &Path) -> bool {
    std::fs::canonicalize(program).is_ok_and(|place| came_by(&place) == Came::Homebrew)
}

/// What a row says of an agent whose copy came with Homebrew and whose card has only an npm line for an update: the line that would be run puts a second copy of the agent under npm and leaves
/// the first as it was, so the version does not change and the row would say that the update failed. `brew` is the card's own way of getting it with brew (`brew install NAME`), and the person
/// is told the line that updates what that put there.
pub fn brewed_words(brew: &str) -> String {
    match brew.strip_prefix("brew install ") {
        Some(rest) => tr_f!("it came with Homebrew, so update it there: run `brew upgrade {}`", rest),
        None => tr!("it came with Homebrew, so update it there with brew").to_string(),
    }
}

/// Self-updaters must run the same file we probe. Package-manager
/// commands keep their own executable and installation rules.
fn update_args(line: &str) -> Option<&str> {
    let (binary, args) = line.split_once(' ')?;
    (matches!(args, "update" | "upgrade" | "update --self")
        && crate::vendors::by_binary(binary).is_some_and(|id| id.spec().update_line == Some(line))).then_some(args)
}

/// `update` for the agent whose card is `install`ed in the ways it names, with its program at `program` (where the shell finds it, if it does): a copy from Homebrew is not given the card's npm line,
/// which would put a second copy of it under npm (`is_from_brew`, `brewed_words`), and nothing is run for it. Any other line, and any other copy, is `update`. A card with no way of its own
/// with brew is not asked: a program of its name in a Cellar may be another program altogether (the `dsh` of Homebrew is a shell), and nothing can be said of how to update it.
pub fn update_of(
    way: &Way,
    line: &str,
    program: Option<&Path>,
    install: &[crate::vendors::first_hour::InstallWay],
    before: Option<&str>,
    read: impl FnOnce() -> Result<String, String>,
) -> State {
    let brew = install.iter().find(|way| way.label == "brew").map(|way| way.line);
    if let Some(brew) = brew
        && is_npm_line(line)
        && program.is_some_and(is_from_brew)
    {
        return State::Failed { why: brewed_words(brew) };
    }
    if update_args(line).is_some() {
        let Some(path) = program.filter(|path| path.is_absolute()) else { return State::NeedsTerminal(Needs::Way) };
        return came_to(way.run_with(line, Some(path)), before, read);
    }
    update(way, line, before, read)
}

/// Whether the end of what a line said asks the person for something, and what: a question that wants an answer, a password, a permission.
fn asks_of(tail: &str) -> Option<Needs> {
    let text = plain(tail).to_lowercase();
    const QUESTIONS: [&str; 8] = ["[y/n]", "(y/n)", "[yes/no]", "(yes/no)", "press enter", "press return", "hit enter", "press any key"];
    const PASSWORDS: [&str; 5] = ["[sudo]", "sudo:", "password", "passphrase", "sudo "];
    const PERMISSIONS: [&str; 8] =
        ["eacces", "permission denied", "operation not permitted", "eperm", "access is denied", "access denied", "administrator", "as root"];
    let said = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if said(&QUESTIONS) {
        Some(Needs::Question)
    } else if said(&PASSWORDS) {
        Some(Needs::Password)
    } else if said(&PERMISSIONS) {
        Some(Needs::Permission)
    } else {
        None
    }
}

/// What a line that failed needs: what its words ask (`asks_of`), or a program that the shell did not know (127 is the shell's own code for it).
fn needs_of(code: Option<i32>, tail: &str) -> Option<Needs> {
    if let Some(needs) = asks_of(tail) {
        return Some(needs);
    }
    let text = plain(tail).to_lowercase();
    let unknown = ["command not found", "is not recognized as", "not found in path"].iter().any(|words| text.contains(words));
    (code == Some(127) || unknown).then_some(Needs::Program)
}

/// What a text is when the marks that a program draws a terminal with are taken out: the colours and the moves of the cursor (`ESC [ ... letter`), the titles
/// (`ESC ] ... BEL`), and a line that was written over (`\r`) is only what it ended as.
fn plain(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => match chars.peek() {
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\u{7}' || (next == '\u{1b}' && chars.peek() == Some(&'\\')) {
                            if next != '\u{7}' {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            },
            '\n' | '\t' | '\r' => clean.push(ch),
            ch if ch.is_control() => {}
            ch => clean.push(ch),
        }
    }
    clean
        .lines()
        .map(|line| line.trim_end_matches('\r').rsplit('\r').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A line of the end of what a program printed that says nothing of why: what a failed `npm` points at after the cause, and what a shell says when it has no
/// terminal to take.
fn is_noise(line: &str) -> bool {
    let line = line.to_lowercase();
    ["complete log of this run", "no job control", "cannot set terminal process group", "for more information", "run `npm", "see the log"]
        .iter()
        .any(|words| line.contains(words))
}

/// Whether a line gives a cause: it names something that went wrong.
fn names_a_cause(line: &str) -> bool {
    let line = line.to_lowercase();
    ["fail", "fatal", "cannot", "can't", "could not", "couldn't", "unable", "denied", "not found", "no such", "invalid", "refused", "timed out", "timeout", "no space", "enoent", "enospc", "econn", "error"]
        .iter()
        .any(|words| line.contains(words))
}

/// A word of a line that is a key, a token or a hash (long, with letters and digits in it) or the value of a name that says it is one: not shown.
fn redacted(word: &str) -> String {
    if let Some((name, value)) = word.split_once('=') {
        let lower = name.to_lowercase();
        if !value.is_empty() && ["token", "key", "secret", "pass", "auth", "bearer", "cookie"].iter().any(|part| lower.contains(part)) {
            return format!("{name}=…");
        }
    }
    let long = word.chars().count() >= 32 && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_.+/=~:".contains(ch));
    if long && word.chars().any(|ch| ch.is_ascii_digit()) && word.chars().any(|ch| ch.is_ascii_alphabetic()) {
        return "…".to_string();
    }
    word.to_string()
}

/// The one line of the end of what a failed line printed that says why it failed, cut to a row: the last that names a cause (and is no noise), or else the last
/// that says anything; the code it left where it said nothing. The agent's own words are not reworded.
fn reason_of(code: Option<i32>, tail: &str) -> String {
    let text = plain(tail);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| line.chars().any(char::is_alphanumeric) && !is_noise(line)).collect();
    let chosen = lines.iter().rev().find(|line| names_a_cause(line)).or(lines.last());
    match chosen {
        Some(line) => {
            let mut line = *line;
            for prefix in ["npm error ", "npm ERR! ", "error: ", "Error: ", "ERROR: ", "fatal: "] {
                line = line.strip_prefix(prefix).unwrap_or(line);
            }
            let line = line.split_whitespace().map(redacted).collect::<Vec<_>>().join(" ");
            let line = line.trim_end_matches('.');
            let cut = crate::graphemes::head(line, 90);
            if cut.len() < line.len() { format!("{cut}…") } else { line.to_string() }
        }
        None => match code {
            Some(code) => tr_f!("exited with code {code}", code = code),
            None => tr!("it was ended by a signal").to_string(),
        },
    }
}

/// `Update all`: the agents that were asked for, one after the other, in the order of the list. A failure does not stop the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    keys: Vec<&'static str>,
    at: usize,
}

impl Batch {
    /// A batch of these agents; none where there are none.
    pub fn of(keys: Vec<&'static str>) -> Option<Batch> {
        (!keys.is_empty()).then_some(Batch { keys, at: 0 })
    }

    /// The agent that is being updated now.
    pub fn current(&self) -> &'static str {
        self.keys[self.at]
    }

    /// Which agent of the batch this is, counted from one, and how many there are: `Updating 2 of 5`.
    pub fn place(&self) -> (usize, usize) {
        (self.at + 1, self.keys.len())
    }

    /// The agents that the batch has not come to yet, in the order that it will.
    pub fn waiting(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.keys.iter().skip(self.at + 1).copied()
    }

    /// Whether this agent is one that the batch has not come to yet.
    pub fn is_waiting(&self, key: &str) -> bool {
        self.waiting().any(|waiting| waiting == key)
    }

    /// Goes on to the next agent: its key, or none where the batch is over.
    pub fn next(&mut self) -> Option<&'static str> {
        if self.at + 1 >= self.keys.len() {
            return None;
        }
        self.at += 1;
        Some(self.keys[self.at])
    }
}

// The press of `Update` as a function with no window in it (`in_place`), which the window runs off its own thread and a test runs with stand-ins.
#[cfg(any(feature = "gui", unix))]
mod verification;
#[cfg(any(feature = "gui", unix))]
pub(crate) use verification::reaches;
#[cfg(any(feature = "gui", unix))]
mod in_place;
#[cfg(feature = "gui")]
pub(crate) use in_place::{for_offer, terminal_version};
#[cfg(feature = "gui")]
pub(crate) use verification::{accepts, local_action};
#[cfg(any(feature = "gui", unix))]
pub use in_place::in_place;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod way_tests;
#[cfg(test)]
mod pin_tests;
// How an update stands is one kind for every stage and state, in every language of the window.
#[cfg(test)]
mod follow_status_tests;
// What an update came to, against copies of the agent in folders of the test's own (`testkit::fake_update`): which copy was read, which one was changed, and how a line that ends is ended.
#[cfg(all(test, unix))]
mod verify_tests;
// The same against the program that the next Thread runs: the person's own word for it, the copy that the shell says, and a version that is read of a file that is not the one that the line changed.
#[cfg(all(test, unix))]
mod thread_tests;
// The same for Codex, whose Thread runs the word of the adapter, the word of the relay or the copy that is found, in that order.
#[cfg(all(test, unix))]
mod codex_thread_tests;
