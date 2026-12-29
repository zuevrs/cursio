//! Telling agents that Cursio has tools for them: `cursio mcp install`.
//!
//! An agent that speaks the Model Context Protocol keeps a list of the tool
//! servers it starts. Cursio is put on that list the way the agent itself would
//! put it, by running the agent's own command for it (`claude mcp add`,
//! `codex mcp add`, `pi mcp add`), so that what is written, and where, is its
//! business and stays right when it changes. An agent that has no command for
//! it (omp, OpenCode) has the entry written in its file, which is kept as it was
//! beside the new one. Only what is Cursio's is touched.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::agents;
use crate::graphemes;
use crate::install::{self, Wrote};
use crate::mcp::Options;
use crate::vendors::McpConfigShape;

/// What Cursio is called on an agent's list.
pub const NAME: &str = "cursio";

/// What the setting that gives the threads Cursio runs Cursio's tools is called, wherever a person reads it: the first row of the list on
/// the Tools page (its switch is the one for it), its place in the search, and the line of `cursio mcp config` that sends a reader to
/// it. One word for one thing: a place that says it differently is a place a person cannot find the switch from (the second audit,
/// `P2-8`). The calm Tools page (build6_settings_pages2) names it after what it is a row of, the Threads in Cursio, since the row stands
/// among the agents and has no "Tools for" heading over it.
pub const TOOLS_FOR_THREADS: &str = tr_const!("Threads in Cursio");

/// What `cursio mcp config` says last: a Thread that Cursio runs needs none of the lists above.
pub fn about_threads() -> String {
    format!(
        "\nA Thread that Cursio runs (`cursio acp`) needs none of this: `cursio acp --tools read|panes|all -- AGENT`, or the Tools\n\
         settings' \"{TOOLS_FOR_THREADS}\" switch, gives the Thread these tools for that Thread alone."
    )
}

crate::vendors::views::card_view! {
    /// The agents that can have Cursio's tools put on their list of servers: every card that says so (`VendorSpec::mcp_install`).
    Agent { Claude, Codex, Cursor, Omp, Pi, OpenCode }
}

/// What pi is told Cursio's tools are, for it to say when it has to choose among tools.
fn about(serve: &[String]) -> String {
    let can = Options::parse(serve).map(|options| options.can()).unwrap_or_else(|_| "use Cursio's tools".to_string());
    format!("Cursio's tools: {can}")
}

impl TryFrom<crate::vendors::VendorId> for Agent {
    type Error = ();

    fn try_from(vendor: crate::vendors::VendorId) -> Result<Self, Self::Error> {
        if vendor.spec().mcp_install { Ok(Agent(vendor)) } else { Err(()) }
    }
}

/// The order `cursio mcp` names its agents in, by key; a card that is not named stands after these, in the order of the registry.
const ORDER: &[&str] = &["claude", "codex", "cursor", "omp", "pi", "opencode"];

static LIST: crate::vendors::views::Derived<Agent> = crate::vendors::views::Derived::new();

static EVERY: crate::vendors::views::Derived<crate::vendors::VendorId> = crate::vendors::views::Derived::new();

/// Every card a person can run, in the one order of the Tools page: the six that were given tools first in the order `cursio mcp` names them, then
/// the rest in the order of the registry. An agent that `Agent::all()` does not hold stands in it too, so that the page has a row for every agent
/// and says why that one has no step, and one more card is one more row with no edit but its own.
pub fn every_card() -> &'static [crate::vendors::VendorId] {
    EVERY.get(|cards| crate::vendors::views::ordered(cards, ORDER, |_| true, |vendor| vendor))
}

/// Why Cursio does not put its tools on an agent's own list, as the agent's card shows it, for the row of the Tools page that has to say so
/// in words a person can use. Read from what the card says of the list and not from the agent's name, so that a card that learns a way in
/// (`mcp_install` true) is no longer one of these with no edit here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apart {
    /// The card names no file for the list, so Cursio has none to read back or to write.
    NoPlace,
    /// The card names the file, and nothing that Cursio runs or writes for it has been shown to work.
    NoWay,
}

/// Why `vendor` is not an agent that Cursio puts tools on (`Agent::try_from` says no), or none for one that is.
pub fn apart(vendor: crate::vendors::VendorId) -> Option<Apart> {
    let spec = vendor.spec();
    if spec.mcp_install {
        return None;
    }
    Some(if spec.mcp_shape.is_some() && spec.mcp_config_rel.is_some() { Apart::NoWay } else { Apart::NoPlace })
}

impl Agent {
    /// Every agent that can have Cursio's tools put on its list (`VendorSpec::mcp_install`), in the order `cursio mcp` names them.
    pub fn all() -> &'static [Agent] {
        LIST.get(|cards| crate::vendors::views::ordered(cards, ORDER, |card| card.mcp_install, Agent))
    }

    pub fn word(self) -> &'static str {
        self.spec().tui_binary
    }

    pub fn title(self) -> &'static str {
        self.spec().display_name
    }

    fn parse(word: &str) -> Option<Agent> {
        let vendor = crate::vendors::by_key(word)?;
        Agent::try_from(vendor).ok().filter(|agent| agent.word() == word || word == "cursor")
    }

    /// The commands of the agent that take Cursio off its list, and put it on:
    /// for every user of the computer, not only for a folder. An agent that has
    /// no such command has none here: its file is written (`entry`).
    pub fn commands(self, exe: &Path, serve: &[String]) -> Option<(Vec<String>, Vec<String>)> {
        let cli = self.spec().mcp_cli_setup?;
        let words = |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<_>>();
        let mut add = words(cli.add_prefix);
        // Over 30 tools are too many to put before the model on every turn:
        // pi finds them when it needs them.
        if cli.deferred_description {
            add.push(about(serve));
            add.push("--".to_string());
        }
        add.push(exe.display().to_string());
        add.push("mcp".to_string());
        add.extend(serve.iter().cloned());
        let remove = words(cli.remove_args);
        Some((remove, add))
    }

    /// The word of the agent's file that has the list of its tool servers in it.
    fn key(self) -> &'static str {
        self.spec().mcp_top_key()
    }

    /// What is written in the list of an agent that has no command for it.
    pub fn entry(self, exe: &Path, serve: &[String]) -> Option<Value> {
        let spec = self.spec();
        if spec.mcp_cli_setup.is_some() {
            return None;
        }
        let mut command = vec![exe.display().to_string(), "mcp".to_string()];
        command.extend(serve.iter().cloned());
        match spec.mcp_shape? {
            McpConfigShape::StandardMcpServers { .. } if spec.mcp_entry_has_type => {
                Some(json!({ "type": "stdio", "command": command[0], "args": command[1..] }))
            }
            // What its file says of any program it starts: the program, and what it is given.
            McpConfigShape::StandardMcpServers { .. } => {
                Some(json!({ "command": command[0], "args": command[1..] }))
            }
            McpConfigShape::OpenCodeMcp => Some(json!({ "type": "local", "command": command, "enabled": true })),
            McpConfigShape::CodexToml => None,
            // The same two words, written as lines of YAML (`yaml_mcp.rs`).
            McpConfigShape::YamlMcpServers => Some(json!({ "command": command[0], "args": command[1..] })),
        }
    }
}

#[cfg(any(test, test_support))]
fn omp_folder_in(home: &Path, agent_dir: Option<std::ffi::OsString>, config_dir: Option<std::ffi::OsString>) -> PathBuf {
    crate::vendors::omp::omp_folder_in(home, agent_dir, config_dir)
}

/// The file of OpenCode's settings in its folder: the one that is there (it may
/// have comments in it, and be called `.jsonc`), or else the one it would be.
#[cfg(any(test, test_support))]
fn opencode_file(folder: &Path) -> PathBuf {
    crate::vendors::opencode::SPEC
        .mcp_file_in_folder(folder)
        .unwrap_or_else(|| folder.join("opencode.json"))
}

/// Where the agent keeps the list of its tool servers.
pub fn list_of(agent: Agent) -> PathBuf {
    agent.spec().current_mcp_file().unwrap_or_default()
}

/// What a `.jsonc` file says: the text without its comments, and without the
/// commas left before a closing bracket. What is in a string is left as it is
/// (a `//` is in every URL). What goes is left as spaces of its own length in
/// bytes, and the line ends of a comment stay, so that every line and every
/// byte of what is left is where it was in the text that was given: the place
/// that a parser names a mistake at is a place in the file.
fn without_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut ix, mut in_string) = (0, false);
    let blank = |out: &mut String, gone: char| {
        if gone == '\n' || gone == '\r' {
            out.push(gone);
        } else {
            out.extend(std::iter::repeat_n(' ', gone.len_utf8()));
        }
    };
    while ix < chars.len() {
        let c = chars[ix];
        let next = chars.get(ix + 1).copied();
        if in_string {
            out.push(c);
            if c == '\\' {
                out.extend(next);
                ix += 1;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if c == '/' && next == Some('/') {
            while ix < chars.len() && chars[ix] != '\n' {
                blank(&mut out, chars[ix]);
                ix += 1;
            }
            continue;
        } else if c == '/' && next == Some('*') {
            let start = ix;
            ix += 2;
            while ix < chars.len() && !(chars[ix] == '*' && chars.get(ix + 1) == Some(&'/')) {
                ix += 1;
            }
            ix = (ix + 2).min(chars.len());
            for &gone in &chars[start..ix] {
                blank(&mut out, gone);
            }
            continue;
        } else if c == ',' {
            let after = chars[ix + 1..].iter().find(|c| !c.is_whitespace());
            // A comment between the comma and the bracket is not seen through here: it is
            // taken out first, below, by going round once more.
            if matches!(after, Some('}') | Some(']')) {
                blank(&mut out, c);
            } else {
                out.push(c);
            }
        } else {
            out.push(c);
        }
        ix += 1;
    }
    out
}

/// JSON as OpenCode reads it, which may have comments in it; and whether it has. A text that is none says where it stops
/// being JSON in the text as it was given: the comments are read past as spaces, so the line and the column of the mistake
/// are the ones in the file (a file that begins with a comment, as the settings of Windows Terminal do, stopped at line 1).
pub fn parse_lenient(text: &str) -> Result<(Value, bool), serde_json::Error> {
    match serde_json::from_str::<Value>(text) {
        Ok(value) => Ok((value, false)),
        Err(_) => {
            // Comments first, so that a comma before one that comes before a bracket is seen.
            let plain = without_comments(&without_comments(text));
            serde_json::from_str::<Value>(&plain).map(|value| (value, true))
        }
    }
}

/// How Cursio is on an agent's list.
#[derive(Debug, PartialEq, Eq)]
pub enum Listed {
    Not,
    Yes { command: String, args: Vec<String> },
    /// The file is there, and is not what it should be.
    Unreadable(String),
}

pub fn listed_in(agent: Agent, path: &Path) -> Listed {
    // Read as the writers of the list read it (`os_fs::read_text`): the mark that a Windows editor puts in front of a file is not part of its JSON, and a list
    // that the install goes into is not one that this says is not JSON.
    let text = match crate::os_fs::read_their_text(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Listed::Not,
        Err(error) => return Listed::Unreadable(crate::io_words::why_at(path, &error)),
    };
    if text.trim().is_empty() {
        return Listed::Not;
    }
    let Some(shape) = agent.spec().mcp_shape else {
        return Listed::Not;
    };
    let (command, args) = match shape {
        McpConfigShape::StandardMcpServers { top_key } => {
            let settings: Value = match serde_json::from_str(&text) {
                Ok(settings) => settings,
                Err(error) => return Listed::Unreadable(format!("is not valid JSON ({})", crate::io_words::json_place(&error))),
            };
            let Some(server) = settings.get(top_key).and_then(|servers| servers.get(NAME)) else {
                return Listed::Not;
            };
            let command = server.get("command").and_then(Value::as_str).unwrap_or_default().to_string();
            let args = server
                .get("args")
                .and_then(Value::as_array)
                .map(|args| args.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            (command, args)
        }
        // OpenCode has the program and its arguments in one list.
        McpConfigShape::OpenCodeMcp => {
            let settings = match parse_lenient(&text) {
                Ok((settings, _)) => settings,
                Err(error) => return Listed::Unreadable(format!("is not valid JSON ({})", crate::io_words::json_place(&error))),
            };
            let Some(server) = settings.get(shape.top_key()).and_then(|servers| servers.get(NAME)) else {
                return Listed::Not;
            };
            let words: Vec<String> = server
                .get("command")
                .and_then(Value::as_array)
                .map(|words| words.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            (words.first().cloned().unwrap_or_default(), words.iter().skip(1).cloned().collect())
        }
        McpConfigShape::CodexToml => {
            let settings = match toml::from_str::<toml::Table>(&text) {
                Ok(settings) => settings,
                Err(error) => return Listed::Unreadable(format!("is not valid TOML ({})", error.message())),
            };
            let Some(server) = settings.get(shape.top_key()).and_then(|servers| servers.get(NAME)) else {
                return Listed::Not;
            };
            let command = server.get("command").and_then(toml::Value::as_str).unwrap_or_default().to_string();
            let args = server
                .get("args")
                .and_then(toml::Value::as_array)
                .map(|args| args.iter().filter_map(toml::Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            (command, args)
        }
        // Read by its lines: Cursio's own block says the program and its arguments, a mapping of the person's own with the name in it is theirs.
        McpConfigShape::YamlMcpServers => match crate::vendors::yaml_mcp::read_entry(&text, NAME) {
            Ok(Some(found)) => found,
            Ok(None) => return Listed::Not,
            Err(why) => return Listed::Unreadable(why),
        },
    };
    Listed::Yes { command, args }
}

pub fn listed(agent: Agent) -> Listed {
    listed_in(agent, &list_of(agent))
}

/// Where an agent's program is, for running its own commands.
fn program_of(agent: Agent) -> Option<PathBuf> {
    program_of_card(agent.id())
}

/// Where the program of any card is: the Tools page asks it of the cards that are not `Agent`s too, for the word `Not installed`.
pub fn program_of_card(vendor: crate::vendors::VendorId) -> Option<PathBuf> {
    agents::find(vendor.spec().tui_binary, &agents::search_dirs())
}

/// What an agent has of Cursio, in words: whether it is there, and whether it
/// is a Cursio that is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Absent,
    Current(Vec<String>),
    /// On the list, but starting something that is not this Cursio.
    Elsewhere { command: String, gone: bool },
    Broken(String),
}

pub fn standing(listed: Listed, exe: &Path) -> Standing {
    match listed {
        Listed::Not => Standing::Absent,
        Listed::Unreadable(why) => Standing::Broken(why),
        Listed::Yes { command, args } => {
            let same = |path: &str| {
                let (a, b) = (Path::new(path), exe);
                a == b || matches!((crate::os_fs::canonical(a), crate::os_fs::canonical(b)), (Ok(a), Ok(b)) if a == b)
            };
            if same(&command) && args.first().map(String::as_str) == Some("mcp") {
                Standing::Current(args[1..].to_vec())
            } else {
                let gone = !Path::new(&command).exists();
                Standing::Elsewhere { command, gone }
            }
        }
    }
}

// ---- the commands -----------------------------------------------------------------------------

struct Asked {
    agents: Vec<Agent>,
    all: bool,
    dry: bool,
    serve: Vec<String>,
}

/// What the tests of the words of `install` read: `read_on` for putting tools on, on the system that the test runs as (never Windows: `win_help::here`).
#[cfg(any(test, test_support))]
fn read(args: &[String]) -> Result<Asked, String> {
    read_on(args, false, crate::win_help::here())
}

/// What `install` and `config` say where the options ask for tools that the system has not (`Options::asks_for_unserved_on`), said before anything is written or printed, for what they would say next is that the tools are on an
/// agent's list. Nothing where they ask for no such tool.
fn refused_on(options: &Options, windows: bool) -> Result<(), String> {
    if options.asks_for_unserved_on(windows) {
        return Err(format!("{}: leave out --screen, --screen-only and the scope `screen` (--all gives every tool that Windows has)", crate::mcp::SCREEN_NOT_SERVED));
    }
    Ok(())
}

/// `read` for the system that `windows` says, and for taking tools off (`remove`) or putting them on. Putting them on is refused where the options ask for tools that the system has not: the words that were asked for are not
/// made into the other tools (`Options::parse_on` keeps them), which would put on a set that is not the one that was asked for, and say that it is done. Taking them off needs no tools, and is let be.
fn read_on(args: &[String], remove: bool, windows: bool) -> Result<Asked, String> {
    let mut agents = Vec::new();
    let mut dry = false;
    let mut serve = Vec::new();
    let mut items = args.iter();
    while let Some(item) = items.next() {
        match item.as_str() {
            "--dry-run" => dry = true,
            "all" => agents.extend(Agent::all().iter().copied()),
            "--profile" => {
                serve.push(item.clone());
                serve.push(items.next().cloned().ok_or("--profile wants a name")?);
            }
            "--screen-only" => {
                serve.push(item.clone());
                serve.push(items.next().cloned().ok_or("--screen-only wants the name of an app")?);
            }
            "--scope" | "--tools" => {
                serve.push(item.clone());
                serve.push(items.next().cloned().ok_or_else(|| format!("{item} wants a scope"))?);
            }
            word if word.starts_with('-') => serve.push(item.clone()),
            word => match Agent::parse(word) {
                Some(agent) => agents.push(agent),
                None => {
                    let names: Vec<&str> = Agent::all().iter().map(|agent| agent.word()).collect();
                    return Err(format!("{word} is not an agent that can have tools ({}, all)", names.join(", ")));
                }
            },
        }
    }
    // What the tools are, as will be started, is told now, not found out when an agent starts it.
    let options = Options::parse_on(&serve, windows)?;
    if !remove {
        refused_on(&options, windows)?;
    }
    let all = agents.is_empty();
    if all {
        agents.extend(Agent::all().iter().copied());
    }
    agents.dedup();
    Ok(Asked { agents, all, dry, serve: options.words() })
}

/// How long an agent's own program has to put Cursio on its list or take it off. It writes one entry into its own file, so a minute is a long
/// time; a program that is waiting for a question or for the network is ended with everything it started, because the page of tools keeps
/// its rows busy until this comes back. Five seconds in a test: short enough to stand in for a program that never ends, and what a test that is not about
/// the wait asks to be longer (`be_patient_for`): a machine that is at its limit starts a batch file later than that, and the call then says `it did not
/// answer in 5s, and was ended` of a program that was never given the time to begin.
fn patience() -> Duration {
    #[cfg(any(test, test_support))]
    {
        AT_LEAST.with(std::cell::Cell::get).max(Duration::from_secs(5))
    }
    #[cfg(not(any(test, test_support)))]
    {
        Duration::from_secs(60)
    }
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// The least that `patience` is for the calls of this thread, that a test asked for (`be_patient_for`); none, until one does.
    static AT_LEAST: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

/// For a test that judges what is said of a program that ends, and not how long a program is waited for: the calls of this thread give a program `at_least` to end in
/// (never less than the five seconds of a test), until the value that is given back is dropped. A call that another thread makes is not asked to wait more, so the
/// closure that a test hands to a thread of its own asks for it itself.
#[cfg(any(test, test_support))]
pub fn be_patient_for(at_least: Duration) -> Patient {
    Patient(AT_LEAST.with(|least| least.replace(at_least)))
}

/// What `be_patient_for` gives back: the patience that the thread had, which it has again when this is dropped.
#[cfg(any(test, test_support))]
pub struct Patient(Duration);

#[cfg(any(test, test_support))]
impl Drop for Patient {
    fn drop(&mut self) {
        AT_LEAST.with(|least| least.set(self.0));
    }
}

/// What is kept of what a program said. The one line that is told of a failure is its first; the rest is read and let go, so that a program
/// that says megabytes is not left waiting to say them, and Cursio does not hold them.
const SAID_MOST: usize = 64 * 1024;

/// How many letters the line that is told of a failure has, at the most: a row of the window, and a line of a terminal.
const LINE_MOST: usize = 240;

/// The first line with something in it of what a program said, for a row of the window and a line of a terminal: the secrets taken out
/// (what a program says when it fails may repeat a line of the file it could not read), the controls gone (an escape would be run by
/// the terminal that shows it), cut at a whole cluster with an ellipsis.
fn first_line(bytes: &[u8]) -> String {
    let text = crate::report::redact(crate::acp::program_text(bytes).trim());
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let spaced: String = line.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    let line = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if graphemes::head(&line, LINE_MOST).len() == line.len() {
        return line;
    }
    let mut cut = graphemes::head(&line, LINE_MOST - 1).trim_end().to_string();
    cut.push('\u{2026}');
    cut
}

/// The one line of warning that a program said and still came out well, for a quiet line under the result (b3217, b3233): the first line that it said on its error stream, and where it said none
/// there, the first on the other that begins with the word `warning` (any case, a mark or a bracket before it is no matter). A confirmation is no warning, and a program that said nothing has
/// none. It is made as the line of a failure is (`first_line`): the secrets out of it, the controls gone, cut at a whole cluster.
fn warning_of(out: &[u8], err: &[u8]) -> String {
    let said = crate::acp::program_text(out);
    let warns: Vec<&str> = said.lines().filter(|line| line.trim_start_matches(|letter: char| !letter.is_alphanumeric()).to_ascii_lowercase().starts_with("warn")).collect();
    [first_line(err), first_line(warns.join("\n").as_bytes())].into_iter().find(|line| !line.is_empty()).unwrap_or_default()
}

/// Runs a command of an agent's, and says how it came out. The program has no terminal to ask a person on (it leads a session of its own, as
/// git does) and nothing to read, and it has `patience()` to end in: past that, it and what it started are ended. A failure is told in one
/// line, the program's own words where it has any.
pub fn run(program: &Path, words: &[String]) -> Result<String, String> {
    heard(program, words).map(|heard| heard.said)
}

/// What a program that came out well said: its words, which `run` gives, and the warning in them, where there was one (`warning_of`).
struct Heard {
    said: String,
    warning: String,
}

/// `run`, with the warning that a program that came out well said kept beside its words, for the caller that tells it (`change_one`).
fn heard(program: &Path, words: &[String]) -> Result<Heard, String> {
    let mut command = crate::os_exec::command(program);
    command.args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::gitops::lead_group(&mut command);
    let deadline = Instant::now() + patience();
    let mut child = crate::catalogue::spawn_until(&mut command, deadline)
        .map_err(|error| crate::io_words::not_started(program.display(), &error))?;
    let (out, err) = (crate::gitops::drain(child.stdout.take(), SAID_MOST), crate::gitops::drain(child.stderr.take(), SAID_MOST));
    let status = loop {
        out.poll_once();
        err.poll_once();
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                crate::gitops::end_group(&mut child);
                return Err(format!("it did not answer in {}, and was ended", crate::elapsed::span(patience().as_secs())));
            }
        }
    };
    let until = Instant::now() + crate::gitops::GRACE;
    let (out, err) = (out.take(until), err.take(until));
    if status.success() {
        return Ok(Heard { said: crate::acp::program_text(&out.bytes).trim().to_string(), warning: warning_of(&out.bytes, &err.bytes) });
    }
    let why = [first_line(&err.bytes), first_line(&out.bytes)].into_iter().find(|why| !why.is_empty());
    Err(why.unwrap_or_else(|| format!("it failed ({})", status.code().unwrap_or(-1))))
}

fn shown(words: &[String]) -> String {
    words
        .iter()
        .map(|word| {
            if word.is_empty() || word.contains([' ', '"', '\'', '\\']) {
                format!("'{}'", word.replace('\'', "'\\''"))
            } else {
                word.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Puts Cursio on the list of an agent that has no command for it, or takes it
/// off, by writing its file: the rest of the file is as it was, and the file
/// as it was before Cursio first changed it is kept beside the new one, and
/// stays there through every change after (`install::rewrite_keeping_first`: a copy
/// made again at each change was the file with Cursio's own entry in it by the
/// second, and a JSON file that is written again whole has lost its mark, its
/// tabs and its line ends by then).
pub fn write_entry(agent: Agent, file: &Path, entry: Option<Value>) -> Result<Wrote, String> {
    // A file of YAML is not written again whole: Cursio's entry is one block of lines in it, and every other byte stays (`yaml_mcp.rs`).
    if agent.spec().mcp_shape == Some(McpConfigShape::YamlMcpServers) {
        return install::rewrite_keeping_first(file, |before| match &entry {
            Some(entry) => crate::vendors::yaml_mcp::put_entry(before, NAME, entry),
            None => crate::vendors::yaml_mcp::take_entry(before),
        });
    }
    let key = agent.key();
    install::rewrite_keeping_first(file, |before| {
        let mut root: Value = match before.map(str::trim).filter(|text| !text.is_empty()) {
            None => json!({}),
            Some(text) => match parse_lenient(text) {
                Ok((root, false)) => root,
                // Written again, it would have none: they are the person's.
                Ok((_, true)) => {
                    return Err("has comments in it (or a comma after its last item), which would be lost if Cursio wrote the file \
                                again: put the entry in by hand, or take it out (`cursio mcp config` says what it is)"
                        .to_string());
                }
                Err(error) => {
                    let place = crate::io_words::json_place(&error);
                    return Err(format!("is not valid JSON ({place}); `cursio mcp config` says what to put in it by hand"));
                }
            },
        };
        let Some(object) = root.as_object_mut() else {
            return Err("is not a JSON object".to_string());
        };
        match entry {
            Some(entry) => {
                let servers = object.entry(key).or_insert_with(|| json!({}));
                let Some(servers) = servers.as_object_mut() else {
                    return Err(format!("has a `{key}` that is not an object"));
                };
                if servers.get(NAME) == Some(&entry) {
                    return Ok(None);
                }
                servers.insert(NAME.to_string(), entry);
            }
            None => {
                let Some(servers) = object.get_mut(key).and_then(Value::as_object_mut) else {
                    return Ok(None);
                };
                if servers.shift_remove(NAME).is_none() {
                    return Ok(None);
                }
            }
        }
        let mut text = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;
        text.push('\n');
        Ok(Some(text))
    })
}

/// One thing said of an agent while Cursio's tools are put on its list or
/// taken off it: the words, and whether it is a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub bad: bool,
}

impl Line {
    fn said(text: String) -> Line {
        Line { text, bad: false }
    }

    pub fn failed(text: String) -> Line {
        Line { text, bad: true }
    }
}

/// `cursio mcp install` and `uninstall`: the second says `remove`.
pub fn change(remove: bool, args: &[String]) -> i32 {
    let asked = match read_on(args, remove, crate::win_help::here()) {
        Ok(asked) => asked,
        Err(message) => {
            eprintln!("cursio: mcp: {message}");
            return 2;
        }
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            eprintln!("cursio: mcp: where is cursio? {}", crate::io_words::why(&error));
            return 1;
        }
    };
    let mut failed = false;
    for agent in asked.agents {
        for line in change_one(agent, remove, asked.dry, asked.all, &asked.serve, &exe) {
            if line.bad {
                eprintln!("cursio: mcp: {}", line.text);
                failed = true;
            } else {
                println!("{}", line.text);
            }
        }
    }
    i32::from(failed)
}

/// Puts Cursio's tools on one agent's list, or takes them off, and says what
/// was done, as `cursio mcp install` would. `all` is for when the agent was not
/// asked for by name: one that is not here is then left alone, and not a
/// failure. `serve` is how the tools are to be started (`Options::words`).
pub fn change_one(agent: Agent, remove: bool, dry: bool, all: bool, serve: &[String], exe: &Path) -> Vec<Line> {
    let mut out = Vec::new();
    let Some(program) = program_of(agent) else {
        // Not an error to leave out what is not here, unless it was asked for by name.
        if all {
            out.push(Line::said(format!("{}: not installed here, left alone", agent.title())));
        } else {
            out.push(Line::failed(format!("{} is not installed here", agent.title())));
        }
        return out;
    };
    let shown_serve = serve.iter().map(|word| format!(" {word}")).collect::<String>();
    let Some((take_off, put_on)) = agent.commands(exe, serve) else {
        // No command of its own: its file is written.
        let file = list_of(agent);
        let entry = agent.entry(exe, serve);
        if dry {
            out.push(Line::said(match (&entry, remove) {
                (Some(entry), false) => format!(
                    "{}: in {}, under \"{}\", \"{NAME}\": {entry}",
                    agent.title(),
                    install::shown(&file),
                    agent.key()
                ),
                _ => format!("{}: from {}, \"{NAME}\" taken out of \"{}\"", agent.title(), install::shown(&file), agent.key()),
            }));
            return out;
        }
        match write_entry(agent, &file, if remove { None } else { entry }) {
            Ok(wrote) => {
                let kept = match &wrote {
                    Wrote::Changed { backup: Some(backup) } => {
                        format!("; as it was, it is kept in {}", install::shown(backup))
                    }
                    _ => String::new(),
                };
                out.push(Line::said(match (remove, &wrote) {
                    (true, Wrote::Nothing) => format!("{}: Cursio's tools were not on its list", agent.title()),
                    (true, _) => format!("{}: Cursio's tools are off its list ({}{kept})", agent.title(), install::shown(&file)),
                    (false, Wrote::Nothing) => format!(
                        "{}: Cursio's tools are on its list already ({} mcp{shown_serve})",
                        agent.title(),
                        exe.display()
                    ),
                    (false, _) => format!(
                        "{}: Cursio's tools are on its list ({} mcp{shown_serve}; in {}{kept}); it takes them up the next time it starts",
                        agent.title(),
                        exe.display(),
                        install::shown(&file)
                    ),
                }));
            }
            Err(why) => out.push(Line::failed(format!("{}: {why}", agent.title()))),
        }
        return out;
    };
    if dry {
        let program = program.display().to_string();
        out.push(Line::said(format!("{program} {}", shown(&take_off))));
        if !remove {
            out.push(Line::said(format!("{program} {}", shown(&put_on))));
        }
        return out;
    }
    // What is on the list is taken off first, so that what is put on is what was asked for now.
    let was = !matches!(listed(agent), Listed::Not);
    let off = run(&program, &take_off);
    if remove {
        match off {
            Ok(_) if was => out.push(Line::said(format!("{}: Cursio's tools are off its list", agent.title()))),
            Ok(_) => out.push(Line::said(format!("{}: Cursio's tools were not on its list", agent.title()))),
            Err(_) if !was => out.push(Line::said(format!("{}: Cursio's tools were not on its list", agent.title()))),
            Err(why) => out.push(Line::failed(format!("{}: {why}", agent.title()))),
        }
        return out;
    }
    match heard(&program, &put_on) {
        Ok(heard) => {
            out.push(Line::said(format!(
                "{}: Cursio's tools are on its list ({} mcp{shown_serve}); it takes them up the next time it starts",
                agent.title(),
                exe.display()
            )));
            // A warning that it said where it came out well (a server that the organization turned off is written to the list and not loaded) is shown under the result, as a quiet line, and not lost.
            if !heard.warning.is_empty() {
                out.push(Line::said(format!("{}: {}", agent.title(), heard.warning)));
            }
        }
        Err(why) => out.push(Line::failed(format!("{}: {why}", agent.title()))),
    }
    out
}

/// `cursio mcp status` takes no option and no word: one that is given is said (the old way was to list the agents and say nothing of it, and a name after it
/// read as the one agent that was asked about while all of them were listed).
pub fn status_options_ok(args: &[String]) -> Result<(), String> {
    crate::control::check_options("cursio mcp status", args, &[])?;
    match args.iter().find(|word| word.as_str() != "--") {
        Some(word) => Err(format!("cursio mcp status: {word} is not wanted here (it lists every agent and takes no name: `cursio mcp --help` says what each word takes)")),
        None => Ok(()),
    }
}

/// `cursio mcp status`.
pub fn status() -> i32 {
    let exe = std::env::current_exe().unwrap_or_default();
    for &agent in Agent::all() {
        let file = list_of(agent);
        let installed = program_of(agent).is_some();
        let words = match standing(listed_in(agent, &file), &exe) {
            Standing::Absent if installed => {
                format!("no tools of Cursio  -> cursio mcp install {}", agent.word())
            }
            Standing::Absent => "not installed here".to_string(),
            Standing::Current(serve) if serve.is_empty() => "has Cursio's tools".to_string(),
            Standing::Current(serve) => format!("has Cursio's tools ({})", serve.join(" ")),
            Standing::Elsewhere { command, gone: true } => {
                format!("starts {command} for Cursio's tools, which is not there any more  -> cursio mcp install {}", agent.word())
            }
            Standing::Elsewhere { command, gone: false } => {
                format!("starts {command} for Cursio's tools, not this cursio  -> cursio mcp install {}", agent.word())
            }
            Standing::Broken(why) => format!("{} {why}", file.display()),
        };
        println!("{:<12} {words}", agent.title());
    }
    0
}

/// The options of `cursio mcp config` for the system that `windows` says: the tools that were asked for, or why they are not given (`refused_on`), so that no entry is printed for tools that the system has not.
fn config_options_on(args: &[String], windows: bool) -> Result<Options, String> {
    let options = Options::parse_on(args, windows)?;
    refused_on(&options, windows)?;
    Ok(options)
}

/// `cursio mcp config`: for an agent that is set up by hand.
pub fn config(args: &[String]) -> i32 {
    let options = match config_options_on(args, crate::win_help::here()) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("cursio: mcp: {message}");
            return 2;
        }
    };
    let exe = std::env::current_exe().unwrap_or_default().display().to_string();
    let mut serve = vec!["mcp".to_string()];
    serve.extend(options.words());
    let json = serde_json::json!({ "mcpServers": { NAME: { "command": exe, "args": serve } } });
    println!("For Claude Code (.mcp.json), omp (~/.omp/agent/mcp.json), pi (~/.pi/agent/mcp.json), Cursor (~/.cursor/mcp.json) and most others:\n");
    println!("{}\n", serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("For Codex (~/.codex/config.toml):\n");
    let quoted: Vec<String> = serve.iter().map(|word| format!("{word:?}")).collect();
    println!("[mcp_servers.{NAME}]\ncommand = {exe:?}\nargs = [{}]\n", quoted.join(", "));
    println!("For OpenCode (~/.config/opencode/opencode.json):\n");
    let opencode = Agent::OpenCode.entry(Path::new(&exe), &serve[1..]).unwrap_or_default();
    println!("{}", serde_json::to_string_pretty(&json!({ "mcp": { NAME: opencode } })).unwrap_or_default());
    println!("{}", about_threads());
    0
}

#[cfg(test)]
mod scope_tests;

#[cfg(test)]
mod windows_screen_tests;

#[cfg(test)]
mod status_words_tests;

#[cfg(test)]
mod first_copy_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn words(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cursio-mcp-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn the_five_seconds_of_a_test_are_the_least_and_a_test_that_is_patient_has_more_for_its_own_thread_only() {
        assert_eq!(patience(), Duration::from_secs(5));
        {
            let _patient = be_patient_for(Duration::from_secs(40));
            assert_eq!(patience(), Duration::from_secs(40));
            assert_eq!(std::thread::spawn(patience).join().unwrap(), Duration::from_secs(5), "the other threads are not asked to wait more");
            let _less = be_patient_for(Duration::from_secs(2));
            assert_eq!(patience(), Duration::from_secs(5), "what is asked for that is less than the five does not take them away");
        }
        assert_eq!(patience(), Duration::from_secs(5), "the thread is as it was when the ones that asked are gone");
    }

    #[test]
    fn an_agents_program_that_is_not_there_is_said_so_and_a_list_that_cannot_be_read_says_why() {
        assert_eq!(run(Path::new("/nonexistent/cursio-agent"), &[]), Err("/nonexistent/cursio-agent was not found".to_string()));
        let dir = folder("unread");
        assert_eq!(listed_in(Agent::Claude, &dir), Listed::Unreadable("it is a folder, not a file".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_agent_is_told_in_its_own_words() {
        let exe = Path::new("/opt/cursio/bin/cursio");
        let (off, on) = Agent::Claude.commands(exe, &[]).unwrap();
        assert_eq!(off, words(&["mcp", "remove", "cursio", "--scope", "user"]));
        assert_eq!(on, words(&["mcp", "add", "--scope", "user", "cursio", "--", "/opt/cursio/bin/cursio", "mcp"]));
        let (off, on) = Agent::Codex.commands(exe, &words(&["--read-only", "--profile", "work"])).unwrap();
        assert_eq!(off, words(&["mcp", "remove", "cursio"]));
        assert_eq!(
            on,
            words(&["mcp", "add", "cursio", "--", "/opt/cursio/bin/cursio", "mcp", "--read-only", "--profile", "work"])
        );
        // pi has a command, and tools that it finds when it needs them.
        let (off, on) = Agent::Pi.commands(exe, &words(&["--all"])).unwrap();
        assert_eq!(off, words(&["mcp", "remove", "cursio"]));
        assert_eq!(&on[..6], words(&["mcp", "add", "cursio", "--exposure", "deferred", "--description"]));
        assert_eq!(&on[on.len() - 4..], words(&["--", "/opt/cursio/bin/cursio", "mcp", "--all"]));
        // What it is told the tools are depends on which of them there are.
        assert_eq!(
            on[6],
            "Cursio's tools: run agents in Cursio's panes, use Cursio's browser, see and work any window, read the project's files and git state, and start and archive tasks and commit, push and open pull requests"
        );
        let (_, on) = Agent::Pi.commands(exe, &words(&["--read-only", "--panes"])).unwrap();
        assert_eq!(on[6], "Cursio's tools: read Cursio's panes");
        // omp, OpenCode and Cursor's agent have none: their files are written.
        for agent in [Agent::Omp, Agent::OpenCode, Agent::Cursor] {
            assert_eq!(agent.commands(exe, &[]), None);
        }
        assert_eq!(
            Agent::Cursor.entry(exe, &words(&["--all"])),
            Some(json!({ "command": "/opt/cursio/bin/cursio", "args": ["mcp", "--all"] }))
        );
        // It is called by the name of its program, and by the one people use for it.
        assert_eq!(Agent::parse("cursor-agent"), Some(Agent::Cursor));
        assert_eq!(Agent::parse("cursor"), Some(Agent::Cursor));
        assert_eq!(Agent::parse("agent"), None);
        assert_eq!(
            Agent::Omp.entry(exe, &words(&["--read-only"])),
            Some(json!({ "type": "stdio", "command": "/opt/cursio/bin/cursio", "args": ["mcp", "--read-only"] }))
        );
        assert_eq!(
            Agent::OpenCode.entry(exe, &[]),
            Some(json!({ "type": "local", "command": ["/opt/cursio/bin/cursio", "mcp"], "enabled": true }))
        );
        assert_eq!(Agent::Claude.entry(exe, &[]), None);
    }

    #[test]
    fn where_each_agent_keeps_its_list_is_told() {
        let home = Path::new("/h");
        assert_eq!(omp_folder_in(home, None, None), Path::new("/h/.omp/agent"));
        assert_eq!(omp_folder_in(home, None, Some(".omp-work".into())), Path::new("/h/.omp-work/agent"));
        assert_eq!(omp_folder_in(home, Some("/elsewhere".into()), Some(".x".into())), Path::new("/elsewhere"));
        let dir = folder("opencode-file");
        // None there: the one it would be; one there: that one, whichever it is called.
        assert_eq!(opencode_file(&dir), dir.join("opencode.json"));
        std::fs::write(dir.join("opencode.jsonc"), "{}").unwrap();
        assert_eq!(opencode_file(&dir), dir.join("opencode.jsonc"));
        std::fs::write(dir.join("opencode.json"), "{}").unwrap();
        assert_eq!(opencode_file(&dir), dir.join("opencode.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_omp_pi_and_opencode_have_of_cursio_is_read_from_their_files() {
        let dir = folder("listed-more");
        let file = dir.join("mcp.json");
        for agent in [Agent::Omp, Agent::Pi, Agent::Cursor] {
            let _ = std::fs::remove_file(&file);
            assert_eq!(listed_in(agent, &file), Listed::Not);
            std::fs::write(&file, r#"{ "mcpServers": { "other": { "command": "x" } } }"#).unwrap();
            assert_eq!(listed_in(agent, &file), Listed::Not);
            std::fs::write(
                &file,
                r#"{ "mcpServers": { "cursio": { "type": "stdio", "command": "/w/cursio", "args": ["mcp", "--all"] } } }"#,
            )
            .unwrap();
            assert_eq!(
                listed_in(agent, &file),
                Listed::Yes { command: "/w/cursio".into(), args: words(&["mcp", "--all"]) }
            );
        }
        let opencode = dir.join("opencode.json");
        std::fs::write(&opencode, r#"{ "mcp": { "other": { "type": "local", "command": ["x"] } } }"#).unwrap();
        assert_eq!(listed_in(Agent::OpenCode, &opencode), Listed::Not);
        std::fs::write(
            &opencode,
            r#"{ "mcp": { "cursio": { "type": "local", "command": ["/w/cursio", "mcp", "--read-only"], "enabled": true } } }"#,
        )
        .unwrap();
        assert_eq!(
            listed_in(Agent::OpenCode, &opencode),
            Listed::Yes { command: "/w/cursio".into(), args: words(&["mcp", "--read-only"]) }
        );
        // A file with comments in it (OpenCode reads them, and keeps its settings in a .jsonc file for them) is read.
        let commented = dir.join("opencode.jsonc");
        std::fs::write(
            &commented,
            "{\n  // my settings\n  \"$schema\": \"https://opencode.ai/config.json\", /* the usual */\n  \"mcp\": {\n    \"cursio\": { \"type\": \"local\", \"command\": [\"/w/cursio\", \"mcp\"], }, // here\n  },\n}\n",
        )
        .unwrap();
        assert_eq!(
            listed_in(Agent::OpenCode, &commented),
            Listed::Yes { command: "/w/cursio".into(), args: words(&["mcp"]) }
        );
        // What is not JSON at all is said to be so.
        std::fs::write(&commented, "{ \"mcp\": ").unwrap();
        assert!(matches!(listed_in(Agent::OpenCode, &commented), Listed::Unreadable(why) if why.contains("not valid JSON")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn comments_are_taken_out_of_what_is_read_and_nothing_else() {
        let plain = |text: &str| serde_json::from_str::<Value>(&without_comments(&without_comments(text))).unwrap();
        // A URL has `//` in it, and a string may have what looks like a comment.
        assert_eq!(
            plain("{ \"a\": \"https://x.io/y\", \"b\": \"/* not */ // not\" }"),
            json!({ "a": "https://x.io/y", "b": "/* not */ // not" })
        );
        assert_eq!(plain("{ // one\n \"a\": 1, /* two\n lines */ \"b\": [1, 2,], }"), json!({ "a": 1, "b": [1, 2] }));
        // A comma before a comment before a bracket is a trailing one too.
        assert_eq!(plain("{ \"a\": [1, // last\n ] }"), json!({ "a": [1] }));
        // A quote that is escaped does not end the string.
        assert_eq!(plain(r#"{ "a": "say \"hi\" // ok" }"#), json!({ "a": "say \"hi\" // ok" }));
        // What has none is as it was, and what is not JSON stays not so.
        assert_eq!(without_comments("{ \"a\": [1, 2] }"), "{ \"a\": [1, 2] }");
        assert!(parse_lenient("{ \"a\": ").is_err());
        assert_eq!(parse_lenient("{ \"a\": 1 }").map(|(_, commented)| commented).ok(), Some(false));
        assert_eq!(parse_lenient("{ \"a\": 1, // x\n }").map(|(_, commented)| commented).ok(), Some(true));
    }

    /// A file that is no JSON is told at the line and the column that it has in the file. The comments of it were taken out whole, and the lines that a block of them held went with them: a file that began with a
    /// comment (the settings of Windows Terminal begin with four lines of them) was told to stop at its first line, which is where its comment is and not where the mistake is.
    #[test]
    fn a_mistake_is_told_at_its_place_in_the_file_also_when_comments_come_before_it() {
        let place = |text: &str| parse_lenient(text).err().map(|error| (error.line(), error.column()));
        // The comma that the fourth key lacks is on line 7; a comment of each kind is above it, one of them of three lines, and one is on its line, in Russian (two bytes a letter).
        let text = "// a header\n/* a block\n   of three lines */\n{ \"a\": 1, // one\n  \"b\": [1, 2, ], /* two */\n  \"c\": 3, // три\n  \"d\": 4 /* пять */ \"e\": 5 }\n";
        let at = place(text).expect("the text is no JSON");
        assert_eq!(at.0, 7, "{at:?}");
        // A parser that does not know of comments stops at the first of them, on line 1: that was the place that the reader gave back.
        assert_eq!(serde_json::from_str::<Value>(text).map_err(|error| error.line()).err(), Some(1));
        // What goes is as many spaces as it was bytes, and the line ends stay: the same file with spaces for its comments has the same place, and so has the file with the line ends of Windows.
        let spaces = |comment: &str| comment.chars().map(|ch| if ch == '\n' { "\n".to_string() } else { " ".repeat(ch.len_utf8()) }).collect::<String>();
        let mut spaced = text.to_string();
        for comment in ["// a header", "/* a block\n   of three lines */", "// one", "/* two */", "// три", "/* пять */"] {
            spaced = spaced.replace(comment, &spaces(comment));
        }
        assert_eq!(spaced.len(), text.len());
        assert_eq!(place(&spaced), Some(at));
        assert_eq!(place(&text.replace('\n', "\r\n")), Some(at));
        // A comma before a bracket is no mistake, and it does not hide one that comes after it.
        assert_eq!(place("{ \"a\": [1, 2, ],\n  \"b\": 3 \"c\": 4 }").map(|at| at.0), Some(2));
        // What is JSON with comments is read as it was, and says that it had them.
        assert_eq!(parse_lenient(text.replace("\"e\": 5", ", \"e\": 5").as_str()).map(|(value, commented)| (value["e"].clone(), commented)).ok(), Some((json!(5), true)));
    }

    #[test]
    fn a_file_with_comments_is_not_written_again_for_they_would_be_lost() {
        let dir = folder("commented");
        let file = dir.join("opencode.jsonc");
        let mine = "{\n  // my own\n  \"theme\": \"x\"\n}\n";
        std::fs::write(&file, mine).unwrap();
        let why = write_entry(Agent::OpenCode, &file, Agent::OpenCode.entry(Path::new("/w/cursio"), &[])).unwrap_err();
        assert!(why.contains("by hand") && why.contains("comments"), "{why}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), mine);
        assert!(!install::backup_path(&file).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_of_an_agent_with_no_command_is_written_as_little_as_may_be() {
        let dir = folder("write");
        let file = dir.join("opencode.json");
        let exe = Path::new("/w/cursio");
        let entry = |serve: &[&str]| Agent::OpenCode.entry(exe, &words(serve));
        let read = |file: &Path| std::fs::read_to_string(file).unwrap();

        // No file: a new one, with nothing but this.
        assert_eq!(write_entry(Agent::OpenCode, &file, entry(&[])), Ok(Wrote::Changed { backup: None }));
        let written: Value = serde_json::from_str(&read(&file)).unwrap();
        assert_eq!(written, json!({ "mcp": { "cursio": { "type": "local", "command": ["/w/cursio", "mcp"], "enabled": true } } }));
        // The same again: nothing to do, and the file is not touched.
        assert_eq!(write_entry(Agent::OpenCode, &file, entry(&[])), Ok(Wrote::Nothing));

        // A file of the user's: what is in it stays, in its order, and is kept as it was.
        let mine = "{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"model\": \"a/b\",\n  \"mcp\": {\n    \"mine\": { \"type\": \"local\", \"command\": [\"m\"] }\n  },\n  \"theme\": \"x\"\n}\n";
        std::fs::write(&file, mine).unwrap();
        let Ok(Wrote::Changed { backup: Some(backup) }) = write_entry(Agent::OpenCode, &file, entry(&["--all"])) else {
            panic!("the file was not kept");
        };
        assert!(backup.ends_with("opencode.json.cursio-backup"), "{backup:?}");
        assert_eq!(read(&backup), mine);
        let text = read(&file);
        let keys: Vec<&str> = text.lines().filter(|line| line.starts_with("  \"")).map(|line| line.trim().split('"').nth(1).unwrap()).collect();
        assert_eq!(keys, ["$schema", "model", "mcp", "theme"], "{text}");
        let now: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(now["mcp"]["mine"], json!({ "type": "local", "command": ["m"] }));
        assert_eq!(now["mcp"]["cursio"]["command"], json!(["/w/cursio", "mcp", "--all"]));
        assert_eq!(now["model"], "a/b");
        // What was asked for another way is put right.
        assert_eq!(write_entry(Agent::OpenCode, &file, entry(&[])).map(|wrote| wrote != Wrote::Nothing), Ok(true));
        assert_eq!(serde_json::from_str::<Value>(&read(&file)).unwrap()["mcp"]["cursio"]["command"], json!(["/w/cursio", "mcp"]));

        // Taking it off leaves what is the user's.
        assert!(matches!(write_entry(Agent::OpenCode, &file, None), Ok(Wrote::Changed { .. })));
        let now: Value = serde_json::from_str(&read(&file)).unwrap();
        assert_eq!(now["mcp"], json!({ "mine": { "type": "local", "command": ["m"] } }));
        assert_eq!(write_entry(Agent::OpenCode, &file, None), Ok(Wrote::Nothing));
        // And where there is no file there is none made for that.
        let none = dir.join("none.json");
        assert_eq!(write_entry(Agent::OpenCode, &none, None), Ok(Wrote::Nothing));
        assert!(!none.exists());

        // What is not JSON, or not what it should be, is left as it is, with the reason.
        for broken in ["{ not json", "[1, 2]", "{ \"mcp\": 5 }"] {
            std::fs::write(&file, broken).unwrap();
            let why = write_entry(Agent::OpenCode, &file, entry(&[])).unwrap_err();
            assert!(why.contains("opencode.json"), "{why}");
            assert_eq!(read(&file), broken);
        }
        // omp's file has the Claude Code shape.
        let omp = dir.join("mcp.json");
        write_entry(Agent::Omp, &omp, Agent::Omp.entry(exe, &[])).unwrap();
        let now: Value = serde_json::from_str(&read(&omp)).unwrap();
        assert_eq!(now, json!({ "mcpServers": { "cursio": { "type": "stdio", "command": "/w/cursio", "args": ["mcp"] } } }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_asked_for_is_read_and_the_options_are_checked_now() {
        let asked = read(&[]).unwrap();
        assert_eq!(asked.agents, Agent::all());
        assert!(asked.all && !asked.dry && asked.serve.is_empty());

        let asked = read(&words(&["codex", "--screen", "--dry-run", "--read-only"])).unwrap();
        assert_eq!(asked.agents, [Agent::Codex]);
        assert!(!asked.all && asked.dry);
        assert_eq!(asked.serve, words(&["--screen", "--read-only"]));

        let asked = read(&words(&["all", "--profile", "work"])).unwrap();
        assert_eq!(asked.serve, words(&["--profile", "work"]));

        // The apps the screen is kept to are the option's, not an agent's name.
        let asked = read(&words(&["claude", "--screen-only", "Cursio,Notes"])).unwrap();
        assert_eq!(asked.agents, [Agent::Claude]);
        assert_eq!(asked.serve, words(&["--screen", "--screen-only", "Cursio,Notes"]));
        let asked = read(&words(&["--screen-only=Cursio", "codex"])).unwrap();
        assert_eq!(asked.agents, [Agent::Codex]);
        assert_eq!(asked.serve, words(&["--screen", "--screen-only", "Cursio"]));
        assert!(read(&words(&["--screen-only"])).is_err());

        // Mended to the new fact (A1061b item 2): Gemini CLI is an agent of mcp setup now (its own command was run), and dsh is a card that is still none.
        assert_eq!(read(&words(&["gemini"])).unwrap().agents.iter().map(|agent| agent.spec().key).collect::<Vec<_>>(), ["gemini"]);
        assert!(read(&words(&["dsh"])).is_err());
        assert!(read(&words(&["claude", "--bogus"])).is_err());
        assert!(read(&words(&["--profile"])).is_err());
    }

    #[test]
    fn what_an_agent_has_of_cursio_is_read_from_its_list() {
        let dir = folder("listed");
        let claude = dir.join(".claude.json");
        let codex = dir.join("config.toml");

        assert_eq!(listed_in(Agent::Claude, &claude), Listed::Not, "no file is no tools");
        std::fs::write(&claude, "").unwrap();
        assert_eq!(listed_in(Agent::Claude, &claude), Listed::Not);

        std::fs::write(&claude, r#"{ "projects": {}, "mcpServers": { "other": { "command": "x" } } }"#).unwrap();
        assert_eq!(listed_in(Agent::Claude, &claude), Listed::Not);
        std::fs::write(
            &claude,
            r#"{ "mcpServers": { "cursio": { "type": "stdio", "command": "/w/cursio", "args": ["mcp", "--read-only"], "env": {} } } }"#,
        )
        .unwrap();
        assert_eq!(
            listed_in(Agent::Claude, &claude),
            Listed::Yes { command: "/w/cursio".into(), args: words(&["mcp", "--read-only"]) }
        );
        std::fs::write(&claude, "{ not json").unwrap();
        assert!(matches!(listed_in(Agent::Claude, &claude), Listed::Unreadable(_)));

        std::fs::write(&codex, "model = \"x\"\n[mcp_servers.other]\ncommand = \"y\"\n").unwrap();
        assert_eq!(listed_in(Agent::Codex, &codex), Listed::Not);
        std::fs::write(&codex, "[mcp_servers.cursio]\ncommand = \"/w/cursio\"\nargs = [\"mcp\"]\n").unwrap();
        assert_eq!(
            listed_in(Agent::Codex, &codex),
            Listed::Yes { command: "/w/cursio".into(), args: words(&["mcp"]) }
        );
        std::fs::write(&codex, "[mcp_servers").unwrap();
        assert!(matches!(listed_in(Agent::Codex, &codex), Listed::Unreadable(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn whether_it_is_this_cursio_that_an_agent_starts_is_told() {
        let dir = folder("standing");
        let exe = dir.join("cursio");
        std::fs::write(&exe, "").unwrap();
        let yes = |command: &Path, args: &[&str]| Listed::Yes { command: command.display().to_string(), args: words(args) };

        assert!(matches!(standing(Listed::Not, &exe), Standing::Absent));
        assert!(matches!(standing(yes(&exe, &["mcp"]), &exe), Standing::Current(serve) if serve.is_empty()));
        assert!(matches!(standing(yes(&exe, &["mcp", "--all"]), &exe), Standing::Current(serve) if serve == ["--all"]));
        // The same file by another way to it is the same: a link where there is one to make, and on a PC the long spelling that `canonicalize` gives
        // (`\\?\C:\...`) and the same path with its slashes the other way, which is how a program writes it in the file of an agent.
        #[cfg(unix)]
        {
            let linked = dir.join("link");
            crate::os_fs::symlink(&exe, &linked).unwrap();
            assert!(matches!(standing(yes(&linked, &["mcp"]), &exe), Standing::Current(_)));
        }
        #[cfg(windows)]
        {
            let long = std::fs::canonicalize(&exe).unwrap();
            assert!(matches!(standing(yes(&long, &["mcp"]), &exe), Standing::Current(_)), "{long:?}");
            let slashes = Path::new(&exe.to_string_lossy().replace('\\', "/")).to_path_buf();
            assert!(matches!(standing(yes(&slashes, &["mcp"]), &exe), Standing::Current(_)), "{slashes:?}");
        }
        // Another program, there or gone.
        let other = dir.join("other");
        std::fs::write(&other, "").unwrap();
        assert!(matches!(standing(yes(&other, &["mcp"]), &exe), Standing::Elsewhere { gone: false, .. }));
        assert!(matches!(standing(yes(&dir.join("old"), &["mcp"]), &exe), Standing::Elsewhere { gone: true, .. }));
        // Not started to serve.
        assert!(matches!(standing(yes(&exe, &["browser"]), &exe), Standing::Elsewhere { .. }));
        assert!(matches!(standing(Listed::Unreadable("x".into()), &exe), Standing::Broken(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn words_with_spaces_are_shown_so_that_they_can_be_pasted() {
        assert_eq!(shown(&words(&["mcp", "add", "cursio", "--", "/Applications/Cursio App/cursio"])), "mcp add cursio -- '/Applications/Cursio App/cursio'");
        assert_eq!(shown(&words(&["it's"])), "'it'\\''s'");
    }
}
