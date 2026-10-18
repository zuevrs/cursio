//! The first run: which of the coding agents are on this Mac, how each stands in a word (not found, found, needs sign-in,
//! ready), and the one thing to do next for each (install it, sign in, set up its hooks).
//!
//! Whether a program is here is a few `stat` calls. What it says of itself (`--version`, and where it has a way to say it,
//! whether it is signed in) is asked in the background, with a time limit, once for every agent in a session: a program that
//! hangs is given up on and the window never waits for it. Nothing here reads or keeps a token: signing in is the agent's own,
//! done in a terminal pane, and a file that says "signed in" is looked for, never opened.
//!
//! The logic is plain functions on plain values, tested against tables; only `probe_in_background` and `run_within` touch
//! the machine, and their tests run stand-in programs of their own, never an agent. A scripted run says `CURSIO_PATH_ONLY`, and
//! then only the programs on its own `PATH` count (`agents::search_dirs`): it is only ever the stand-ins that are run.

use crate::agents;
use crate::config::Config;
use crate::config_edit::Pick;
use crate::welcome::{self, Agent, Standing};
use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---- what is known of an agent -------------------------------------------------------------------------------------

/// What asking an agent's program found out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// Not asked yet, or being asked.
    Pending,
    /// It answered in time: what it said its version is, and whether it is signed in where it can say (`None` where it cannot).
    Answered { version: Option<String>, signed_in: Option<bool> },
    /// It did not answer in time, or could not be run.
    Silent,
}

/// How an agent stands, in one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    NotFound,
    /// Its program is here; whether it is signed in is not known.
    Found,
    NeedsSignIn,
    Ready,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Phase::NotFound => "not found",
            Phase::Found => "found",
            Phase::NeedsSignIn => "needs sign-in",
            Phase::Ready => "ready",
        }
    }
}

/// How an agent stands from whether its program is here and what it said of itself.
pub fn phase_of(here: bool, probe: &Probe) -> Phase {
    if !here {
        return Phase::NotFound;
    }
    match probe {
        Probe::Answered { signed_in: Some(true), .. } => Phase::Ready,
        Probe::Answered { signed_in: Some(false), .. } => Phase::NeedsSignIn,
        // Not asked yet, not answered, or no way to say: found is all that is known.
        _ => Phase::Found,
    }
}

/// The one thing that can be done next for an agent: its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Shows the command that installs it, and copies it. Never installs.
    Install,
    /// Starts its own sign-in in a terminal pane.
    SignIn,
    /// Shows what its hooks would change, and then sets them up.
    Hooks,
    /// Puts back what the hooks changed.
    TakeOut,
    Nothing,
}

/// What is next for an agent that stands so, whose hooks stand so, and which is known to be installed by a command (or not).
pub fn next_of(phase: Phase, hooks: &Standing, install_known: bool) -> Next {
    match phase {
        Phase::NotFound if install_known => Next::Install,
        Phase::NotFound => Next::Nothing,
        Phase::NeedsSignIn => Next::SignIn,
        Phase::Found | Phase::Ready => {
            if hooks.can_set_up() {
                Next::Hooks
            } else if *hooks == Standing::Done {
                Next::TakeOut
            } else if phase == Phase::Found {
                // Nothing is known of whether it is signed in, and nothing else is to be done: the way to is offered.
                Next::SignIn
            } else {
                Next::Nothing
            }
        }
    }
}

/// One agent, as the first run shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub agent: Agent,
    /// Whether it is here: its program was found where programs are looked for, or the person's own shell finds it.
    pub here: bool,
    /// Where its program was found, where it was found by looking (what the person's shell finds has no path here).
    pub program: Option<PathBuf>,
    pub probe: Probe,
    /// How its hooks stand.
    pub hooks: Standing,
    /// The file the hooks change, as it is shown.
    pub place: String,
}

impl Row {
    pub fn phase(&self) -> Phase {
        phase_of(self.here, &self.probe)
    }

    pub fn next(&self) -> Next {
        next_of(self.phase(), &self.hooks, install_line(self.agent).is_some())
    }
}

/// The rows now: where each program is (quick: a few `stat` calls) and how each one's hooks stand (a file read each). What the
/// programs say of themselves is `Pending`, or what the session already knows.
pub fn rows() -> Vec<Row> {
    let dirs = agents::search_dirs();
    let known = cache().lock().map(|known| known.clone()).unwrap_or_default();
    let mut rows: Vec<Row> = welcome::look()
        .into_iter()
        .map(|entry| {
            let program = agents::find(entry.agent.word(), &dirs);
            Row {
                agent: entry.agent,
                here: program.is_some(),
                program,
                probe: known.get(&entry.agent).cloned().unwrap_or(Probe::Pending),
                hooks: entry.standing,
                place: entry.place,
            }
        })
        .collect();
    // The agents that are here come first, as they are the ones to be done something about; each group keeps its order.
    rows.sort_by_key(|row| !row.here);
    rows
}

// ---- how to tell that an agent is signed in ------------------------------------------------------------------------

/// What says that an agent is signed in, without reading anything it keeps secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// Files under the home folder whose being there says so (they are not opened).
    pub files: &'static [&'static str],
    /// Variables of the environment whose being set says so (their values are not read).
    pub vars: &'static [&'static str],
    /// The agent's own command for it: exit 0 says signed in, exit 1 says not; anything else says nothing.
    pub command: Option<&'static [&'static str]>,
}

pub fn check_of(agent: Agent) -> Check {
    let (files, vars, command): (&[&str], &[&str], Option<&[&str]>) = match agent {
        Agent::Claude => (&[".claude/.credentials.json"], &["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"], Some(&["auth", "status"])),
        Agent::Codex => (&[".codex/auth.json"], &["OPENAI_API_KEY"], Some(&["login", "status"])),
        Agent::Gemini => (&[".gemini/oauth_creds.json"], &["GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI"], None),
        Agent::Cursor => (&[], &["CURSOR_API_KEY"], None),
        Agent::Grok => (&[], &["GROK_API_KEY", "XAI_API_KEY"], None),
        Agent::Pi => (&[".pi/agent/auth.json"], &[], None),
        Agent::OpenCode => (&[".local/share/opencode/auth.json"], &[], None),
        Agent::Omp | Agent::Dsh => (&[], &[], None),
    };
    Check { files, vars, command }
}

/// How an agent ended when it was asked something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    Ended { code: Option<i32>, first_line: String },
    TimedOut,
    Failed,
}

/// Whether an agent is signed in, from what its check found: a file or a variable says yes; its command says yes or no; and
/// nothing else says anything, for not finding a file is not finding that it is signed out (its secrets may be in the Keychain).
pub fn signed_in_from(check: &Check, var_set: &dyn Fn(&str) -> bool, file_there: &dyn Fn(&str) -> bool, command: Option<&Ran>) -> Option<bool> {
    if check.vars.iter().any(|name| var_set(name)) || check.files.iter().any(|file| file_there(file)) {
        return Some(true);
    }
    match command {
        Some(Ran::Ended { code: Some(0), .. }) => Some(true),
        Some(Ran::Ended { code: Some(1), .. }) => Some(false),
        _ => None,
    }
}

// ---- asking a program, with a time limit ---------------------------------------------------------------------------

/// How much of what a program says is kept: a version is a line.
const ASKED_AT_MOST: usize = 16 * 1024;

/// Runs `program args` with no input and no terminal, in a group of its own, and gives up on it after `within`: the group is
/// ended, and what is left behind by it with it. What it said first is kept.
pub fn run_within(program: &Path, args: &[&str], within: Duration) -> Ran {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("TERM", "dumb").env("NO_COLOR", "1");
    // SAFETY: only `setsid` and the signal mask, which are async-signal-safe, are touched between fork and exec. A program
    // with no terminal of its own cannot disturb ours, and its group can be ended whole.
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            libc::setsid();
            Ok(())
        });
    }
    let Ok(mut child) = command.spawn() else {
        return Ran::Failed;
    };
    let pid = child.id() as libc::pid_t;
    let reader = crate::gitops::drain(child.stdout.take(), ASKED_AT_MOST);
    let deadline = Instant::now() + within;
    let exited = loop {
        if crate::catalogue::has_exited_unreaped(pid) {
            break true;
        }
        if Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        } else {
            break false;
        }
    };
    // Whatever the group still has is ended before `child` is reaped (so `pid` cannot have been reused by the OS):
    // a program that has gone and left one holding the pipe would keep the reader.
    // SAFETY: `child` has not been waited on yet, so `-pid` is still the group that `setsid` made of it.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let status = if exited {
        child.wait().ok()
    } else {
        let _ = child.kill();
        let _ = child.wait();
        None
    };
    match status {
        None => Ran::TimedOut,
        Some(status) => {
            // A program that has gone and left a process of a session of its own on the output (a daemon): the group does not
            // reach that one, so what it said is taken after a short wait and the reader is let go.
            let said = reader.take(Instant::now() + crate::gitops::GRACE);
            let said = String::from_utf8_lossy(&said.bytes).into_owned();
            Ran::Ended {
                code: status.code(),
                first_line: said
                    .lines()
                    .map(|line| line.chars().filter(|ch| !ch.is_control()).collect::<String>())
                    .map(|line| line.trim().to_string())
                    .find(|line| !line.is_empty())
                    .unwrap_or_default()
                    .chars()
                    .take(80)
                    .collect(),
            }
        }
    }
}

/// How long the program is given to say its version, and to say whether it is signed in.
const VERSION_WITHIN: Duration = Duration::from_secs(5);
const SIGN_IN_WITHIN: Duration = Duration::from_secs(8);

/// What a person's window waits is not what a test waits: on a Mac that is building and running tests at once, starting a program
/// can take seconds (every start is looked at by the system's security software), and a program that is slow to start is not a
/// hung one. The tests ask what the program says, not how fast it starts, so they are given six times as long.
fn limit(real: Duration) -> Duration {
    if cfg!(test) { real * 6 } else { real }
}

/// What an agent's program says of itself: its version, and whether it is signed in. A program that does not answer in time is
/// `Silent`, and is not asked anything else.
pub fn probe(agent: Agent, program: &Path, home: Option<&Path>) -> Probe {
    let version = match run_within(program, &["--version"], limit(VERSION_WITHIN)) {
        Ran::Ended { code, first_line } => (code == Some(0) && !first_line.is_empty()).then_some(first_line),
        Ran::TimedOut | Ran::Failed => return Probe::Silent,
    };
    let check = check_of(agent);
    // A file or a variable that already says "signed in" is enough: the agent's own command is not asked.
    let file_there = |file: &str| there(home, file);
    let said_by_itself = signed_in_from(&check, &env_is_set, &file_there, None) == Some(true);
    let asked = check.command.filter(|_| !said_by_itself).map(|args| run_within(program, args, limit(SIGN_IN_WITHIN)));
    let signed_in = signed_in_from(&check, &env_is_set, &file_there, asked.as_ref());
    Probe::Answered { version, signed_in }
}

fn env_is_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| !value.is_empty())
}

fn there(home: Option<&Path>, file: &str) -> bool {
    home.is_some_and(|home| home.join(file).exists())
}

// ---- asking them all, once a session -------------------------------------------------------------------------------

/// What the background looks have found, as it is found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// What a program said of itself.
    Probed(Agent, Probe),
    /// Its program is not where programs are looked for, but the person's own shell finds it.
    ByShell(Agent),
    /// Nothing more is coming.
    Done,
}

fn cache() -> &'static Mutex<HashMap<Agent, Probe>> {
    static KNOWN: std::sync::OnceLock<Mutex<HashMap<Agent, Probe>>> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Forgets what was found of an agent, so that it is asked again (it was signed in to, or installed, since).
pub fn forget(agent: Agent) {
    if let Ok(mut known) = cache().lock() {
        known.remove(&agent);
    }
}

/// Asks the programs that were found what they say of themselves, and the person's own shell for those that were not, all in
/// the background and each by itself, so that one that hangs holds up nothing but its own answer. `tell` is called from the
/// threads, as an answer comes; the last thing it is told is `Done`. What the session already knows is told at once.
pub fn probe_in_background(rows: &[Row], tell: impl Fn(Found) + Send + Sync + 'static) {
    let tell = std::sync::Arc::new(tell);
    let home = crate::procinfo::home();
    let known = cache().lock().map(|known| known.clone()).unwrap_or_default();
    let mut workers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    for row in rows {
        let agent = row.agent;
        let Some(program) = row.program.clone() else { continue };
        if let Some(probe) = known.get(&agent).filter(|probe| **probe != Probe::Pending) {
            tell(Found::Probed(agent, probe.clone()));
            continue;
        }
        let (tell, home) = (tell.clone(), home.clone());
        workers.push(std::thread::spawn(move || {
            let probe = probe(agent, &program, home.as_deref());
            if let Ok(mut known) = cache().lock() {
                known.insert(agent, probe.clone());
            }
            tell(Found::Probed(agent, probe));
        }));
    }
    let missing: Vec<String> = rows.iter().filter(|row| !row.here).map(|row| row.agent.word().to_string()).collect();
    let by_shell = {
        let tell = tell.clone();
        std::thread::spawn(move || {
            // The login shell's own PATH is the person's, not the scripted run's: it would find the agents of the Mac.
            let only_path = std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty());
            if missing.is_empty() || only_path {
                return;
            }
            for word in agents::ask_login_shell(&missing) {
                if let Some(agent) = Agent::of_program(&word) {
                    tell(Found::ByShell(agent));
                }
            }
        })
    };
    std::thread::spawn(move || {
        for worker in workers {
            let _ = worker.join();
        }
        let _ = by_shell.join();
        tell(Found::Done);
    });
}

// ---- what a button does ----------------------------------------------------------------------------------------

/// The command that installs an agent, to be shown and copied: never run by Cursio. None where there is no way that is known to
/// be right.
pub fn install_line(agent: Agent) -> Option<&'static str> {
    match agent {
        Agent::Claude => Some("curl -fsSL https://claude.ai/install.sh | bash"),
        Agent::Codex => Some("npm install -g @openai/codex"),
        Agent::Gemini => Some("npm install -g @google/gemini-cli"),
        Agent::Cursor => Some("curl https://cursor.com/install -fsS | bash"),
        Agent::OpenCode => Some("curl -fsSL https://opencode.ai/install | bash"),
        Agent::Pi => Some("npm install -g @mariozechner/pi-coding-agent"),
        Agent::Omp => Some("bun install -g @oh-my-pi/pi-coding-agent"),
        Agent::Grok | Agent::Dsh => None,
    }
}

/// What is typed into a terminal pane to sign in: the agent's own program, and the way it has to be told. The person goes through
/// it there; Cursio sees nothing of it.
pub fn sign_in_line(agent: Agent) -> String {
    match agent {
        Agent::Claude => "claude auth login",
        Agent::Codex => "codex login",
        Agent::Cursor => "cursor-agent login",
        Agent::OpenCode => "opencode auth login",
        // These have no command for it: they ask on their first screen, or have a command inside (`/login`).
        Agent::Gemini | Agent::Grok | Agent::Pi | Agent::Omp | Agent::Dsh => agent.word(),
    }
    .to_string()
}

/// What to tell the person once the sign-in is in a pane.
pub fn sign_in_note(agent: Agent) -> &'static str {
    match agent {
        Agent::Pi | Agent::Omp => "Type /login in it. Then come back: Set Up Agents, in the palette, shows how it stands.",
        Agent::Gemini | Agent::Grok | Agent::Dsh => "It asks how to sign in on its first screen. Then come back: Set Up Agents, in the palette, shows how it stands.",
        _ => "Go through it there. Then come back: Set Up Agents, in the palette, shows how it stands.",
    }
}

/// What is typed into a new tab to start an agent: the command the palette would start it with, which is the agent's own screen,
/// or its chat where it has no screen (dsh) or where the config asks for one. A chat that runs through an adapter (`npx`, for Claude
/// Code, Codex and pi) is found by the program of the agent's own screen it has as its twin, for the adapter is what it needs.
pub fn start_line(agent: Agent, config: &Config) -> String {
    agents::candidates(config)
        .into_iter()
        .find(|candidate| candidate.needs() == Some(agent.word()) || candidate.binaries().contains(&agent.word()))
        .map_or_else(|| agent.word().to_string(), |candidate| candidate.command)
}

// ---- the first tab -------------------------------------------------------------------------------------------------

/// A folder to start in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub label: &'static str,
    pub path: PathBuf,
}

/// The folders offered for the first tab, the first being the one that is chosen: the last project worked in, where Cursio was
/// opened from (when it is a place and not the root, which is where the Dock starts it), and the home folder. One that is not a
/// folder is left out, and each place is there once.
pub fn folder_choices(home: &Path, launched: Option<&Path>, last: Option<&Path>, is_dir: &dyn Fn(&Path) -> bool) -> Vec<Folder> {
    let mut folders: Vec<Folder> = Vec::new();
    let mut offer = |label: &'static str, path: &Path| {
        if is_dir(path) && path != Path::new("/") && !folders.iter().any(|folder| folder.path == path) {
            folders.push(Folder { label, path: path.to_path_buf() });
        }
    };
    if let Some(last) = last {
        offer("Last project", last);
    }
    if let Some(launched) = launched {
        offer("Where you opened Cursio", launched);
    }
    offer("Home", home);
    folders
}

/// The folder worked in last, from the layout that Cursio saved (its list of projects, newest first).
pub fn last_folder(state: &str) -> Option<PathBuf> {
    let value: serde_json::Value = serde_json::from_str(state).ok()?;
    value.get("projects")?.as_array()?.iter().find_map(|path| path.as_str().map(PathBuf::from))
}

/// The folders offered now, from this Mac.
pub fn folders_now() -> Vec<Folder> {
    let Some(home) = crate::procinfo::home() else { return Vec::new() };
    let last = std::fs::read_to_string(crate::config::state_path()).ok().and_then(|state| last_folder(&state));
    let launched = std::env::current_dir().ok();
    folder_choices(&home, launched.as_deref(), last.as_deref(), &|path| path.is_dir())
}

/// Which agent is chosen for the first tab when nothing was said: one that is ready, else one that is found, else none (a shell).
pub fn default_agent(rows: &[Row]) -> Option<Agent> {
    let by = |phase: Phase| rows.iter().find(|row| row.phase() == phase).map(|row| row.agent);
    by(Phase::Ready).or_else(|| by(Phase::Found)).or_else(|| by(Phase::NeedsSignIn))
}

// ---- when no agent is here ----------------------------------------------------------------------------------------------

/// Whether no agent is on this Mac: every program was asked for (`asking` is over) and none is here. An agent that is still being
/// looked for is not one that was not found, so nothing says "not found" before the looking is done.
pub fn none_found(rows: &[Row], asking: bool) -> bool {
    !asking && !rows.iter().any(|row| row.here)
}

/// What is said, on the step that starts the first tab and on the tab it opens, when there is no agent to start in it: the same
/// words in both places, so that the tab is what the step said it would be.
pub const NONE_FOUND_START: &str = "No agent found. Start opens a shell";

/// The word on the action that goes with `NONE_FOUND_START`: it shows how to get an agent, and runs nothing.
pub const SHOW_HOW_TO_INSTALL: &str = "Show how to install";

/// What the first step says once, over the whole list, when no agent was found: each row of the list then says only that it is not
/// found, and its button is `SHOW_COMMAND`.
pub const NONE_FOUND_LIST: &str = "No agent found. Show command tells how to get one";

/// The button of a row whose agent was not found: it shows the command that installs it (and copies it), and runs nothing.
pub const SHOW_COMMAND: &str = "Show command";

/// Names in a sentence: `A`, `A and B`, `A, B and C`.
pub fn and_list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [only] => (*only).to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// What the one Yes of the question to the agents writes, in a line: a skill and a note at the start of each session, for the agents
/// that were found and read skills (`names`; with none named, for every agent that does).
pub fn teach_writes(names: &[&str]) -> String {
    if names.is_empty() {
        "Adds a skill and a note at the start of each session to every agent that reads skills".to_string()
    } else {
        format!("Adds a skill and a note at the start of each session to {}", and_list(names))
    }
}

/// Whether the offer to teach the agents about Cursio is made: once, never when none is here (there is nobody to teach), and not
/// after the person said not now.
pub fn teach_is_asked(rows: &[Row], dismissed: bool) -> bool {
    !dismissed && rows.iter().any(|row| row.here)
}

/// What the step that starts the first tab says Start opens: the line that says no agent was found, or the tab with the agent
/// that is chosen (by its name), or with a shell.
pub fn start_sentence(none_found: bool, chosen: Option<&str>) -> String {
    match (none_found, chosen) {
        (true, _) => NONE_FOUND_START.to_string(),
        (false, Some(agent)) => format!("Start opens a tab with {agent}"),
        (false, None) => "Start opens a tab with a shell".to_string(),
    }
}

/// How each agent that has a known way is installed, in the order the rows are in: what `SHOW_HOW_TO_INSTALL` shows. These lines
/// are only ever shown; the person runs one, in a terminal of their own.
pub fn install_lines() -> Vec<(Agent, &'static str)> {
    Agent::ALL.into_iter().filter_map(|agent| install_line(agent).map(|line| (agent, line))).collect()
}

/// Whether a terminal screen is still as a new tab leaves it: a prompt, and at most one line more (a prompt of two lines, or a
/// line the shell printed first), nothing the person ran. Said of the first tab that was opened with no agent found, which says
/// so over its empty place until the person has used it.
pub fn screen_is_bare(screen: &str) -> bool {
    screen.lines().filter(|line| !line.trim().is_empty()).count() <= 2
}

// ---- all of them at once, and how they start ---------------------------------------------------------------------------

/// The agents that "Set up all found agents" is about: the ones that are here and whose hooks a click could set up or finish. Whether
/// one is signed in does not matter to its hooks, so an agent that needs to sign in is among them (its own button stays Sign in).
pub fn bulk_targets(rows: &[Row]) -> Vec<Agent> {
    rows.iter().filter(|row| row.here && row.hooks.can_set_up()).map(|row| row.agent).collect()
}

/// The programs that the chat form of the agents that have one runs through: `npx` for Claude Code and Codex, the agent's own
/// where it speaks ACP itself. A chat cannot start where its program is not, so these are looked for before one is offered.
pub fn chat_programs() -> Vec<&'static str> {
    agents::both_ways().into_iter().filter_map(agents::needs_over_acp).collect()
}

/// The agents that can be told to start as a chat: they are here, they have a chat form, and what that form runs through is here
/// too (`found`). dsh is not among them, for it has no screen of its own to be told apart from.
pub fn chat_capable(rows: &[Row], found: &std::collections::HashSet<String>) -> Vec<Agent> {
    let both = agents::both_ways();
    rows.iter()
        .filter(|row| row.here && both.contains(&row.agent.title()))
        .filter(|row| agents::needs_over_acp(row.agent.title()).is_none_or(|program| found.contains(program)))
        .map(|row| row.agent)
        .collect()
}

/// How the agents that can start as a chat do start, as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Experience {
    /// Every one is a chat that Cursio draws.
    Chat,
    /// Every one is in its own screen, as in any terminal.
    Terminal,
    /// Some of each (omp is a chat unless it is told otherwise, and the settings can say it agent by agent).
    Mixed,
}

/// How these agents start under this config; none when there is no agent that could be told.
pub fn experience(config: &Config, capable: &[Agent]) -> Option<Experience> {
    let chats = capable.iter().filter(|agent| agents::starts_as_chat(config, agent.title())).count();
    match (capable.len(), chats) {
        (0, _) => None,
        (all, chats) if chats == all => Some(Experience::Chat),
        (_, 0) => Some(Experience::Terminal),
        _ => Some(Experience::Mixed),
    }
}

/// What to write so that every one of these agents starts as a chat (`chat`) or in its own screen: a pick for each that does not
/// already, and none for the rest, so that a choice that is already so changes nothing.
pub fn experience_picks(config: &Config, capable: &[Agent], chat: bool) -> Vec<Pick> {
    capable
        .iter()
        .filter(|agent| agents::starts_as_chat(config, agent.title()) != chat)
        .map(|agent| Pick::AcpAgent(agent.title().to_string(), chat))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-firstrun-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A program of this test's own: a shell script, never an agent. Written to a staging file, synced and closed before
    /// it is moved into place, so a concurrent `fork` never inherits an open write descriptor on the executable path.
    fn stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        let stage = dir.join(format!(".{name}.stage"));
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&stage).unwrap();
            file.write_all(format!("#!/bin/sh\n{body}\n").as_bytes()).unwrap();
            file.set_permissions(std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = file.sync_all();
        }
        std::fs::rename(&stage, &path).unwrap();
        path
    }

    fn answered(signed_in: Option<bool>) -> Probe {
        Probe::Answered { version: Some("1.0".into()), signed_in }
    }

    #[test]
    fn an_agent_stands_in_one_of_four_words_from_whether_it_is_here_and_what_it_said() {
        let table = [
            (false, Probe::Pending, Phase::NotFound),
            (false, answered(Some(true)), Phase::NotFound),
            (true, Probe::Pending, Phase::Found),
            (true, Probe::Silent, Phase::Found),
            (true, answered(None), Phase::Found),
            (true, answered(Some(false)), Phase::NeedsSignIn),
            (true, answered(Some(true)), Phase::Ready),
        ];
        for (here, probe, phase) in table {
            assert_eq!(phase_of(here, &probe), phase, "here {here}, {probe:?}");
        }
        assert_eq!(
            [Phase::NotFound, Phase::Found, Phase::NeedsSignIn, Phase::Ready].map(Phase::word),
            ["not found", "found", "needs sign-in", "ready"]
        );
    }

    #[test]
    fn the_one_button_is_install_then_sign_in_then_hooks_and_then_taking_them_out() {
        let open = Standing::Open;
        let table = [
            (Phase::NotFound, &open, true, Next::Install),
            (Phase::NotFound, &open, false, Next::Nothing),
            (Phase::NeedsSignIn, &open, true, Next::SignIn),
            // Signing in comes before the hooks.
            (Phase::NeedsSignIn, &Standing::Done, true, Next::SignIn),
            (Phase::Ready, &open, true, Next::Hooks),
            (Phase::Ready, &Standing::Some(2, 7), true, Next::Hooks),
            (Phase::Ready, &Standing::Untrusted, true, Next::Hooks),
            (Phase::Found, &Standing::Old, true, Next::Hooks),
            (Phase::Ready, &Standing::Done, true, Next::TakeOut),
            (Phase::Found, &Standing::Done, true, Next::TakeOut),
            (Phase::Ready, &Standing::Itself, true, Next::Nothing),
            // Found, and nothing else to do: the way to sign in, for it is not known that they are.
            (Phase::Found, &Standing::Itself, true, Next::SignIn),
            (Phase::Found, &Standing::Trouble("x".into()), true, Next::SignIn),
        ];
        for (phase, hooks, known, next) in table {
            assert_eq!(next_of(phase, hooks, known), next, "{phase:?} {hooks:?}");
        }
    }

    #[test]
    fn a_file_or_a_variable_says_signed_in_and_only_the_agents_own_command_says_not() {
        let check = Check { files: &["a/auth.json"], vars: &["AGENT_KEY"], command: Some(&["status"]) };
        let (none_set, none_there) = (|_: &str| false, |_: &str| false);
        let ended = |code: Option<i32>| Ran::Ended { code, first_line: String::new() };
        assert_eq!(signed_in_from(&check, &|name| name == "AGENT_KEY", &none_there, None), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &|file| file == "a/auth.json", None), Some(true));
        // They win over a command that says no (an API key is a way to be signed in, whatever `status` says).
        assert_eq!(signed_in_from(&check, &|_| true, &none_there, Some(&ended(Some(1)))), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&ended(Some(0)))), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&ended(Some(1)))), Some(false));
        // Not finding a file says nothing, and neither does a command that failed, was not understood or hung.
        assert_eq!(signed_in_from(&check, &none_set, &none_there, None), None);
        for said in [ended(Some(2)), ended(Some(127)), ended(None), Ran::TimedOut, Ran::Failed] {
            assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&said)), None, "{said:?}");
        }
        let nothing = Check { files: &[], vars: &[], command: None };
        assert_eq!(signed_in_from(&nothing, &|_| true, &|_| true, Some(&ended(Some(0)))), Some(true));
    }

    #[test]
    fn every_agent_has_a_check_a_sign_in_that_starts_with_its_program_and_an_install_that_is_only_shown() {
        for agent in Agent::ALL {
            let check = check_of(agent);
            // Nothing that is looked for is a path out of the home folder, and no file is a folder of the agent's secrets.
            assert!(check.files.iter().all(|file| !file.starts_with('/') && !file.contains("..")), "{agent:?}");
            assert!(sign_in_line(agent).starts_with(agent.word()), "{agent:?}: {}", sign_in_line(agent));
            assert!(!sign_in_note(agent).is_empty());
            if let Some(line) = install_line(agent) {
                assert!(line.starts_with("curl ") || line.starts_with("npm ") || line.starts_with("bun "), "{line}");
            }
        }
        // Where there is a command for the state of the sign-in it is only a question.
        assert_eq!(check_of(Agent::Claude).command, Some(&["auth", "status"][..]));
        assert_eq!(check_of(Agent::Codex).command, Some(&["login", "status"][..]));
        assert!(Agent::ALL.iter().filter(|agent| install_line(**agent).is_none()).count() <= 2);
    }

    #[test]
    fn what_a_program_says_is_its_first_line_and_how_it_ended() {
        let dir = temp("run");
        let says = stand_in(&dir, "says", "printf '\\n  agent 1.2.3 (build 9)  \\nsecond line\\n'");
        assert_eq!(run_within(&says, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "agent 1.2.3 (build 9)".into() });
        let no = stand_in(&dir, "no", "echo not logged in; exit 1");
        assert_eq!(run_within(&no, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(1), first_line: "not logged in".into() });
        let args = stand_in(&dir, "args", "echo \"$1 $2\"");
        assert_eq!(run_within(&args, &["auth", "status"], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "auth status".into() });
        assert_eq!(run_within(&dir.join("not-there"), &[], Duration::from_secs(1)), Ran::Failed);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_program_that_hangs_is_given_up_on_with_what_it_left_behind() {
        let dir = temp("hang");
        let started = Instant::now();
        let hangs = stand_in(&dir, "hangs", "sleep 30");
        assert_eq!(run_within(&hangs, &[], Duration::from_millis(300)), Ran::TimedOut);
        // One that leaves a child holding its output open is not waited for either, when it is gone.
        let leaves = stand_in(&dir, "leaves", "sleep 30 &\necho hello");
        assert_eq!(run_within(&leaves, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "hello".into() });
        // One that says nothing and waits for input is given none.
        let reads = stand_in(&dir, "reads", "read line; echo got-$line");
        assert_eq!(run_within(&reads, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "got-".into() });
        // The two that leave a sleep of thirty seconds behind: not waiting for them is being well under that.
        assert!(started.elapsed() < Duration::from_secs(25), "{:?}", started.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_program_that_leaves_a_process_of_its_own_on_its_output_is_not_waited_for() {
        // The one above leaves its child in its own group, which is ended with it. This one leaves one that made a session of its
        // own (as a daemon does), which the group does not reach, and that keeps the output open.
        if Command::new("perl").args(["-e", "1"]).status().is_err() {
            println!("SKIPPED: there is no perl here");
            return;
        }
        let dir = temp("daemon");
        let leaves = stand_in(&dir, "daemon", "echo hello\nperl -MPOSIX -e 'exit 0 if fork(); POSIX::setsid(); sleep 12'");
        let began = Instant::now();
        assert_eq!(run_within(&leaves, &[], Duration::from_secs(10)), Ran::Ended { code: Some(0), first_line: "hello".into() });
        assert!(began.elapsed() < Duration::from_secs(9), "the probe waited for what the program left running: {:?}", began.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_probe_asks_the_version_and_for_the_agents_that_can_say_it_whether_they_are_signed_in() {
        let dir = temp("probe");
        let home = temp("probe-home");
        // Stands in for Codex: `login status` says no, with exit 1.
        let codex = stand_in(&dir, "codex", "case \"$1\" in --version) echo 'codex-cli 9.9.9';; login) echo 'Not logged in'; exit 1;; esac");
        // A person who has OPENAI_API_KEY in the environment is signed in whatever the command says.
        let signed_in = Some(env_is_set("OPENAI_API_KEY"));
        assert_eq!(probe(Agent::Codex, &codex, Some(&home)), Probe::Answered { version: Some("codex-cli 9.9.9".into()), signed_in });
        // Its auth file is there: signed in, and the command is not even asked.
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex/auth.json"), "{}").unwrap();
        let asked_file = dir.join("asked");
        let logs = stand_in(&dir, "codex2", &format!("echo \"$1\" >> {}; echo v1", asked_file.display()));
        assert_eq!(probe(Agent::Codex, &logs, Some(&home)), Probe::Answered { version: Some("v1".into()), signed_in: Some(true) });
        assert_eq!(std::fs::read_to_string(&asked_file).unwrap().trim(), "--version", "only the version was asked");
        // An agent with no way to say it is found, and its version known.
        let pi = stand_in(&dir, "pi", "echo 'pi 0.5'");
        assert_eq!(probe(Agent::Pi, &pi, Some(&home)), Probe::Answered { version: Some("pi 0.5".into()), signed_in: None });
        // One that hangs is silent, and nothing more is asked of it; one that cannot be run is too.
        let hangs = stand_in(&dir, "hung", "sleep 30");
        assert_eq!(probe_with_limit(Agent::Pi, &hangs, Duration::from_millis(300)), Probe::Silent);
        assert_eq!(probe(Agent::Pi, &dir.join("not-there"), None), Probe::Silent);
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(home);
    }

    /// `probe`, with a shorter time to say the version, for a test that does not want to wait for the real one.
    fn probe_with_limit(agent: Agent, program: &Path, within: Duration) -> Probe {
        match run_within(program, &["--version"], within) {
            Ran::TimedOut | Ran::Failed => Probe::Silent,
            Ran::Ended { .. } => probe(agent, program, None),
        }
    }

    #[test]
    fn the_rows_say_what_is_here_first_and_what_the_session_knows() {
        let rows = rows();
        assert_eq!(rows.len(), Agent::ALL.len());
        // The ones that are here come first.
        let flags: Vec<bool> = rows.iter().map(|row| row.here).collect();
        assert!(flags.windows(2).all(|pair| pair[0] || !pair[1]), "{flags:?}");
        forget(Agent::Pi);
        assert!(cache().lock().unwrap().get(&Agent::Pi).is_none());
    }

    #[test]
    fn what_is_asked_in_the_background_is_told_as_it_comes_and_ends_with_done() {
        let dir = temp("background");
        let pi = stand_in(&dir, "pi", "echo 'pi 0.5'");
        let row = Row { agent: Agent::Pi, here: true, program: Some(pi), probe: Probe::Pending, hooks: Standing::Open, place: String::new() };
        forget(Agent::Pi);
        let (tx, rx) = std::sync::mpsc::channel();
        let sender = Mutex::new(tx);
        probe_in_background(std::slice::from_ref(&row), move |found| {
            let _ = sender.lock().unwrap().send(found);
        });
        let mut told = Vec::new();
        loop {
            let found = rx.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done");
            if found == Found::Done {
                break;
            }
            told.push(found);
        }
        assert!(told.contains(&Found::Probed(Agent::Pi, Probe::Answered { version: Some("pi 0.5".into()), signed_in: None })), "{told:?}");
        // The session knows it now: a second look tells it at once.
        let (tx, rx) = std::sync::mpsc::channel();
        let sender = Mutex::new(tx);
        probe_in_background(&[row], move |found| {
            let _ = sender.lock().unwrap().send(found);
        });
        assert!(matches!(rx.recv_timeout(Duration::from_secs(60)).unwrap(), Found::Probed(Agent::Pi, _)));
        forget(Agent::Pi);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_first_tab_is_offered_the_last_project_where_cursio_was_opened_and_home() {
        let home = PathBuf::from("/Users/me");
        let all = |_: &Path| true;
        let got = folder_choices(&home, Some(Path::new("/Users/me/work/x")), Some(Path::new("/Users/me/work/y")), &all);
        assert_eq!(
            got.iter().map(|folder| (folder.label, folder.path.to_str().unwrap())).collect::<Vec<_>>(),
            [("Last project", "/Users/me/work/y"), ("Where you opened Cursio", "/Users/me/work/x"), ("Home", "/Users/me")]
        );
        // Each place once, and the first label is the one that stays; the root is where the Dock starts a program, not a place.
        let same = folder_choices(&home, Some(Path::new("/Users/me")), Some(Path::new("/Users/me/work/y")), &all);
        assert_eq!(same.iter().map(|folder| folder.label).collect::<Vec<_>>(), ["Last project", "Where you opened Cursio"]);
        let dock = folder_choices(&home, Some(Path::new("/")), None, &all);
        assert_eq!(dock, [Folder { label: "Home", path: home.clone() }]);
        // What is not a folder (any more) is left out.
        let only_home = |path: &Path| path == Path::new("/Users/me");
        assert_eq!(folder_choices(&home, Some(Path::new("/gone")), Some(Path::new("/gone")), &only_home).len(), 1);
    }

    #[test]
    fn the_last_folder_is_the_newest_project_of_the_saved_layout() {
        assert_eq!(last_folder(r#"{"tabs": [], "projects": ["/a/b", "/c"]}"#), Some(PathBuf::from("/a/b")));
        assert_eq!(last_folder(r#"{"projects": [3, "/c"]}"#), Some(PathBuf::from("/c")));
        assert_eq!(last_folder(r#"{"projects": []}"#), None);
        assert_eq!(last_folder(r#"{"tabs": []}"#), None);
        assert_eq!(last_folder("not json"), None);
    }

    #[test]
    fn the_agent_for_the_first_tab_is_one_that_is_ready_then_one_that_is_found() {
        let row = |agent: Agent, here: bool, probe: Probe| Row {
            agent,
            here,
            program: here.then(|| PathBuf::from("/x")),
            probe,
            hooks: Standing::Open,
            place: String::new(),
        };
        let rows = vec![
            row(Agent::Gemini, false, Probe::Pending),
            row(Agent::Codex, true, answered(Some(false))),
            row(Agent::Pi, true, Probe::Pending),
            row(Agent::Claude, true, answered(Some(true))),
        ];
        assert_eq!(default_agent(&rows), Some(Agent::Claude));
        assert_eq!(default_agent(&rows[..3]), Some(Agent::Pi));
        assert_eq!(default_agent(&rows[..2]), Some(Agent::Codex));
        assert_eq!(default_agent(&rows[..1]), None);
        assert_eq!(default_agent(&[]), None);
    }

    #[test]
    fn an_agent_is_started_as_the_palette_would_start_it() {
        let config = Config::default();
        assert_eq!(start_line(Agent::Claude, &config), "claude");
        assert_eq!(start_line(Agent::Cursor, &config), "cursor-agent");
        // One with no screen of its own is a chat.
        assert!(start_line(Agent::Dsh, &config).contains("acp"), "{}", start_line(Agent::Dsh, &config));
    }

    #[test]
    fn an_agent_that_is_asked_to_be_a_chat_is_started_as_one_even_when_an_adapter_runs_it() {
        let chats = Config { acp_agents: vec!["Claude Code".into(), "Cursor Agent".into(), "pi".into()], ..Config::default() };
        // The adapter of Claude Code and pi is `npx`, which is not the program of the agent: the agent is found by its own screen.
        let claude = start_line(Agent::Claude, &chats);
        assert!(claude.contains("acp") && claude.contains("claude-agent-acp"), "{claude}");
        let pi = start_line(Agent::Pi, &chats);
        assert!(pi.contains("acp") && pi.contains("pi-acp"), "{pi}");
        // One that runs its own program as the chat needed no help, and still does not.
        assert!(start_line(Agent::Cursor, &chats).contains("cursor-agent acp"), "{}", start_line(Agent::Cursor, &chats));
        // The ones that were not asked stay as they were.
        assert_eq!(start_line(Agent::Codex, &chats), "codex");
        assert_eq!(start_line(Agent::OpenCode, &chats), "opencode");
    }

    fn row_of(agent: Agent, here: bool, hooks: Standing, probe: Probe) -> Row {
        Row { agent, here, program: here.then(|| PathBuf::from("/x")), probe, hooks, place: String::new() }
    }

    #[test]
    fn every_agent_that_is_here_and_whose_hooks_a_click_could_set_up_is_set_up_by_the_one_button() {
        let rows = vec![
            row_of(Agent::Claude, true, Standing::Open, answered(Some(true))),
            // Not signed in is no reason to leave its hooks: they are the same, and its own button stays Sign in.
            row_of(Agent::Codex, true, Standing::Untrusted, answered(Some(false))),
            row_of(Agent::Pi, true, Standing::Some(2, 5), Probe::Pending),
            // Done, or nothing to do, or not readable: nothing for it to do.
            row_of(Agent::Gemini, true, Standing::Done, Probe::Pending),
            row_of(Agent::Omp, true, Standing::Itself, Probe::Pending),
            row_of(Agent::Cursor, true, Standing::Trouble("unreadable".into()), Probe::Pending),
            // Not on this Mac: the hooks of an agent that is not there are not for it to write.
            row_of(Agent::OpenCode, false, Standing::Open, Probe::Pending),
            row_of(Agent::Grok, false, Standing::Old, Probe::Pending),
        ];
        assert_eq!(bulk_targets(&rows), [Agent::Claude, Agent::Codex, Agent::Pi]);
        assert!(bulk_targets(&rows[3..]).is_empty());
        assert!(bulk_targets(&[]).is_empty());
    }

    #[test]
    fn the_step_that_starts_the_first_tab_says_there_is_no_agent_when_none_is_found_and_names_the_agent_when_one_is() {
        // (none found, the agent chosen) -> what Start is said to open.
        let table: [(bool, Option<&str>, &str); 4] = [
            (true, None, "No agent found. Start opens a shell"),
            // Nothing is chosen where nothing is found, and a name that was chosen before the agents were looked for is not said.
            (true, Some("Claude Code"), "No agent found. Start opens a shell"),
            (false, Some("Claude Code"), "Start opens a tab with Claude Code"),
            (false, None, "Start opens a tab with a shell"),
        ];
        for (none, chosen, line) in table {
            assert_eq!(start_sentence(none, chosen), line, "{none} {chosen:?}");
        }
        // The one that is never said is the old line that sends the person to an agent that is not there.
        for (none, chosen, _) in table {
            assert!(!start_sentence(none, chosen).contains("the agent"), "{none} {chosen:?}");
        }
    }

    #[test]
    fn no_agent_is_found_only_when_all_were_asked_for_and_none_is_here_and_one_still_being_looked_for_is_not_missing() {
        let none = [row_of(Agent::Claude, false, Standing::Absent, Probe::Pending), row_of(Agent::Codex, false, Standing::Absent, Probe::Pending)];
        let one = [row_of(Agent::Claude, false, Standing::Absent, Probe::Pending), row_of(Agent::Pi, true, Standing::Open, Probe::Pending)];
        assert!(none_found(&none, false));
        assert!(none_found(&[], false));
        // The person's own shell may still find one, and until it has answered nothing is said to be missing.
        assert!(!none_found(&none, true));
        assert!(!none_found(&one, false));
        assert!(!none_found(&one, true));
    }

    #[test]
    fn the_offer_to_teach_the_agents_is_made_once_and_only_where_an_agent_is_found() {
        let none = [row_of(Agent::Claude, false, Standing::Absent, Probe::Pending), row_of(Agent::Codex, false, Standing::Absent, Probe::Pending)];
        let one = [row_of(Agent::Claude, false, Standing::Absent, Probe::Pending), row_of(Agent::Pi, true, Standing::Open, Probe::Pending)];
        // (the rows, whether the person said not now) -> whether it is asked.
        assert!(!teach_is_asked(&none, false), "nobody is here to be taught");
        assert!(!teach_is_asked(&[], false));
        assert!(teach_is_asked(&one, false));
        assert!(!teach_is_asked(&one, true), "not now is the answer, and it is not asked again");
        assert!(!teach_is_asked(&none, true));
    }

    #[test]
    fn the_line_on_what_teaching_writes_names_the_agents_it_writes_for_and_says_them_in_a_sentence() {
        let table: [(&[&str], &str); 4] = [
            (&[], "Adds a skill and a note at the start of each session to every agent that reads skills"),
            (&["Codex"], "Adds a skill and a note at the start of each session to Codex"),
            (&["Claude Code", "Codex"], "Adds a skill and a note at the start of each session to Claude Code and Codex"),
            (&["Claude Code", "Codex", "pi"], "Adds a skill and a note at the start of each session to Claude Code, Codex and pi"),
        ];
        for (names, line) in table {
            assert_eq!(teach_writes(names), line, "{names:?}");
        }
        assert_eq!(and_list(&[]), "");
    }

    #[test]
    fn show_how_to_install_shows_a_line_for_each_agent_whose_row_offers_to_show_one_and_for_no_other() {
        let lines = install_lines();
        let offered: Vec<Agent> = Agent::ALL.into_iter().filter(|agent| row_of(*agent, false, Standing::Absent, Probe::Pending).next() == Next::Install).collect();
        assert_eq!(lines.iter().map(|(agent, _)| *agent).collect::<Vec<_>>(), offered);
        assert!(lines.iter().any(|(agent, line)| *agent == Agent::Claude && line.contains("claude.ai/install.sh")), "{lines:?}");
        // An agent that has no known way is not given a line made up for it.
        assert!(lines.iter().all(|(agent, _)| !matches!(agent, Agent::Grok | Agent::Dsh)), "{lines:?}");
    }

    #[test]
    fn a_screen_with_a_prompt_and_at_most_a_line_more_is_bare_and_one_with_something_run_is_not() {
        let table: [(&str, bool); 7] = [
            ("", true),
            ("% \n\n\n\n", true),
            ("user@mac ~ % \n", true),
            // A prompt of two lines, or a line that the shell printed before it.
            ("~/work\n> \n\n", true),
            // A command that printed nothing leaves a line more, as a second prompt does: the line is still the prompt's.
            ("% cd src\n% \n  \n", true),
            // A command, what it printed and the prompt that came back: the person has used the tab.
            ("% ls\nREADME.md\n% \n", false),
            ("% ls\nREADME.md\nsrc\n% \n", false),
        ];
        for (screen, bare) in table {
            assert_eq!(screen_is_bare(screen), bare, "{screen:?}");
        }
    }

    #[test]
    fn the_agents_that_can_be_told_to_start_as_a_chat_are_here_with_a_chat_form_and_what_it_runs_through() {
        let rows = vec![
            row_of(Agent::Claude, true, Standing::Open, Probe::Pending),
            row_of(Agent::Codex, true, Standing::Open, Probe::Pending),
            row_of(Agent::Cursor, true, Standing::Open, Probe::Pending),
            row_of(Agent::Dsh, true, Standing::Itself, Probe::Pending),
            row_of(Agent::Pi, false, Standing::Absent, Probe::Pending),
        ];
        let with = |programs: &[&str]| programs.iter().map(|program| program.to_string()).collect::<std::collections::HashSet<String>>();
        // The adapters of Claude Code and Codex run through npx; Cursor Agent's chat is its own program, which is here.
        assert_eq!(chat_capable(&rows, &with(&["npx", "cursor-agent"])), [Agent::Claude, Agent::Codex, Agent::Cursor]);
        // Without npx there is no chat to start for those two, and offering one would take them out of the palette.
        assert_eq!(chat_capable(&rows, &with(&["cursor-agent"])), [Agent::Cursor]);
        assert!(chat_capable(&rows, &with(&[])).is_empty());
        // dsh is a chat already and has no other form; pi is not here.
        assert!(chat_capable(&rows, &with(&["npx", "pi", "dsh"])).iter().all(|agent| !matches!(agent, Agent::Dsh | Agent::Pi)));
        // What the check looks for is what the config's chat form runs through: the same names as the settings' page uses.
        assert!(chat_programs().contains(&"npx"), "{:?}", chat_programs());
    }

    #[test]
    fn the_start_of_the_agents_is_chat_or_terminal_or_a_mix_and_asking_for_one_writes_what_makes_it_so() {
        let capable = [Agent::Claude, Agent::Omp, Agent::Cursor];
        let config = Config::default();
        // As it comes: omp is a chat first and the others are in their own screens.
        assert_eq!(experience(&config, &capable), Some(Experience::Mixed));
        assert_eq!(experience(&config, &capable[..1]), Some(Experience::Terminal));
        assert_eq!(experience(&config, &capable[1..2]), Some(Experience::Chat));
        assert_eq!(experience(&config, &[]), None);
        // Only what is not so yet is written.
        assert_eq!(
            experience_picks(&config, &capable, true),
            [Pick::AcpAgent("Claude Code".into(), true), Pick::AcpAgent("Cursor Agent".into(), true)]
        );
        assert_eq!(experience_picks(&config, &capable, false), [Pick::AcpAgent("omp".into(), false)]);
        // Written to a config file, read back: the one that was asked for is what the file says, in either order, and a second
        // request of the same has nothing to write.
        let mut text = crate::config::TEMPLATE.to_string();
        for chat in [true, false, true, false] {
            let config = Config::parse(&text).unwrap();
            let changes: Vec<crate::config_edit::Change> = experience_picks(&config, &capable, chat).iter().flat_map(Pick::changes).collect();
            text = crate::config_edit::apply(&text, &changes).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(experience(&config, &capable), Some(if chat { Experience::Chat } else { Experience::Terminal }), "{text}");
            assert!(experience_picks(&config, &capable, chat).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_grandchild_that_outlives_a_firstrun_probe_is_ended_before_reap() {
        let dir = temp("grandchild");
        let pid_file = dir.join("sleep.pid");
        let script = stand_in(&dir, "leaves-child", &format!("sleep 30 & echo $! > '{}'; exit 0", pid_file.display()));
        let within = limit(VERSION_WITHIN);
        let deadline = Instant::now() + within;
        let ran = loop {
            let ran = run_within(&script, &[], within);
            if ran != Ran::Failed || Instant::now() >= deadline {
                break ran;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(matches!(ran, Ran::Ended { code: Some(0), .. }), "{ran:?}");
        let pid: libc::pid_t = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        let gone = loop {
            if unsafe { libc::kill(pid, 0) } != 0 {
                break true;
            }
            if Instant::now() >= until {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(gone, "grandchild {pid} outlived run_within");
    }
}
