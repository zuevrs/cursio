//! Agents that were not started in a pane of Cursio: in iTerm, in the terminal of an IDE, over ssh. Their hooks (the
//! ones `cursio hooks install` puts in the agents' own settings) fire in every terminal, so what they say can be taken
//! in even where there is no pane to put it in. This is the plain part of that: how the app that holds the terminal is
//! named, how one agent is told from another, how the agent's process is found, and the small table the session
//! server keeps of what they said. Nothing here looks at a clock or at the processes by itself: the times and the
//! processes are given, so that what decides can be tried.

use crate::wire::{self, AgentState, Elsewhere};
use std::time::{Duration, Instant};

// ---- where the terminal is ------------------------------------------------------------

/// The app that holds the terminal an agent runs in, as a person would call it: `iTerm`, `Cursor`, `VS Code`,
/// `Terminal`, `ssh`. It is told by the environment the terminal gives what it starts (`TERM_PROGRAM`, the bundle
/// identifier a macOS app passes on, whether `sshd` made the session); each is plain data and none is a secret.
pub fn host_name(term_program: Option<&str>, bundle: Option<&str>, in_ssh: bool, cursor_terminal: bool) -> String {
    // A session that came in over ssh is that, whatever the environment it was started from says.
    if in_ssh {
        return "ssh".to_string();
    }
    let by_bundle = bundle.and_then(|id| match id {
        "com.googlecode.iterm2" => Some("iTerm"),
        "com.apple.Terminal" => Some("Terminal"),
        "com.microsoft.VSCode" | "com.microsoft.VSCodeInsiders" => Some("VS Code"),
        "com.exafunction.windsurf" => Some("Windsurf"),
        "dev.zed.Zed" => Some("Zed"),
        "dev.warp.Warp-Stable" => Some("Warp"),
        "com.mitchellh.ghostty" => Some("Ghostty"),
        "net.kovidgoyal.kitty" => Some("kitty"),
        "org.alacritty" => Some("Alacritty"),
        "com.github.wez.wezterm" => Some("WezTerm"),
        id if id.starts_with("com.todesktop.") => Some("Cursor"),
        _ => None,
    });
    if let Some(name) = by_bundle {
        return name.to_string();
    }
    match term_program.map(str::trim).filter(|name| !name.is_empty()) {
        Some("iTerm.app") => "iTerm".to_string(),
        Some("Apple_Terminal") => "Terminal".to_string(),
        // Cursor is a fork of VS Code, and says what VS Code says.
        Some("vscode") if cursor_terminal => "Cursor".to_string(),
        Some("vscode") => "VS Code".to_string(),
        Some("WarpTerminal") => "Warp".to_string(),
        Some("ghostty") => "Ghostty".to_string(),
        Some(other) => wire::tidy_name_of_agent(other.trim_end_matches(".app")).unwrap_or_else(|| "Terminal".to_string()),
        None => "Terminal".to_string(),
    }
}

/// The app that holds the terminal this program runs in.
#[cfg(unix)]
pub fn host_here() -> String {
    let var = |name: &str| std::env::var(name).ok();
    host_name(
        var("TERM_PROGRAM").as_deref(),
        var("__CFBundleIdentifier").as_deref(),
        std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some(),
        std::env::var_os("CURSOR_TRACE_ID").is_some(),
    )
}

/// The same on Windows: what the terminal says of itself by `TERM_PROGRAM` (the terminal of VS Code and of Cursor does), and Windows Terminal, which says nothing but a
/// `WT_SESSION` for each terminal that it holds (`windows_host`). No app has a bundle there.
#[cfg(windows)]
pub fn host_here() -> String {
    let var = |name: &str| std::env::var(name).ok();
    let named = host_name(
        var("TERM_PROGRAM").as_deref(),
        None,
        std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some(),
        std::env::var_os("CURSOR_TRACE_ID").is_some(),
    );
    windows_host(named, std::env::var_os("WT_SESSION").is_some())
}

/// What a terminal that named no app is on Windows: Windows Terminal, where it gave the session its own number (`WT_SESSION`), else what `host_name` said.
#[cfg(any(windows, test))]
fn windows_host(named: String, in_windows_terminal: bool) -> String {
    if named == "Terminal" && in_windows_terminal { "Windows Terminal".to_string() } else { named }
}

// ---- which agent ------------------------------------------------------------------

/// What makes one agent one row: the session it says it is in, when its report has one (`hook` is which agent's
/// hook told it, so that two kinds never share a row); else where it runs, the terminal and the process.
pub fn key_of(hook: &str, session: Option<&str>, tty: &str, pid: u32) -> String {
    match session.filter(|session| !session.is_empty()) {
        Some(session) => format!("{hook}:{session}"),
        None => format!("{hook}:{tty}:{pid}"),
    }
}

/// What the system says of a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub ppid: u32,
    /// The terminal it is on, as a word to tell it by; `??` for none.
    pub tty: String,
    /// Its name, without the folders in front of it.
    pub comm: String,
}

fn base_of(path: &str) -> &str {
    crate::os_paths::last_part(path.trim())
}

/// A line of `ps -o ppid=,tty=,comm= -p PID`: the parent, the terminal and the name, which is last because it may have
/// spaces in it.
#[cfg(any(not(windows), test))]
pub fn parse_ps(line: &str) -> Option<Proc> {
    let line = line.trim();
    let (ppid, rest) = line.split_once(char::is_whitespace)?;
    let (tty, comm) = rest.trim_start().split_once(char::is_whitespace)?;
    Some(Proc { ppid: ppid.parse().ok()?, tty: tty.to_string(), comm: base_of(comm).to_string() })
}

#[cfg(target_os = "macos")]
fn proc_in_process(pid: u32) -> Option<Proc> {
    // SAFETY: the system fills the struct it is given, of the size it is told; a process that is not there, or that
    // this one may not look at, makes it say a smaller number, which is no answer.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let got = unsafe {
        libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size)
    };
    if got != size {
        return None;
    }
    let name: Vec<u8> = info.pbi_comm.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    Some(Proc {
        ppid: info.pbi_ppid,
        tty: if info.e_tdev == u32::MAX { "??".to_string() } else { format!("{:x}", info.e_tdev) },
        comm: String::from_utf8_lossy(&name).into_owned(),
    })
}

#[cfg(target_os = "linux")]
fn proc_in_process(pid: u32) -> Option<Proc> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // `pid (name) state ppid group session tty ...`: the name may hold spaces and brackets, so it is cut at the last one.
    let (head, tail) = stat.rsplit_once(')')?;
    let comm = head.split_once('(')?.1;
    let mut fields = tail.split_whitespace().skip(1);
    let ppid = fields.next()?.parse().ok()?;
    let tty: u32 = fields.nth(2)?.parse().ok()?;
    Some(Proc { ppid, tty: if tty == 0 { "??".to_string() } else { format!("{tty:x}") }, comm: comm.to_string() })
}

#[cfg(any(not(windows), test))]
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[cfg(unix)]
fn proc_in_process(_: u32) -> Option<Proc> {
    None
}

/// The same through `ps`, which tells pids and names and nothing else (never the command line, never the environment).
#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn proc_by_ps(pid: u32) -> Option<Proc> {
    let out = crate::os_exec::command(crate::agents::on_path("ps"))
        .args(["-o", "ppid=,tty=,comm=", "-p", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    parse_ps(String::from_utf8_lossy(&out.stdout).lines().next()?)
}

/// What the system says of a process: asked of the system itself, which takes microseconds, and of `ps` where it
/// cannot say.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn proc_of(pid: u32) -> Option<Proc> {
    proc_in_process(pid).or_else(|| proc_by_ps(pid))
}

/// The processes that `find_agent` looks up on the way from a hook up to its agent. A Unix is asked for each one when it is looked at (`proc_of`).
#[cfg(unix)]
pub fn processes() -> impl Fn(u32) -> Option<Proc> {
    proc_of
}

/// The same on Windows, which has no call for one process by its number that says its parent and its name: the list of every process is taken once, as it is at that moment, and
/// each is looked up in it (a number is given to another process when one ends, so no later look could be trusted to be of the same). No process has a terminal of its own to
/// tell it by, so each is `??`, and an agent with no session is told by its process.
#[cfg(windows)]
pub fn processes() -> impl Fn(u32) -> Option<Proc> {
    let table: std::collections::HashMap<u32, Proc> =
        crate::procinfo::program_list().into_iter().map(|(pid, ppid, comm)| (pid, Proc { ppid, tty: "??".to_string(), comm })).collect();
    move |pid| table.get(&pid).cloned()
}

/// A program that only starts another: the shell a hook is run by, and the like. The agent is not one of these. Cursio is one under
/// every name it is run by (`remote_update::is_cursio_program`): `cursio`, and on a Computer that it updated the file of a build.
///
/// This place has only a NAME, the one the system gives a process, so it asks the name rule and not `remote_update::is_cursio_path`. On a
/// Mac the system names a process that was run through the link `current` by the file the link points at (measured on Darwin 25.5: the
/// name is `cursio-<build>`, cut to 15 characters), which the name rule knows; the path is not asked again, and a program that is only
/// called `current` is no launcher (b129).
fn is_launcher(comm: &str) -> bool {
    let name = base_of(comm).trim_start_matches('-');
    crate::procinfo::is_shell(name)
        || crate::remote_update::is_cursio_program(name)
        || matches!(name, "env" | "nohup" | "timeout" | "time" | "exec" | "sudo")
}

/// How far up the processes the agent is looked for.
const HOPS: usize = 12;

/// The agent a hook is run for, found by walking up from the hook's parent: the first process that is not a shell or
/// a launcher (the hook is run as `sh -c command`, and the agent is what runs that). Says its process and its
/// terminal. When the walk ends without finding one, it is the highest process that was seen.
pub fn find_agent(start: u32, look: impl Fn(u32) -> Option<Proc>) -> Option<(u32, String)> {
    let mut at = start;
    let mut seen: Option<(u32, String)> = None;
    for _ in 0..HOPS {
        if at <= 1 {
            break;
        }
        let Some(process) = look(at) else { break };
        if !is_launcher(&process.comm) {
            return Some((at, process.tty));
        }
        seen = Some((at, process.tty));
        at = process.ppid;
    }
    seen
}

/// Whether a process is there: asking the system to look at it, with a signal that does nothing. A process that
/// belongs to another user is there too.
pub fn is_alive(pid: u32) -> bool {
    if pid <= 1 || pid > i32::MAX as u32 {
        return false;
    }
    crate::os_process::exists(pid as crate::os_process::Pid)
}

// ---- what the server keeps -----------------------------------------------------------

/// How many agents are kept: past that the quietest goes.
pub const MOST: usize = 64;

/// How many steps of an agent's turn are shown.
const TRAIL: usize = 3;

/// The longest key and place that are kept.
const MAX_KEY: usize = 160;
const MAX_PLACE: usize = 240;

/// How long an agent lives in the table, and how often it is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// At work, and this long without a word: shown as stale.
    pub quiet_after: Duration,
    /// After it said it is done or failed, this long.
    pub linger: Duration,
    /// Without a word for this long, it is forgotten.
    pub forget: Duration,
    /// How often the table is swept, while there is anything in it.
    pub every: Duration,
}

impl Rules {
    pub const STANDARD: Rules = Rules {
        quiet_after: Duration::from_secs(90),
        linger: Duration::from_secs(600),
        forget: Duration::from_secs(1200),
        every: Duration::from_secs(60),
    };

    /// All the times in the proportions of the standard ones, with `linger` as long as it says: for a test that cannot
    /// wait ten minutes.
    pub fn scaled(linger: Duration) -> Rules {
        Rules {
            quiet_after: linger * 15 / 100,
            linger,
            forget: linger * 2,
            every: (linger / 10).max(Duration::from_millis(25)),
        }
    }

    /// The standard times, or those of `CURSIO_OUTSIDE_TTL_MS` when it is set: that is read for the tests' sake, and
    /// nobody has a reason to set it.
    pub fn current() -> Rules {
        std::env::var("CURSIO_OUTSIDE_TTL_MS")
            .ok()
            .and_then(|ms| ms.trim().parse::<u64>().ok())
            .filter(|ms| *ms > 0)
            .map_or(Rules::STANDARD, |ms| Rules::scaled(Duration::from_millis(ms)))
    }
}

/// What an agent's hook said, as the table is told it.
#[derive(Debug, Clone, Default)]
pub struct Word {
    pub key: String,
    pub agent: String,
    pub host: String,
    pub cwd: Option<String>,
    /// No state is the end of the agent's session: it is no longer in the table.
    pub state: Option<AgentState>,
    pub message: Option<String>,
    pub task: Option<String>,
    pub activity: Option<String>,
    pub session: Option<String>,
    /// The process of the agent, to be looked for later.
    pub pid: Option<u32>,
}

#[derive(Debug, Clone)]
struct Entry {
    key: String,
    agent: String,
    host: String,
    cwd: Option<String>,
    state: AgentState,
    message: Option<String>,
    task: Option<String>,
    trail: Vec<String>,
    session: Option<String>,
    pid: Option<u32>,
    /// What the table counted when this last changed what is to be seen.
    serial: u64,
    /// When it last said anything.
    heard: Instant,
    /// Since when it has been in this state.
    since: Instant,
    /// When it said it was done or failed, and has not said anything else since.
    ended: Option<Instant>,
}

/// What of an entry is to be seen: when this is the same, the windows need not be told again.
type Shown = (AgentState, Option<String>, Option<String>, Vec<String>, String, String, Option<String>, Option<String>);

impl Entry {
    fn shown(&self) -> Shown {
        (
            self.state,
            self.message.clone(),
            self.task.clone(),
            self.trail.clone(),
            self.agent.clone(),
            self.host.clone(),
            self.cwd.clone(),
            self.session.clone(),
        )
    }

    fn stale(&self, now: Instant, rules: &Rules) -> bool {
        self.state == AgentState::Working && now.saturating_duration_since(self.heard) >= rules.quiet_after
    }
}

/// An id as the agents write one: what is typed into a shell to go back to a session must be nothing else.
fn plain_id(id: &str) -> Option<String> {
    let id = id.trim();
    (!id.is_empty() && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| id.to_string())
}

/// What the agents that were started outside Cursio have said, for as long as it is of use.
#[derive(Debug)]
pub struct Table {
    entries: Vec<Entry>,
    rules: Rules,
}

impl Table {
    pub fn new(rules: Rules) -> Table {
        Table { entries: Vec::new(), rules }
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// An agent said something. Whether there is news in it for the windows: an agent at work says so after every
    /// step it takes, and only a step that is a new one is news.
    pub fn tell(&mut self, now: Instant, serial: u64, word: Word) -> bool {
        let Some(key) = wire::tidy(&word.key, MAX_KEY) else {
            return false;
        };
        let Some(state) = word.state else {
            let before = self.entries.len();
            self.entries.retain(|entry| entry.key != key);
            return self.entries.len() != before;
        };
        let message = word.message.as_deref().and_then(|text| wire::tidy_said(Some(state), text));
        let task = word.task.as_deref().and_then(wire::tidy_task);
        let step = word.activity.as_deref().and_then(wire::tidy_message);
        let agent = wire::tidy_name_of_agent(&word.agent).unwrap_or_else(|| "Agent".to_string());
        let host = wire::tidy_name_of_agent(&word.host).unwrap_or_else(|| "Terminal".to_string());
        let cwd = word.cwd.as_deref().and_then(|cwd| wire::tidy(cwd, MAX_PLACE));
        let session = word.session.as_deref().and_then(plain_id);
        let ended = matches!(state, AgentState::Done | AgentState::Error).then_some(now);

        let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) else {
            while self.entries.len() >= MOST {
                self.drop_the_quietest();
            }
            self.entries.push(Entry {
                key,
                agent,
                host,
                cwd,
                state,
                message,
                task,
                trail: step.into_iter().collect(),
                session,
                pid: word.pid,
                serial,
                heard: now,
                since: now,
                ended,
            });
            return true;
        };
        let was_stale = entry.stale(now, &self.rules);
        let before = entry.shown();
        // A new task is a new turn: what was done in the last one is not what is being done.
        if task.is_some() {
            entry.trail.clear();
            entry.task = task;
        }
        if let Some(step) = step
            && entry.trail.last() != Some(&step)
        {
            entry.trail.push(step);
            if entry.trail.len() > TRAIL {
                entry.trail.remove(0);
            }
        }
        if entry.state != state {
            entry.since = now;
        }
        entry.state = state;
        entry.message = message;
        entry.agent = agent;
        entry.host = host;
        entry.cwd = cwd.or(entry.cwd.take());
        entry.session = session.or(entry.session.take());
        entry.pid = word.pid.or(entry.pid);
        entry.heard = now;
        entry.ended = ended;
        let changed = was_stale || entry.shown() != before;
        if changed {
            entry.serial = serial;
        }
        changed
    }

    /// The one that goes to make room: what is over before what is at work, what is at work before what asks, and
    /// among those the one that has been quiet longest.
    fn drop_the_quietest(&mut self) {
        let rank = |state: AgentState| match state {
            AgentState::Done | AgentState::Error => 0,
            AgentState::Working => 1,
            AgentState::Waiting => 2,
        };
        if let Some(at) = self
            .entries
            .iter()
            .enumerate()
            .min_by_key(|(_, entry)| (rank(entry.state), entry.heard))
            .map(|(at, _)| at)
        {
            self.entries.remove(at);
        }
    }

    /// Lets go of what is over: done or failed long enough ago, silent for too long, or a process that is gone. An
    /// agent that asks, and is still there, is not let go of for its silence: that is what the user is to come back
    /// to. Whether anything was let go of.
    pub fn sweep(&mut self, now: Instant, alive: impl Fn(u32) -> bool) -> bool {
        let before = self.entries.len();
        let rules = self.rules;
        self.entries.retain(|entry| {
            if !entry.pid.is_none_or(&alive) {
                return false;
            }
            if entry.ended.is_some_and(|ended| now.saturating_duration_since(ended) >= rules.linger) {
                return false;
            }
            let waiting_for_the_user = entry.state == AgentState::Waiting && entry.pid.is_some();
            waiting_for_the_user || now.saturating_duration_since(entry.heard) < rules.forget
        });
        self.entries.len() != before
    }

    /// Forgets all of them. Whether there were any.
    #[cfg(test)]
    pub fn clear(&mut self) -> bool {
        let any = !self.entries.is_empty();
        self.entries.clear();
        any
    }

    /// What the windows are told, the agents in the order they were first heard.
    pub fn list(&self, now: Instant) -> Vec<Elsewhere> {
        let millis = |since: Instant| now.saturating_duration_since(since).as_millis() as u64;
        self.entries
            .iter()
            .map(|entry| Elsewhere {
                key: entry.key.clone(),
                agent: entry.agent.clone(),
                host: entry.host.clone(),
                cwd: entry.cwd.clone(),
                state: entry.state,
                message: entry.message.clone(),
                task: entry.task.clone(),
                activity: (!entry.trail.is_empty()).then(|| entry.trail.join(" \u{b7} ")),
                session: entry.session.clone(),
                serial: entry.serial,
                for_secs: millis(entry.since) / 1000,
                quiet_ms: millis(entry.heard),
                stale_after_ms: self.rules.quiet_after.as_millis() as u64,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
