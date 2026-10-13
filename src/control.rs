//! The command line's way of working the panes of a running Cursio from outside:
//! to list them, read what they show, type into them, start more, wait for
//! an agent to be done. What an agent in one pane runs to have another do
//! something is the same as what a person runs in a terminal.
//!
//! Everything goes through the session server, so none of it needs the
//! window: the panes of a Cursio whose window is closed can be worked just the
//! same, and a window that is open shows what happens.

use crate::config::{Config, MachineConfig};
use crate::menu;
use crate::procinfo;
use crate::remote;
use crate::server::Line;
use crate::wire::{AgentState, Launch, PaneInfo, Reply, Request};
use serde_json::{Value, json};
use std::io::Read as _;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The commands that work panes, as `cursio --help` lists them.
pub const USAGE: &str = "       cursio ps [--json]     the panes, and how the agents in them are
       cursio spawn [--name N] [--cwd DIR] [--run COMMAND]
                              start a pane (prints its number)
       cursio read PANE [-n LINES]
                              what a pane shows (with -n: its last lines)
       cursio send PANE [--no-enter] [--] TEXT...
                              type text into a pane and press Return
                              (TEXT of - is read from standard input)
       cursio keys PANE KEY...
                              press keys: enter esc tab up down left right
                              backspace space ctrl-c alt-x f1 ... or a character
       cursio answer PANE [OPTION [--label TEXT]]
                              what the agent in a pane is asking (a permission, a
                              choice), one option to a line; with the number of an
                              option (or yes, no), the keys that choose it; with
                              --label, only when that option is TEXT (else exit 1)
       cursio wait PANE [--for STATE] [--timeout SECONDS]
                              wait until the agent is done, waiting for you or has
                              failed (or --for working, exit, quiet)
       cursio name PANE [NAME]
                              name a pane, or take its name away
       cursio close PANE      end a pane
       cursio agent start [--name N] [--cwd DIR] [--prompt TEXT] [--wait] [--] COMMAND...
                              start an agent in a new pane, and give it work
       cursio agent prompt PANE [--wait] [--timeout SECONDS] [--] TEXT...
                              give the agent in a pane work
       cursio rig up|down|ps [NAME]
                              agents started together (the [[rig]] tables of the
                              config file)
       cursio ... --machine NAME
                              any of the above, about another computer's panes
";

/// What the commands that work panes say about themselves, in the end.
pub const NOTES: &str = "\
A PANE is the number `cursio ps` shows, or the name it was given (`cursio spawn
--name`, a rig's seats are rig/seat); in a pane, $CURSIO_PANE is its own number.
These work with no window open, and what they start appears as a tab in the
window when there is one. Exit status: 0 done, 1 not in time, 2 not understood
or no such pane, 3 the program in the pane ended first.

--machine NAME, with any of them, is about the panes of another computer (a
[[machine]] of the config file, reached over ssh) instead of this one's: the
agents there are started, read, waited for and answered the same way.
";

// ---- keys --------------------------------------------------------------------

/// What a key, by its name, sends to a program. The arrows are not what they
/// are otherwise once the program has asked for the application cursor mode.
pub fn key_bytes(name: &str, application_cursor: bool) -> Option<Vec<u8>> {
    let lower = name.to_lowercase();
    let arrow = |letter: u8| {
        let lead = if application_cursor { b'O' } else { b'[' };
        vec![0x1b, lead, letter]
    };
    let tilde = |code: &str| format!("\x1b[{code}~").into_bytes();
    let function = |letter: u8| vec![0x1b, b'O', letter];
    let bytes = match lower.as_str() {
        "enter" | "return" => b"\r".to_vec(),
        "esc" | "escape" => vec![0x1b],
        "tab" => b"\t".to_vec(),
        "shift-tab" | "backtab" => b"\x1b[Z".to_vec(),
        "space" => b" ".to_vec(),
        "backspace" | "bs" => vec![0x7f],
        "delete" | "del" => tilde("3"),
        "insert" => tilde("2"),
        "up" => arrow(b'A'),
        "down" => arrow(b'B'),
        "right" => arrow(b'C'),
        "left" => arrow(b'D'),
        "home" => arrow(b'H'),
        "end" => arrow(b'F'),
        "pageup" | "pgup" => tilde("5"),
        "pagedown" | "pgdn" => tilde("6"),
        "f1" => function(b'P'),
        "f2" => function(b'Q'),
        "f3" => function(b'R'),
        "f4" => function(b'S'),
        "f5" => tilde("15"),
        "f6" => tilde("17"),
        "f7" => tilde("18"),
        "f8" => tilde("19"),
        "f9" => tilde("20"),
        "f10" => tilde("21"),
        "f11" => tilde("23"),
        "f12" => tilde("24"),
        _ => return modified_or_plain(name, &lower, application_cursor),
    };
    Some(bytes)
}

fn modified_or_plain(name: &str, lower: &str, application_cursor: bool) -> Option<Vec<u8>> {
    if let Some(rest) = lower.strip_prefix("ctrl-").or_else(|| lower.strip_prefix("c-")) {
        let mut chars = rest.chars();
        let (Some(key), None) = (chars.next(), chars.next()) else {
            return (rest == "space").then(|| vec![0]);
        };
        return match key {
            'a'..='z' => Some(vec![key as u8 & 0x1f]),
            '@' => Some(vec![0]),
            '[' => Some(vec![0x1b]),
            '\\' => Some(vec![0x1c]),
            ']' => Some(vec![0x1d]),
            '^' => Some(vec![0x1e]),
            '_' | '-' => Some(vec![0x1f]),
            _ => None,
        };
    }
    for prefix in ["alt-", "meta-", "opt-", "a-", "m-"] {
        // The case of what follows matters: the prefix is not all there is.
        if lower.starts_with(prefix) {
            let mut bytes = vec![0x1b];
            bytes.extend(key_bytes(&name[prefix.len()..], application_cursor)?);
            return Some(bytes);
        }
    }
    // Any one character is itself.
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => Some(only.to_string().into_bytes()),
        _ => None,
    }
}

// ---- finding a pane ----------------------------------------------------------------

/// The pane that `wanted` means: a number, or a name (or the beginning of one,
/// if only one pane has such a name).
pub fn find<'a>(panes: &'a [PaneInfo], wanted: &str) -> Result<&'a PaneInfo, String> {
    let wanted = wanted.trim();
    if let Ok(number) = wanted.parse::<u32>() {
        return panes
            .iter()
            .find(|pane| pane.id == number)
            .ok_or_else(|| format!("there is no pane {number} (`cursio ps` lists them)"));
    }
    let lower = wanted.to_lowercase();
    let named = |pane: &PaneInfo| pane.name.as_deref().map(str::to_lowercase);
    if let Some(exact) = panes.iter().find(|pane| named(pane).as_deref() == Some(lower.as_str())) {
        return Ok(exact);
    }
    let near: Vec<&PaneInfo> = panes
        .iter()
        .filter(|pane| named(pane).is_some_and(|name| !lower.is_empty() && name.starts_with(&lower)))
        .collect();
    match near.as_slice() {
        [only] => Ok(only),
        [] => Err(format!("no pane is called {wanted} (`cursio ps` lists them)")),
        many => Err(format!(
            "{wanted} could be any of {}",
            many.iter()
                .filter_map(|pane| pane.name.as_deref())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

// ---- what is printed -------------------------------------------------------------------

/// A path as a person would write it: the home folder as `~`.
fn shorten(path: &str) -> String {
    match procinfo::home() {
        Some(home) => {
            let home = home.to_string_lossy();
            match path.strip_prefix(home.as_ref()) {
                Some("") => "~".to_string(),
                Some(rest) if rest.starts_with('/') => format!("~{rest}"),
                _ => path.to_string(),
            }
        }
        None => path.to_string(),
    }
}

fn clip(text: &str, width: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= width {
        return one_line;
    }
    let mut cut: String = one_line.chars().take(width.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

/// What a pane is doing, in a word: what the agent in it said, or that the
/// program ended.
pub fn state_word(pane: &PaneInfo) -> String {
    match (&pane.exited, &pane.status) {
        (Some(code), _) => format!("exited {code}"),
        (None, Some(status)) => status.state.word().to_string(),
        (None, None) => "-".to_string(),
    }
}

/// What `cursio ps` prints.
pub fn table(panes: &[PaneInfo], mine: Option<u32>) -> String {
    if panes.is_empty() {
        return "no panes\n".to_string();
    }
    let rows: Vec<[String; 6]> = panes
        .iter()
        .map(|pane| {
            let said = pane.status.as_ref().and_then(|status| {
                status
                    .message
                    .as_deref()
                    .or(status.task.as_deref())
                    .map(|text| clip(text, 44))
            });
            [
                format!("{}{}", if mine == Some(pane.id) { "*" } else { "" }, pane.id),
                pane.name.clone().unwrap_or_else(|| "-".to_string()),
                pane.process.clone(),
                state_word(pane),
                said.unwrap_or_default(),
                pane.cwd.as_deref().map(shorten).unwrap_or_else(|| "-".to_string()),
            ]
        })
        .collect();
    let header = ["PANE", "NAME", "PROGRAM", "STATE", "SAID", "FOLDER"];
    // A column that nothing is said in has no use.
    let shown: Vec<usize> = (0..header.len())
        .filter(|&column| column != 4 || rows.iter().any(|row| !row[column].is_empty()))
        .collect();
    let mut widths = header.map(str::len);
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut out = String::new();
    for row in std::iter::once(header.map(str::to_string)).chain(rows) {
        let mut line = String::new();
        for &at in &shown {
            if Some(&at) == shown.last() {
                line.push_str(&row[at]);
            } else {
                line.push_str(&format!("{:<width$}  ", row[at], width = widths[at]));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// What `cursio ps --json` prints: one object for every pane.
pub fn json(panes: &[PaneInfo]) -> Value {
    Value::Array(
        panes
            .iter()
            .map(|pane| {
                let status = pane.status.as_ref();
                json!({
                    "pane": pane.id,
                    "name": pane.name,
                    "program": pane.process,
                    "folder": pane.cwd,
                    "exited": pane.exited,
                    "state": status.map(|status| status.state.word()),
                    "message": status.and_then(|status| status.message.as_deref()),
                    "task": status.and_then(|status| status.task.as_deref()),
                    "activity": status.and_then(|status| status.activity.as_deref()),
                    "agent": status.and_then(|status| status.agent.as_deref()),
                    "session": status.and_then(|status| status.session.as_deref()),
                    "subagents": status.map(|status| {
                        status
                            .subagents
                            .iter()
                            .map(|sub| {
                                json!({
                                    "name": sub.name,
                                    "task": sub.task,
                                    "activity": sub.activity,
                                    "done": sub.done,
                                })
                            })
                            .collect::<Vec<_>>()
                    }).unwrap_or_default(),
                })
            })
            .collect(),
    )
}

// ---- reading the command line --------------------------------------------------------------

/// The options and the words of a command, told apart. An option is read only
/// before a `--`: after it, everything is a word, whatever it looks like.
#[derive(Debug, Default)]
pub struct Args {
    flags: Vec<String>,
    options: Vec<(String, String)>,
    pub words: Vec<String>,
}

impl Args {
    /// Reads `items`. `flags` are the options that stand alone, `valued` the
    /// ones that want a value (`--name x` or `--name=x`).
    pub fn read(items: &[String], flags: &[&str], valued: &[&str]) -> Result<Args, String> {
        let mut args = Args::default();
        let mut items = items.iter();
        while let Some(item) = items.next() {
            if item == "--" {
                args.words.extend(items.by_ref().cloned());
                break;
            }
            let (name, inline) = match item.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (item.as_str(), None),
            };
            if flags.contains(&name) && inline.is_none() {
                args.flags.push(name.to_string());
            } else if valued.contains(&name) {
                let value = match inline {
                    Some(value) => value,
                    None => items
                        .next()
                        .cloned()
                        .ok_or_else(|| format!("{name} wants a value"))?,
                };
                args.options.push((name.to_string(), value));
            } else if item.len() > 1 && item.starts_with('-') && item.parse::<f64>().is_err() {
                return Err(format!("{item} is not an option of this command"));
            } else {
                args.words.push(item.clone());
            }
        }
        Ok(args)
    }

    pub fn flag(&self, names: &[&str]) -> bool {
        self.flags.iter().any(|flag| names.contains(&flag.as_str()))
    }

    /// The last value an option was given.
    pub fn option(&self, names: &[&str]) -> Option<&str> {
        self.options
            .iter()
            .rev()
            .find(|(name, _)| names.contains(&name.as_str()))
            .map(|(_, value)| value.as_str())
    }

    fn number(&self, names: &[&str]) -> Result<Option<f64>, String> {
        match self.option(names) {
            None => Ok(None),
            Some(text) => text
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite() && *number >= 0.0)
                .map(Some)
                .ok_or_else(|| format!("{} wants a number, not {text}", names[0])),
        }
    }
}

// ---- waiting -----------------------------------------------------------------------------

/// What `cursio wait` waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// The agent is no longer working: it is done, waiting for the user, or
    /// failed.
    Settled,
    State(AgentState),
    /// The program in the pane ends.
    Exit,
    /// The screen stops changing, for agents that do not say how they are.
    Quiet,
}

impl Goal {
    pub fn parse(word: &str) -> Option<Goal> {
        match word.trim().to_lowercase().as_str() {
            "settled" | "any" | "stopped" => Some(Goal::Settled),
            "exit" | "exited" | "end" | "ended" => Some(Goal::Exit),
            "quiet" | "silent" | "still" => Some(Goal::Quiet),
            other => AgentState::parse(other).map(Goal::State),
        }
    }
}

/// Whether the pane is where the goal says, going by what it was last
/// said to be; only what was said after `after` counts.
pub fn reached(goal: Goal, pane: &PaneInfo, after: u64) -> bool {
    let said = pane.status.as_ref().filter(|status| status.serial > after);
    match goal {
        Goal::Settled => pane.exited.is_some() || said.is_some_and(|status| status.state != AgentState::Working),
        Goal::State(state) => said.is_some_and(|status| status.state == state),
        Goal::Exit => pane.exited.is_some(),
        // Judged by the screen, not by what was said.
        Goal::Quiet => false,
    }
}

/// How the wait ended.
#[derive(Debug, PartialEq)]
pub enum Ended {
    Reached(Box<PaneInfo>),
    TimedOut(Box<PaneInfo>),
    /// The program ended while something else was waited for.
    Exited(i32),
    /// The program that was in front ended, and the shell is back.
    Returned,
}

/// How long a screen has to stay as it is for an agent that does not say how
/// it is to be taken for done.
const QUIET: Duration = Duration::from_secs(5);
/// How long an agent that is expected to say how it is gets to say anything,
/// before the screen is what is looked at.
const GRACE: Duration = Duration::from_secs(6);
const POLL: Duration = Duration::from_millis(250);

/// A screen that changes, and the moment it last did.
struct Watch {
    seen: Option<String>,
    changed_at: Instant,
    changed: bool,
    /// Whether the screen as it is when first looked at is already one that
    /// has been drawn, rather than one that has not yet reacted to anything.
    drawn: bool,
}

impl Watch {
    fn new(drawn: bool) -> Watch {
        Watch { seen: None, changed_at: Instant::now(), changed: false, drawn }
    }

    /// Takes `text` for the screen as it was before anything was done.
    fn seed(&mut self, text: String) {
        self.seen = Some(text);
        self.changed_at = Instant::now();
        self.changed = false;
    }

    /// Looks at the screen again; whether it has stopped changing, for as
    /// long as `quiet`, after having changed at all.
    fn still(&mut self, text: String, now: Instant, quiet: Duration) -> bool {
        match &self.seen {
            None => {
                self.seen = Some(text);
                self.changed_at = now;
                self.changed = self.drawn;
            }
            Some(before) if *before != text => {
                self.seen = Some(text);
                self.changed_at = now;
                self.changed = true;
            }
            Some(_) => {}
        }
        self.changed && now.duration_since(self.changed_at) >= quiet
    }
}

/// How a wait goes about it.
pub struct Wait {
    pub goal: Goal,
    /// What was said before this does not count.
    pub after: u64,
    pub timeout: Option<Duration>,
    /// When the agent says nothing at all, fall back on the screen going
    /// still.
    pub fall_back: bool,
    /// What the screen showed before what is waited for was set going.
    pub baseline: Option<String>,
}

/// Waits for a pane. `note` is called with what the wait has to say about
/// itself (that it is watching the screen, say).
pub fn wait_for(
    line: &mut Line,
    pane: u32,
    wait: &Wait,
    mut note: impl FnMut(&str),
) -> std::io::Result<Result<Ended, String>> {
    let started = Instant::now();
    let mut watch = Watch::new(false);
    if let Some(text) = wait.baseline.clone() {
        watch.seed(text);
    }
    let mut by_screen = wait.goal == Goal::Quiet;
    let mut ever_said = false;
    let mut saw_program = false;
    loop {
        let Reply::Panes(panes) = line.call(&Request::List)? else {
            return Ok(Err("the server answered something else".into()));
        };
        let Some(info) = panes.into_iter().find(|info| info.id == pane) else {
            return Ok(Err(format!("pane {pane} is gone")));
        };
        ever_said |= info.status.is_some();
        if !by_screen && reached(wait.goal, &info, wait.after) {
            return Ok(Ok(Ended::Reached(Box::new(info))));
        }
        // What was running in front has ended, and the shell is back: there
        // is nobody left to say anything.
        if !procinfo::is_shell(&info.process) {
            saw_program = true;
        } else if saw_program && info.exited.is_none() && info.status.is_none() && wait.goal != Goal::Exit {
            return Ok(Ok(Ended::Returned));
        }
        if let Some(code) = info.exited {
            return Ok(Ok(if wait.goal == Goal::Exit {
                Ended::Reached(Box::new(info))
            } else {
                Ended::Exited(code)
            }));
        }
        if !by_screen && wait.fall_back && !ever_said && started.elapsed() >= GRACE {
            note("the agent does not say how it is (see `cursio hooks`): watching its screen instead");
            by_screen = true;
        }
        // The screen is watched from the start when it may be what decides,
        // so that it is known when it last moved.
        if (by_screen || wait.fall_back)
            && let Reply::Text { text, .. } = line.call(&Request::Read { pane, lines: 0, marked: false })? {
                let still = watch.still(text, Instant::now(), QUIET);
                if by_screen && still {
                    return Ok(Ok(Ended::Reached(Box::new(info))));
                }
            }
        if wait.timeout.is_some_and(|limit| started.elapsed() >= limit) {
            return Ok(Ok(Ended::TimedOut(Box::new(info))));
        }
        std::thread::sleep(POLL);
    }
}

// ---- the commands --------------------------------------------------------------------------

/// What a command ends with.
type Done = Result<i32, String>;

/// The computer the command is about, when it is not this one.
static MACHINE: OnceLock<Option<MachineConfig>> = OnceLock::new();

fn machine() -> Option<&'static MachineConfig> {
    MACHINE.get().and_then(Option::as_ref)
}

/// Takes `--machine NAME` out of the words of a command, wherever it is
/// before a `--` (after which everything is text).
pub fn take_machine(words: &[String]) -> Result<(Option<String>, Vec<String>), String> {
    let mut name = None;
    let mut kept = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            kept.push(word.clone());
            kept.extend(words.by_ref().cloned());
            break;
        }
        if word == "--machine" {
            let value = words.next().ok_or("--machine wants the name of a machine")?;
            name = Some(value.clone());
        } else if let Some(value) = word.strip_prefix("--machine=") {
            name = Some(value.to_string());
        } else {
            kept.push(word.clone());
        }
    }
    Ok((name, kept))
}

/// The machine of the config that is called `name`.
pub fn find_machine(config: &Config, name: &str) -> Result<MachineConfig, String> {
    config
        .machine(name)
        .cloned()
        .ok_or_else(|| format!("no machine is called {name} ({})", config.machine_names()))
}

/// Makes the commands that follow be about a machine.
fn use_machine(name: &str) -> Result<(), String> {
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    let machine = find_machine(&config, name)?;
    let _ = MACHINE.set(Some(machine));
    Ok(())
}

/// Connects to the session server of this computer, or of the machine the
/// command is about.
pub fn connect(start: bool) -> Result<Line, String> {
    connect_to(machine(), start)
}

/// Connects to the session server of a machine (none: this computer). A
/// machine's is started by ssh when it is not running: `start` is for this
/// one.
pub fn connect_to(machine: Option<&MachineConfig>, start: bool) -> Result<Line, String> {
    match machine {
        None => Line::open(start).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => {
                "no session server is running (open Cursio, or start a pane with `cursio spawn`)".to_string()
            }
            _ => format!("the session server: {error}"),
        }),
        Some(machine) => remote::connect_machine(machine)
            .and_then(Line::over)
            .map_err(|error| format!("{}: {error}", machine.name)),
    }
}

fn io(error: std::io::Error) -> String {
    format!("the session server: {error}")
}

pub fn panes_of(line: &mut Line) -> Result<Vec<PaneInfo>, String> {
    match line.call(&Request::List).map_err(io)? {
        Reply::Panes(panes) => Ok(panes),
        Reply::Error { message, .. } => Err(message),
        _ => Err("the server answered something else".into()),
    }
}

/// The number of the pane a command is about.
fn target(line: &mut Line, wanted: Option<&String>) -> Result<u32, String> {
    let wanted = wanted.ok_or("which pane? (`cursio ps` lists them)")?;
    let panes = panes_of(line)?;
    find(&panes, wanted).map(|pane| pane.id)
}

fn expect_ok(reply: Reply) -> Result<(), String> {
    match reply {
        Reply::Ok => Ok(()),
        Reply::Error { message, .. } => Err(message),
        _ => Err("the server answered something else".into()),
    }
}

/// The directory a command was run in: where a new pane starts. (Not on
/// another computer: this one's folders are not there.)
fn here() -> Option<String> {
    if machine().is_some() {
        return None;
    }
    std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned())
}

/// The pane the command is run in. (Not another computer's.)
fn mine() -> Option<u32> {
    if machine().is_some() {
        return None;
    }
    std::env::var("CURSIO_PANE").ok()?.trim().parse().ok()
}

/// Whether `command` is one of those that work panes.
pub fn run_known(command: &str) -> bool {
    matches!(
        command,
        "ps" | "spawn" | "read" | "send" | "keys" | "answer" | "wait" | "name" | "close" | "agent" | "rig"
    )
}

/// Runs one of the commands that work panes; `None` if `command` is not one.
pub fn run(command: &str, rest: &[String]) -> Option<i32> {
    let (machine, rest) = match take_machine(rest) {
        Ok(taken) => taken,
        Err(message) => {
            eprintln!("cursio: {message}");
            return Some(2);
        }
    };
    let rest = rest.as_slice();
    if let Some(name) = machine {
        let chosen = if command == "rig" {
            Err("a rig's seats say where they run (`machine = \"NAME\"` in the config), not the command".to_string())
        } else {
            use_machine(&name)
        };
        if let Err(message) = chosen {
            eprintln!("cursio: {message}");
            return Some(2);
        }
    }
    let result = match command {
        "ps" => ps(rest),
        "spawn" => spawn(rest),
        "read" => read(rest),
        "send" => send(rest),
        "keys" => keys(rest),
        "answer" => answer(rest),
        "wait" => wait(rest),
        "name" => name(rest),
        "close" => close(rest),
        "agent" => agent(rest),
        "rig" => crate::rigs::rig(rest),
        _ => return None,
    };
    Some(match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    })
}

fn ps(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--json"], &[])?;
    let mut line = match connect(false) {
        Ok(line) => line,
        // Where no server runs there are no panes, which is an answer: an
        // agent that asks is not to be told of a failure.
        Err(message) if machine().is_none() && message.starts_with("no session server is running") => {
            if args.flag(&["--json"]) {
                println!("[]");
            } else {
                println!("no panes");
            }
            return Ok(0);
        }
        Err(message) => return Err(message),
    };
    let panes = panes_of(&mut line)?;
    if args.flag(&["--json"]) {
        println!("{}", serde_json::to_string_pretty(&json(&panes)).unwrap_or_default());
    } else {
        print!("{}", table(&panes, mine()));
    }
    Ok(0)
}

fn spawn(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["--name", "--cwd", "--run"])?;
    if let Some(extra) = args.words.first() {
        return Err(format!("{extra}: spawn takes options only (--run COMMAND starts something in it)"));
    }
    let mut line = connect(true)?;
    let launched = launch(
        &mut line,
        Launch {
            cwd: args.option(&["--cwd"]).map(str::to_string).or_else(here),
            name: args.option(&["--name"]).map(str::to_string),
            input: args.option(&["--run"]).map(|command| format!("{command}\r")),
        },
    )?;
    println!("{launched}");
    Ok(0)
}

/// Starts a pane, and says its number.
pub fn launch(line: &mut Line, launch: Launch) -> Result<u32, String> {
    match line.call(&Request::Launch(launch)).map_err(io)? {
        Reply::Launched { pane } => Ok(pane),
        Reply::Error { message, .. } => Err(message),
        _ => Err("the server answered something else".into()),
    }
}

fn read(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["-n", "--lines"])?;
    let lines = args
        .number(&["-n", "--lines"])?
        .map_or(0, |number| number as usize);
    let mut line = connect(false)?;
    let pane = target(&mut line, args.words.first())?;
    match line.call(&Request::Read { pane, lines, marked: false }).map_err(io)? {
        Reply::Text { text, .. } => {
            print!("{text}");
            Ok(0)
        }
        Reply::Error { message, .. } => Err(message),
        _ => Err("the server answered something else".into()),
    }
}

fn send(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--no-enter"], &[])?;
    let mut words = args.words.iter();
    let pane = words.next();
    let text: Vec<&String> = words.collect();
    let text = if text.len() == 1 && text[0] == "-" {
        let mut piped = String::new();
        std::io::stdin().read_to_string(&mut piped).map_err(|error| error.to_string())?;
        piped.trim_end_matches('\n').to_string()
    } else {
        text.iter().map(|word| word.as_str()).collect::<Vec<_>>().join(" ")
    };
    if text.is_empty() {
        return Err("send what? (cursio send PANE TEXT...)".into());
    }
    let mut line = connect(false)?;
    let pane = target(&mut line, pane)?;
    say(&mut line, pane, &text, !args.flag(&["--no-enter"]))?;
    Ok(0)
}

/// Says something to the program in a pane.
pub fn say(line: &mut Line, pane: u32, text: &str, enter: bool) -> Result<(), String> {
    expect_ok(
        line.call(&Request::Say { pane, text: text.to_string(), enter })
            .map_err(io)?,
    )
}

fn keys(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &[])?;
    let mut words = args.words.iter();
    let pane = words.next();
    let keys: Vec<String> = words.cloned().collect();
    if keys.is_empty() {
        return Err("which keys? (cursio keys PANE enter, down, ctrl-c, ...)".into());
    }
    if let Some(unknown) = keys.iter().find(|key| key_bytes(key, false).is_none()) {
        return Err(format!("{unknown} is not a key"));
    }
    let mut line = connect(false)?;
    let pane = target(&mut line, pane)?;
    expect_ok(line.call(&Request::Keys { pane, keys }).map_err(io)?)?;
    Ok(0)
}

/// What a menu asks, one option to a line, with `>` at the one the cursor is on.
fn menu_lines(menu: &menu::Menu) -> String {
    let mut text = menu.question.clone().unwrap_or_else(|| "(a choice)".to_string());
    for (at, option) in menu.options.iter().enumerate() {
        let cursor = if menu.cursor == Some(at) { ">" } else { " " };
        text.push_str(&format!("\n  {cursor} {}. {option}", at + 1));
    }
    text
}

/// Which option a word chooses: its number, or yes and no for a question
/// that is answered by one of those.
fn choice_of(word: &str, menu: &menu::Menu) -> Result<usize, String> {
    let lower = word.trim().to_lowercase();
    let at = match lower.as_str() {
        "y" | "yes" if menu.kind == menu::Kind::YesNo => 1,
        "n" | "no" if menu.kind == menu::Kind::YesNo => 2,
        number => number.parse::<usize>().map_err(|_| format!("{word} is not the number of an option"))?,
    };
    if (1..=menu.options.len()).contains(&at) {
        Ok(at)
    } else {
        Err(format!("there are {} options, and {word} is not one of them", menu.options.len()))
    }
}

/// The keys of a program's menu, as `cursio keys` names them.
fn names_of(presses: &[menu::Press]) -> Vec<String> {
    presses
        .iter()
        .flat_map(|press| match press {
            menu::Press::Up => vec!["up".to_string()],
            menu::Press::Down => vec!["down".to_string()],
            menu::Press::Left => vec!["left".to_string()],
            menu::Press::Right => vec!["right".to_string()],
            menu::Press::Enter => vec!["enter".to_string()],
            menu::Press::Escape => vec!["esc".to_string()],
            menu::Press::Text(text) => text.chars().map(|ch| ch.to_string()).collect(),
        })
        .collect()
}

/// What `cursio answer` does with the screen it read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answering {
    /// Nothing is asked on the screen.
    Nothing,
    /// No option was given: the question and its options, as lines.
    Lines(String),
    /// The option is not the one that `--label` says: it is another question now, and nothing is pressed.
    Another,
    /// Which option is the picked one cannot be told from the screen, so how far to go is not known.
    Unclear(usize),
    /// The keys that choose an option, by its number and its words.
    Press { at: usize, option: String, keys: Vec<String> },
}

/// What `answer` does with one reading of the screen. What is checked against `label` and what the keys are made for are the same
/// reading, so that a question that is moved on from between a check and a press (the agent goes on, or it is answered at the keyboard)
/// cannot get keys that were made for another one.
pub(crate) fn answering(screen: &str, option: Option<&str>, label: Option<&str>) -> Result<Answering, String> {
    let Some(menu) = menu::find(screen) else {
        return Ok(Answering::Nothing);
    };
    let Some(word) = option else {
        return Ok(Answering::Lines(menu_lines(&menu)));
    };
    let at = match choice_of(word, &menu) {
        Ok(at) => at,
        // With a label, a number that is not an option now is a question that is another one.
        Err(_) if label.is_some() && word.trim().parse::<usize>().is_ok() => return Ok(Answering::Another),
        Err(error) => return Err(error),
    };
    // The label is what the window read of the lines this prints (`farwatch::menu_of`, which trims), so the option is compared trimmed too.
    if label.is_some_and(|label| menu.options[at - 1].trim() != label.trim()) {
        return Ok(Answering::Another);
    }
    let keys = names_of(&menu::answer(&menu, at - 1));
    if keys.is_empty() {
        return Ok(Answering::Unclear(at));
    }
    Ok(Answering::Press { at, option: menu.options[at - 1].clone(), keys })
}

/// `cursio answer PANE [OPTION [--label TEXT]]`: what the agent in a pane is asking, read off its screen, and with an option the keys
/// that choose it. With `--label` the keys are pressed only when the option is that text, as read on the one reading of the screen
/// that the keys are made from: a window on another computer checks and presses in one call this way, and not in two.
fn answer(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["--label"])?;
    if args.words.len() > 2 {
        return Err("cursio answer PANE [OPTION [--label TEXT]]".into());
    }
    let label = args.option(&["--label"]);
    if label.is_some() && args.words.len() < 2 {
        return Err("--label goes with an option: cursio answer PANE OPTION --label TEXT".into());
    }
    let mut line = connect(false)?;
    let pane = target(&mut line, args.words.first())?;
    let screen = match line.call(&Request::Read { pane, lines: 0, marked: true }).map_err(io)? {
        Reply::Text { text, .. } => text,
        Reply::Error { message, .. } => return Err(message),
        _ => return Err("the server answered something else".into()),
    };
    match answering(&screen, args.words.get(1).map(String::as_str), label)? {
        Answering::Nothing => {
            eprintln!("cursio: nothing is being asked in pane {pane} (what it shows is in `cursio read {pane}`)");
            Ok(1)
        }
        Answering::Lines(text) => {
            println!("{text}");
            Ok(0)
        }
        Answering::Another => {
            eprintln!("cursio: it asks something else now: option {} of pane {pane} is not the one that was picked", args.words[1]);
            Ok(1)
        }
        Answering::Unclear(at) => {
            Err(format!("cannot tell which of the options is the picked one in pane {pane}, so how far to go to {at}"))
        }
        Answering::Press { at, option, keys } => {
            expect_ok(line.call(&Request::Keys { pane, keys }).map_err(io)?)?;
            println!("chose {at}. {option}");
            Ok(0)
        }
    }
}

fn wait(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["--for", "--timeout"])?;
    let goal = match args.option(&["--for"]) {
        None => Goal::Settled,
        Some(word) => Goal::parse(word).ok_or_else(|| {
            format!("{word} is not something to wait for (done, waiting, working, error, exit, quiet)")
        })?,
    };
    let timeout = args.number(&["--timeout"])?.map(Duration::from_secs_f64);
    let mut line = connect(false)?;
    let pane = target(&mut line, args.words.first())?;
    let wait = Wait { goal, after: 0, timeout, fall_back: false, baseline: None };
    report(&mut line, pane, &wait)
}

/// How many lines of what is new on the screen are told.
const NEWS: usize = 12;

/// The lines of `now` that `before` did not have, the last few: what an agent
/// that does not say anything about itself put on its screen. Blank lines and
/// the rules and boxes drawn around a prompt are not news.
fn new_on_screen(before: &str, now: &str, most: usize) -> Vec<String> {
    let mut had: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for line in before.lines().map(str::trim) {
        *had.entry(line).or_default() += 1;
    }
    let drawn = |line: &str| line.chars().all(|ch| "─━═╭╮╰╯┌┐└┘├┤╌-_ │┃║".contains(ch));
    let mut fresh: Vec<String> = Vec::new();
    for line in now.lines().map(str::trim).filter(|line| !line.is_empty() && !drawn(line)) {
        match had.get_mut(line) {
            Some(count) if *count > 0 => *count -= 1,
            _ => fresh.push(clip(line, 200)),
        }
    }
    let skip = fresh.len().saturating_sub(most);
    fresh.split_off(skip)
}

/// Waits, and says how it came out: in the exit status, and in a word.
fn report(line: &mut Line, pane: u32, wait: &Wait) -> Done {
    let ended = wait_for(line, pane, wait, |note| eprintln!("cursio: {note}")).map_err(io)??;
    Ok(match ended {
        Ended::Reached(info) => {
            println!("{}", if info.status.is_none() { "quiet".to_string() } else { describe(&info) });
            // An agent that says nothing about itself is known by its screen:
            // what is new on it is what the agent did.
            if info.status.is_none()
                && let Some(before) = &wait.baseline
                && let Ok(Reply::Text { text, .. }) = line.call(&Request::Read { pane, lines: 0, marked: false })
            {
                for news in new_on_screen(before, &text, NEWS) {
                    println!("  {news}");
                }
            }
            0
        }
        Ended::TimedOut(info) => {
            eprintln!("cursio: not in time; it is {}", describe(&info));
            1
        }
        Ended::Exited(code) => {
            eprintln!("cursio: the program in pane {pane} ended ({code})");
            3
        }
        Ended::Returned => {
            eprintln!("cursio: the program in pane {pane} ended; the shell is back");
            3
        }
    })
}

/// A pane's state, and what it said with it.
fn describe(pane: &PaneInfo) -> String {
    let word = state_word(pane);
    match pane.status.as_ref().and_then(|status| status.message.as_deref()) {
        Some(message) if pane.exited.is_none() => format!("{word}: {}", clip(message, 200)),
        _ => word,
    }
}

fn name(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &[])?;
    let mut line = connect(false)?;
    let pane = target(&mut line, args.words.first())?;
    let name = args.words.get(1..).filter(|words| !words.is_empty()).map(|words| words.join(" "));
    expect_ok(line.call(&Request::Rename { pane, name }).map_err(io)?)?;
    Ok(0)
}

fn close(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &[])?;
    let mut line = connect(false)?;
    let pane = target(&mut line, args.words.first())?;
    expect_ok(line.call(&Request::Close { pane }).map_err(io)?)?;
    Ok(0)
}

// ---- agents ----------------------------------------------------------------------------------

fn agent(rest: &[String]) -> Done {
    match rest.first().map(String::as_str) {
        Some("start") => agent_start(&rest[1..]),
        Some("prompt") => agent_prompt(&rest[1..]),
        _ => Err("cursio agent start ... | cursio agent prompt PANE TEXT... (see `cursio --help`)".into()),
    }
}

/// How long a program that was just started has to come up: it is up once
/// it is not the shell any more and its screen has stopped changing.
const COMING_UP: Duration = Duration::from_secs(40);
const SETTLE: Duration = Duration::from_millis(1500);

/// Waits for what was typed into a new pane to have started a program, and
/// for that program to have drawn itself: what is said to it before is said
/// to the shell, which would run it.
pub fn wait_until_up(line: &mut Line, pane: u32) -> Result<(), String> {
    let started = Instant::now();
    let mut watch = Watch::new(true);
    loop {
        let panes = panes_of(line)?;
        let info = panes.iter().find(|info| info.id == pane).ok_or("the pane is gone")?;
        if let Some(code) = info.exited {
            return Err(format!("the program ended before it came up ({code})"));
        }
        if !procinfo::is_shell(&info.process)
            && let Reply::Text { text, .. } = line.call(&Request::Read { pane, lines: 0, marked: false }).map_err(io)?
                && watch.still(text, Instant::now(), SETTLE) {
                    return Ok(());
                }
        if started.elapsed() >= COMING_UP {
            return Err("the program did not come up (is it installed?)".into());
        }
        std::thread::sleep(POLL);
    }
}

/// What is typed to start an agent from the words of the command. One word is
/// the command line itself (`"claude --resume"`, or `"cd src && codex"`); several are
/// a program and what it is given, and each is quoted for the shell where it
/// has to be (`claude --allowedTools "Bash(ls:*)" "fix the build"`).
fn command_line(words: &[String]) -> String {
    match words {
        [one] => one.clone(),
        several => several.iter().map(|word| quoted(word)).collect::<Vec<_>>().join(" "),
    }
}

/// A word as the shell takes it: as it is if it is plain, else in quotes.
fn quoted(word: &str) -> String {
    let plain = |ch: char| ch.is_ascii_alphanumeric() || "_@%+=:,./-".contains(ch);
    let tilde = word.strip_prefix("~/").unwrap_or(word);
    if !word.is_empty() && tilde.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

fn agent_start(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--wait"], &["--name", "--cwd", "--prompt", "--timeout"])?;
    if args.words.is_empty() {
        return Err("which agent? (cursio agent start claude)".into());
    }
    let command = command_line(&args.words);
    let timeout = args.number(&["--timeout"])?.map(Duration::from_secs_f64);
    let mut line = connect(true)?;
    let pane = launch(
        &mut line,
        Launch {
            cwd: args.option(&["--cwd"]).map(str::to_string).or_else(here),
            name: args.option(&["--name"]).map(str::to_string),
            input: Some(format!("{command}\r")),
        },
    )?;
    println!("{pane}");
    let Some(prompt) = args.option(&["--prompt"]) else {
        return Ok(0);
    };
    wait_until_up(&mut line, pane)?;
    prompt_agent(&mut line, pane, prompt, args.flag(&["--wait"]), timeout)
}

fn agent_prompt(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--wait"], &["--timeout"])?;
    let mut words = args.words.iter();
    let pane = words.next();
    let text: Vec<&str> = words.map(String::as_str).collect();
    let text = if text == ["-"] {
        let mut piped = String::new();
        std::io::stdin().read_to_string(&mut piped).map_err(|error| error.to_string())?;
        piped.trim_end_matches('\n').to_string()
    } else {
        text.join(" ")
    };
    if text.is_empty() {
        return Err("what is the agent to do? (cursio agent prompt PANE TEXT...)".into());
    }
    let timeout = args.number(&["--timeout"])?.map(Duration::from_secs_f64);
    let mut line = connect(false)?;
    let pane = target(&mut line, pane)?;
    prompt_agent(&mut line, pane, &text, args.flag(&["--wait"]), timeout)
}

/// What a menu on the screen asks, in a line.
fn asked(menu: &menu::Menu) -> String {
    let options: Vec<String> =
        menu.options.iter().enumerate().map(|(at, option)| format!("{}. {}", at + 1, clip(option, 48))).collect();
    let question = menu.question.as_deref().map_or("to choose".to_string(), |question| format!("\"{}\"", clip(question, 120)));
    format!("{question} [{}]", options.join(" | "))
}

/// Gives an agent work, and with `wait` waits until it has done it, or wants
/// something.
fn prompt_agent(line: &mut Line, pane: u32, text: &str, wait: bool, timeout: Option<Duration>) -> Done {
    // What the agent said before is not what it says about this.
    let before = panes_of(line)?
        .iter()
        .find(|info| info.id == pane)
        .and_then(|info| info.status.as_ref().map(|status| status.serial))
        .unwrap_or(0);
    let baseline = match line.call(&Request::Read { pane, lines: 0, marked: true }).map_err(io)? {
        Reply::Text { text, .. } => Some(text),
        _ => None,
    };
    // Something is being asked on the screen (a permission, "do you trust this
    // folder", a notice of an update): the text typed now would answer it, and
    // its Enter would choose what the cursor is on. That is not giving a task.
    if let Some(menu) = baseline.as_deref().and_then(menu::find) {
        return Err(format!(
            "the agent is asking {}; answer that first (`cursio keys {pane} ...`), and then give it the task",
            asked(&menu)
        ));
    }
    // What is new on the screen later is told from this, and is without marks.
    let baseline = baseline.map(|text| menu::plain(&text));
    say(line, pane, text, true)?;
    if !wait {
        return Ok(0);
    }
    let wait = Wait { goal: Goal::Settled, after: before, timeout, fall_back: true, baseline };
    report(line, pane, &wait)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::PaneStatus;

    fn pane(id: u32, name: Option<&str>, process: &str) -> PaneInfo {
        PaneInfo {
            id,
            pid: 100 + id,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: process.to_string(),
            cwd: Some("/tmp/project".into()),
            title: None,
            exited: None,
            status: None,
            name: name.map(str::to_string),
            ports: Vec::new(),
        }
    }

    fn said(state: AgentState, serial: u64, message: Option<&str>) -> Option<PaneStatus> {
        Some(PaneStatus {
            state,
            message: message.map(str::to_string),
            serial,
            task: None,
            activity: None,
            agent: None,
            subagents: Vec::new(),
            session: None,
        })
    }

    #[test]
    fn what_a_menu_asks_is_said_in_a_line() {
        let menu = menu::find("  Update available · 0.160.1 → 9.9.9\n  Release notes: x\n\n› 1. Update now\n  2. Skip\n\n  enter continue · esc skip\n")
            .expect("a menu");
        assert_eq!(asked(&menu), "\"Update available · 0.160.1 → 9.9.9\" [1. Update now | 2. Skip]");
        let long = menu::Menu {
            kind: menu::Kind::YesNo,
            question: None,
            options: vec!["Yes".into(), "x".repeat(100)],
            cursor: None,
            more: false,
        };
        let said = asked(&long);
        assert!(said.starts_with("to choose [1. Yes | 2. xxxx") && said.ends_with("\u{2026}]"), "{said}");
    }

    #[test]
    fn the_words_of_a_command_are_quoted_for_the_shell_when_there_are_several() {
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        // One word is a command line, as it is.
        assert_eq!(command_line(&words(&["claude --resume"])), "claude --resume");
        assert_eq!(command_line(&words(&["cd src && codex"])), "cd src && codex");
        // Several are a program and what it is given.
        assert_eq!(command_line(&words(&["claude", "--resume"])), "claude --resume");
        assert_eq!(command_line(&words(&["env", "A=b", "/opt/x/bin/agent", "-m", "x.y"])), "env A=b /opt/x/bin/agent -m x.y");
        assert_eq!(command_line(&words(&["claude", "--allowedTools", "Bash(sleep:*)"])), "claude --allowedTools 'Bash(sleep:*)'");
        assert_eq!(command_line(&words(&["claude", "fix the build"])), "claude 'fix the build'");
        assert_eq!(command_line(&words(&["claude", "it's \"x\" $HOME"])), "claude 'it'\\''s \"x\" $HOME'");
        assert_eq!(command_line(&words(&["~/bin/agent", "~x", ""])), "~/bin/agent '~x' ''");
    }

    #[test]
    fn what_is_new_on_a_screen_is_what_the_agent_did() {
        let before = "\n  v18.6.1\n────────\n ❯\n────────\n 0.7%/1M\n";
        let after = "\n  v18.6.1\n────────\n Reply with exactly the word: pong\n pong\n────────\n ❯\n────────\n 0.8%/1M\n";
        assert_eq!(new_on_screen(before, after, 12), ["Reply with exactly the word: pong", "pong", "0.8%/1M"]);
        // Only the last few, and a line that was twice on the screen and is twice is not new.
        assert_eq!(new_on_screen("a\na\n", "a\na\nb\nc\nd\n", 2), ["c", "d"]);
        assert_eq!(new_on_screen("a\n", "a\na\n", 5), ["a"]);
        assert!(new_on_screen("same\n", "same\n", 5).is_empty());
        assert!(new_on_screen("", "╭──╮\n│  │\n╰──╯\n\n", 5).is_empty());
    }

    #[test]
    fn a_menu_is_told_and_chosen_from_by_number_or_by_yes_and_no() {
        let list = menu::find(
            "Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and always\n   3. No\n\n Esc to cancel\n",
        )
        .expect("a list");
        assert_eq!(menu_lines(&list), "Do you want to proceed?\n  > 1. Yes\n    2. Yes, and always\n    3. No");
        assert_eq!(choice_of("2", &list), Ok(2));
        assert_eq!(choice_of(" 3 ", &list), Ok(3));
        assert!(choice_of("4", &list).unwrap_err().contains("3 options"));
        assert!(choice_of("0", &list).is_err());
        // Yes and no are for a question that wants one.
        assert!(choice_of("yes", &list).unwrap_err().contains("not the number"));
        let asked = menu::find("Overwrite the file (yes/no)?\n").expect("a question");
        assert_eq!(choice_of("yes", &asked), Ok(1));
        assert_eq!(choice_of("N", &asked), Ok(2));
        assert_eq!(menu_lines(&asked), "Overwrite the file (yes/no)?\n    1. Yes\n    2. No");

        // The keys that choose are those the rail presses.
        assert_eq!(names_of(&menu::answer(&list, 2)), ["down", "down", "enter"]);
        assert_eq!(names_of(&menu::answer(&list, 0)), ["enter"]);
        assert_eq!(names_of(&menu::answer(&asked, 1)), ["n", "enter"]);
        assert_eq!(names_of(&[menu::Press::Escape, menu::Press::Text("12".into()), menu::Press::Up]), ["esc", "1", "2", "up"]);
        for key in names_of(&menu::answer(&list, 1)) {
            assert!(key_bytes(&key, false).is_some(), "{key}");
        }
    }

    #[test]
    fn an_option_with_a_label_is_pressed_only_on_the_screen_that_has_that_label_there() {
        let run_it = "Run it?\n  > 1. Yes\n    2. No\n";
        let delete_it = "Delete it?\n  > 1. Delete\n    2. Yes\n";
        let press = |screen, option: &str, label| answering(screen, Some(option), label);
        // The option that was picked is where it was: pressed, as it is without a label.
        assert!(matches!(press(run_it, "2", Some("No")), Ok(Answering::Press { at: 2, ref option, ref keys }) if option == "No" && !keys.is_empty()));
        assert_eq!(press(run_it, "2", None), press(run_it, "2", Some("No")));
        // The same number on the question that took its place, a number that is no option there, and no question: nothing is pressed.
        assert_eq!(press(delete_it, "2", Some("No")), Ok(Answering::Another));
        assert_eq!(press(delete_it, "3", Some("No")), Ok(Answering::Another));
        assert_eq!(press("nothing asked\n", "2", Some("No")), Ok(Answering::Nothing));
        // Without a label what is not an option is an error, as it was.
        assert!(press(delete_it, "3", None).is_err());
        // A word that is no number is an error with a label as well.
        assert!(press(run_it, "maybe", Some("No")).is_err());
        // The label is told apart by every character: words that only begin the same are another option.
        assert_eq!(press(run_it, "1", Some("Ye")), Ok(Answering::Another));
        // The option is read as `--label` and the words, wherever it is said, and what a Cursio from before knows nothing of is refused.
        let read = |items: &[&str]| Args::read(&args(items), &[], &["--label"]);
        let parsed = read(&["--label", "-1 more", "7", "2"]).unwrap();
        assert_eq!((parsed.option(&["--label"]), parsed.words.as_slice()), (Some("-1 more"), ["7".to_string(), "2".to_string()].as_slice()));
        assert_eq!(Args::read(&args(&["--label", "No", "7", "2"]), &[], &[]).err().as_deref(), Some("--label is not an option of this command"));
    }

    #[test]
    fn keys_are_what_a_terminal_sends() {
        let plain = |name: &str| key_bytes(name, false).unwrap();
        assert_eq!(plain("enter"), b"\r");
        assert_eq!(plain("Esc"), b"\x1b");
        assert_eq!(plain("tab"), b"\t");
        assert_eq!(plain("shift-tab"), b"\x1b[Z");
        assert_eq!(plain("backspace"), [0x7f]);
        assert_eq!(plain("up"), b"\x1b[A");
        assert_eq!(key_bytes("up", true).unwrap(), b"\x1bOA");
        assert_eq!(plain("delete"), b"\x1b[3~");
        assert_eq!(plain("f1"), b"\x1bOP");
        assert_eq!(plain("f5"), b"\x1b[15~");
        assert_eq!(plain("ctrl-c"), [3]);
        assert_eq!(plain("Ctrl-D"), [4]);
        assert_eq!(plain("ctrl-["), [0x1b]);
        assert_eq!(plain("ctrl-space"), [0]);
        assert_eq!(plain("alt-x"), b"\x1bx");
        assert_eq!(plain("alt-enter"), b"\x1b\r");
        assert_eq!(plain("alt-up"), b"\x1b\x1b[A");
        // A character is itself, and keeps its case.
        assert_eq!(plain("y"), b"y");
        assert_eq!(plain("Y"), b"Y");
        assert_eq!(plain("1"), b"1");
        assert_eq!(plain("\u{44b}"), "\u{44b}".as_bytes());
        // A word that is not a key is not typed letter by letter.
        assert_eq!(key_bytes("yes", false), None);
        assert_eq!(key_bytes("ctrl-", false), None);
        assert_eq!(key_bytes("ctrl-1", false), None);
        assert_eq!(key_bytes("", false), None);
    }

    #[test]
    fn a_pane_is_found_by_its_number_or_its_name() {
        let panes = vec![
            pane(1, None, "zsh"),
            pane(2, Some("builder"), "claude"),
            pane(1 << 20, Some("reviewer"), "codex"),
            pane((1 << 20) + 1, Some("review-bot"), "codex"),
        ];
        assert_eq!(find(&panes, "1").unwrap().id, 1);
        assert_eq!(find(&panes, "builder").unwrap().id, 2);
        assert_eq!(find(&panes, "BUILDER").unwrap().id, 2);
        // Where the beginning is enough, and where it is not.
        assert_eq!(find(&panes, "bui").unwrap().id, 2);
        assert!(find(&panes, "rev").unwrap_err().contains("could be any of"));
        // An exact name wins over a longer one that starts the same.
        assert_eq!(find(&panes, "reviewer").unwrap().id, 1 << 20);
        assert!(find(&panes, "9").unwrap_err().contains("no pane 9"));
        assert!(find(&panes, "nobody").unwrap_err().contains("no pane is called"));
        assert!(find(&panes, "").is_err());
    }

    #[test]
    fn the_table_shows_what_matters_and_marks_this_pane() {
        let mut working = pane(2, Some("builder"), "claude");
        working.status = said(AgentState::Working, 3, Some("Ran cargo test"));
        let mut ended = pane(3, None, "zsh");
        ended.exited = Some(1);
        let text = table(&[pane(1, None, "zsh"), working, ended], Some(2));
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("PANE"), "{text}");
        assert!(lines[1].contains("zsh") && lines[1].contains("-"), "{text}");
        assert!(lines[2].starts_with("*2"), "{text}");
        assert!(lines[2].contains("builder") && lines[2].contains("claude") && lines[2].contains("working"));
        assert!(lines[2].contains("Ran cargo test"), "{text}");
        assert!(lines[3].contains("exited 1"), "{text}");
        // The columns line up, and nothing trails.
        assert!(lines.iter().all(|line| !line.ends_with(' ')));
        let folder = lines.iter().map(|line| line.find("/tmp/project")).collect::<Vec<_>>();
        assert_eq!(folder[1], folder[2]);
        assert_eq!(table(&[], None), "no panes\n");
    }

    #[test]
    fn the_json_has_one_object_for_every_pane() {
        let mut working = pane(2, Some("builder"), "claude");
        working.status = Some(PaneStatus {
            state: AgentState::Waiting,
            message: Some("needs a permission".into()),
            serial: 4,
            task: Some("fix the build".into()),
            activity: Some("Ran cargo test".into()),
            agent: Some("Gemini".into()),
            subagents: vec![crate::wire::Subagent {
                id: "a1".into(),
                name: "Explore".into(),
                task: None,
                activity: Some("Read main.rs".into()),
                done: false,
            }],
            session: Some("0b1c-22".into()),
        });
        let value = json(&[pane(1, None, "zsh"), working]);
        assert_eq!(value[0]["subagents"], json!([]));
        assert_eq!(value[1]["subagents"][0]["name"], "Explore");
        assert_eq!(value[1]["subagents"][0]["activity"], "Read main.rs");
        assert_eq!(value[1]["subagents"][0]["done"], false);
        assert_eq!(value[0]["pane"], 1);
        assert_eq!(value[0]["state"], Value::Null);
        assert_eq!(value[1]["name"], "builder");
        assert_eq!(value[1]["agent"], "Gemini");
        assert_eq!(value[0]["agent"], Value::Null);
        assert_eq!(value[1]["session"], "0b1c-22");
        assert_eq!(value[0]["session"], Value::Null);
        assert_eq!(value[1]["state"], "waiting");
        assert_eq!(value[1]["task"], "fix the build");
        assert_eq!(value[1]["message"], "needs a permission");
    }

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn options_are_read_before_the_words_and_never_after_dashes() {
        let read = Args::read(
            &args(&["builder", "--no-enter", "--name=x", "--cwd", "/tmp", "go", "-"]),
            &["--no-enter"],
            &["--name", "--cwd"],
        )
        .unwrap();
        assert_eq!(read.words, ["builder", "go", "-"]);
        assert!(read.flag(&["--no-enter"]));
        assert_eq!(read.option(&["--name"]), Some("x"));
        assert_eq!(read.option(&["--cwd"]), Some("/tmp"));

        // After `--` an option is only a word.
        let read = Args::read(&args(&["builder", "--", "--no-enter", "-n"]), &["--no-enter"], &[]).unwrap();
        assert_eq!(read.words, ["builder", "--no-enter", "-n"]);
        assert!(!read.flag(&["--no-enter"]));

        // A negative number is a word; an option nobody knows is a mistake.
        let read = Args::read(&args(&["-5"]), &[], &[]).unwrap();
        assert_eq!(read.words, ["-5"]);
        assert!(Args::read(&args(&["--nope"]), &[], &[]).is_err());
        assert!(Args::read(&args(&["--name"]), &[], &["--name"]).unwrap_err().contains("wants a value"));
        // The last of an option given twice counts.
        let read = Args::read(&args(&["--name", "a", "--name", "b"]), &[], &["--name"]).unwrap();
        assert_eq!(read.option(&["--name"]), Some("b"));
        assert_eq!(read.number(&["--name"]).unwrap_err(), "--name wants a number, not b");
        let read = Args::read(&args(&["-n", "2.5"]), &[], &["-n"]).unwrap();
        assert_eq!(read.number(&["-n"]).unwrap(), Some(2.5));
    }

    #[test]
    fn the_machine_is_taken_out_wherever_it_is_but_after_dashes() {
        let words = |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<String>>();
        assert_eq!(
            take_machine(&words(&["--machine", "devbox", "3"])).unwrap(),
            (Some("devbox".to_string()), words(&["3"]))
        );
        assert_eq!(
            take_machine(&words(&["3", "--machine=devbox", "hi"])).unwrap(),
            (Some("devbox".to_string()), words(&["3", "hi"]))
        );
        assert_eq!(take_machine(&words(&["3", "hi"])).unwrap(), (None, words(&["3", "hi"])));
        // After `--` it is text, like everything.
        assert_eq!(
            take_machine(&words(&["3", "--", "--machine", "x"])).unwrap(),
            (None, words(&["3", "--", "--machine", "x"]))
        );
        assert!(take_machine(&words(&["3", "--machine"])).is_err());
    }

    #[test]
    fn a_machine_is_found_by_its_name_however_it_is_written() {
        let config = Config::parse("[[machine]]\nname = \"DevBox\"\nhost = \"me@devbox\"").unwrap();
        assert_eq!(find_machine(&config, " devbox ").unwrap().host, "me@devbox");
        let error = find_machine(&config, "other").unwrap_err();
        assert!(error.contains("other") && error.contains("DevBox"), "{error}");
        let error = find_machine(&Config::default(), "x").unwrap_err();
        assert!(error.contains("none is set up"), "{error}");
    }

    #[test]
    fn goals_have_the_words_people_use() {
        assert_eq!(Goal::parse("done"), Some(Goal::State(AgentState::Done)));
        assert_eq!(Goal::parse("idle"), Some(Goal::State(AgentState::Done)));
        assert_eq!(Goal::parse("Waiting"), Some(Goal::State(AgentState::Waiting)));
        assert_eq!(Goal::parse("working"), Some(Goal::State(AgentState::Working)));
        assert_eq!(Goal::parse("exit"), Some(Goal::Exit));
        assert_eq!(Goal::parse("quiet"), Some(Goal::Quiet));
        assert_eq!(Goal::parse("settled"), Some(Goal::Settled));
        assert_eq!(Goal::parse("sleepy"), None);
    }

    #[test]
    fn only_what_was_said_after_counts() {
        let mut info = pane(1, None, "claude");
        // Nothing said: nothing to settle.
        assert!(!reached(Goal::Settled, &info, 0));
        info.status = said(AgentState::Working, 5, None);
        assert!(!reached(Goal::Settled, &info, 0));
        assert!(reached(Goal::State(AgentState::Working), &info, 0));
        info.status = said(AgentState::Done, 6, Some("all done"));
        assert!(reached(Goal::Settled, &info, 5));
        assert!(reached(Goal::State(AgentState::Done), &info, 5));
        // The same word, but said before the prompt was given.
        assert!(!reached(Goal::Settled, &info, 6));
        assert!(!reached(Goal::State(AgentState::Done), &info, 9));
        // Waiting and failing settle it too; the wanted word must be the one.
        info.status = said(AgentState::Waiting, 7, None);
        assert!(reached(Goal::Settled, &info, 6));
        assert!(!reached(Goal::State(AgentState::Done), &info, 6));
        info.status = said(AgentState::Error, 8, Some("out of tokens"));
        assert!(reached(Goal::Settled, &info, 6));
        // A program that ended is as settled as it gets.
        info.status = None;
        info.exited = Some(0);
        assert!(reached(Goal::Settled, &info, 99));
        assert!(reached(Goal::Exit, &info, 99));
        // The screen is judged elsewhere.
        assert!(!reached(Goal::Quiet, &info, 0));
    }

    #[test]
    fn a_screen_is_still_when_it_changed_and_then_stopped() {
        let start = Instant::now();
        let quiet = Duration::from_secs(5);
        let mut watch = Watch::new(false);
        // Never having changed is not being done: the first look is only a look.
        assert!(!watch.still("a".into(), start, quiet));
        assert!(!watch.still("a".into(), start + Duration::from_secs(60), quiet));
        // A change, and then silence for long enough.
        assert!(!watch.still("b".into(), start + Duration::from_secs(61), quiet));
        assert!(!watch.still("b".into(), start + Duration::from_secs(64), quiet));
        assert!(watch.still("b".into(), start + Duration::from_secs(66), quiet));
        // Moving again starts the count anew.
        assert!(!watch.still("c".into(), start + Duration::from_secs(67), quiet));
        assert!(!watch.still("c".into(), start + Duration::from_secs(70), quiet));
    }

    #[test]
    fn a_screen_that_was_drawn_before_it_was_first_looked_at_is_still_after_a_while() {
        let start = Instant::now();
        let quiet = Duration::from_millis(1500);
        let mut watch = Watch::new(true);
        assert!(!watch.still("banner".into(), start, quiet));
        assert!(!watch.still("banner".into(), start + Duration::from_millis(1000), quiet));
        assert!(watch.still("banner".into(), start + Duration::from_millis(1600), quiet));
    }

    #[test]
    fn words_are_clipped_to_one_line() {
        assert_eq!(clip("a  b\n c", 20), "a b c");
        assert_eq!(clip("abcdefghij", 5), "abcd\u{2026}");
        assert_eq!(clip("", 5), "");
        let mut info = pane(1, None, "claude");
        info.status = said(AgentState::Done, 1, Some("Fixed it\nand more"));
        assert_eq!(describe(&info), "done: Fixed it and more");
        info.exited = Some(2);
        assert_eq!(describe(&info), "exited 2");
    }
}
