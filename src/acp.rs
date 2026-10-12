//! The Agent Client Protocol (version 1), from the side of the one who uses
//! the agent: `cursio acp -- gemini --experimental-acp` runs an agent that
//! speaks it, and is the conversation with it on the screen of a pane.
//!
//! Any agent that speaks the protocol is then a program in a pane like
//! another: it has its tab, it is on the rail, it is driven from the command
//! line, it keeps running when the window is closed, it may be on another
//! computer.
//!
//! Everything that decides anything is in `Engine`, which is given what
//! happens (a line from the agent, a key, the time) and says what to do about
//! it (write this, send that, tell the pane this): it has no terminal, no
//! process and no clock, and is tested without them. `run` is the little that
//! connects it to the world.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::chat::{self, AskKind};
use crate::elicit::{self, Kind};
use crate::hooks::Told;
use crate::ttyio::{self, Choice, Decoder, Edit, Key, Line, Picked};
use crate::wire::AgentState;

/// The version of the protocol this speaks.
pub const PROTOCOL: u64 = 1;

// ---- the messages ---------------------------------------------------------------

/// JSON-RPC: a request to answer, a notice, or an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Request { id: Value, method: String, params: Value },
    Notice { method: String, params: Value },
    Response { id: Value, result: Result<Value, Failure> },
}

/// An agent's refusal, or its failing.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

/// The code of "authentication is required".
const AUTH_REQUIRED: i64 = -32000;
/// The code of "there is no such method".
const NO_SUCH_METHOD: i64 = -32601;

impl Failure {
    /// What went wrong, in words: the message, and what the agent adds to it.
    pub fn said(&self) -> String {
        let more = self.data.as_ref().and_then(|data| match data {
            Value::String(text) => Some(text.clone()),
            other => other
                .get("details")
                .or_else(|| other.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string),
        });
        match more {
            Some(more) if !more.is_empty() && !self.message.contains(&more) => {
                format!("{} ({more})", self.message)
            }
            _ => self.message.clone(),
        }
    }
}

/// What a line from the agent is, if it is a message at all.
pub fn parse(line: &str) -> Option<Message> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let object = value.as_object()?;
    if let Some(method) = object.get("method").and_then(Value::as_str) {
        let method = method.to_string();
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        return Some(match object.get("id") {
            Some(id) if !id.is_null() => Message::Request { id: id.clone(), method, params },
            _ => Message::Notice { method, params },
        });
    }
    let id = object.get("id")?.clone();
    let result = match object.get("error") {
        Some(error) => Err(Failure {
            code: error.get("code").and_then(Value::as_i64).unwrap_or(0),
            message: error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("it failed")
                .to_string(),
            data: error.get("data").cloned(),
        }),
        None => Ok(object.get("result").cloned().unwrap_or(Value::Null)),
    };
    Some(Message::Response { id, result })
}

fn request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

fn reply(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// A picture that is sent in itself is at most so large.
const MOST_IMAGE: u64 = 6 << 20;

/// What a file is called, without where it is.
fn file_name_of(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned())
}

fn file_names(paths: &[String]) -> String {
    paths.iter().map(|path| file_name_of(path)).collect::<Vec<_>>().join(", ")
}

/// What kind of file a name says, for the few kinds an agent is told of.
fn mime_of(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?.to_string_lossy().to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "md" | "markdown" => "text/markdown",
        "txt" | "log" | "rs" | "toml" | "py" | "js" | "ts" | "tsx" | "swift" | "go" | "c" | "h" | "cpp" | "sh" | "yaml" | "yml" | "html" | "css" => "text/plain",
        _ => return None,
    })
}

/// Where a file is, as an address: what is not a letter, a digit, or one of a few marks is written as its bytes.
fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => uri.push(*byte as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

fn refuse(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

/// The commands in an `available_commands_update`: a name without its `/`, what it does, and what it takes after it. A
/// name that is not a word, and a list that is too long, are not taken.
fn commands_of(update: &Value) -> Vec<chat::Command> {
    let Some(list) = update.get("availableCommands").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut items: Vec<chat::Command> = Vec::new();
    for command in list {
        let Some(name) = text(command, "name").map(|name| name.trim().trim_start_matches('/')) else {
            continue;
        };
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            continue;
        }
        if items.iter().any(|known| known.name == name) {
            continue;
        }
        let clip = |words: &str, most: usize| -> String { words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect() };
        items.push(chat::Command {
            name: name.to_string(),
            about: text(command, "description").map(|words| clip(words, 240)).unwrap_or_default(),
            hint: command
                .get("input")
                .and_then(|input| text(input, "hint"))
                .map(|words| clip(words, 120))
                .filter(|words| !words.is_empty()),
        });
        if items.len() >= 200 {
            break;
        }
    }
    items
}

/// What a `usage_update` says: how many tokens the context holds and can hold, and what the session cost so far. An update
/// that does not say both counts is not taken, and a cost that has no amount or no currency is left out of it.
fn usage_of(update: &Value) -> Option<chat::Event> {
    let count = |key: &str| {
        let said = update.get(key)?;
        said.as_u64().or_else(|| said.as_f64().filter(|count| count.is_finite() && *count >= 0.0).map(|count| count as u64))
    };
    let cost = update.get("cost").and_then(|cost| {
        let amount = cost.get("amount")?.as_f64().filter(|amount| amount.is_finite())?;
        let currency = text(cost, "currency")?.trim();
        (!currency.is_empty()).then(|| chat::Cost { amount, currency: currency.chars().take(8).collect() })
    });
    Some(chat::Event::Usage { used: count("used")?, size: count("size")?, cost })
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

// ---- what is asked of it ---------------------------------------------------------------

/// What may be done without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approve {
    /// Nothing: every permission is asked of the user.
    Ask,
    /// What only looks: reading, searching, fetching, thinking.
    Read,
    /// Everything.
    All,
}

impl Approve {
    pub fn parse(word: &str) -> Option<Approve> {
        match word.trim().to_ascii_lowercase().as_str() {
            "ask" | "none" | "never" => Some(Approve::Ask),
            "read" | "reads" | "safe" => Some(Approve::Read),
            "all" | "everything" | "yes" => Some(Approve::All),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Options {
    /// The agent: the program and what it is run with.
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub approve: Approve,
    /// What to begin with.
    pub prompt: Option<String>,
    /// Answer the prompt and end, with a code that says how it went.
    pub once: bool,
    pub auth: Option<String>,
    /// What it is called, where the agent's own name for itself is not wanted.
    pub name: Option<String>,
    /// Show what it thinks as it goes.
    pub thoughts: bool,
    /// A person is there: keys one at a time, a line to edit, a list to
    /// choose from. Without, lines are read and nothing is asked.
    pub interactive: bool,
    pub color: bool,
    pub width: usize,
    /// Say what happens in words that a window can read (see `chat`), beside
    /// the screen: for a pane of Cursio, which asks for them by being one.
    pub chat: bool,
    /// A session of the agent's to go back to, by the id the agent gave it, instead of beginning one.
    pub resume: Option<String>,
}

pub const USAGE: &str = "\
usage: cursio acp [options] -- AGENT [ARGS…]
       runs an agent that speaks the Agent Client Protocol, and talks with it
       here (in a pane of Cursio, it is on the rail like the agents that have a
       screen of their own, and the window shows the conversation as one:
       messages, cards for what the agent did, buttons for what it asks. The
       pane's two words, Chat and Terminal, switch between that and this screen)

  --cwd DIR           the folder it works in (default: this one)
  --approve WHAT      what it may do without asking: ask (default), read
                      (looking at things, not changing them), or all
  --prompt TEXT       what to ask it first
  --once              with --prompt: answer once and end; the exit code says
                      whether it went well
  --auth ID           sign in with this method first (the agent lists them
                      when it wants one)
  --name NAME         what it is called on the rail (default: what the agent
                      says it is called)
  --thoughts          show what it thinks as it goes
  --resume ID         go back to a session the agent had (by the id it gave
                      it), with what was said in it shown again, instead of
                      beginning one; for the agents that can (`loadSession`)
  --no-color

  cursio acp -- gemini --experimental-acp
  cursio acp --approve read --prompt 'what does this folder do?' --once -- AGENT
";

/// What the command line comes to.
pub fn parse_args(args: &[String], interactive: bool, color: bool, width: usize) -> Result<Options, String> {
    let mut options = Options {
        command: Vec::new(),
        cwd: std::env::current_dir().map_err(|error| format!("no folder to work in: {error}"))?,
        approve: Approve::Ask,
        prompt: None,
        once: false,
        auth: None,
        name: None,
        thoughts: false,
        interactive,
        color,
        width,
        chat: false,
        resume: None,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |name: &str| -> Result<String, String> {
            rest.next()
                .cloned()
                .ok_or_else(|| format!("{name} wants a value"))
        };
        match arg.as_str() {
            "--" => {
                options.command = rest.by_ref().cloned().collect();
                break;
            }
            "--cwd" => {
                let dir = PathBuf::from(value("--cwd")?);
                options.cwd = std::fs::canonicalize(&dir)
                    .map_err(|error| format!("{}: {error}", dir.display()))?;
            }
            "--approve" => {
                let word = value("--approve")?;
                options.approve =
                    Approve::parse(&word).ok_or_else(|| format!("`{word}` is not one of ask, read, all"))?;
            }
            "--prompt" => options.prompt = Some(value("--prompt")?),
            "--auth" => options.auth = Some(value("--auth")?),
            "--name" => {
                let name = value("--name")?;
                if name.trim().is_empty() {
                    return Err("--name wants a name".to_string());
                }
                options.name = Some(name.trim().to_string());
            }
            "--resume" => {
                let id = value("--resume")?;
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')) {
                    return Err(format!("`{id}` is not an id of a session"));
                }
                options.resume = Some(id);
            }
            "--once" => options.once = true,
            "--thoughts" => options.thoughts = true,
            "--no-color" => options.color = false,
            "-h" | "--help" => return Err(String::new()),
            flag if flag.starts_with('-') => return Err(format!("no option {flag}")),
            // The first word that is no option is the agent.
            _ => {
                options.command = std::iter::once(arg.clone()).chain(rest.by_ref().cloned()).collect();
                break;
            }
        }
    }
    if options.command.is_empty() {
        return Err("which agent? it follows `--`".to_string());
    }
    if options.once && options.prompt.is_none() {
        return Err("--once is for --prompt: it answers that, and ends".to_string());
    }
    Ok(options)
}

// ---- what it says ---------------------------------------------------------------------

/// What there is to show of what an agent said.
#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// A piece of what it says; `fresh` when a new message begins with it.
    Said { text: String, fresh: bool },
    /// A piece of what it thinks.
    Thought(String),
    /// It began something.
    Began { id: String, title: String, kind: String },
    /// It ended something.
    Ended { id: String, title: String, ok: bool, details: Vec<Detail> },
    /// What it means to do, as it is now.
    Plan(Vec<Step>),
    /// What the user said, told again: when a session is gone back to, the agent says what was said in it.
    Asked(String),
    /// What a tool printed, as much of it as is kept, when the lines of its `Ended` leave some out: told after it.
    Output { id: String, lines: Vec<Detail> },
}

/// A line of what a tool did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    Output(String),
    File(String),
    Added(String),
    Removed(String),
    /// A line that is the same on both sides, next to a change: what it is in the middle of.
    Same(String),
    /// Lines that are the same on both sides, between two changes, and are left out.
    Skip(usize),
    More(usize),
    /// Lines of what a tool printed, between the first of them and the last, that are left out.
    Left(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub what: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Doing,
    Done,
}

/// What a tool call is, as far as it was told.
#[derive(Debug, Clone, Default)]
pub struct Tool {
    pub title: String,
    pub kind: String,
    status: String,
    content: Vec<Value>,
    input: Option<Value>,
    /// Whether its diff was already shown, to ask for a permission.
    diff_shown: bool,
    ended: bool,
}

/// The conversation as far as it was told, so that what is said in pieces
/// can be shown as a whole.
#[derive(Default)]
pub struct Transcript {
    tools: HashMap<String, Tool>,
    plan: Vec<Step>,
    message: Option<String>,
    /// What it said since its last step: the answer, if this is the last.
    said: String,
    /// What the user said, as the agent tells it again (see `Draw::Asked`): in pieces, until it is whole.
    asked: Option<(Option<String>, String)>,
}

const MOST_DETAIL: usize = 8;
/// Of what a tool printed, so many lines from its head and so many from its tail are what a card shows: the end of a test
/// run that failed is looked for as much as its beginning.
const HEAD: usize = 6;
const TAIL: usize = MOST_DETAIL * 2 - HEAD;
/// What a card can be opened to show of what a tool printed: so many lines from its head and from its tail, and no more
/// than `MOST_WHOLE` bytes of them as JSON, which a window takes in one event of at most `osc::REPORT_LIMIT`.
const WHOLE_HEAD: usize = 60;
const WHOLE_TAIL: usize = 180;
const MOST_WHOLE: usize = 48 * 1024;
/// A message of the user's that is told again is at most so long: what is asked of the agent can be a whole file.
const MOST_ASKED: usize = 6000;
/// How many lines of a plan are shown; it is long, and what is shown of it is to judge by.
const MOST_PLAN: usize = 40;
const MOST_LINE: usize = 160;

/// A block of content as text.
fn block_text(content: Option<&Value>) -> String {
    let Some(content) = content else {
        return String::new();
    };
    match text(content, "type") {
        Some("text") | None => text(content, "text").unwrap_or_default().to_string(),
        Some("image") => "[image]".to_string(),
        Some("audio") => "[audio]".to_string(),
        Some("resource_link") => {
            let what = text(content, "name").or_else(|| text(content, "uri")).unwrap_or("link");
            format!("[{what}]")
        }
        Some("resource") => {
            let resource = content.get("resource").unwrap_or(&Value::Null);
            resource
                .get("text")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("[{}]", text(resource, "uri").unwrap_or("resource")))
        }
        Some(_) => String::new(),
    }
}

/// A line cut to what can be shown of it.
fn cut(line: &str, most: usize) -> String {
    let line = line.trim_end();
    if line.chars().count() <= most {
        return line.to_string();
    }
    let mut short: String = line.chars().take(most.saturating_sub(1)).collect();
    short.push('\u{2026}');
    short
}

/// What the content of a tool call shows: its words, and the changes of its files, all of them (`cap` is what a card
/// shows of them).
fn details_of(content: &[Value], diff_shown: bool) -> Vec<Detail> {
    let mut details = Vec::new();
    for entry in content {
        match text(entry, "type") {
            Some("diff") if diff_shown => {}
            Some("diff") => {
                let path = text(entry, "path").unwrap_or("a file");
                details.push(Detail::File(path.to_string()));
                details.extend(diff_lines(
                    text(entry, "oldText").unwrap_or_default(),
                    text(entry, "newText").unwrap_or_default(),
                ));
            }
            Some("content") => {
                let said = block_text(entry.get("content"));
                for line in said.lines().filter(|line| !line.trim().is_empty()) {
                    details.push(Detail::Output(cut(line, MOST_LINE)));
                }
            }
            _ => {}
        }
    }
    details
}

/// How many unchanged lines are kept on each side of a change.
const CONTEXT: usize = 2;
/// Texts that have more lines than this where they differ are not compared line by line: what is there is shown as gone
/// and as new.
const MOST_COMPARED: usize = 400;

/// Two lines are the same unless more than the ends of them differ.
fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Same,
    Gone,
    New,
}

/// How the lines of two texts go with each other, as the longest run of lines that both have in order says: for each
/// line, whether it is in both, or only in the old one (gone), or only in the new one.
fn compare<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(Mark, &'a str)> {
    let (n, m) = (old.len(), new.len());
    // How many lines `old[i..]` and `new[j..]` have in common, in order.
    let mut table = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[at(i, j)] = if same(old[i], new[j]) {
                table[at(i + 1, j + 1)] + 1
            } else {
                table[at(i + 1, j)].max(table[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::with_capacity(n.max(m)));
    while i < n || j < m {
        if i < n && j < m && same(old[i], new[j]) {
            lines.push((Mark::Same, old[i]));
            i += 1;
            j += 1;
        } else if j >= m || (i < n && table[at(i + 1, j)] >= table[at(i, j + 1)]) {
            lines.push((Mark::Gone, old[i]));
            i += 1;
        } else {
            lines.push((Mark::New, new[j]));
            j += 1;
        }
    }
    lines
}

/// What differs between two texts: the lines that are gone and the ones that are new, each in its place among the lines
/// that are the same, of which a few next to a change are kept, and the others are counted.
fn diff_lines(old: &str, new: &str) -> Vec<Detail> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let start = old.iter().zip(&new).take_while(|(a, b)| same(a, b)).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (gone, fresh) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if gone.is_empty() && fresh.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<(Mark, &str)> = old[..start].iter().map(|line| (Mark::Same, *line)).collect();
    if gone.len().max(fresh.len()) <= MOST_COMPARED {
        rows.extend(compare(gone, fresh));
    } else {
        rows.extend(gone.iter().map(|line| (Mark::Gone, *line)));
        rows.extend(fresh.iter().map(|line| (Mark::New, *line)));
    }
    rows.extend(old[old.len() - end..].iter().map(|line| (Mark::Same, *line)));
    let changed = |at: usize| rows.get(at).is_some_and(|(mark, _)| *mark != Mark::Same);
    let first = rows.iter().position(|(mark, _)| *mark != Mark::Same).unwrap_or(0);
    let last = rows.iter().rposition(|(mark, _)| *mark != Mark::Same).unwrap_or(0);
    let mut lines = Vec::new();
    let mut left_out = 0;
    for (at, (mark, line)) in rows.iter().enumerate() {
        let line = cut(line, MOST_LINE);
        let detail = match mark {
            Mark::Gone => Detail::Removed(line),
            Mark::New => Detail::Added(line),
            Mark::Same => {
                let near = (at.saturating_sub(CONTEXT)..=at + CONTEXT).any(changed);
                if !near {
                    // Between two changes it is counted; beyond the first and the last it is not shown at all.
                    if at > first && at < last {
                        left_out += 1;
                    }
                    continue;
                }
                Detail::Same(line)
            }
        };
        if left_out > 0 {
            lines.push(Detail::Skip(left_out));
            left_out = 0;
        }
        lines.push(detail);
    }
    lines
}

/// Whether some of the lines are changes to a file.
fn changes(details: &[Detail]) -> bool {
    details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)))
}

/// Few enough lines to be read at a glance. A change to a file is let have more, as it is what is looked for, and is cut
/// at its end; what was printed is cut in its middle, which is said (`Detail::Left`), and has its first lines and its last.
fn cap(mut details: Vec<Detail>) -> Vec<Detail> {
    if !changes(&details) {
        return ends(details, HEAD, TAIL);
    }
    let most = MOST_DETAIL * 5;
    if details.len() > most {
        let more = details.len() - most;
        details.truncate(most);
        details.push(Detail::More(more));
    }
    details
}

/// What `cap` leaves out of the lines: only what was printed, and only when it is more than it keeps.
fn is_cut(details: &[Detail]) -> bool {
    details.len() > HEAD + TAIL + 1 && !changes(details)
}

/// The first `head` lines and the last `tail` of them, with how many are between, when there are more. A line that is
/// left out alone is shown instead: it would take as much room to say that it is not there.
fn ends(mut lines: Vec<Detail>, head: usize, tail: usize) -> Vec<Detail> {
    if lines.len() <= head + tail + 1 {
        return lines;
    }
    let left = lines.len() - head - tail;
    let last = lines.split_off(lines.len() - tail);
    lines.truncate(head);
    lines.push(Detail::Left(left));
    lines.extend(last);
    lines
}

/// What a card can be opened to show of what was printed: far more than it shows, and still not all of what a build or a
/// test run can print. A line that is full of what a terminal is told with is long as JSON, so what is kept is made less
/// until an event of it is short enough for a window to take.
fn whole_of(printed: &[Detail]) -> Vec<Detail> {
    let (mut head, mut tail) = (WHOLE_HEAD, WHOLE_TAIL);
    loop {
        let whole = ends(printed.to_vec(), head, tail);
        if (head, tail) == (HEAD, TAIL) || serde_json::to_string(&whole).is_ok_and(|json| json.len() <= MOST_WHOLE) {
            return whole;
        }
        head = (head / 2).max(HEAD);
        tail = (tail / 2).max(TAIL);
    }
}

/// What a terminal shows of the details of a step: what changed or was printed, and not what is around it, as many of
/// them as can be read at a glance; and how many there are beyond them.
fn glance(details: &[Detail]) -> Vec<Detail> {
    let mut hidden = 0;
    let mut shown: Vec<Detail> = details
        .iter()
        .filter(|detail| match detail {
            Detail::More(count) => {
                hidden += count;
                false
            }
            Detail::Same(_) | Detail::Skip(_) => false,
            _ => true,
        })
        .cloned()
        .collect();
    // What was printed is cut in its middle already, and the line that says so is not one of those that are counted.
    let most = MOST_DETAIL * 2 + shown.iter().filter(|detail| matches!(detail, Detail::Left(_))).count();
    hidden += shown.len().saturating_sub(most);
    shown.truncate(most);
    if hidden > 0 {
        shown.push(Detail::More(hidden));
    }
    shown
}

fn command_of(input: &Value) -> Option<String> {
    let command = input.get("command").or_else(|| input.get("cmd"))?;
    match command {
        Value::String(text) => Some(text.clone()),
        Value::Array(words) => Some(
            words
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

impl Transcript {
    /// What a `session/update` is to show.
    pub fn update(&mut self, update: &Value) -> Vec<Draw> {
        if text(update, "sessionUpdate") == Some("user_message_chunk") {
            return self.user_chunk(update);
        }
        // What the user said is whole when something else is told.
        let mut draws = self.whole_asked();
        draws.extend(self.told(update));
        draws
    }

    /// A piece of what the user said, told again.
    fn user_chunk(&mut self, update: &Value) -> Vec<Draw> {
        let id = text(update, "messageId").map(str::to_string);
        // Another message than the one that was told: that one is whole.
        let mut draws = Vec::new();
        if self.asked.as_ref().is_some_and(|(was, _)| id.is_some() && was.is_some() && *was != id) {
            draws = self.whole_asked();
        }
        let content = update.get("content");
        let piece = block_text(content);
        if piece.is_empty() {
            return draws;
        }
        let words = matches!(content.and_then(|content| text(content, "type")), Some("text") | None);
        let (_, said) = self.asked.get_or_insert((id, String::new()));
        // What is not words (a picture, a file) is on a line of its own.
        if !said.is_empty() && !words {
            said.push('\n');
        }
        said.push_str(&piece);
        draws
    }

    /// What the user said, as far as it was told, as one message.
    pub fn whole_asked(&mut self) -> Vec<Draw> {
        match self.asked.take() {
            Some((_, said)) if !said.trim().is_empty() => vec![Draw::Asked(cut(&said, MOST_ASKED))],
            _ => Vec::new(),
        }
    }

    fn told(&mut self, update: &Value) -> Vec<Draw> {
        match text(update, "sessionUpdate") {
            Some("agent_message_chunk") => {
                let piece = block_text(update.get("content"));
                if piece.is_empty() {
                    return Vec::new();
                }
                let id = text(update, "messageId").map(str::to_string);
                let fresh = id.is_some() && id != self.message;
                if id.is_some() {
                    self.message = id;
                }
                if fresh {
                    self.said.clear();
                }
                self.said.push_str(&piece);
                vec![Draw::Said { text: piece, fresh }]
            }
            Some("agent_thought_chunk") => {
                let piece = block_text(update.get("content"));
                if piece.is_empty() { Vec::new() } else { vec![Draw::Thought(piece)] }
            }
            Some("tool_call") => self.tool_call(update),
            Some("tool_call_update") => self.tool_call(update),
            Some("plan") => {
                let steps: Vec<Step> = update
                    .get("entries")
                    .and_then(Value::as_array)
                    .map(|entries| {
                        entries
                            .iter()
                            .map(|entry| Step {
                                what: text(entry, "content").unwrap_or_default().to_string(),
                                status: match text(entry, "status") {
                                    Some("completed") => StepStatus::Done,
                                    Some("in_progress") => StepStatus::Doing,
                                    _ => StepStatus::Pending,
                                },
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if steps == self.plan {
                    return Vec::new();
                }
                self.plan = steps.clone();
                if steps.is_empty() { Vec::new() } else { vec![Draw::Plan(steps)] }
            }
            _ => Vec::new(),
        }
    }

    /// A tool call, new or told of again: only what it says changes it.
    fn tool_call(&mut self, update: &Value) -> Vec<Draw> {
        let Some(id) = text(update, "toolCallId") else {
            return Vec::new();
        };
        let mut draws = Vec::new();
        let new = !self.tools.contains_key(id);
        let tool = self.tools.entry(id.to_string()).or_default();
        if let Some(title) = text(update, "title").or_else(|| text(update, "name")) {
            tool.title = title.to_string();
        }
        if let Some(kind) = text(update, "kind") {
            tool.kind = kind.to_string();
        }
        if let Some(status) = text(update, "status") {
            tool.status = status.to_string();
        }
        if let Some(content) = update.get("content").and_then(Value::as_array) {
            tool.content = content.clone();
        }
        if let Some(input) = update.get("rawInput").filter(|input| !input.is_null()) {
            tool.input = Some(input.clone());
        }
        if tool.title.is_empty() {
            tool.title = "tool call".to_string();
        }
        if tool.kind.is_empty() {
            tool.kind = "other".to_string();
        }
        if new {
            // What it is called on its first mention is what it is shown as.
            draws.push(Draw::Began { id: id.to_string(), title: tool.title.clone(), kind: tool.kind.clone() });
        }
        if matches!(tool.status.as_str(), "completed" | "failed") && !tool.ended {
            tool.ended = true;
            let printed = details_of(&tool.content, tool.diff_shown);
            // What a card leaves out of what was printed can be had by opening it.
            let whole = is_cut(&printed).then(|| whole_of(&printed));
            draws.push(Draw::Ended {
                id: id.to_string(),
                title: tool.title.clone(),
                ok: tool.status == "completed",
                details: cap(printed),
            });
            if let Some(lines) = whole {
                draws.push(Draw::Output { id: id.to_string(), lines });
            }
        }
        draws
    }

    /// What an agent said since it last did something: what it would say
    /// of how it went.
    pub fn answer(&self) -> &str {
        &self.said
    }

    /// What changes a call makes were shown, and are not to be again.
    fn shown_diff_of(&mut self, call: &str) {
        if let Some(tool) = self.tools.get_mut(call) {
            tool.diff_shown = tool.content.iter().any(|entry| text(entry, "type") == Some("diff"));
        }
    }

    /// A step was taken: what was said before it is not the answer.
    fn stepped(&mut self) {
        self.said.clear();
    }

    /// A turn begins: what an agent numbers its tools by is its own, and may begin again with
    /// this one; the tools of the last are not the tools of this, and are not to be kept for ever.
    fn began_turn(&mut self) {
        self.stepped();
        self.tools.clear();
    }

    /// Every call that is not ended is, now: a turn was cancelled. Which they
    /// were is given back, as `Draw::Ended` would have said it.
    fn cancel_all(&mut self) -> Vec<Draw> {
        let mut ended = Vec::new();
        for (id, tool) in self.tools.iter_mut() {
            if !tool.ended {
                tool.status = "cancelled".to_string();
                tool.ended = true;
                ended.push(Draw::Ended { id: id.clone(), title: tool.title.clone(), ok: false, details: Vec::new() });
            }
        }
        ended
    }
}

// ---- what it asks of the user ---------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    Other,
}

/// One of the answers the agent offers to a permission.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub way: Way,
}

/// A permission the agent asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// The call it is about.
    pub call: String,
    pub title: String,
    pub kind: String,
    /// What it is to do, to be looked at before it is allowed.
    pub details: Vec<Detail>,
    pub offers: Vec<Offer>,
}

impl Ask {
    /// What a `session/request_permission` asks. The call it is about may
    /// not have been told of yet, or told of in part: what it says is added
    /// to what is known.
    pub fn of(params: &Value, transcript: &mut Transcript) -> (Ask, Vec<Draw>) {
        let call = params.get("toolCall").cloned().unwrap_or(Value::Null);
        let draws = if text(&call, "toolCallId").is_some() {
            transcript.tool_call(&call)
        } else {
            Vec::new()
        };
        let known = text(&call, "toolCallId").and_then(|id| transcript.tools.get_mut(id));
        let (title, kind, details) = match known {
            Some(tool) => {
                let mut details = Vec::new();
                if tool.kind == "execute"
                    && let Some(command) = tool.input.as_ref().and_then(command_of) {
                        details.push(Detail::Output(format!("$ {}", cut(&command, MOST_LINE))));
                    }
                details.extend(details_of(&tool.content, false));
                (tool.title.clone(), tool.kind.clone(), cap(details))
            }
            None => ("a tool call".to_string(), "other".to_string(), Vec::new()),
        };
        let offers = params
            .get("options")
            .and_then(Value::as_array)
            .map(|options| {
                options
                    .iter()
                    .filter_map(|option| {
                        Some(Offer {
                            id: text(option, "optionId")?.to_string(),
                            name: text(option, "name").unwrap_or("?").to_string(),
                            way: match text(option, "kind") {
                                Some("allow_once") => Way::AllowOnce,
                                Some("allow_always") => Way::AllowAlways,
                                Some("reject_once") => Way::RejectOnce,
                                Some("reject_always") => Way::RejectAlways,
                                _ => Way::Other,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let call = text(&call, "toolCallId").unwrap_or_default().to_string();
        (Ask { call, title, kind, details, offers }, draws)
    }

    /// The answer that allows just this.
    fn allowing(&self) -> Option<usize> {
        [Way::AllowOnce, Way::AllowAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }

    /// The answer that refuses just this.
    fn rejecting(&self) -> Option<usize> {
        [Way::RejectOnce, Way::RejectAlways]
            .iter()
            .find_map(|way| self.offers.iter().position(|offer| offer.way == *way))
    }
}

impl Approve {
    /// Which answer to give without asking, if one is.
    fn allows(self, ask: &Ask) -> Option<usize> {
        match self {
            Approve::Ask => None,
            Approve::All => ask.allowing(),
            Approve::Read if matches!(ask.kind.as_str(), "read" | "search" | "think" | "fetch") => {
                ask.allowing()
            }
            Approve::Read => None,
        }
    }
}

fn selected(ask: &Ask, at: usize) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": ask.offers[at].id}})
}

fn cancelled() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}

// ---- the conversation -------------------------------------------------------------------

/// What happens, for the engine to answer.
#[derive(Debug)]
pub enum Ev {
    Start,
    Agent(Message),
    /// The agent wrote something that is no message.
    Noise(String),
    /// A line of what the agent says on its error output.
    Log(String),
    /// The agent ended, with this code if it had one.
    Gone(Option<i32>),
    Key(Key),
    /// A line of input, where there is no keyboard to type on.
    Said(String),
    InputEnd,
    Tick,
    Resize(usize),
}

/// What the engine would have done.
#[derive(Debug)]
pub enum Out {
    /// Write this on the screen.
    Screen(String),
    /// Send this line to the agent.
    Agent(String),
    /// Tell the pane how this is.
    Told(Told),
    /// Tell a window that shows the conversation in its own way (see `chat`).
    Chat(chat::Event),
    /// End, with this code.
    Exit(i32),
}

/// What a window is told of the conversation, and what is kept of it, to tell
/// it again to a window that comes later.
#[derive(Default)]
struct Telling {
    on: bool,
    hello: Option<chat::Event>,
    /// What can be changed in the session, as it is now (no part of the conversation).
    settings: Option<chat::Event>,
    /// The commands of its own that the agent has, as they are now (no part of the conversation either).
    commands: Option<chat::Event>,
    /// How much of its context the session uses, and what it cost, as it is now (nor is this).
    usage: Option<chat::Event>,
    kept: VecDeque<chat::Event>,
    /// About how much is kept, in bytes.
    size: usize,
    /// What it is doing now, if it is at work.
    working: Option<chat::Event>,
    /// When a beat was last told.
    beat: Duration,
}

/// How often a window is told that the program is there, which is how a window that comes later knows that it
/// may ask it for all that was said.
const BEAT: Duration = Duration::from_secs(1);

/// The most that is kept to be told again: a conversation of a day is far
/// less.
const MOST_KEPT: usize = 1 << 20;
const MOST_KEPT_EVENTS: usize = 4000;
/// A message that is kept in one piece is at most so long, so that what is told
/// again is never an event too long for a window to take.
const MOST_PIECE: usize = 16 * 1024;

impl Telling {
    fn weight(event: &chat::Event) -> usize {
        64 + match event {
            chat::Event::Said { text, .. } | chat::Event::Thought { text } | chat::Event::User { text, .. } => text.len(),
            chat::Event::ToolEnded { details, .. } => details.len() * 80,
            chat::Event::Ask { details, .. } => details.len() * 80,
            chat::Event::Plan { steps } => steps.len() * 80,
            chat::Event::Output { lines, .. } => lines.len() * 80,
            _ => 0,
        }
    }

    /// Keeps an event to be told again. What is said in pieces is kept as
    /// one, up to a size.
    fn keep(&mut self, event: &chat::Event) {
        match (self.kept.back_mut(), event) {
            (Some(chat::Event::Said { text: kept, .. }), chat::Event::Said { text, fresh: false }) if kept.len() < MOST_PIECE => {
                kept.push_str(text);
                self.size += text.len();
            }
            (Some(chat::Event::Thought { text: kept }), chat::Event::Thought { text }) if kept.len() < MOST_PIECE => {
                kept.push_str(text);
                self.size += text.len();
            }
            _ => {
                self.size += Self::weight(event);
                self.kept.push_back(event.clone());
            }
        }
        while self.size > MOST_KEPT || self.kept.len() > MOST_KEPT_EVENTS {
            let Some(old) = self.kept.pop_front() else {
                break;
            };
            self.size = self.size.saturating_sub(Self::weight(&old));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// `initialize` was sent, and is waited for.
    Init(u64),
    Auth(u64),
    Session(u64),
    Idle,
    /// A prompt, with this id, is being worked on.
    Turn(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Nothing,
    Prompt,
    Words,
    Tool,
    Plan,
    Footer,
}

/// Where the writing is, so that what follows can start on a line of its own.
struct Page {
    fresh: bool,
    last: Block,
}

/// What the user says to the agent: words, and files that go along.
#[derive(Clone, Debug, Default, PartialEq)]
struct Saying {
    text: String,
    files: Vec<String>,
}

impl Saying {
    fn words(text: String) -> Saying {
        Saying { text, files: Vec::new() }
    }
}

struct Pending {
    id: Value,
    ask: Ask,
    choice: Choice,
    what: What,
    /// What a window knows the question by.
    chat_id: u64,
    /// What a window is told of the offers when it is not what the list says (the list has a row for words of the
    /// user's own, which a window has its own way to take), and how the answer may be given.
    window: Option<(Vec<String>, chat::Shape)>,
}

impl Pending {
    /// What the agent is answered when the user gives the question up.
    fn given_up(&self) -> Value {
        match self.what {
            What::Form { .. } => elicit::cancelled(),
            _ => cancelled(),
        }
    }
}

/// What an answer of the user is for.
enum What {
    /// A permission: the answer is one of the agent's offers.
    Permission,
    /// Questions of Cursor's (`cursor/ask_question`), put one after the
    /// other: the one that is asked, and what was answered to those before.
    Questions { queries: Vec<Query>, at: usize, answers: Vec<Value> },
    /// A plan of Cursor's (`cursor/create_plan`) to be accepted or not.
    Plan,
    /// A form that the agent asks to have filled in (`elicitation/create`), a field after the other: the field that
    /// is asked, and what was filled in of those before.
    Form { form: elicit::Form, at: usize, content: serde_json::Map<String, Value>, stage: Stage },
    /// The way to sign in to an agent that wants it, of those it offers (their ids and names); and what is said if
    /// none is chosen.
    SignIn { methods: Vec<(String, String)>, words: String },
}

/// How far the user is in filling in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The list, or the line of text, that the field is.
    Field,
    /// Words of their own, where none of the list is what they mean.
    Own,
}

/// What the user gave to the field that is asked.
#[derive(Debug)]
enum Given {
    /// A row of the list.
    Row(usize),
    /// Words that were written.
    Words(String),
    /// Some of the rows, and perhaps words of their own with them (what a window says).
    Several { rows: Vec<usize>, words: Option<String> },
    /// Nothing: it was let go of.
    Nothing,
}

impl From<Picked> for Given {
    fn from(picked: Picked) -> Given {
        match picked {
            Picked::Option(row) => Given::Row(row),
            Picked::Text(words) => Given::Words(words),
            Picked::Dismissed => Given::Nothing,
        }
    }
}

/// One of the questions that Cursor's agent asks: what it asks, and the
/// answers that it gives to choose from (their ids, and their words).
#[derive(Debug, Clone, PartialEq)]
struct Query {
    id: String,
    prompt: String,
    options: Vec<(String, String)>,
}

/// The questions that a `cursor/ask_question` asks. One that has nothing to
/// choose from is no question; the answers to one that may have more than one
/// are one here, which is what the list can do.
fn queries_of(params: &Value) -> Vec<Query> {
    let Some(list) = params.get("questions").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|question| {
            let options: Vec<(String, String)> = question
                .get("options")?
                .as_array()?
                .iter()
                .filter_map(|option| {
                    let id = text(option, "id")?;
                    Some((id.to_string(), text(option, "label").unwrap_or(id).to_string()))
                })
                .collect();
            (!options.is_empty()).then(|| Query {
                id: text(question, "id").unwrap_or_default().to_string(),
                prompt: text(question, "prompt").unwrap_or("?").to_string(),
                options,
            })
        })
        .collect()
}

/// A value that a setting may have, as the agent says it: by which of its fields.
fn choose_of(value: &Value, id: &str, name: &str) -> Option<chat::Choose> {
    let own = text(value, id)?;
    Some(chat::Choose {
        value: own.to_string(),
        name: text(value, name).unwrap_or(own).to_string(),
        note: text(value, "description").unwrap_or_default().to_string(),
    })
}

/// The options of the configuration of a session that are a choice among values (a select), with the values in
/// groups made one list.
fn settings_of(options: Option<&Value>) -> Vec<chat::Setting> {
    let Some(options) = options.and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .filter_map(|option| {
            let id = text(option, "id")?;
            if text(option, "type").is_some_and(|kind| kind != "select") {
                return None;
            }
            let mut choices = Vec::new();
            let mut take = |list: &Vec<Value>| {
                for value in list {
                    if let Some(inner) = value.get("options").and_then(Value::as_array) {
                        choices.extend(inner.iter().filter_map(|value| choose_of(value, "value", "name")));
                    } else if let Some(choice) = choose_of(value, "value", "name") {
                        choices.push(choice);
                    }
                }
            };
            take(option.get("options")?.as_array()?);
            (!choices.is_empty()).then(|| chat::Setting {
                id: id.to_string(),
                name: text(option, "name").unwrap_or(id).to_string(),
                category: text(option, "category").unwrap_or_default().to_string(),
                current: text(option, "currentValue").unwrap_or_default().to_string(),
                choices,
            })
        })
        .collect()
}

/// What stands in for a permission, for what is asked by other means: the
/// pane is told of it as of one.
fn standing_in(call: &str, title: &str) -> Ask {
    Ask { call: call.to_string(), title: title.to_string(), kind: "other".to_string(), details: Vec::new(), offers: Vec::new() }
}

/// The steps that Cursor's todos are: what is cancelled is done with.
fn steps_of(params: &Value) -> Vec<Step> {
    params
        .get("todos")
        .and_then(Value::as_array)
        .map(|todos| {
            todos
                .iter()
                .filter_map(|todo| {
                    let what = text(todo, "content")?;
                    Some(match text(todo, "status") {
                        Some("completed") => Step { what: what.to_string(), status: StepStatus::Done },
                        Some("cancelled") => Step { what: format!("{what} (cancelled)"), status: StepStatus::Done },
                        Some("in_progress") => Step { what: what.to_string(), status: StepStatus::Doing },
                        _ => Step { what: what.to_string(), status: StepStatus::Pending },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

struct Look {
    color: bool,
}

impl Look {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
    }
    fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
    fn bold(&self, text: &str) -> String {
        self.paint("1", text)
    }
    fn red(&self, text: &str) -> String {
        self.paint("31", text)
    }
    fn green(&self, text: &str) -> String {
        self.paint("32", text)
    }
    fn yellow(&self, text: &str) -> String {
        self.paint("33", text)
    }
    fn cyan(&self, text: &str) -> String {
        self.paint("36", text)
    }

    /// A line of what an agent wrote in Markdown, as a terminal can say it: a
    /// heading in bold, a bullet as a dot, `code` in colour, **bold** in bold.
    /// Where there is no colour it is left as it was written, which is also
    /// what reads best in a file.
    fn markdown(&self, line: &str) -> String {
        if !self.color {
            return line.to_string();
        }
        let indent = line.len() - line.trim_start().len();
        let (space, body) = line.split_at(indent);
        if let Some(heading) = body.trim_start_matches('#').strip_prefix(' ').filter(|_| body.starts_with('#')) {
            return format!("{space}{}", self.bold(&self.inline(heading)));
        }
        for bullet in ["- ", "* ", "+ "] {
            if let Some(rest) = body.strip_prefix(bullet) {
                return format!("{space}\u{2022} {}", self.inline(rest));
            }
        }
        format!("{space}{}", self.inline(body))
    }

    /// `code` in colour and **bold** in bold, inside a line. A mark that is not
    /// closed is left as it is.
    fn inline(&self, text: &str) -> String {
        let mut shown = String::new();
        let mut rest = text;
        while !rest.is_empty() {
            let code = rest.find('`');
            let bold = rest.find("**");
            let (at, mark) = match (code, bold) {
                (Some(code), Some(bold)) if code < bold => (code, "`"),
                (Some(code), None) => (code, "`"),
                (_, Some(bold)) => (bold, "**"),
                (None, None) => break,
            };
            let after = &rest[at + mark.len()..];
            match after.find(mark) {
                // Nothing between the marks is no mark at all.
                Some(end) if end > 0 => {
                    shown.push_str(&rest[..at]);
                    let inside = &after[..end];
                    shown.push_str(&if mark == "`" { self.cyan(inside) } else { self.bold(inside) });
                    rest = &after[end + mark.len()..];
                }
                _ => {
                    shown.push_str(&rest[..at + mark.len()]);
                    rest = after;
                }
            }
        }
        shown.push_str(rest);
        shown
    }
}

const SPIN: [&str; 10] = [
    "\u{280b}", "\u{2819}", "\u{2839}", "\u{2838}", "\u{283c}", "\u{2834}", "\u{2826}", "\u{2827}", "\u{2807}",
    "\u{280f}",
];

/// How long an agent has to answer `initialize`.
const START_WITHIN: Duration = Duration::from_secs(30);
/// How long after text was pasted a Return is not an answer.
const PASTE_THEN_RETURN: Duration = Duration::from_millis(1500);
/// How long a cancelled turn may take to end before it is said.
const CANCEL_TAKES: Duration = Duration::from_secs(10);
/// A session that another program still holds is asked for again after this long, and so many times: for as long as
/// it takes (a minute, for what Codex's shared server holds on to after its own screen was closed, whatever way it was
/// closed), and a little longer.
const HELD_RETRY_AFTER: Duration = Duration::from_secs(2);
const HELD_RETRIES: u32 = 40;

pub struct Engine {
    opts: Options,
    look: Look,
    phase: Phase,
    ids: u64,
    now: Duration,
    since: Duration,
    session: Option<String>,
    who: String,
    methods: Vec<(String, String)>,
    transcript: Transcript,
    line: Line,
    asks: VecDeque<Pending>,
    page: Page,
    /// What was said while it was busy, to be said when it is not.
    queue: VecDeque<Saying>,
    input_ended: bool,
    log: VecDeque<String>,
    told: Option<Told>,
    cancelling: Option<Duration>,
    cancel_said: bool,
    turn_began: Duration,
    thought_of: bool,
    /// What it is doing, for the line that shows it is at work.
    doing: Option<String>,
    spinner: bool,
    no_return_until: Option<Duration>,
    width: usize,
    /// Whether the agent's thoughts were being shown, in a line of their own.
    in_thought: bool,
    /// What a window that shows the conversation is told.
    chat: Telling,
    ask_ids: u64,
    /// What can be changed in the session, as the agent said.
    settings: Vec<chat::Setting>,
    /// The commands of its own that the agent has.
    commands: Vec<chat::Command>,
    /// Which of them the agent has a method of its own for (the older way to say modes and models), by id.
    older: Vec<(String, &'static str)>,
    /// What was asked of the agent to change, by the id of the request: which setting, what it was before, what it is to be.
    changes: HashMap<u64, (String, String, String)>,
    /// What the agent can do with a session of an earlier time, and with a picture, as it said.
    can_load: bool,
    can_resume: bool,
    can_image: bool,
    /// What a session that was gone back to said is being told again: it is not the agent at work.
    replaying: bool,
    /// When a session that another program held is asked for again, and how many times it was.
    retry_at: Option<Duration>,
    retries: u32,
    /// Whether the agent took a way of signing in that was given to it: one that is wanted again after it was is
    /// not asked for again, but said.
    signed_in: bool,
}

impl Engine {
    pub fn new(opts: Options) -> Engine {
        let width = opts.width;
        let chat = Telling { on: opts.chat, ..Telling::default() };
        let look = Look { color: opts.color };
        let who = opts
            .name
            .clone()
            .or_else(|| opts.command.first().map(|program| base_name(program)))
            .unwrap_or_default();
        Engine {
            opts,
            look,
            phase: Phase::Idle,
            ids: 0,
            now: Duration::ZERO,
            since: Duration::ZERO,
            session: None,
            who,
            methods: Vec::new(),
            transcript: Transcript::default(),
            line: Line::default(),
            asks: VecDeque::new(),
            page: Page { fresh: true, last: Block::Nothing },
            queue: VecDeque::new(),
            input_ended: false,
            log: VecDeque::new(),
            told: None,
            cancelling: None,
            cancel_said: false,
            turn_began: Duration::ZERO,
            thought_of: false,
            doing: None,
            spinner: false,
            no_return_until: None,
            width,
            in_thought: false,
            chat,
            ask_ids: 0,
            settings: Vec::new(),
            commands: Vec::new(),
            older: Vec::new(),
            changes: HashMap::new(),
            can_load: false,
            can_resume: false,
            can_image: false,
            replaying: false,
            retry_at: None,
            retries: 0,
            signed_in: false,
        }
    }

    pub fn on(&mut self, ev: Ev, now: Duration) -> Vec<Out> {
        self.now = now;
        let mut out = Vec::new();
        match ev {
            Ev::Start => self.start(&mut out),
            Ev::Agent(message) => self.agent(message, &mut out),
            Ev::Noise(line) | Ev::Log(line) => {
                if !line.trim().is_empty() {
                    self.log.push_back(line);
                    while self.log.len() > 8 {
                        self.log.pop_front();
                    }
                }
            }
            Ev::Gone(code) => self.gone(code, &mut out),
            Ev::Key(key) => self.key(key, &mut out),
            Ev::Said(line) => self.said(line, Vec::new(), &mut out),
            Ev::InputEnd => {
                self.input_ended = true;
                if self.phase == Phase::Idle && self.queue.is_empty() {
                    self.leave(0, &mut out);
                }
            }
            Ev::Tick => self.tick(&mut out),
            Ev::Resize(width) => self.width = width,
        }
        out
    }

    /// Ends: with the line that was being written finished.
    fn leave(&mut self, code: i32, out: &mut Vec<Out>) {
        if self.spinner {
            self.spinner = false;
            out.push(Out::Screen("\r\x1b[K".to_string()));
        }
        if !self.page.fresh {
            out.push(Out::Screen("\n".to_string()));
            self.page.fresh = true;
        }
        self.window(out, chat::Event::Over);
        out.push(Out::Exit(code));
    }

    fn next_id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }

    /// What a window knows a question by.
    fn next_ask(&mut self) -> u64 {
        self.ask_ids += 1;
        self.ask_ids
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = self.now;
    }

    // ---- writing

    /// Writes, taking away the line that says the agent is at work first.
    fn put(&mut self, out: &mut Vec<Out>, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut written = String::new();
        if self.spinner {
            written.push_str("\r\x1b[K");
            self.spinner = false;
        }
        written.push_str(text);
        self.page.fresh = text.ends_with('\n');
        out.push(Out::Screen(written));
    }

    /// Starts a block on a line of its own, an empty line after one of
    /// another kind.
    fn begin(&mut self, out: &mut Vec<Out>, block: Block, apart: bool) {
        let mut gap = String::new();
        if !self.page.fresh {
            gap.push('\n');
        }
        if self.page.last != Block::Nothing && (self.page.last != block || apart) {
            gap.push('\n');
        }
        self.page.last = block;
        self.in_thought = false;
        self.put(out, &gap);
    }

    /// A line of a block that goes on from the one before.
    fn line(&mut self, out: &mut Vec<Out>, block: Block, text: &str) {
        self.begin(out, block, false);
        self.put(out, &format!("{text}\n"));
    }

    /// A line that is about what just happened, and goes with it.
    fn note(&mut self, out: &mut Vec<Out>, text: &str) {
        if !self.page.fresh {
            self.put(out, "\n");
        }
        self.put(out, &format!("{text}\n"));
    }

    fn room(&self) -> usize {
        self.width.saturating_sub(6).max(20)
    }

    fn tell(&mut self, mut told: Told, out: &mut Vec<Out>) {
        told.agent = Some(self.who.clone());
        // At work, a step said again is not news; a new task always is.
        if told.task.is_none() && self.told.as_ref() == Some(&told) {
            return;
        }
        self.told = Some(told.clone());
        out.push(Out::Told(told));
    }

    // ---- what a window is told

    /// Tells a window what happened, and keeps it to tell again to one that
    /// comes later.
    fn window(&mut self, out: &mut Vec<Out>, event: chat::Event) {
        if !self.chat.on {
            return;
        }
        match &event {
            chat::Event::Working { .. } => self.chat.working = Some(event.clone()),
            chat::Event::Hello { .. } => self.chat.hello = Some(event.clone()),
            chat::Event::Settings { .. } => self.chat.settings = Some(event.clone()),
            chat::Event::Commands { .. } => self.chat.commands = Some(event.clone()),
            chat::Event::Usage { .. } => self.chat.usage = Some(event.clone()),
            chat::Event::Reset => {}
            chat::Event::Done { .. } | chat::Event::Over => {
                self.chat.working = None;
                self.chat.keep(&event);
            }
            _ => self.chat.keep(&event),
        }
        out.push(Out::Chat(event));
    }

    /// What the agent is doing, and for how long it has been at work.
    fn window_works(&mut self, out: &mut Vec<Out>, doing: Option<String>) {
        let secs = self.now.saturating_sub(self.turn_began).as_secs();
        self.window(out, chat::Event::Working { doing, secs });
    }

    /// What there is to show of what the agent said or did.
    fn window_draws(&mut self, draw: &Draw, stopped: bool, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        let event = match draw {
            Draw::Said { text, fresh } => chat::Event::Said { text: text.clone(), fresh: *fresh },
            Draw::Thought(text) => chat::Event::Thought { text: text.clone() },
            Draw::Began { id, title, kind } => {
                chat::Event::ToolBegan { id: id.clone(), title: title.clone(), kind: kind.clone() }
            }
            Draw::Ended { id, title, ok, details } => chat::Event::ToolEnded {
                id: id.clone(),
                title: title.clone(),
                ok: *ok,
                details: details.clone(),
                stopped,
            },
            Draw::Plan(steps) => chat::Event::Plan { steps: steps.clone() },
            Draw::Asked(text) => chat::Event::User { text: text.clone(), queued: false, files: Vec::new() },
            Draw::Output { id, lines } => chat::Event::Output { id: id.clone(), lines: lines.clone() },
        };
        self.window(out, event);
        // What it began is what it is doing: unless that was long ago, and is only told again.
        if let Draw::Began { title, .. } = draw
            && !self.replaying
        {
            self.window_works(out, Some(title.clone()));
        }
    }

    /// Says it all again, to a window that has none of it: from the beginning
    /// to where the conversation is.
    fn window_resend(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        out.push(Out::Chat(chat::Event::Reset));
        if let Some(hello) = self.chat.hello.clone() {
            out.push(Out::Chat(hello));
        }
        if let Some(settings) = self.chat.settings.clone() {
            out.push(Out::Chat(settings));
        }
        if let Some(commands) = self.chat.commands.clone() {
            out.push(Out::Chat(commands));
        }
        if let Some(usage) = self.chat.usage.clone() {
            out.push(Out::Chat(usage));
        }
        for event in self.chat.kept.iter().cloned() {
            out.push(Out::Chat(event));
        }
        if let (Phase::Turn(_), Some(chat::Event::Working { doing, .. })) = (self.phase, self.chat.working.clone()) {
            let secs = self.now.saturating_sub(self.turn_began).as_secs();
            out.push(Out::Chat(chat::Event::Working { doing, secs }));
        }
    }

    /// What the window says: the program takes it as it takes what is typed.
    fn window_says(&mut self, json: &str, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        let Ok(input) = serde_json::from_str::<chat::Input>(json) else {
            return;
        };
        match input {
            chat::Input::Say { text, files } => self.said(text, files, out),
            chat::Input::Answer { ask, choice } => {
                let Some(pending) = self.asks.front() else {
                    return;
                };
                // An answer to what is no longer asked is not an answer to what is.
                if pending.chat_id != ask {
                    return;
                }
                match choice {
                    Some(at) if at < pending.choice.options.len() => self.settle(Picked::Option(at), out),
                    // What is not one of the offers is no answer, and not a no.
                    Some(_) => {}
                    None => self.settle(Picked::Dismissed, out),
                }
            }
            chat::Input::Pick { ask, chosen, text } => {
                if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Form { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_form(pending, Given::Several { rows: chosen, words: text }, out);
                }
            }
            chat::Input::Reply { ask, text } => {
                if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Form { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_form(pending, Given::Words(text), out);
                }
            }
            chat::Input::Set { id, value } => self.change(&id, &value, out),
            chat::Input::Cancel => self.cancel(out),
            chat::Input::Resend => self.window_resend(out),
            chat::Input::Unqueue { at, text } => self.unqueue(at, &text, out),
        }
    }

    /// What waits for its turn is taken back, as the user asked: the message at this place, or, if it is not the one with these
    /// words any more (the hand was on its way while the one before it was taken up), the first that waits with them. A window
    /// is told, to drop the row; one that came later is told of it too, in its place.
    fn unqueue(&mut self, at: usize, text: &str, out: &mut Vec<Out>) {
        let place = match self.queue.get(at) {
            Some(waiting) if waiting.text == text => at,
            _ => match self.queue.iter().position(|waiting| waiting.text == text) {
                Some(found) => found,
                None => return,
            },
        };
        self.queue.remove(place);
        self.window(out, chat::Event::Unqueued { at: place });
    }

    /// What waits for its turn is given up, the oldest first, as a window is told: Stop is to stop, and not to go on to the
    /// next message at once. How many were given up.
    fn drop_queue(&mut self, out: &mut Vec<Out>) -> usize {
        let mut dropped = 0;
        while self.queue.pop_front().is_some() {
            self.window(out, chat::Event::Unqueued { at: 0 });
            dropped += 1;
        }
        dropped
    }

    // ---- getting started

    /// What this can do for an agent: little, besides asking the user.
    fn capabilities(&self) -> Value {
        let mut capabilities = json!({
            "fs": {"readTextFile": false, "writeTextFile": false},
            "terminal": false,
        });
        if self.opts.interactive {
            // The agent may ask the user for words, and for choices.
            capabilities["elicitation"] = json!({"form": {}});
        }
        capabilities
    }

    fn start(&mut self, out: &mut Vec<Out>) {
        let hello = chat::Event::Hello {
            who: self.who.clone(),
            cwd: tidy_home(&self.opts.cwd),
            ready: false,
            // A session that is gone back to is the one asked for, and is known from the start.
            session: self.opts.resume.clone(),
        };
        self.window(out, hello);
        let id = self.next_id();
        self.enter(Phase::Init(id));
        out.push(Out::Agent(request(
            id,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": self.capabilities(),
                "clientInfo": {
                    "name": "cursio",
                    "title": "Cursio",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }),
        )));
        let program = self.opts.command.first().cloned().unwrap_or_default();
        let note = self.look.dim(&format!("starting {}\u{2026}", base_name(&program)));
        self.note(out, &note);
    }

    fn fatal(&mut self, words: String, out: &mut Vec<Out>) {
        let shown = format!("{} {}", self.look.red("\u{2717}"), words);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words.clone(), bad: true });
        let log: Vec<String> = self.log.iter().rev().take(6).rev().cloned().collect();
        if !log.is_empty() {
            let lines = log.iter().map(|line| cut(line, 200)).collect::<Vec<_>>().join("\n");
            self.window(out, chat::Event::Note { text: lines, bad: false });
        }
        for line in log {
            let shown = self.look.dim(&format!("  {}", cut(&line, self.room())));
            self.note(out, &shown);
        }
        self.tell(Told { state: Some(AgentState::Error), message: Some(words), ..Told::default() }, out);
        self.leave(1, out);
    }

    fn initialized(&mut self, result: Value, out: &mut Vec<Out>) {
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            let words = match version {
                Some(other) => format!("the agent speaks version {other} of the protocol; this speaks {PROTOCOL}"),
                None => "the agent did not say which version of the protocol it speaks".to_string(),
            };
            self.fatal(words, out);
            return;
        }
        if let Some(info) = result.get("agentInfo") {
            let name = text(info, "title").or_else(|| text(info, "name"));
            if let Some(name) = name.filter(|name| !name.trim().is_empty() && self.opts.name.is_none()) {
                self.who = match text(info, "version") {
                    Some(version) if !name.contains(version) => format!("{name} {version}"),
                    _ => name.to_string(),
                };
            }
        }
        let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
        self.can_load = can.get("loadSession").and_then(Value::as_bool).unwrap_or(false);
        self.can_resume = can.get("sessionCapabilities").and_then(|sessions| sessions.get("resume")).is_some_and(|resume| !resume.is_null());
        self.can_image = can.get("promptCapabilities").and_then(|prompts| prompts.get("image")).and_then(Value::as_bool).unwrap_or(false);
        self.methods = result
            .get("authMethods")
            .and_then(Value::as_array)
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(|method| {
                        let id = text(method, "id")?;
                        Some((id.to_string(), text(method, "name").unwrap_or(id).to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        match self.opts.auth.clone() {
            Some(method) => self.sign_in(&method, out),
            None => self.new_session(out),
        }
    }

    /// Signs in to the agent by one of the ways it offers. What comes of it is waited for as long as it takes: a way
    /// may be one that is gone through in a browser.
    fn sign_in(&mut self, method: &str, out: &mut Vec<Out>) {
        let id = self.next_id();
        self.enter(Phase::Auth(id));
        out.push(Out::Agent(request(id, "authenticate", json!({"methodId": method}))));
    }

    /// An agent that wants signing in, and a person who is there: the ways it offers are asked, as a question of the
    /// agent's would be, and what the agent said of why it wants it goes with it. (Where nobody is there, it is said
    /// how to sign in, and that is the end.)
    fn ask_to_sign_in(&mut self, why: &str, words: String, out: &mut Vec<Out>) {
        let question = format!("Sign in to {}?", self.who);
        let methods = self.methods.clone();
        let names = methods.iter().map(|(_, name)| name.clone()).collect();
        let mut ask = standing_in("sign-in", &question);
        ask.details = vec![Detail::Output(why.to_string())];
        let chat_id = self.next_ask();
        self.asks.push_back(Pending {
            id: Value::Null,
            ask,
            choice: Choice::new(question, names),
            what: What::SignIn { methods, words },
            chat_id,
            window: None,
        });
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    /// The user chose a way to sign in, or gave it up.
    fn settle_sign_in(&mut self, pending: Pending, picked: Picked, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { what, chat_id, .. } = pending;
        let What::SignIn { methods, words } = what else {
            return;
        };
        match picked {
            Picked::Option(at) if at < methods.len() => {
                let (method, name) = methods[at].clone();
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(name.clone()), ok: true });
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&format!("signing in: {name}")));
                self.line(out, Block::Tool, &shown);
                self.tell(
                    Told { state: Some(AgentState::Working), activity: Some("Signing in\u{2026}".to_string()), ..Told::default() },
                    out,
                );
                self.sign_in(&method, out);
            }
            _ => {
                self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
                self.fatal(words, out);
            }
        }
    }

    fn new_session(&mut self, out: &mut Vec<Out>) {
        let id = self.next_id();
        let cwd = self.opts.cwd.to_string_lossy().into_owned();
        let Some(earlier) = self.opts.resume.clone() else {
            self.enter(Phase::Session(id));
            out.push(Out::Agent(request(id, "session/new", json!({"cwd": cwd, "mcpServers": []}))));
            return;
        };
        // Going back to a session: the agent tells what was said in it (`session/load`) where it can, and where it
        // cannot, only goes on from it (`session/resume`), and what was said is not shown.
        let method = if self.can_load {
            "session/load"
        } else if self.can_resume {
            "session/resume"
        } else {
            self.fatal("this agent cannot go back to a session of an earlier time".to_string(), out);
            return;
        };
        self.session = Some(earlier.clone());
        self.replaying = method == "session/load";
        self.enter(Phase::Session(id));
        out.push(Out::Agent(request(id, method, json!({"sessionId": earlier, "cwd": cwd, "mcpServers": []}))));
    }

    fn session_ready(&mut self, result: Value, out: &mut Vec<Out>) {
        // A session that was gone back to is not told of again: it is the one that was asked for.
        let Some(session) = text(&result, "sessionId").map(str::to_string).or_else(|| self.opts.resume.clone()) else {
            self.fatal("the agent began no session".to_string(), out);
            return;
        };
        // The last of what the user said that was told again is whole now.
        for draw in self.transcript.whole_asked() {
            self.show(draw, out);
        }
        self.replaying = false;
        self.session = Some(session);
        self.learn_settings(&result, out);
        let folder = tidy_home(&self.opts.cwd);
        let known = self.session.clone();
        self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: folder.clone(), ready: true, session: known });
        // What was said of it while it signed in (at work, on that) is not to be said of it for good: an agent that is
        // up waits to be talked to.
        if self.told.as_ref().is_some_and(|told| told.state.is_some()) {
            self.tell(Told::default(), out);
        }
        let banner = format!("{} {}", self.look.bold(&self.who), self.look.dim(&format!("\u{b7} {folder}")));
        self.note(out, &banner);
        if self.opts.interactive {
            let hint = self.look.dim("Ctrl-C stops what it is doing \u{b7} Ctrl-D leaves");
            self.note(out, &hint);
        }
        self.enter(Phase::Idle);
        self.next(out);
    }

    fn session_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
        // A session that another program holds is let go of in a moment when that program is on its way out: it was in
        // this pane a moment ago (the agent was switched to its other form), or it is being quit. It is asked for
        // again a few times before it is said that there is none.
        if self.opts.resume.is_some() && held_by_another(&failure) && self.retries < HELD_RETRIES {
            self.retries += 1;
            self.retry_at = Some(self.now + HELD_RETRY_AFTER);
            if self.retries == 1 {
                let words = "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}";
                let shown = self.look.dim(words);
                self.note(out, &shown);
                // A window shows it too: what it would have is a chat that is starting, and nothing to say why for a minute.
                self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
            }
            return;
        }
        let mut words = format!("no session: {}", failure.said());
        let wants_signing_in = failure.code == AUTH_REQUIRED || failure.message.to_lowercase().contains("auth");
        if wants_signing_in {
            if self.methods.is_empty() {
                words.push_str(" (it wants you signed in, and names no way to)");
            } else {
                let ways: Vec<String> = self
                    .methods
                    .iter()
                    .map(|(id, name)| if id == name { id.clone() } else { format!("{id} ({name})") })
                    .collect();
                words.push_str(&format!("; sign in with --auth: {}", ways.join(", ")));
            }
        }
        // A person is there, and the agent offers ways to sign in: they are asked, and one answer does it (not twice:
        // an agent that wants it again after a way it took has more wrong than that).
        if wants_signing_in && !self.methods.is_empty() && self.opts.interactive && self.opts.auth.is_none() && !self.signed_in {
            return self.ask_to_sign_in(&failure.said(), words, out);
        }
        self.fatal(words, out);
    }

    // ---- what can be changed in the session

    /// What the agent says can be changed: the options of its configuration (`configOptions`), or, in the
    /// older way of saying it, its modes and its models. A window is told all of it each time it changes.
    fn learn_settings(&mut self, said: &Value, out: &mut Vec<Out>) {
        let mut settings = settings_of(said.get("configOptions"));
        let mut older = Vec::new();
        if settings.is_empty() {
            if let Some(modes) = said.get("modes") {
                let choices = modes
                    .get("availableModes")
                    .and_then(Value::as_array)
                    .map(|modes| modes.iter().filter_map(|mode| choose_of(mode, "id", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
                if let (Some(current), false) = (text(modes, "currentModeId"), choices.is_empty()) {
                    settings.push(chat::Setting {
                        id: "mode".into(),
                        name: "Mode".into(),
                        category: "mode".into(),
                        current: current.to_string(),
                        choices,
                    });
                    older.push(("mode".to_string(), "session/set_mode"));
                }
            }
            if let Some(models) = said.get("models") {
                let choices = models
                    .get("availableModels")
                    .and_then(Value::as_array)
                    .map(|models| models.iter().filter_map(|model| choose_of(model, "modelId", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
                if let (Some(current), false) = (text(models, "currentModelId"), choices.is_empty()) {
                    settings.push(chat::Setting {
                        id: "model".into(),
                        name: "Model".into(),
                        category: "model".into(),
                        current: current.to_string(),
                        choices,
                    });
                    older.push(("model".to_string(), "session/set_model"));
                }
            }
        }
        if settings.is_empty() && self.settings.is_empty() {
            return;
        }
        if !older.is_empty() || said.get("configOptions").is_some() {
            self.older = older;
        }
        self.settings = settings;
        self.told_settings(out);
    }

    fn told_settings(&mut self, out: &mut Vec<Out>) {
        let items = self.settings.clone();
        self.window(out, chat::Event::Settings { items });
    }

    /// The commands of its own that the agent says it has (`/compact`, `/review`): a window offers them when a
    /// message begins with `/`. They are said again whenever they change, and told to the window when they do.
    fn learn_commands(&mut self, update: &Value, out: &mut Vec<Out>) {
        let items = commands_of(update);
        if items == self.commands {
            return;
        }
        self.commands = items.clone();
        self.window(out, chat::Event::Commands { items });
    }

    /// How much of its context the session uses and what it cost so far (`usage_update`): a window shows it by the field. What
    /// is said again as it was is no news, and an agent that never says it has nothing shown.
    fn learn_usage(&mut self, update: &Value, out: &mut Vec<Out>) {
        let Some(usage) = usage_of(update) else {
            return;
        };
        if self.chat.usage.as_ref() != Some(&usage) {
            self.window(out, usage);
        }
    }

    /// The value of a setting is what the agent says now.
    fn set_current(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        let Some(setting) = self.settings.iter_mut().find(|setting| setting.id == id) else {
            return;
        };
        if setting.current == value {
            return;
        }
        setting.current = value.to_string();
        self.told_settings(out);
    }

    /// The user changes a setting: the agent is asked to, and what it will say is what it is; until it says, the
    /// window is told that it is.
    fn change(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        let Some(setting) = self.settings.iter().find(|setting| setting.id == id) else {
            return;
        };
        if setting.current == value || !setting.choices.iter().any(|choice| choice.value == value) {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let before = setting.current.clone();
        let call = self.next_id();
        let (method, params) = match self.older.iter().find(|(own, _)| own == id) {
            Some((_, "session/set_mode")) => ("session/set_mode", json!({"sessionId": session, "modeId": value})),
            Some((_, method)) => (*method, json!({"sessionId": session, "modelId": value})),
            None => ("session/set_config_option", json!({"sessionId": session, "configId": id, "value": value})),
        };
        out.push(Out::Agent(request(call, method, params)));
        self.changes.insert(call, (id.to_string(), before, value.to_string()));
        self.set_current(id, value, out);
    }

    /// The agent answered a change: what it says is what the settings are, or it did not, and they are what they were.
    fn changed(&mut self, id: &str, before: &str, value: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        match result {
            Ok(result) => {
                if result.get("configOptions").is_some() {
                    self.learn_settings(&result, out);
                }
                let name = self
                    .settings
                    .iter()
                    .find(|setting| setting.id == id)
                    .map(|setting| format!("{}: {}", setting.name.to_lowercase(), setting.current_name()))
                    .unwrap_or_else(|| format!("{id}: {value}"));
                let shown = self.look.dim(&format!("\u{b7} {name}"));
                self.line(out, Block::Tool, &shown);
            }
            Err(failure) => {
                self.set_current(id, before, out);
                let words = format!("could not change {id} to {value}: {}", failure.said());
                let shown = format!("{} {}", self.look.red("\u{2717}"), words);
                self.line(out, Block::Tool, &shown);
                self.window(out, chat::Event::Note { text: words, bad: true });
            }
        }
    }

    // ---- what the agent sends

    fn agent(&mut self, message: Message, out: &mut Vec<Out>) {
        match message {
            Message::Response { id, result } => self.answered(&id, result, out),
            Message::Notice { method, params } => match method.as_str() {
                "session/update" => self.updated(&params, out),
                // What Cursor's agent adds, that is told and needs no answer.
                "cursor/update_todos" => self.todos(&params, out),
                "cursor/task" => self.helper(&params, out),
                "cursor/generate_image" => self.image(&params, out),
                _ => {}
            },
            Message::Request { id, method, params } => match method.as_str() {
                "session/request_permission" => self.permission(id, &params, out),
                // What Cursor's agent asks of the user besides: the agent waits
                // for each, and the pane says it does.
                "cursor/ask_question" => self.questions(id, &params, out),
                "cursor/create_plan" => self.plan(id, &params, out),
                // What agents ask by the standard way of asking a user for words: a form.
                "elicitation/create" => self.elicit(id, &params, out),
                // The same that are told, when they come as requests: answered
                // as it takes them.
                "cursor/update_todos" => {
                    self.todos(&params, out);
                    let todos = params.get("todos").cloned().unwrap_or_else(|| json!([]));
                    out.push(Out::Agent(reply(&id, json!({"outcome": {"outcome": "accepted", "todos": todos}}))));
                }
                "cursor/task" => {
                    self.helper(&params, out);
                    out.push(Out::Agent(reply(&id, json!({"outcome": {"outcome": "completed"}}))));
                }
                "cursor/generate_image" => {
                    self.image(&params, out);
                    let no = json!({"outcome": {"outcome": "rejected", "reason": "this client makes no pictures"}});
                    out.push(Out::Agent(reply(&id, no)));
                }
                other => out.push(Out::Agent(refuse(
                    &id,
                    NO_SUCH_METHOD,
                    &format!("{other}: this client does not do that"),
                ))),
            },
        }
    }

    fn answered(&mut self, id: &Value, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let Some(id) = id.as_u64() else {
            return;
        };
        if let Some((setting, before, value)) = self.changes.remove(&id) {
            self.changed(&setting, &before, &value, result, out);
            return;
        }
        match (self.phase, result) {
            (Phase::Init(mine), Ok(result)) if mine == id => self.initialized(result, out),
            (Phase::Init(mine), Err(failure)) if mine == id => {
                self.fatal(format!("the agent did not take `initialize`: {}", failure.said()), out);
            }
            (Phase::Auth(mine), Ok(_)) if mine == id => {
                self.signed_in = true;
                self.new_session(out);
            }
            (Phase::Auth(mine), Err(failure)) if mine == id => {
                // Where a way was chosen from a list, another may be: they are asked again, with what went wrong.
                if self.opts.auth.is_none() && self.opts.interactive && !self.methods.is_empty() {
                    let ways: Vec<String> = self
                        .methods
                        .iter()
                        .map(|(id, name)| if id == name { id.clone() } else { format!("{id} ({name})") })
                        .collect();
                    let words = format!("signing in failed: {}; sign in with --auth: {}", failure.said(), ways.join(", "));
                    let shown = format!("{} signing in failed: {}", self.look.red("\u{2717}"), failure.said());
                    self.note(out, &shown);
                    self.window(out, chat::Event::Note { text: format!("signing in failed: {}", failure.said()), bad: true });
                    return self.ask_to_sign_in(&failure.said(), words, out);
                }
                self.fatal(format!("signing in failed: {}", failure.said()), out);
            }
            (Phase::Session(mine), Ok(result)) if mine == id => self.session_ready(result, out),
            (Phase::Session(mine), Err(failure)) if mine == id => self.session_failed(failure, out),
            (Phase::Turn(mine), result) if mine == id => self.turn_over(result, out),
            _ => {}
        }
    }

    fn updated(&mut self, params: &Value, out: &mut Vec<Out>) {
        if let (Some(mine), Some(theirs)) = (self.session.as_deref(), text(params, "sessionId"))
            && mine != theirs {
                return;
            }
        let Some(update) = params.get("update") else {
            return;
        };
        match text(update, "sessionUpdate") {
            Some("config_option_update") => {
                self.learn_settings(update, out);
                return;
            }
            Some("current_mode_update") => {
                if let Some(mode) = text(update, "currentModeId") {
                    self.set_current("mode", mode, out);
                }
                return;
            }
            Some("available_commands_update") => {
                self.learn_commands(update, out);
                return;
            }
            Some("usage_update") => {
                self.learn_usage(update, out);
                return;
            }
            _ => {}
        }
        for draw in self.transcript.update(update) {
            self.show(draw, out);
        }
    }

    fn show(&mut self, draw: Draw, out: &mut Vec<Out>) {
        self.window_draws(&draw, false, out);
        match draw {
            Draw::Said { text, fresh } => {
                if self.page.last != Block::Words || self.in_thought || fresh {
                    // What it thought is set apart from what it says.
                    let apart = fresh || self.in_thought;
                    self.begin(out, Block::Words, apart);
                }
                self.put(out, &text);
            }
            Draw::Thought(piece) => {
                if self.opts.thoughts {
                    if !self.in_thought {
                        self.begin(out, Block::Words, true);
                        self.in_thought = true;
                    }
                    let shown = self.look.dim(&piece);
                    self.put(out, &shown);
                } else if !self.thought_of {
                    self.thought_of = true;
                    let shown = self.look.dim("\u{b7} thinking");
                    self.line(out, Block::Tool, &shown);
                }
            }
            Draw::Began { title, kind, .. } => {
                let mut shown = format!("{} {}", self.look.cyan("\u{25cf}"), cut(&title, self.room()));
                if kind != "other" && !kind.is_empty() {
                    shown.push_str(&self.look.dim(&format!("  {kind}")));
                }
                self.line(out, Block::Tool, &shown);
                // What was done long ago is not what is being done: the rail is told of the latter.
                if !self.replaying {
                    self.transcript.stepped();
                    self.doing = Some(title.clone());
                    // omp asks first, and tells of the tool that asks after it: an agent that waits for an answer is not at
                    // work, whatever it began. What it began is what it is at once the answer is given.
                    if self.asks.is_empty() {
                        self.tell(
                            Told { state: Some(AgentState::Working), activity: Some(title), ..Told::default() },
                            out,
                        );
                    }
                }
            }
            Draw::Asked(words) => {
                let shown = format!("{}{}", self.look.bold("\u{203a} "), cut(&words.replace('\n', " "), self.room()));
                self.line(out, Block::Prompt, &shown);
            }
            Draw::Ended { ok, details, .. } => {
                if !ok {
                    let shown = format!("  {}", self.look.red("\u{2717} failed"));
                    self.line(out, Block::Tool, &shown);
                }
                for detail in glance(&details) {
                    let shown = self.detail(&detail);
                    self.line(out, Block::Tool, &shown);
                }
            }
            // The screen has what a card is opened to show, as far as it shows any (see `Ended`).
            Draw::Output { .. } => {}
            Draw::Plan(steps) => {
                self.begin(out, Block::Plan, true);
                // How far it has come, then each step: done, at it, and to do.
                let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
                let heading = self.look.dim(&format!("  Steps {done}/{}", steps.len()));
                self.put(out, &format!("{heading}\n"));
                for step in steps {
                    let shown = match step.status {
                        StepStatus::Done => self.look.dim(&format!("  \u{2713} {}", cut(&step.what, self.room()))),
                        StepStatus::Doing => format!(
                            "  {} {}",
                            self.look.yellow("\u{25b8}"),
                            self.look.bold(&cut(&step.what, self.room()))
                        ),
                        StepStatus::Pending => format!("  \u{25cb} {}", cut(&step.what, self.room())),
                    };
                    self.put(out, &format!("{shown}\n"));
                }
            }
        }
    }

    fn detail(&self, detail: &Detail) -> String {
        let room = self.room().saturating_sub(4);
        match detail {
            Detail::Output(line) => format!("    {}", self.look.dim(&format!("\u{2502} {}", cut(line, room)))),
            Detail::File(path) => format!("    {}", self.look.cyan(&format!("~ {}", cut(path, room)))),
            Detail::Added(line) => format!("    {}", self.look.green(&format!("+ {}", cut(line, room)))),
            Detail::Removed(line) => format!("    {}", self.look.red(&format!("- {}", cut(line, room)))),
            Detail::Same(line) => format!("    {}", self.look.dim(&format!("  {}", cut(line, room)))),
            Detail::Skip(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} unchanged lines"))),
            Detail::More(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} more lines"))),
            Detail::Left(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} lines left out"))),
        }
    }

    // ---- permissions

    fn permission(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let (ask, draws) = Ask::of(params, &mut self.transcript);
        for draw in draws {
            self.show(draw, out);
        }
        if let Some(at) = self.opts.approve.allows(&ask) {
            out.push(Out::Agent(reply(&id, selected(&ask, at))));
            let shown = format!(
                "  {} {}",
                self.look.green("\u{2713}"),
                self.look.dim(&format!("{} (--approve)", ask.offers[at].name))
            );
            self.line(out, Block::Tool, &shown);
            return;
        }
        if !self.opts.interactive {
            // Nobody is there to ask. Saying no is the safe answer.
            let answer = match ask.rejecting() {
                Some(at) => selected(&ask, at),
                None => cancelled(),
            };
            out.push(Out::Agent(reply(&id, answer)));
            let shown = format!(
                "  {} {}",
                self.look.red("\u{2717}"),
                self.look.dim(&format!("not allowed: {} (nobody to ask; see --approve)", ask.title))
            );
            self.line(out, Block::Tool, &shown);
            return;
        }
        let question = format!("Allow \u{201c}{}\u{201d}?", cut(&ask.title, self.room().saturating_sub(10)));
        let names = ask.offers.iter().map(|offer| offer.name.clone()).collect();
        let chat_id = self.next_ask();
        self.asks.push_back(Pending { id, ask, choice: Choice::new(question, names), what: What::Permission, chat_id, window: None });
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    // ---- what Cursor's agent adds to the protocol

    /// `cursor/ask_question`: questions with answers to choose from, put one
    /// after the other, and what was chosen is sent when they are all
    /// answered. Where nobody is, they are skipped, and it is told so.
    fn questions(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let queries = queries_of(params);
        let Some(first) = queries.first() else {
            let none = json!({"outcome": {"outcome": "skipped", "reason": "there was nothing to choose from"}});
            out.push(Out::Agent(reply(&id, none)));
            return;
        };
        if !self.opts.interactive {
            let nobody = json!({"outcome": {"outcome": "skipped", "reason": "nobody is there to ask"}});
            out.push(Out::Agent(reply(&id, nobody)));
            let shown = format!("  {}", self.look.dim(&format!("not answered: {} (nobody to ask)", cut(&first.prompt, self.room()))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        let call = text(params, "toolCallId").unwrap_or_default();
        let ask = standing_in(call, &first.prompt);
        let choice = Choice::new(first.prompt.clone(), first.options.iter().map(|(_, words)| words.clone()).collect());
        let chat_id = self.next_ask();
        self.asks.push_back(Pending { id, ask, choice, what: What::Questions { queries, at: 0, answers: Vec::new() }, chat_id, window: None });
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    // ---- what agents ask by elicitation

    /// `elicitation/create`: a form for the user to fill in, a field after the other (a choice, some choices, a
    /// yes or no, a line of text). What was filled in is sent back when all of it is. Where nobody is, the agent
    /// is told that it was declined.
    fn elicit(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let Some(form) = elicit::form_of(params) else {
            out.push(Out::Agent(reply(&id, elicit::declined())));
            return;
        };
        if !self.opts.interactive {
            out.push(Out::Agent(reply(&id, elicit::declined())));
            let what = first_line(&elicit::title_of(&form)).unwrap_or_default();
            let shown = format!("  {}", self.look.dim(&format!("not answered: {} (nobody to ask)", cut(&what, self.room()))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        let chat_id = self.next_ask();
        let pending = self.field_pending(id, form, 0, serde_json::Map::new(), Stage::Field, chat_id);
        self.asks.push_back(pending);
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    /// A field of a form as it is asked: the list or the line that the user answers, and what a window is told.
    fn field_pending(
        &self,
        id: Value,
        form: elicit::Form,
        at: usize,
        content: serde_json::Map<String, Value>,
        stage: Stage,
        chat_id: u64,
    ) -> Pending {
        let room = self.room();
        let field = form.fields[at].clone();
        let asking = elicit::asking(&form, at);
        let ask = standing_in("", &asking);
        // What it asks, a line of it each; and what the field says of itself, dimmed, after.
        let mut lines: Vec<String> = asking.lines().map(|line| cut(line, room.saturating_sub(4))).collect();
        if form.fields.len() > 1
            && let Some(first) = lines.first_mut()
        {
            // Which of how many, for a form of more than one field.
            first.push_str(&format!(" ({}/{})", at + 1, form.fields.len()));
        }
        if let Some(note) = field.note.as_deref().and_then(|note| note.lines().find(|line| !line.trim().is_empty())) {
            lines.push(self.look.dim(&cut(note.trim(), room.saturating_sub(4))));
        }
        let question = lines.join("\n");
        let rows = |options: &[(String, String)]| -> Vec<String> {
            options
                .iter()
                .enumerate()
                .map(|(at, (_, words))| {
                    let note = field.notes.get(at).map(String::as_str).unwrap_or_default();
                    cut(&elicit::worded(words, note), room.saturating_sub(12))
                })
                .collect()
        };
        let own = field.other.as_ref().map(|(_, words)| words.clone());
        let base = chat::Shape {
            head: field.note.clone(),
            step: (form.fields.len() > 1).then_some((at, form.fields.len())),
            ..chat::Shape::default()
        };
        let line_of = |words: Option<String>| chat::Shape {
            free: Some(words.unwrap_or_else(|| "Type the answer\u{2026}".to_string())),
            ..base.clone()
        };
        let (mut choice, window) = match &field.kind {
            Kind::One { options, default } => {
                let mut shown = rows(options);
                if let Some(own) = &own {
                    shown.push(format!("{own}\u{2026}"));
                }
                let mut choice = Choice::new(question.clone(), shown);
                choice.cursor = default.unwrap_or(0);
                let offers = options.iter().map(|(_, words)| words.clone()).collect();
                let shape = chat::Shape { notes: field.notes.clone(), pick: *default, free: own.clone(), ..base.clone() };
                (choice, (offers, shape))
            }
            Kind::Many { options } => {
                let mut shown = rows(options);
                if let Some(own) = &own {
                    shown.push(format!("{own}\u{2026}"));
                }
                let choice = Choice::some(question.clone(), shown, "Send".to_string());
                let offers = options.iter().map(|(_, words)| words.clone()).collect();
                let shape = chat::Shape { notes: field.notes.clone(), multi: true, free: own.clone(), ..base.clone() };
                (choice, (offers, shape))
            }
            Kind::Yes => {
                let choice = Choice::new(question.clone(), vec![elicit::YES.to_string(), elicit::NO.to_string()]);
                let shape = chat::Shape { pick: Some(0), ..base.clone() };
                (choice, (vec![elicit::YES.to_string(), elicit::NO.to_string()], shape))
            }
            Kind::Text { default } => {
                let mut choice = Choice::text(question.clone());
                if let Some(default) = default {
                    choice.apply(&Key::Paste(default.clone()));
                    choice.take_changed();
                }
                (choice, (Vec::new(), line_of(None)))
            }
            Kind::Number { whole } => {
                let choice = Choice::text(question.clone());
                let words = if *whole { "Type a whole number\u{2026}" } else { "Type a number\u{2026}" };
                (choice, (Vec::new(), line_of(Some(words.to_string()))))
            }
        };
        if stage == Stage::Own {
            // Words of their own are asked in the place of the list.
            let words = own.clone().unwrap_or_else(|| "Other".to_string());
            choice = Choice::text(format!("{question}\n{}", self.look.dim(&cut(&words, room.saturating_sub(4)))));
        }
        Pending { id, ask, choice, what: What::Form { form, at, content, stage }, chat_id, window: Some(window) }
    }

    /// `cursor/create_plan`: the plan is shown, and it is asked whether it is
    /// accepted. The agent does not go on before it is.
    fn plan(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let name = text(params, "name").unwrap_or("The plan").to_string();
        if self.chat.on {
            let mut body = format!("**Plan: {name}**");
            for part in [text(params, "overview"), text(params, "plan")].into_iter().flatten() {
                if !part.trim().is_empty() {
                    body.push_str("\n\n");
                    body.push_str(part.trim_end());
                }
            }
            self.window(out, chat::Event::Said { text: body, fresh: true });
        }
        self.begin(out, Block::Plan, true);
        let heading = self.look.bold(&format!("Plan: {}", cut(&name, self.room())));
        self.put(out, &format!("{heading}\n"));
        if let Some(overview) = text(params, "overview").filter(|overview| !overview.trim().is_empty()) {
            let shown = self.look.dim(&cut(overview, self.room()));
            self.put(out, &format!("{shown}\n"));
        }
        let room = self.room();
        let lines: Vec<&str> = text(params, "plan").unwrap_or_default().lines().collect();
        // A fenced piece of code is said as it is, dimmed; the rest is Markdown.
        let mut fenced = false;
        for line in lines.iter().take(MOST_PLAN) {
            let shown = if line.trim_start().starts_with("```") {
                fenced = !fenced;
                self.look.dim(&cut(line, room))
            } else if fenced {
                self.look.dim(&cut(line, room))
            } else {
                self.look.markdown(&cut(line, room))
            };
            self.put(out, &format!("  {shown}\n"));
        }
        if lines.len() > MOST_PLAN {
            let more = self.look.dim(&format!("  \u{2026} {} more lines", lines.len() - MOST_PLAN));
            self.put(out, &format!("{more}\n"));
        }
        let steps = steps_of(params);
        if !steps.is_empty() {
            self.show(Draw::Plan(steps), out);
        }
        if !self.opts.interactive {
            let nobody = json!({"outcome": {"outcome": "rejected", "reason": "nobody is there to accept it"}});
            out.push(Out::Agent(reply(&id, nobody)));
            return;
        }
        let ask = standing_in(text(params, "toolCallId").unwrap_or_default(), &name);
        let choice = Choice::new(
            format!("Accept \u{201c}{}\u{201d}?", cut(&name, self.room().saturating_sub(12))),
            vec!["Accept the plan".to_string(), "Not this plan".to_string()],
        );
        let chat_id = self.next_ask();
        self.asks.push_back(Pending { id, ask, choice, what: What::Plan, chat_id, window: None });
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    /// `cursor/update_todos`: what it means to do, as it is now.
    fn todos(&mut self, params: &Value, out: &mut Vec<Out>) {
        let steps = steps_of(params);
        if !steps.is_empty() {
            self.show(Draw::Plan(steps), out);
        }
    }

    /// `cursor/task`: a helper of the agent did something.
    fn helper(&mut self, params: &Value, out: &mut Vec<Out>) {
        let what = text(params, "description").unwrap_or("a task");
        let kind = match params.get("subagentType") {
            Some(Value::String(kind)) => kind.replace('_', " "),
            Some(other) => text(other, "custom").unwrap_or("helper").to_string(),
            None => "helper".to_string(),
        };
        let mut shown = format!("{} {}", self.look.cyan("\u{25b8}"), cut(&format!("{kind}: {what}"), self.room()));
        let took = params.get("durationMs").and_then(Value::as_u64);
        let call = text(params, "toolCallId").unwrap_or(what).to_string();
        self.window(out, chat::Event::ToolEnded { id: call, title: format!("{kind}: {what}"), ok: true, details: Vec::new(), stopped: false });
        if let Some(took) = took {
            shown.push_str(&self.look.dim(&format!("  {}", took_words(Duration::from_millis(took)))));
        }
        self.line(out, Block::Tool, &shown);
        let note = crate::wire::SubagentNote {
            id: text(params, "toolCallId").unwrap_or(what).to_string(),
            name: Some(kind),
            task: Some(what.to_string()),
            activity: None,
            done: took.is_some(),
        };
        self.tell(Told { subagent: Some(note), ..Told::default() }, out);
    }

    /// `cursor/generate_image`: a picture was made.
    fn image(&mut self, params: &Value, out: &mut Vec<Out>) {
        let what = text(params, "description").unwrap_or("a picture");
        let mut shown = format!("{} {}", self.look.cyan("\u{25b8}"), cut(&format!("picture: {what}"), self.room()));
        let mut details = Vec::new();
        if let Some(path) = text(params, "filePath") {
            shown.push_str(&self.look.dim(&format!("  {path}")));
            details.push(Detail::File(path.to_string()));
        }
        let call = text(params, "toolCallId").unwrap_or(what).to_string();
        self.window(out, chat::Event::ToolEnded { id: call, title: format!("picture: {what}"), ok: true, details, stopped: false });
        self.line(out, Block::Tool, &shown);
    }

    /// Shows the permission that is asked first, and says the agent waits.
    fn draw_ask(&mut self, out: &mut Vec<Out>) {
        let Some(pending) = self.asks.front() else {
            return;
        };
        let title = pending.ask.title.clone();
        let call = pending.ask.call.clone();
        let details: Vec<String> = glance(&pending.ask.details).iter().map(|detail| self.detail(detail)).collect();
        let lines = pending.choice.lines();
        let (offers, shape) = match &pending.window {
            Some((offers, shape)) => (offers.clone(), shape.clone()),
            None => (pending.choice.options.clone(), chat::Shape::default()),
        };
        let asked = chat::Event::Ask {
            id: pending.chat_id,
            what: match pending.what {
                What::Permission => AskKind::Permission,
                What::Questions { .. } | What::Form { .. } | What::SignIn { .. } => AskKind::Question,
                What::Plan => AskKind::Plan,
            },
            title: title.clone(),
            details: pending.ask.details.clone(),
            offers,
            shape,
        };
        let writes = pending.choice.is_text();
        let room = self.room();
        let writing = pending.choice.redraw(room);
        self.window(out, asked);
        self.transcript.shown_diff_of(&call);
        self.begin(out, Block::Tool, false);
        for line in details {
            self.put(out, &format!("{line}\n"));
        }
        // The question stands out; the hint after the list is not to.
        let last = lines.len() - 1;
        for (at, line) in lines.iter().enumerate() {
            let shown = match at {
                0 => self.look.bold(line),
                at if at == last => self.look.dim(line),
                _ => line.clone(),
            };
            self.put(out, &format!("{shown}\n"));
        }
        if writes {
            // The line to write on, under the hint.
            self.put(out, &writing);
        }
        let what = first_line(&title).unwrap_or_default();
        let message = match self.asks.front().map(|pending| &pending.what) {
            Some(What::Questions { .. } | What::Form { .. } | What::SignIn { .. }) => format!("Question: {what}"),
            Some(What::Plan) => format!("Plan: {what}"),
            _ => format!("Permission: {what}"),
        };
        self.tell(Told { state: Some(AgentState::Waiting), message: Some(message), ..Told::default() }, out);
    }

    fn key_in_ask(&mut self, key: Key, out: &mut Vec<Out>) {
        let writes = self.asks.front().is_some_and(|pending| pending.choice.is_text());
        match key {
            Key::Ctrl('c') => return self.cancel(out),
            // A paste is not an answer to a list; into a line of text it goes.
            Key::Paste(_) if !writes => {
                self.no_return_until = Some(self.now + PASTE_THEN_RETURN);
                return;
            }
            Key::Enter if self.no_return_until.is_some_and(|until| self.now < until) => return,
            _ => {}
        }
        let room = self.room();
        let Some(pending) = self.asks.front_mut() else {
            return;
        };
        match pending.choice.apply(&key) {
            Some(picked) => self.settle(picked, out),
            None if pending.choice.take_changed() => {
                let redraw = pending.choice.redraw(room);
                self.put(out, &redraw);
            }
            None => {}
        }
    }

    /// The user chose.
    fn settle(&mut self, picked: Picked, out: &mut Vec<Out>) {
        let Some(pending) = self.asks.pop_front() else {
            return;
        };
        if matches!(pending.what, What::Form { .. }) {
            return self.settle_form(pending, picked.into(), out);
        }
        if matches!(pending.what, What::SignIn { .. }) {
            return self.settle_sign_in(pending, picked, out);
        }
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask, choice, what, chat_id, window: _ } = pending;
        // What a window is told of how it was answered.
        let answered = match (&what, &picked) {
            (What::Permission, Picked::Option(at)) => (
                Some(ask.offers[*at].name.clone()),
                matches!(ask.offers[*at].way, Way::AllowOnce | Way::AllowAlways),
            ),
            (What::Permission, Picked::Dismissed) => (ask.rejecting().map(|at| ask.offers[at].name.clone()), false),
            (What::Questions { queries, at, .. }, Picked::Option(chosen)) => {
                (Some(queries[*at].options[*chosen].1.clone()), true)
            }
            (What::Questions { .. }, Picked::Dismissed) => (None, false),
            (What::Plan, Picked::Option(0)) => (Some("Plan accepted".to_string()), true),
            (What::Plan, Picked::Option(_)) => (Some("Plan not accepted".to_string()), false),
            (What::Plan, Picked::Dismissed) => (None, false),
            (What::Form { .. } | What::SignIn { .. }, _) => (None, false),
            (What::Permission, _) | (What::Questions { .. }, _) | (What::Plan, _) => (None, false),
        };
        self.window(out, chat::Event::Answered { id: chat_id, label: answered.0, ok: answered.1 });
        let (answer, shown) = match what {
            What::Permission => match picked {
                Picked::Option(at) => {
                    let offer = &ask.offers[at];
                    let allowed = matches!(offer.way, Way::AllowOnce | Way::AllowAlways);
                    let mark = if allowed { self.look.green("\u{2713}") } else { self.look.red("\u{2717}") };
                    (selected(&ask, at), format!("  {mark} {}", offer.name))
                }
                Picked::Dismissed | Picked::Text(_) => match ask.rejecting() {
                    Some(at) => (
                        selected(&ask, at),
                        format!("  {} {}", self.look.red("\u{2717}"), ask.offers[at].name),
                    ),
                    None => (cancelled(), format!("  {}", self.look.dim("\u{b7} not answered"))),
                },
            },
            What::Questions { queries, at, mut answers } => match picked {
                Picked::Option(chosen) => {
                    let query = &queries[at];
                    let (option, words) = &query.options[chosen];
                    answers.push(json!({"questionId": query.id, "selectedOptionIds": [option]}));
                    let shown = format!(
                        "  {} {}",
                        self.look.green("\u{2713}"),
                        self.look.dim(&format!("{}: {}", cut(&query.prompt, self.room() / 2), words))
                    );
                    if let Some(next) = queries.get(at + 1) {
                        // The next is asked, and the agent waits for all of them.
                        let choice = Choice::new(next.prompt.clone(), next.options.iter().map(|(_, words)| words.clone()).collect());
                        let ask = standing_in(&ask.call, &next.prompt);
                        self.line(out, Block::Tool, &shown);
                        let chat_id = self.next_ask();
                        self.asks.push_front(Pending { id, ask, choice, what: What::Questions { queries, at: at + 1, answers }, chat_id, window: None });
                        self.draw_ask(out);
                        return;
                    }
                    (json!({"outcome": {"outcome": "answered", "answers": answers}}), shown)
                }
                Picked::Dismissed | Picked::Text(_) => (
                    json!({"outcome": {"outcome": "skipped", "reason": "the user did not answer"}}),
                    format!("  {}", self.look.dim("\u{b7} not answered")),
                ),
            },
            What::Plan => match picked {
                Picked::Option(0) => (
                    json!({"outcome": {"outcome": "accepted"}}),
                    format!("  {} {}", self.look.green("\u{2713}"), "Plan accepted"),
                ),
                Picked::Option(_) => (
                    json!({"outcome": {"outcome": "rejected", "reason": "the user did not accept it"}}),
                    format!("  {} {}", self.look.red("\u{2717}"), "Plan not accepted"),
                ),
                Picked::Dismissed | Picked::Text(_) => (cancelled(), format!("  {}", self.look.dim("\u{b7} not answered"))),
            },
            // A form is settled where it is (`settle_form`), and a way to sign in (`settle_sign_in`).
            What::Form { .. } | What::SignIn { .. } => (elicit::cancelled(), String::new()),
        };
        let _ = choice;
        out.push(Out::Agent(reply(&id, answer)));
        self.line(out, Block::Tool, &shown);
        self.on_to_the_next_ask(out);
    }

    /// What is done when a question is answered: the next that waits is asked, or the work goes on.
    fn on_to_the_next_ask(&mut self, out: &mut Vec<Out>) {
        if self.asks.is_empty() {
            let doing = self.doing.clone();
            self.tell(Told { state: Some(AgentState::Working), activity: doing, ..Told::default() }, out);
        } else {
            self.draw_ask(out);
        }
    }

    /// The user gave something to the field of a form that was asked: the next field is asked, or all of it is
    /// sent, or it is asked again when what was given does not do.
    fn settle_form(&mut self, pending: Pending, given: Given, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask, choice, what, chat_id, window } = pending;
        let What::Form { form, at, mut content, stage } = what else {
            return;
        };
        let field = form.fields[at].clone();
        let other = field.other.as_ref().map(|(key, _)| key.clone());
        /// What came of what was given.
        enum Step {
            /// The field is filled in, and this is how it is told.
            Filled(String),
            /// It is asked as it was: nothing that was given fits it.
            Same,
            /// It is asked again, with this typed in.
            Retry(String),
            /// It is asked again, in this stage.
            Again(Stage),
            /// The form is let go of.
            GiveUp,
        }
        // What is chosen of a list that has any number of rows, put as the words that were chosen.
        let chosen = |options: &[(String, String)], rows: &[usize]| -> (Vec<Value>, Vec<String>) {
            let mut seen = Vec::new();
            let (mut values, mut words) = (Vec::new(), Vec::new());
            for &row in rows {
                if row < options.len() && !seen.contains(&row) {
                    seen.push(row);
                    values.push(json!(options[row].0));
                    words.push(options[row].1.clone());
                }
            }
            (values, words)
        };
        let step = match (&field.kind, given, stage) {
            (Kind::Text { .. } | Kind::Number { .. }, Given::Nothing, _) => Step::GiveUp,
            (_, Given::Nothing, Stage::Own) => Step::Again(Stage::Field),
            (_, Given::Nothing, _) => Step::GiveUp,
            (Kind::One { options, .. }, Given::Row(row), _) if row < options.len() => {
                content.insert(field.key.clone(), json!(options[row].0));
                Step::Filled(options[row].1.clone())
            }
            // The row that is for words of their own: they are asked for.
            (Kind::One { options, .. }, Given::Row(row), Stage::Field) if field.other.is_some() && row == options.len() => {
                Step::Again(Stage::Own)
            }
            (Kind::One { .. }, Given::Words(words), _) if other.is_some() && !words.trim().is_empty() => {
                if let Some(key) = &other {
                    content.insert(key.clone(), json!(words.trim()));
                }
                Step::Filled(words.trim().to_string())
            }
            (Kind::Yes, Given::Row(row), _) if row < 2 => {
                content.insert(field.key.clone(), json!(row == 0));
                Step::Filled(if row == 0 { elicit::YES } else { elicit::NO }.to_string())
            }
            (Kind::Many { options }, Given::Row(row), Stage::Field) if row == options.len() + usize::from(other.is_some()) => {
                // The row that sends what is marked.
                let marks = choice.marked().unwrap_or(&[]).to_vec();
                let rows: Vec<usize> = (0..options.len()).filter(|row| marks.get(*row) == Some(&true)).collect();
                let (values, words) = chosen(options, &rows);
                content.insert(field.key.clone(), Value::Array(values));
                if other.is_some() && marks.get(options.len()) == Some(&true) {
                    Step::Again(Stage::Own)
                } else if words.is_empty() {
                    Step::Filled("nothing".to_string())
                } else {
                    Step::Filled(words.join(", "))
                }
            }
            (Kind::Many { options }, Given::Several { rows, words }, _) => {
                let (values, mut said) = chosen(options, &rows);
                content.insert(field.key.clone(), Value::Array(values));
                if let (Some(key), Some(words)) = (&other, words.as_deref().map(str::trim).filter(|words| !words.is_empty())) {
                    content.insert(key.clone(), json!(words));
                    said.push(words.to_string());
                }
                Step::Filled(if said.is_empty() { "nothing".to_string() } else { said.join(", ") })
            }
            (Kind::Many { options }, Given::Words(words), Stage::Own) if other.is_some() && !words.trim().is_empty() => {
                // What was marked is in, already; words of their own are with it.
                if let Some(key) = &other {
                    content.insert(key.clone(), json!(words.trim()));
                }
                let marked: Vec<String> = match content.get(&field.key) {
                    Some(Value::Array(values)) => values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|value| options.iter().find(|(v, _)| v == value).map(|(_, words)| words.clone()).unwrap_or_else(|| value.to_string()))
                        .collect(),
                    _ => Vec::new(),
                };
                let mut said = marked;
                said.push(words.trim().to_string());
                Step::Filled(said.join(", "))
            }
            (Kind::Many { .. }, Given::Words(words), Stage::Field) if other.is_some() && !words.trim().is_empty() => {
                if let Some(key) = &other {
                    content.insert(key.clone(), json!(words.trim()));
                    content.entry(field.key.clone()).or_insert_with(|| json!([]));
                }
                Step::Filled(words.trim().to_string())
            }
            (Kind::Text { .. }, Given::Words(words), _) if !words.trim().is_empty() => {
                content.insert(field.key.clone(), json!(words));
                Step::Filled(words)
            }
            (Kind::Number { whole }, Given::Words(words), _) => match elicit::number_of(&words, *whole) {
                Some(number) => {
                    content.insert(field.key.clone(), number);
                    Step::Filled(words.trim().to_string())
                }
                None => Step::Retry(words),
            },
            _ => Step::Same,
        };
        let in_form = |content, stage| What::Form { form: form.clone(), at, content, stage };
        match step {
            Step::Same => {
                self.asks.push_front(Pending { id, ask, choice, what: in_form(content, stage), chat_id, window });
                self.draw_ask(out);
            }
            Step::Retry(words) => {
                let mut again = self.field_pending(id, form.clone(), at, content, stage, chat_id);
                again.choice.apply(&Key::Paste(words));
                again.choice.take_changed();
                self.asks.push_front(again);
                self.draw_ask(out);
            }
            Step::Again(stage) => {
                let again = self.field_pending(id, form.clone(), at, content, stage, chat_id);
                self.asks.push_front(again);
                self.draw_ask(out);
            }
            Step::GiveUp => {
                self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
                out.push(Out::Agent(reply(&id, elicit::cancelled())));
                let shown = format!("  {}", self.look.dim("\u{b7} not answered"));
                self.line(out, Block::Tool, &shown);
                self.on_to_the_next_ask(out);
            }
            Step::Filled(words) => {
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(words.clone()), ok: true });
                let what = first_line(&ask.title).unwrap_or_default();
                let shown = format!(
                    "  {} {}",
                    self.look.green("\u{2713}"),
                    self.look.dim(&format!("{}: {}", cut(&what, self.room() / 2), cut(&words, self.room() / 2)))
                );
                if at + 1 < form.fields.len() {
                    // The next field is asked, and the agent waits for all of them.
                    self.line(out, Block::Tool, &shown);
                    let chat_id = self.next_ask();
                    let next = self.field_pending(id, form, at + 1, content, Stage::Field, chat_id);
                    self.asks.push_front(next);
                    self.draw_ask(out);
                    return;
                }
                out.push(Out::Agent(reply(&id, elicit::accepted(content))));
                self.line(out, Block::Tool, &shown);
                self.on_to_the_next_ask(out);
            }
        }
    }

    // ---- turns

    /// What is done next, when nothing is being done.
    fn next(&mut self, out: &mut Vec<Out>) {
        if let Some(prompt) = self.opts.prompt.take() {
            return self.begin_turn(Saying::words(prompt), true, true, out);
        }
        // What waited was told of when it was said.
        if let Some(prompt) = self.queue.pop_front() {
            return self.begin_turn(prompt, true, false, out);
        }
        if self.input_ended && !self.opts.interactive {
            self.leave(0, out);
            return;
        }
        self.enter(Phase::Idle);
        if self.opts.interactive {
            self.draw_prompt(out);
        }
    }

    fn draw_prompt(&mut self, out: &mut Vec<Out>) {
        if self.page.fresh && self.page.last != Block::Nothing {
            // An empty line between what was said and what is to be.
            if self.page.last != Block::Prompt {
                self.put(out, "\n");
            }
        }
        let (shown, column) = self.line.view(self.width.saturating_sub(3));
        let drawn = format!("\r\x1b[K{}{}\r\x1b[{}C", self.look.bold("\u{203a} "), shown, column + 2);
        self.put(out, &drawn);
        self.page.fresh = false;
        self.page.last = Block::Prompt;
    }

    fn key_in_idle(&mut self, key: Key, out: &mut Vec<Out>) {
        match self.line.apply(&key) {
            Edit::Submit(prompt) => {
                // The line stays as it was typed, and what follows is below.
                self.put(out, "\n");
                self.begin_turn(Saying::words(prompt), false, true, out);
            }
            Edit::Changed => self.draw_prompt(out),
            Edit::End => self.leave(0, out),
            Edit::Interrupt | Edit::Same => {}
        }
    }

    /// `echo`: the prompt is written on the screen (it was not typed there).
    /// `announce`: a window is told what was said (it was not, as it was said).
    fn begin_turn(&mut self, prompt: Saying, echo: bool, announce: bool, out: &mut Vec<Out>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let id = self.next_id();
        self.enter(Phase::Turn(id));
        self.turn_began = self.now;
        if announce {
            self.window(out, chat::Event::User { text: prompt.text.clone(), queued: false, files: prompt.files.clone() });
        }
        self.window(out, chat::Event::Started);
        self.cancelling = None;
        self.cancel_said = false;
        self.thought_of = false;
        self.doing = None;
        self.transcript.began_turn();
        let attached = if prompt.files.is_empty() {
            String::new()
        } else {
            self.look.dim(&format!("  [{}]", file_names(&prompt.files)))
        };
        if echo {
            let shown = format!("{}{}{attached}", self.look.bold("\u{203a} "), prompt.text.replace('\n', " "));
            self.line(out, Block::Prompt, &shown);
        } else {
            self.page.last = Block::Prompt;
            if !attached.is_empty() {
                self.line(out, Block::Prompt, attached.trim_start());
            }
        }
        let content = self.prompt_of(&prompt);
        out.push(Out::Agent(request(id, "session/prompt", json!({"sessionId": session, "prompt": content}))));
        let task = if prompt.text.trim().is_empty() { file_names(&prompt.files) } else { prompt.text };
        self.tell(Told { state: Some(AgentState::Working), task: Some(task), ..Told::default() }, out);
    }

    fn turn_over(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        // A question that was still asked is asked no more.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        let took = self.now.saturating_sub(self.turn_began);
        let (reason, good) = match &result {
            Ok(value) => {
                let reason = text(value, "stopReason").unwrap_or("end_turn").to_string();
                let good = reason == "end_turn";
                (reason, good)
            }
            Err(_) => ("error".to_string(), false),
        };
        let (mark, words, state, said) = match (&result, reason.as_str()) {
            (Err(failure), _) => (
                self.look.red("\u{2717}"),
                format!("it failed: {}", failure.said()),
                AgentState::Error,
                failure.said(),
            ),
            (_, "end_turn") => {
                let answer = first_line(self.transcript.answer()).unwrap_or_else(|| "Done".to_string());
                (self.look.green("\u{2713}"), "done".to_string(), AgentState::Done, answer)
            }
            (_, "cancelled") => (
                self.look.yellow("\u{25a0}"),
                "cancelled".to_string(),
                AgentState::Done,
                "Cancelled".to_string(),
            ),
            (_, "refusal") => (
                self.look.red("\u{2717}"),
                "it refused".to_string(),
                AgentState::Error,
                "It refused".to_string(),
            ),
            (_, "max_tokens") => (
                self.look.yellow("\u{2026}"),
                "stopped: out of tokens".to_string(),
                AgentState::Done,
                "Stopped: out of tokens".to_string(),
            ),
            (_, "max_turn_requests") => (
                self.look.yellow("\u{2026}"),
                "stopped: too many steps".to_string(),
                AgentState::Done,
                "Stopped: too many steps".to_string(),
            ),
            (_, other) => (
                self.look.yellow("\u{b7}"),
                format!("stopped: {other}"),
                AgentState::Done,
                format!("Stopped: {other}"),
            ),
        };
        let how = if good {
            chat::How::Fine
        } else if state == AgentState::Error {
            chat::How::Failed
        } else {
            chat::How::Stopped
        };
        self.window(out, chat::Event::Done { how, words: words.clone(), secs: took.as_secs() });
        self.begin(out, Block::Footer, true);
        let footer = format!("{mark} {}", self.look.dim(&format!("{words} \u{b7} {}", took_words(took))));
        self.put(out, &format!("{footer}\n"));
        self.tell(Told { state: Some(state), message: Some(said), ..Told::default() }, out);
        self.doing = None;
        self.cancelling = None;
        if self.opts.once {
            self.leave(if good { 0 } else { 1 }, out);
            return;
        }
        self.next(out);
    }

    /// Ctrl-C: stop what is being done. A second time, leave.
    fn cancel(&mut self, out: &mut Vec<Out>) {
        // The way to sign in that is asked is no work of the agent's to stop: it is given up.
        if self.asks.front().is_some_and(|pending| matches!(pending.what, What::SignIn { .. })) {
            return self.settle(Picked::Dismissed, out);
        }
        let Phase::Turn(_) = self.phase else {
            return;
        };
        if self.cancelling.is_some() {
            self.leave(130, out);
            return;
        }
        self.cancelling = Some(self.now);
        // What waited for its turn is not wanted after a Stop: the turn that ends is not followed by the next at once.
        let dropped = self.drop_queue(out);
        // What was asked of the user is answered: with nothing.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        for draw in self.transcript.cancel_all() {
            self.window_draws(&draw, true, out);
        }
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        self.window_works(out, Some("cancelling\u{2026}".to_string()));
        let shown = self.look.dim("\u{25a0} cancelling\u{2026}");
        self.line(out, Block::Tool, &shown);
        if dropped > 0 {
            let words = if dropped == 1 { "1 message that waited was dropped".to_string() } else { format!("{dropped} messages that waited were dropped") };
            let shown = self.look.dim(&format!("  {words}"));
            self.note(out, &shown);
        }
    }

    // ---- the user

    fn key(&mut self, key: Key, out: &mut Vec<Out>) {
        // What a window says is not a key: it does not wait for the list to be
        // looked at, and is not taken for an answer by being there.
        if let Key::Chat(json) = &key {
            return self.window_says(json, out);
        }
        if !self.asks.is_empty() {
            return self.key_in_ask(key, out);
        }
        match self.phase {
            Phase::Idle => self.key_in_idle(key, out),
            Phase::Turn(_) => {
                if key == Key::Ctrl('c') {
                    self.cancel(out);
                }
            }
            Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) => {
                if matches!(key, Key::Ctrl('c') | Key::Ctrl('d')) {
                    self.leave(130, out);
                }
            }
        }
    }

    fn said(&mut self, line: String, files: Vec<String>, out: &mut Vec<Out>) {
        if line.trim().is_empty() && files.is_empty() {
            return;
        }
        // A window is told of it as it is said: what has to wait is shown waiting.
        let waits = self.phase != Phase::Idle;
        self.window(out, chat::Event::User { text: line.clone(), queued: waits, files: files.clone() });
        let message = Saying { text: line, files };
        if !waits {
            self.begin_turn(message, true, false, out);
        } else {
            self.queue.push_back(message);
        }
    }

    /// What goes to the agent of what the user said: the words, and each file as the agent can take it. A picture
    /// goes in itself where the agent takes pictures; any other file, and a picture that is too large, goes as a
    /// link to it, which every agent takes, and the agent opens as it opens any file.
    fn prompt_of(&self, message: &Saying) -> Value {
        let mut blocks = Vec::new();
        if !message.text.trim().is_empty() {
            blocks.push(json!({"type": "text", "text": message.text}));
        }
        for path in &message.files {
            blocks.extend(self.file_block(path));
        }
        if blocks.is_empty() {
            blocks.push(json!({"type": "text", "text": message.text}));
        }
        Value::Array(blocks)
    }

    fn file_block(&self, path: &str) -> Option<Value> {
        let file = Path::new(path);
        let name = file.file_name()?.to_string_lossy().into_owned();
        let size = std::fs::metadata(file).ok().filter(|meta| meta.is_file())?.len();
        let mime = mime_of(&name);
        if let Some(mime) = mime.filter(|mime| mime.starts_with("image/") && self.can_image && size <= MOST_IMAGE)
            && let Ok(bytes) = std::fs::read(file)
        {
            return Some(json!({"type": "image", "data": crate::mcp::base64(&bytes), "mimeType": mime}));
        }
        let mut link = json!({"type": "resource_link", "uri": file_uri(file), "name": name, "size": size});
        if let Some(mime) = mime {
            link["mimeType"] = json!(mime);
        }
        Some(link)
    }

    // ---- time

    fn tick(&mut self, out: &mut Vec<Out>) {
        if let Some(at) = self.retry_at
            && self.now >= at
        {
            self.retry_at = None;
            self.new_session(out);
        }
        if self.chat.on && self.now.saturating_sub(self.chat.beat) >= BEAT {
            self.chat.beat = self.now;
            // Not kept: it is not of the conversation.
            out.push(Out::Chat(chat::Event::Beat));
        }
        match self.phase {
            Phase::Init(_) if self.now.saturating_sub(self.since) > START_WITHIN => {
                self.fatal(
                    "the agent did not answer `initialize`: does it speak the Agent Client Protocol?".to_string(),
                    out,
                );
            }
            Phase::Turn(_) => {
                if let Some(since) = self.cancelling
                    && !self.cancel_said && self.now.saturating_sub(since) > CANCEL_TAKES {
                        self.cancel_said = true;
                        let shown = self.look.dim("  it is not stopping: Ctrl-C again leaves");
                        self.note(out, &shown);
                    }
                if self.opts.interactive && self.asks.is_empty() && self.page.fresh {
                    let frame = SPIN[(self.now.as_millis() / 120) as usize % SPIN.len()];
                    let doing = self
                        .doing
                        .as_deref()
                        .map(|doing| cut(doing, self.room().saturating_sub(16)))
                        .unwrap_or_else(|| "working".to_string());
                    let secs = took_words(self.now.saturating_sub(self.turn_began));
                    let shown = self.look.dim(&format!("{frame} {doing} \u{b7} {secs}"));
                    out.push(Out::Screen(format!("\r\x1b[K{shown}")));
                    self.spinner = true;
                }
            }
            _ => {}
        }
    }

    fn gone(&mut self, code: Option<i32>, out: &mut Vec<Out>) {
        let words = match code {
            Some(code) => format!("the agent ended (exit code {code})"),
            None => "the agent ended".to_string(),
        };
        self.fatal(words, out);
    }
}

/// Whether an agent says that the session it was asked for is held by another program that has it open for writing.
fn held_by_another(failure: &Failure) -> bool {
    let said = failure.said().to_lowercase();
    ["in use by another", "active writer", "already in use", "is locked by"].iter().any(|words| said.contains(words))
}

fn base_name(program: &str) -> String {
    std::path::Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.to_string())
}

fn tidy_home(path: &std::path::Path) -> String {
    let shown = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && shown.starts_with(&home) => format!("~{}", &shown[home.len()..]),
        _ => shown,
    }
}

fn first_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

/// How long something took, the way a person would say it.
fn took_words(took: Duration) -> String {
    let secs = took.as_secs();
    match secs {
        0 => "<1s".to_string(),
        1..=59 => format!("{secs}s"),
        _ => format!("{}m {}s", secs / 60, secs % 60),
    }
}

// ---- the world -------------------------------------------------------------------------------

/// The agent, for what ends this to end it too.
static AGENT: AtomicI32 = AtomicI32::new(0);

extern "C" fn ended_by(signal: libc::c_int) {
    ttyio::restore_now();
    let agent = AGENT.load(Ordering::Relaxed);
    if agent > 0 {
        // SAFETY: kill and _exit are async-signal-safe. The agent has a
        // group of its own, which is all of what it started.
        unsafe {
            libc::kill(-agent, libc::SIGTERM);
        }
    }
    // SAFETY: as above.
    unsafe { libc::_exit(128 + signal) };
}

fn keys_in(tx: mpsc::Sender<Ev>) {
    let mut decoder = Decoder::default();
    let mut buffer = [0_u8; 4096];
    loop {
        // A key that is half there is waited for a moment, and is then what
        // it was: Escape, alone.
        let wait = if decoder.waiting() { 40 } else { -1 };
        let mut watch = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: polls and reads a descriptor into a buffer of our own.
        let ready = unsafe { libc::poll(&mut watch, 1, wait) };
        if ready == 0 {
            for key in decoder.quiet() {
                let _ = tx.send(Ev::Key(key));
            }
            continue;
        }
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        let got = unsafe { libc::read(0, buffer.as_mut_ptr().cast(), buffer.len()) };
        if got <= 0 {
            break;
        }
        for key in decoder.feed(&buffer[..got as usize]) {
            if tx.send(Ev::Key(key)).is_err() {
                return;
            }
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

fn lines_in(tx: mpsc::Sender<Ev>) {
    for line in BufReader::new(std::io::stdin()).lines() {
        let Ok(line) = line else { break };
        if tx.send(Ev::Said(line)).is_err() {
            return;
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

/// `cursio acp`.
pub fn command(args: &[String]) -> i32 {
    let tty = ttyio::is_tty(0) && ttyio::is_tty(1);
    let color = ttyio::is_tty(1) && std::env::var_os("NO_COLOR").is_none();
    let options = match parse_args(args, tty, color, ttyio::columns(1)) {
        Ok(options) => options,
        Err(message) if message.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("cursio: acp: {message}\n\n{USAGE}");
            return 2;
        }
    };
    run(options)
}

fn run(mut options: Options) -> i32 {
    let raw = if options.interactive { ttyio::Raw::on(0) } else { None };
    options.interactive = raw.is_some();
    let interactive = options.interactive;
    // In a pane of Cursio, which may show the conversation in its own way.
    options.chat = interactive && chat::window_may_hear();

    // The adapter of Codex, going back to a session, is run through the bridge that joins the shared server where it
    // holds that session, so that the chat does not wait for the minute it holds it (see `codex_bridge`).
    let command = crate::codex_bridge::wrap(&options.command, options.resume.as_deref());
    let program = command[0].clone();
    let mut child = match Command::new(&program)
        .args(&command[1..])
        .current_dir(&options.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            drop(raw);
            eprintln!("cursio: acp: cannot run {program}: {error}");
            return if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
        }
    };
    let agent = child.id() as i32;
    AGENT.store(agent, Ordering::Relaxed);
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, ended_by as *const () as libc::sighandler_t);
        }
    }

    let (tx, rx) = mpsc::channel::<Ev>();
    let mut to_agent = child.stdin.take().expect("piped");
    let from_agent = child.stdout.take().expect("piped");
    let errors = child.stderr.take().expect("piped");

    let log_tx = tx.clone();
    let log = std::thread::spawn(move || {
        for line in BufReader::new(errors).lines() {
            let Ok(line) = line else { break };
            if log_tx.send(Ev::Log(line)).is_err() {
                break;
            }
        }
    });
    let says_tx = tx.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(from_agent).lines() {
            let Ok(line) = line else { break };
            let ev = match parse(&line) {
                Some(message) => Ev::Agent(message),
                None => Ev::Noise(line),
            };
            if says_tx.send(ev).is_err() {
                return;
            }
        }
        // What it said on its error output comes before that it ended.
        let until = Instant::now() + Duration::from_millis(300);
        while !log.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let code = child.wait().ok().and_then(|status| status.code());
        let _ = says_tx.send(Ev::Gone(code));
    });

    if interactive {
        let tx = tx.clone();
        std::thread::spawn(move || keys_in(tx));
    } else {
        let tx = tx.clone();
        std::thread::spawn(move || lines_in(tx));
    }
    let tick_tx = tx.clone();
    std::thread::spawn(move || {
        let mut width = ttyio::columns(1);
        loop {
            std::thread::sleep(Duration::from_millis(if interactive { 120 } else { 500 }));
            if tick_tx.send(Ev::Tick).is_err() {
                return;
            }
            let now = ttyio::columns(1);
            if now != width {
                width = now;
                if tick_tx.send(Ev::Resize(width)).is_err() {
                    return;
                }
            }
        }
    });

    // What the pane is told is told from a thread of its own: a server that
    // is slow to answer is not to stop the conversation.
    let (told_tx, told_rx) = mpsc::channel::<Told>();
    let teller = std::thread::spawn(move || {
        for told in told_rx {
            crate::hooks::report(told);
        }
    });

    let mut stdout = std::io::stdout();
    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_ON.as_bytes());
    }
    let started = Instant::now();
    let mut engine = Engine::new(options);
    let mut outs = engine.on(Ev::Start, started.elapsed());
    let code = 'talk: loop {
        for out in outs.drain(..) {
            match out {
                Out::Screen(text) => {
                    let _ = stdout.write_all(text.as_bytes());
                    let _ = stdout.flush();
                }
                Out::Agent(line) => {
                    let _ = to_agent.write_all(line.as_bytes());
                    let _ = to_agent.write_all(b"\n");
                    let _ = to_agent.flush();
                }
                Out::Told(told) => {
                    let _ = told_tx.send(told);
                }
                Out::Chat(event) => {
                    let _ = stdout.write_all(chat::event_command(&event).as_bytes());
                    let _ = stdout.flush();
                }
                Out::Exit(code) => break 'talk code,
            }
        }
        let Ok(ev) = rx.recv() else {
            break 1;
        };
        // The keyboard going away is the terminal going away.
        if interactive && matches!(ev, Ev::InputEnd) {
            break 0;
        }
        outs = engine.on(ev, started.elapsed());
    };

    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_OFF.as_bytes());
        let _ = stdout.flush();
    }
    drop(raw);
    drop(to_agent);
    // SAFETY: signals the agent's group, which is ours to end.
    unsafe {
        libc::kill(-agent, libc::SIGTERM);
    }
    let until = Instant::now() + Duration::from_secs(1);
    let mut gone = false;
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(wait) {
            Ok(Ev::Gone(_)) => {
                gone = true;
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    if !gone {
        // SAFETY: as above.
        unsafe {
            libc::kill(-agent, libc::SIGKILL);
        }
    }
    drop(told_tx);
    let _ = teller.join();
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu;

    fn options(interactive: bool) -> Options {
        Options {
            command: vec!["/opt/fake/agent".into(), "--acp".into()],
            cwd: PathBuf::from("/work/project"),
            approve: Approve::Ask,
            prompt: None,
            once: false,
            auth: None,
            name: None,
            thoughts: false,
            interactive,
            color: false,
            width: 80,
            chat: false,
            resume: None,
        }
    }

    /// A conversation, as the one who has it sees it.
    struct Talk {
        engine: Engine,
        now: Duration,
        screen: String,
        sent: Vec<Value>,
        told: Vec<Told>,
        chat: Vec<chat::Event>,
        exit: Option<i32>,
    }

    impl Talk {
        fn new(options: Options) -> Talk {
            Talk {
                engine: Engine::new(options),
                now: Duration::ZERO,
                screen: String::new(),
                sent: Vec::new(),
                told: Vec::new(),
                chat: Vec::new(),
                exit: None,
            }
        }

        fn ev(&mut self, ev: Ev) {
            self.now += Duration::from_millis(50);
            for out in self.engine.on(ev, self.now) {
                match out {
                    Out::Screen(text) => self.screen.push_str(&text),
                    Out::Agent(line) => self.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
                    Out::Told(told) => self.told.push(told),
                    Out::Chat(event) => self.chat.push(event),
                    Out::Exit(code) => self.exit = Some(code),
                }
            }
        }

        fn later(&mut self, by: Duration) {
            self.now += by;
        }

        fn hears(&mut self, value: Value) {
            let message = parse(&value.to_string()).expect("a message");
            self.ev(Ev::Agent(message));
        }

        fn update(&mut self, update: Value) {
            self.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}));
        }

        fn types(&mut self, bytes: &[u8]) {
            for key in Decoder::default().feed(bytes) {
                self.ev(Ev::Key(key));
            }
        }

        fn sent_methods(&self) -> Vec<String> {
            self.sent
                .iter()
                .map(|value| text(value, "method").unwrap_or("(answer)").to_string())
                .collect()
        }

        /// Up to the point where it can be asked something.
        fn up(&mut self) {
            self.ev(Ev::Start);
            assert_eq!(self.sent[0]["method"], "initialize");
            self.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
                "agentCapabilities": {},
                "authMethods": [],
            }}));
            assert_eq!(self.sent[1]["method"], "session/new");
            self.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        }

        /// The screen as a person would read it.
        fn plain(&self) -> String {
            strip(&self.screen)
        }

        /// Whether nothing waits for the user.
        fn asks_is_empty(&self) -> bool {
            self.engine.asks.is_empty()
        }
    }

    /// Text without what colours and moves it.
    fn strip(text: &str) -> String {
        let mut plain = String::new();
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    for next in chars.by_ref() {
                        if next.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            } else if ch != '\r' {
                plain.push(ch);
            }
        }
        plain
    }

    fn call(id: &str, title: &str, kind: &str, status: &str) -> Value {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": status})
    }

    fn said(text: &str) -> Value {
        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
    }

    fn permission_request(id: u64, call: &str, options: &[(&str, &str, &str)]) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
            "sessionId": "s1",
            "toolCall": {"toolCallId": call},
            "options": options.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
        }})
    }

    const ALLOW_OR_NOT: [(&str, &str, &str); 3] = [
        ("once", "Allow once", "allow_once"),
        ("always", "Always allow", "allow_always"),
        ("no", "Reject", "reject_once"),
    ];

    #[test]
    fn a_message_is_read_for_what_it_is() {
        assert_eq!(
            parse(r#"{"jsonrpc":"2.0","id":3,"method":"session/request_permission","params":{"a":1}}"#),
            Some(Message::Request { id: json!(3), method: "session/request_permission".into(), params: json!({"a": 1}) })
        );
        assert_eq!(
            parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#),
            Some(Message::Notice { method: "session/update".into(), params: json!({}) })
        );
        assert_eq!(
            parse(r#"{"jsonrpc":"2.0","id":"x","method":"m"}"#),
            Some(Message::Request { id: json!("x"), method: "m".into(), params: Value::Null })
        );
        assert_eq!(
            parse(r#"{"jsonrpc":"2.0","id":1,"result":{"sessionId":"s"}}"#),
            Some(Message::Response { id: json!(1), result: Ok(json!({"sessionId": "s"})) })
        );
        let Some(Message::Response { result: Err(failure), .. }) =
            parse(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Auth required","data":{"details":"no token"}}}"#)
        else {
            panic!("an error");
        };
        assert_eq!((failure.code, failure.said().as_str()), (-32000, "Auth required (no token)"));
        // Not messages: what a program prints when it starts.
        assert_eq!(parse("Loading..."), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("[1,2]"), None);
        assert_eq!(parse(r#"{"hello":1}"#), None);
    }

    #[test]
    fn what_is_sent_is_one_line_of_json_rpc() {
        let line = request(7, "session/prompt", json!({"text": "a\nb"}));
        assert!(!line.contains('\n'));
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!((value["jsonrpc"].as_str(), value["id"].as_u64()), (Some("2.0"), Some(7)));
        assert_eq!(value["params"]["text"], "a\nb");
        let answer: Value = serde_json::from_str(&reply(&json!("abc"), json!({"ok": true}))).unwrap();
        assert_eq!(answer["id"], "abc");
        let refusal: Value = serde_json::from_str(&refuse(&json!(1), NO_SUCH_METHOD, "no")).unwrap();
        assert_eq!(refusal["error"]["code"], -32601);
        let said: Value = serde_json::from_str(&notice("session/cancel", json!({"sessionId": "s"}))).unwrap();
        assert!(said.get("id").is_none());
    }

    #[test]
    fn the_command_line_says_what_to_run_and_how() {
        let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
        let options = parse_args(&words("--approve read --prompt hi --once -- gemini --experimental-acp"), false, false, 80).unwrap();
        assert_eq!(options.command, ["gemini", "--experimental-acp"]);
        assert_eq!(options.approve, Approve::Read);
        assert_eq!((options.prompt.as_deref(), options.once), (Some("hi"), true));
        // Without the dashes, the first word that is not an option is the agent.
        let options = parse_args(&words("--thoughts agent --flag"), true, true, 80).unwrap();
        assert_eq!(options.command, ["agent", "--flag"]);
        assert!(options.thoughts && options.interactive && options.color);
        // What an agent is run with is not mistaken for what this is.
        let options = parse_args(&words("-- agent --approve all"), false, false, 80).unwrap();
        assert_eq!((options.command.len(), options.approve), (3, Approve::Ask));
        // A name for the rail.
        let options = parse_args(&words("--name dsh -- agent"), false, false, 80).unwrap();
        assert_eq!(options.name.as_deref(), Some("dsh"));
        assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().name, None);
        for bad in ["", "--bogus -- a", "--approve sometimes -- a", "--once -- a", "--approve", "--name", "--cwd /no/such/place -- a"] {
            assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
        }
        assert_eq!(parse_args(&words("--help"), false, false, 80).unwrap_err(), "");
        assert_eq!(Approve::parse("ALL"), Some(Approve::All));
        assert_eq!(Approve::parse("maybe"), None);
    }

    #[test]
    fn it_begins_with_a_greeting_and_a_session_in_the_folder() {
        let mut talk = Talk::new(options(true));
        talk.ev(Ev::Start);
        let hello = &talk.sent[0];
        assert_eq!(hello["id"], 1);
        assert_eq!(hello["params"]["protocolVersion"], 1);
        assert_eq!(hello["params"]["clientInfo"]["name"], "cursio");
        // What it cannot do for the agent it says it cannot.
        assert_eq!(hello["params"]["clientCapabilities"]["terminal"], false);
        assert_eq!(hello["params"]["clientCapabilities"]["fs"]["readTextFile"], false);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        }}));
        let session = &talk.sent[1];
        assert_eq!(session["method"], "session/new");
        assert_eq!(session["params"]["cwd"], "/work/project");
        assert_eq!(session["params"]["mcpServers"], json!([]));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        let screen = talk.plain();
        assert!(screen.contains("Fake Agent 1.2"), "{screen}");
        assert!(screen.contains("/work/project"), "{screen}");
        assert!(screen.contains("\u{203a} "), "the prompt: {screen}");
        // Nothing is said of the pane until there is something to say: the
        // pane is not an agent that is done, only because it started.
        assert!(talk.told.is_empty());
        assert_eq!(talk.exit, None);
    }

    #[test]
    fn an_agent_is_called_what_it_was_named_and_not_what_it_says() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), name: Some("dsh".into()), ..options(false) });
        talk.up();
        assert_eq!(talk.told[0].agent.as_deref(), Some("dsh"));
        assert!(talk.plain().contains("dsh"), "{}", talk.plain());
        assert!(!talk.plain().contains("Fake Agent"), "{}", talk.plain());
    }

    #[test]
    fn a_prompt_goes_to_the_agent_and_what_comes_of_it_is_shown_and_told() {
        let mut talk = Talk::new(Options { prompt: Some("fix the build".into()), once: true, ..options(false) });
        talk.up();
        let prompt = talk.sent[2].clone();
        assert_eq!(prompt["method"], "session/prompt");
        assert_eq!(prompt["id"], 3);
        assert_eq!(prompt["params"]["sessionId"], "s1");
        assert_eq!(prompt["params"]["prompt"], json!([{"type": "text", "text": "fix the build"}]));
        assert_eq!(talk.told.len(), 1);
        assert_eq!(talk.told[0].state, Some(AgentState::Working));
        assert_eq!(talk.told[0].task.as_deref(), Some("fix the build"));
        assert_eq!(talk.told[0].agent.as_deref(), Some("Fake Agent 1.2"));

        // It says it in pieces, takes a step, and says the rest.
        talk.update(said("Looking "));
        talk.update(said("at it.\n"));
        talk.update(call("t1", "Read src/lib.rs", "read", "pending"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
        talk.update(said("Fixed it.\nAll green."));
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));

        let screen = talk.plain();
        let at = |needle: &str| screen.find(needle).unwrap_or_else(|| panic!("{needle:?} in\n{screen}"));
        assert!(at("\u{203a} fix the build") < at("Looking at it."));
        assert!(at("Looking at it.") < at("\u{25cf} Read src/lib.rs"));
        assert!(at("\u{25cf} Read src/lib.rs") < at("Fixed it."));
        assert!(at("Fixed it.") < at("\u{2713} done"));
        // A step is on a line of its own, and set apart from the words.
        assert!(screen.contains("\n\n\u{25cf} Read src/lib.rs"), "{screen}");
        assert!(screen.contains("Fixed it.\nAll green.\n\n\u{2713} done"), "{screen}");

        let last = talk.told.last().unwrap();
        assert_eq!(last.state, Some(AgentState::Done));
        // What it ends on is what it said after its last step.
        assert_eq!(last.message.as_deref(), Some("Fixed it."));
        assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Read src/lib.rs")));
        assert_eq!(talk.exit, Some(0));
    }

    #[test]
    fn a_turn_that_did_not_end_well_says_so_and_the_exit_code_does() {
        for (reason, state, code) in [
            ("end_turn", AgentState::Done, 0),
            ("cancelled", AgentState::Done, 1),
            ("max_tokens", AgentState::Done, 1),
            ("max_turn_requests", AgentState::Done, 1),
            ("refusal", AgentState::Error, 1),
        ] {
            let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
            talk.up();
            talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": reason}}));
            assert_eq!(talk.told.last().unwrap().state, Some(state), "{reason}");
            assert_eq!(talk.exit, Some(code), "{reason}");
        }
        // An error is the agent failing at it.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": "out of credit"}}));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
        assert!(talk.plain().contains("out of credit"), "{}", talk.plain());
        assert_eq!(talk.exit, Some(1));
    }

    #[test]
    fn what_is_said_in_messages_is_set_apart_and_what_is_said_in_pieces_is_not() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "first "}}));
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "part"}}));
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m2", "content": {"type": "text", "text": "second"}}));
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "x", "mimeType": "image/png"}}));
        let screen = talk.plain();
        assert!(screen.contains("first part\n\nsecond"), "{screen}");
        assert!(screen.contains("[image]"), "{screen}");
    }

    #[test]
    fn a_step_is_shown_when_it_begins_and_what_came_of_it_when_it_ends() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit src/lib.rs", "kind": "edit", "status": "in_progress",
            "content": [{"type": "diff", "path": "src/lib.rs", "oldText": "a\nb\nc\n", "newText": "a\nB\nB2\nc\n"}],
        }));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
        talk.update(call("x1", "cargo test", "execute", "in_progress"));
        talk.update(json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed",
            "content": [{"type": "content", "content": {"type": "text", "text": "test a ... ok\ntest b ... FAILED\n"}}],
        }));
        // Told again, it is not shown again.
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed"}));
        let screen = talk.plain();
        assert!(screen.contains("\u{25cf} Edit src/lib.rs  edit"), "{screen}");
        assert!(screen.contains("~ src/lib.rs"), "{screen}");
        assert!(screen.contains("- b\n"), "{screen}");
        assert!(screen.contains("+ B\n"), "{screen}");
        assert!(screen.contains("+ B2\n"), "{screen}");
        // What is the same at the start and at the end is not shown.
        assert!(!screen.contains("- a") && !screen.contains("+ a") && !screen.contains("- c"), "{screen}");
        assert!(screen.contains("\u{25cf} cargo test  execute"), "{screen}");
        assert!(screen.contains("\u{2717} failed"), "{screen}");
        assert!(screen.contains("\u{2502} test b ... FAILED"), "{screen}");
        assert_eq!(screen.matches("failed").count(), 1, "{screen}");
        // Every step is what it is doing, for the rail.
        let doing: Vec<_> = talk.told.iter().filter_map(|told| told.activity.as_deref()).collect();
        assert_eq!(doing, ["Edit src/lib.rs", "cargo test"]);
    }

    #[test]
    fn a_change_is_told_line_by_line_with_a_little_around_it_and_what_is_between_counted() {
        let lines = |texts: &[&str]| texts.join("\n");
        // One line of a block changed: it is that line, with two on each side, and not the whole block.
        let old = lines(&["fn f() {", "    a();", "    b();", "    c();", "    d();", "    e();", "}"]);
        let new = old.replace("c();", "C();");
        assert_eq!(
            diff_lines(&old, &new),
            [
                Detail::Same("    a();".into()),
                Detail::Same("    b();".into()),
                Detail::Removed("    c();".into()),
                Detail::Added("    C();".into()),
                Detail::Same("    d();".into()),
                Detail::Same("    e();".into()),
            ]
        );
        // Two changes with a stretch between them: the stretch is counted, with two of its lines kept on each side.
        let old = lines(&["l0", "l1", "l2", "l3", "l4", "l5", "l6", "l7", "l8", "l9", "l10", "l11"]);
        let new = old.replace("l1\n", "x1\n").replace("l9\n", "x9\n");
        assert_eq!(
            diff_lines(&old, &new),
            [
                Detail::Same("l0".into()),
                Detail::Removed("l1".into()),
                Detail::Added("x1".into()),
                Detail::Same("l2".into()),
                Detail::Same("l3".into()),
                Detail::Skip(3),
                Detail::Same("l7".into()),
                Detail::Same("l8".into()),
                Detail::Removed("l9".into()),
                Detail::Added("x9".into()),
                Detail::Same("l10".into()),
                Detail::Same("l11".into()),
            ]
        );
        // A line put in the middle is that line alone; a file that is new is all of it; the same is nothing.
        assert_eq!(
            diff_lines("a\nb\nc\nd\n", "a\nb\nX\nc\nd\n"),
            [Detail::Same("a".into()), Detail::Same("b".into()), Detail::Added("X".into()), Detail::Same("c".into()), Detail::Same("d".into())]
        );
        assert_eq!(diff_lines("", "one\ntwo\n"), [Detail::Added("one".into()), Detail::Added("two".into())]);
        assert_eq!(diff_lines("same\n", "same\r\n"), Vec::<Detail>::new());
        // What is between is told in order, though a line is moved: the longest run that both have stays.
        let moved = diff_lines("a\nb\nc\n", "b\nc\na\n");
        assert_eq!(moved.iter().filter(|detail| matches!(detail, Detail::Same(_))).count(), 2, "{moved:?}");
        // Texts that are long where they differ are not compared line by line (that is slow), and are shown as they are.
        let long_old: String = (0..500).map(|n| format!("old {n}\n")).collect();
        let long_new: String = (0..500).map(|n| format!("new {n}\n")).collect();
        let long = diff_lines(&long_old, &long_new);
        assert_eq!((long.len(), long[0].clone(), long[500].clone()), (1000, Detail::Removed("old 0".into()), Detail::Added("new 0".into())));
    }

    #[test]
    fn a_terminal_shows_what_changed_and_how_much_more_there_is_and_a_change_is_let_have_more_lines() {
        let mut details = vec![Detail::File("a.rs".into()), Detail::Same("x".into())];
        details.extend((0..20).map(|n| Detail::Removed(format!("old {n}"))));
        details.extend([Detail::Added("new".into()), Detail::Skip(3), Detail::More(5)]);
        let shown = glance(&details);
        assert_eq!(shown.len(), MOST_DETAIL * 2 + 1);
        assert_eq!(shown[0], Detail::File("a.rs".into()));
        assert!(!shown.iter().any(|detail| matches!(detail, Detail::Same(_) | Detail::Skip(_))));
        // 1 file, 20 gone and 1 new are 22 lines, 16 shown; and 5 were beyond them already.
        assert_eq!(shown.last(), Some(&Detail::More(22 - MOST_DETAIL * 2 + 5)));
        // The cap that the engine keeps is wider for a change than for what was printed.
        let printed: Vec<Detail> = (0..30).map(|n| Detail::Output(format!("line {n}"))).collect();
        assert_eq!(cap(printed).len(), MOST_DETAIL * 2 + 1);
        let changed: Vec<Detail> = (0..30).map(|n| Detail::Added(format!("line {n}"))).collect();
        assert_eq!(cap(changed).len(), 30);
        let many: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
        assert_eq!(cap(many).last(), Some(&Detail::More(60 - MOST_DETAIL * 5)));
    }

    fn printed_lines(count: usize) -> Vec<Detail> {
        (0..count).map(|n| Detail::Output(format!("line {n}"))).collect()
    }

    #[test]
    fn what_was_printed_is_cut_in_its_middle_and_it_is_said_how_much_is_left_out() {
        // What a card shows is all of it, and so is one line more: a note that it is left out would take its room.
        for count in [0, 1, HEAD + TAIL, HEAD + TAIL + 1] {
            assert_eq!(cap(printed_lines(count)), printed_lines(count), "{count}");
            assert!(!is_cut(&printed_lines(count)), "{count}");
        }
        // More than that has its first lines and its last, and how many are between.
        assert!(is_cut(&printed_lines(HEAD + TAIL + 2)));
        let capped = cap(printed_lines(60));
        assert_eq!(capped.len(), HEAD + TAIL + 1);
        assert_eq!(capped[HEAD - 1], Detail::Output(format!("line {}", HEAD - 1)));
        assert_eq!(capped[HEAD], Detail::Left(60 - HEAD - TAIL));
        assert_eq!(capped[HEAD + 1], Detail::Output(format!("line {}", 60 - TAIL)));
        assert_eq!(capped.last(), Some(&Detail::Output("line 59".into())));
        assert_eq!(chat::count_lines(&capped), (HEAD + TAIL, 60 - HEAD - TAIL));
        // A change to a file is not cut in its middle, and a terminal shows what a card does, with the end of it.
        let changed: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
        assert!(!is_cut(&changed) && !cap(changed).iter().any(|detail| matches!(detail, Detail::Left(_))));
        let shown = glance(&capped);
        assert_eq!(shown, capped);
    }

    #[test]
    fn what_a_card_is_opened_to_is_far_more_than_it_shows_and_less_than_a_window_can_take() {
        assert_eq!(whole_of(&printed_lines(60)), printed_lines(60));
        let huge = whole_of(&printed_lines(5000));
        assert_eq!(huge.len(), WHOLE_HEAD + WHOLE_TAIL + 1);
        assert_eq!(huge[WHOLE_HEAD], Detail::Left(5000 - WHOLE_HEAD - WHOLE_TAIL));
        assert_eq!(huge.last(), Some(&Detail::Output("line 4999".into())));
        // Lines that are escapes, as a build in colour prints, are six times as long as JSON: fewer are kept, and the
        // event that tells them is short enough for a window to take, whatever the tool's id is.
        let dense: Vec<Detail> = (0..1000).map(|_| Detail::Output("\x1b[0m".repeat(40))).collect();
        let kept = whole_of(&dense);
        assert!(kept.len() < WHOLE_HEAD + WHOLE_TAIL && kept.len() > HEAD + TAIL, "{}", kept.len());
        let event = chat::Event::Output { id: "toolu_".repeat(20), lines: kept };
        let told = chat::event_command(&event).len();
        assert!(told < crate::osc::REPORT_LIMIT, "{told}");
        // The program keeps no more of them than it has room for.
        assert_eq!(Telling::weight(&event), 64 + 80 * match &event { chat::Event::Output { lines, .. } => lines.len(), _ => 0 });
    }

    #[test]
    fn a_tool_that_printed_more_than_a_card_shows_has_its_first_and_last_lines_and_the_rest_to_open() {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
        talk.up();
        talk.heard();
        let mut output: String = (0..59).map(|n| format!("test case_{n} ... ok\n")).collect();
        output.push_str("\ntest result: FAILED. 59 passed; 1 failed\n");
        talk.update(call("t1", "Run cargo test", "execute", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
            "content": [{"type": "content", "content": {"type": "text", "text": output}}]}));
        let told = talk.heard();
        let at = told.iter().position(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")).expect("it ended");
        let chat::Event::ToolEnded { ok: false, details, .. } = &told[at] else { panic!("{told:?}") };
        // The card has the first lines and the last ones, with a note of how many are not there (an empty line is no line).
        assert_eq!(details.len(), HEAD + TAIL + 1);
        assert_eq!(details[HEAD], Detail::Left(60 - HEAD - TAIL));
        assert_eq!(details.last(), Some(&Detail::Output("test result: FAILED. 59 passed; 1 failed".into())));
        // The rest is told right after it, as an event of its own, and has all sixty.
        let Some(chat::Event::Output { id, lines }) = told.get(at + 1) else { panic!("{told:?}") };
        assert_eq!(id, "t1");
        assert_eq!(lines.len(), 60);
        assert_eq!(lines[0], Detail::Output("test case_0 ... ok".into()));
        // The screen of the pane says what the card says, with the end of it.
        let screen = talk.plain();
        assert!(screen.contains("test result: FAILED") && screen.contains("44 lines left out"), "{screen}");
        assert!(!screen.contains("case_30 "), "{screen}");
        // A window that comes later is told both.
        talk.says(chat::Input::Resend);
        let again = talk.heard();
        assert!(again.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")), "{again:?}");
        assert!(again.iter().any(|event| matches!(event, chat::Event::Output { id, lines } if id == "t1" && lines.len() == 60)), "{again:?}");
        // What is short enough for a card has no more to open to.
        talk.update(call("t2", "Run ls", "execute", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "completed",
            "content": [{"type": "content", "content": {"type": "text", "text": "a\nb\nc\n"}}]}));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t2")), "{told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Output { .. })), "{told:?}");
    }

    #[test]
    fn a_plan_that_the_agent_sends_is_told_to_a_window_that_says_how_far_it_has_come() {
        let mut talk = Talk::new(Options { prompt: Some("fix it".into()), ..chatty() });
        talk.up();
        let mut log = chat::ChatLog::default();
        let mut tell = |talk: &mut Talk| {
            for event in talk.heard() {
                log.apply(event);
            }
            log.progress().map(|progress| (progress.done, progress.of, progress.doing))
        };
        assert_eq!(tell(&mut talk), None);
        let plan = |first: &str, second: &str| {
            json!({"sessionUpdate": "plan", "entries": [
                {"content": "Read the code", "priority": "high", "status": first},
                {"content": "Fix the bug", "priority": "high", "status": second},
            ]})
        };
        talk.update(plan("in_progress", "pending"));
        assert_eq!(tell(&mut talk), Some((0, 2, Some("Read the code".to_string()))));
        // The same again is no news; as it goes on, it is the one plan with its step that is at work now.
        talk.update(plan("in_progress", "pending"));
        talk.update(plan("completed", "in_progress"));
        assert_eq!(tell(&mut talk), Some((1, 2, Some("Fix the bug".to_string()))));
        // The turn ends with a step not taken: the agent is not at work on it any more.
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        assert_eq!(tell(&mut talk), None);
    }

    #[test]
    fn how_much_of_its_context_a_session_uses_and_what_it_cost_is_told_to_a_window_when_it_changes() {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.heard();
        let usage = |used: u64, cost: Value| json!({"sessionUpdate": "usage_update", "used": used, "size": 200000, "cost": cost});
        talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
        let first = chat::Event::Usage { used: 42_000, size: 200_000, cost: Some(chat::Cost { amount: 0.31, currency: "USD".into() }) };
        assert_eq!(talk.heard(), [first]);
        // The same again is no news; what is not the same is, in whatever number it is said.
        talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
        assert!(talk.heard().is_empty());
        talk.update(json!({"sessionUpdate": "usage_update", "used": 50_000.0, "size": 200_000}));
        assert_eq!(talk.heard(), [chat::Event::Usage { used: 50_000, size: 200_000, cost: None }]);
        // A cost has its amount and its currency or it is left out; an update that has not both counts is not taken.
        talk.update(usage(51_000, json!({"amount": 0.4})));
        assert_eq!(talk.heard(), [chat::Event::Usage { used: 51_000, size: 200_000, cost: None }]);
        talk.update(json!({"sessionUpdate": "usage_update", "used": 52_000}));
        talk.update(json!({"sessionUpdate": "usage_update", "used": "many", "size": 200_000}));
        assert!(talk.heard().is_empty());
        // A window that comes later is told what it is now, after what the agent is and before the conversation.
        talk.says(chat::Input::Resend);
        let again = talk.heard();
        assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
        assert_eq!(again.iter().filter(|event| matches!(event, chat::Event::Usage { .. })).count(), 1, "{again:?}");
        assert!(again.contains(&chat::Event::Usage { used: 51_000, size: 200_000, cost: None }), "{again:?}");
        // It is no part of what the screen of the program says; and an agent that never says it has nothing told.
        assert!(!talk.plain().contains("51000") && !talk.plain().contains("200000"), "{}", talk.plain());
        let mut quiet = Talk::new(chatty());
        quiet.up();
        quiet.update(said("Hello"));
        assert!(!quiet.heard().iter().any(|event| matches!(event, chat::Event::Usage { .. })));
    }

    #[test]
    fn a_plan_is_shown_when_it_changes() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        let plan = |first: &str, second: &str| {
            json!({"sessionUpdate": "plan", "entries": [
                {"content": "Read the code", "priority": "high", "status": first},
                {"content": "Fix the bug", "priority": "high", "status": second},
            ]})
        };
        talk.update(plan("in_progress", "pending"));
        talk.update(plan("in_progress", "pending"));
        talk.update(plan("completed", "in_progress"));
        let screen = talk.plain();
        assert_eq!(screen.matches("Read the code").count(), 2, "{screen}");
        assert!(screen.contains("\u{25b8} Read the code") && screen.contains("\u{25cb} Fix the bug"), "{screen}");
        assert!(screen.contains("\u{2713} Read the code") && screen.contains("\u{25b8} Fix the bug"), "{screen}");
        // How far it has come is said over the steps.
        assert!(screen.contains("Steps 0/2\n") && screen.contains("Steps 1/2\n"), "{screen}");
        // The new plan is set apart from the one it replaces.
        assert!(screen.contains("\u{25cb} Fix the bug\n\n  Steps 1/2\n  \u{2713} Read the code"), "{screen}");
    }

    #[test]
    fn what_an_agent_writes_in_markdown_is_said_as_a_terminal_can_say_it() {
        let look = Look { color: true };
        assert_eq!(look.markdown("# The plan"), "\x1b[1mThe plan\x1b[0m");
        assert_eq!(look.markdown("### With `code`"), "\x1b[1mWith \x1b[36mcode\x1b[0m\x1b[0m");
        assert_eq!(look.markdown("- item with `code`"), "\u{2022} item with \x1b[36mcode\x1b[0m");
        assert_eq!(look.markdown("  * nested **bold** end"), "  \u{2022} nested \x1b[1mbold\x1b[0m end");
        // What is not Markdown is as it was, and so is a mark that is not closed or has nothing in it.
        for plain in ["1. Inspect the sizing.", "#hashtag", "a ` b", "**", "``", "x ** y", "snake_case and *star"] {
            assert_eq!(look.markdown(plain), plain, "{plain}");
        }
        // Where there is no colour it is left as it was written.
        let plain = Look { color: false };
        assert_eq!(plain.markdown("# The plan\n- `x` **y**"), "# The plan\n- `x` **y**");
    }

    #[test]
    fn a_plan_is_shown_in_markdown_with_its_code_set_apart() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(json!({"jsonrpc": "2.0", "id": 80, "method": "cursor/create_plan", "params": {
            "toolCallId": "p9", "name": "Tidy", "plan": "# Steps\n- `a` **first**\n```\n- not a bullet\n```\n- last",
        }}));
        // Plain, as a person would read it in a file.
        let screen = talk.plain();
        assert!(screen.contains("Plan: Tidy") && screen.contains("# Steps") && screen.contains("- `a` **first**"), "{screen}");
        assert!(screen.contains("- not a bullet") && screen.contains("- last"), "{screen}");
    }

    #[test]
    fn thoughts_are_a_word_unless_they_are_asked_for() {
        let thought = |text: &str| json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}});
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.update(thought("secret "));
        talk.update(thought("plans"));
        let screen = talk.plain();
        assert!(screen.contains("\u{b7} thinking") && !screen.contains("secret"), "{screen}");
        assert_eq!(screen.matches("thinking").count(), 1, "{screen}");
        let mut talk = Talk::new(Options { prompt: Some("go".into()), thoughts: true, ..options(false) });
        talk.up();
        talk.update(thought("secret "));
        talk.update(thought("plans"));
        talk.update(said("Answer"));
        let screen = talk.plain();
        assert!(screen.contains("secret plans\n\nAnswer"), "{screen}");
    }

    #[test]
    fn a_permission_is_a_list_that_the_rail_can_read_and_answer() {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
        talk.up();
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
            "status": "pending", "rawInput": {"command": "cargo test --release"},
        }));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        // Nothing is answered yet, and the pane is told it is waited for.
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Waiting));
        assert_eq!(told.message.as_deref(), Some("Permission: Run cargo test"));
        assert_eq!(told.agent.as_deref(), Some("Fake Agent 1.2"));

        // The screen is a list as the agents of the terminal draw theirs.
        let menu = menu::find(&talk.plain()).expect("a list to choose from");
        assert_eq!(menu.options, ["Allow once", "Always allow", "Reject"]);
        assert_eq!(menu.cursor, Some(0));
        assert_eq!(menu.question.as_deref(), Some("Allow \u{201c}Run cargo test\u{201d}?"));
        assert!(talk.plain().contains("$ cargo test --release"), "{}", talk.plain());

        // What the rail presses to answer "Reject" is understood.
        for press in menu::answer(&menu, 2) {
            talk.types(&press.bytes(false));
        }
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 40);
        assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
        // The list is gone from the screen, and what was chosen is said.
        assert!(strip_after_erase(&talk.screen).contains("\u{2717} Reject"), "{}", talk.plain());
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
        // The turn goes on.
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
    }

    fn cursor_asks(id: u64, questions: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "cursor/ask_question", "params": {
            "toolCallId": "q1", "title": "Need input", "questions": questions,
        }})
    }

    fn two_questions() -> Value {
        json!([
            {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
            {"id": "tests", "prompt": "Run the tests?", "allowMultiple": true,
             "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
        ])
    }

    #[test]
    fn cursors_questions_are_asked_one_after_the_other_and_answered_together() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(cursor_asks(50, two_questions()));
        // The agent waits, and the pane says it does.
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Waiting));
        assert_eq!(told.message.as_deref(), Some("Question: Which mode?"));
        let menu = menu::find(&talk.plain()).expect("a list to choose from");
        assert_eq!(menu.options, ["Agent", "Plan"]);
        assert_eq!(menu.question.as_deref(), Some("Which mode?"));
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
        // The rail answers it as it answers any list: the second option.
        for press in menu::answer(&menu, 1) {
            talk.types(&press.bytes(false));
        }
        // The next is asked; still nothing is answered.
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Waiting));
        assert_eq!(told.message.as_deref(), Some("Question: Run the tests?"));
        let menu = menu::find(&strip_after_erase(&talk.screen)).expect("the next list");
        assert_eq!(menu.options, ["Yes", "No"]);
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
        talk.types(b"1");
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 50);
        assert_eq!(
            answer["result"],
            json!({"outcome": {"outcome": "answered", "answers": [
                {"questionId": "mode", "selectedOptionIds": ["plan"]},
                {"questionId": "tests", "selectedOptionIds": ["yes"]},
            ]}})
        );
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
        let screen = talk.plain();
        assert!(screen.contains("Which mode?: Plan") && screen.contains("Run the tests?: Yes"), "{screen}");
    }

    #[test]
    fn cursors_questions_can_be_left_and_are_skipped_where_nobody_is() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(cursor_asks(51, two_questions()));
        talk.ev(Ev::Key(Key::Esc));
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 51);
        assert_eq!(answer["result"]["outcome"]["outcome"], "skipped");
        assert!(talk.asks_is_empty());
        // Where there is nobody to ask, it is said, and the agent goes on.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(cursor_asks(52, two_questions()));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
        assert!(talk.plain().contains("not answered: Which mode? (nobody to ask)"), "{}", talk.plain());
        // A question with nothing to choose from is no question.
        talk.hears(cursor_asks(53, json!([{"id": "x", "prompt": "Well?", "options": []}])));
        assert_eq!(talk.sent.last().unwrap()["id"], 53);
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
        assert_eq!(queries_of(&json!({})), []);
    }

    #[test]
    fn cursors_plan_is_shown_and_accepted_or_not() {
        let plan = |id: u64| {
            json!({"jsonrpc": "2.0", "id": id, "method": "cursor/create_plan", "params": {
                "toolCallId": "p1", "name": "Refactor tabs layout", "overview": "Tighten layout.",
                "plan": "1. Inspect the sizing.\n2. Update the maths.\n3. Verify.",
                "todos": [
                    {"id": "1", "content": "Inspect the sizing", "status": "completed"},
                    {"id": "2", "content": "Update the maths", "status": "in_progress"},
                    {"id": "3", "content": "Verify", "status": "pending"},
                ],
            }})
        };
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(plan(60));
        let screen = talk.plain();
        assert!(screen.contains("Plan: Refactor tabs layout") && screen.contains("2. Update the maths."), "{screen}");
        assert!(screen.contains("\u{2713} Inspect the sizing") && screen.contains("\u{25b8} Update the maths"), "{screen}");
        let told = talk.told.last().unwrap();
        assert_eq!((told.state, told.message.as_deref()), (Some(AgentState::Waiting), Some("Plan: Refactor tabs layout")));
        let menu = menu::find(&talk.plain()).expect("a list to choose from");
        assert_eq!(menu.options, ["Accept the plan", "Not this plan"]);
        talk.types(b"1");
        assert_eq!(talk.sent.last().unwrap()["id"], 60);
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"outcome": {"outcome": "accepted"}}));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
        // Not this one.
        talk.hears(plan(61));
        talk.types(b"2");
        let outcome = &talk.sent.last().unwrap()["result"]["outcome"];
        assert_eq!(outcome["outcome"], "rejected");
        assert!(outcome["reason"].as_str().unwrap().contains("did not accept"), "{outcome}");
        // Leaving the list answers with nothing.
        talk.hears(plan(62));
        talk.ev(Ev::Key(Key::Esc));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
        // Where nobody is, it is not accepted, and it is said why.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(plan(63));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
    }

    #[test]
    fn cursors_todos_helpers_and_pictures_are_shown_and_answered_when_asked_for() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        let todos = json!([
            {"id": "1", "content": "Set up", "status": "completed"},
            {"id": "2", "content": "Add auth", "status": "in_progress"},
            {"id": "3", "content": "Old idea", "status": "cancelled"},
            {"id": "4", "content": "Write tests", "status": "pending"},
        ]);
        // As a notice: shown, not answered.
        talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": todos, "merge": false}}));
        let screen = talk.plain();
        assert!(screen.contains("\u{2713} Set up") && screen.contains("\u{25b8} Add auth"), "{screen}");
        assert!(screen.contains("\u{2713} Old idea (cancelled)") && screen.contains("\u{25cb} Write tests"), "{screen}");
        // What is cancelled is done with.
        assert!(screen.contains("Steps 2/4"), "{screen}");
        let before = talk.sent.len();
        // As a request: answered as it was taken.
        talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "cursor/update_todos", "params": {"toolCallId": "u2", "todos": todos, "merge": true}}));
        assert_eq!(talk.sent.len(), before + 1);
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "accepted");
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["todos"], todos);
        // A helper that did a task, and what it is called.
        talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
            "toolCallId": "k1", "description": "Explore codebase", "prompt": "find auth", "subagentType": "explore", "durationMs": 3200,
        }}));
        assert!(talk.plain().contains("explore: Explore codebase"), "{}", talk.plain());
        let note = talk.told.last().unwrap().subagent.clone().expect("the rail is told of the helper");
        assert_eq!((note.name.as_deref(), note.task.as_deref(), note.done), (Some("explore"), Some("Explore codebase"), true));
        // A kind of its own.
        talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
            "toolCallId": "k2", "description": "Lint", "prompt": "lint", "subagentType": {"custom": "linter"},
        }}));
        assert!(talk.plain().contains("linter: Lint"), "{}", talk.plain());
        // A picture it made; this client makes none, and says so when asked to.
        talk.hears(json!({"jsonrpc": "2.0", "id": 71, "method": "cursor/generate_image", "params": {
            "toolCallId": "g1", "description": "An icon", "filePath": "/tmp/icon.png",
        }}));
        assert!(talk.plain().contains("picture: An icon"), "{}", talk.plain());
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
    }

    /// The screen as it is left: what was erased is not on it.
    fn strip_after_erase(screen: &str) -> String {
        match screen.rfind("\x1b[J") {
            Some(at) => strip(&screen[at..]),
            None => strip(screen),
        }
    }

    #[test]
    fn the_cursor_and_return_choose_too() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "Write a file", "edit", "pending"));
        talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
        talk.types(b"\x1b[B");
        assert!(talk.screen.ends_with('\n'));
        let again = strip_after_erase(&talk.screen);
        assert!(again.contains("\u{276f} 2. Always allow"), "{again}");
        talk.types(b"\r");
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "always");
        assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"));
        // Escape says no, when no is offered.
        talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
        talk.types(b"\x1b");
        talk.ev(Ev::Key(Key::Esc));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "no");
        // And a number is the option it names.
        talk.hears(permission_request(43, "t1", &ALLOW_OR_NOT));
        talk.types(b"1");
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
    }

    #[test]
    fn something_pasted_and_a_return_are_not_a_yes() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "rm -rf build", "execute", "pending"));
        talk.hears(permission_request(44, "t1", &ALLOW_OR_NOT));
        // What the rail does with words typed into its card: a paste, and a
        // moment later a Return. That Return was meant for a question, and
        // is not what allows this.
        let before = talk.sent.len();
        talk.ev(Ev::Key(Key::Paste("sure, go ahead".into())));
        talk.later(Duration::from_millis(160));
        talk.ev(Ev::Key(Key::Enter));
        assert_eq!(talk.sent.len(), before, "nothing was answered");
        // A Return that is the user's own, a while after, is.
        talk.later(Duration::from_secs(3));
        talk.ev(Ev::Key(Key::Enter));
        assert_eq!(talk.sent.len(), before + 1);
    }

    #[test]
    fn what_may_be_done_without_asking_is_what_was_said() {
        let run = |approve: Approve, kind: &str| {
            let mut talk = Talk::new(Options { prompt: Some("go".into()), approve, ..options(true) });
            talk.up();
            talk.update(call("t1", "Some tool", kind, "pending"));
            talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
            talk
        };
        // Asked: it waits.
        let talk = run(Approve::Ask, "read");
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
        // Looking is allowed without asking, changing and running are not.
        for (kind, allowed) in [("read", true), ("search", true), ("fetch", true), ("think", true), ("edit", false), ("execute", false), ("delete", false), ("other", false)] {
            let talk = run(Approve::Read, kind);
            let answered = talk.sent.last().unwrap()["id"] == 40;
            assert_eq!(answered, allowed, "{kind}");
            if allowed {
                assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
                assert_ne!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
            } else {
                assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting), "{kind}");
            }
        }
        let talk = run(Approve::All, "execute");
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
        assert!(talk.plain().contains("(--approve)"));
        // An agent that offers only to allow always is allowed that.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
        talk.up();
        talk.hears(permission_request(9, "unknown", &[("a", "Always", "allow_always"), ("n", "No", "reject_once")]));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "a");
    }

    #[test]
    fn a_change_that_was_allowed_without_asking_is_shown_when_it_is_made() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
        talk.up();
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
            "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
        }));
        talk.hears(permission_request(61, "e1", &ALLOW_OR_NOT));
        assert!(!talk.plain().contains("+ new line"), "it was not asked about, so not shown yet");
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
        assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"), "{}", talk.plain());
    }

    #[test]
    fn with_nobody_to_ask_the_answer_is_no() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.update(call("t1", "rm -rf /", "execute", "pending"));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
        assert!(talk.plain().contains("not allowed: rm -rf /"), "{}", talk.plain());
        // And when it offers no way of saying no, the turn is what is given up.
        talk.hears(permission_request(41, "t1", &[("a", "Yes", "allow_once")]));
        assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
    }

    #[test]
    fn several_permissions_are_asked_one_at_a_time() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "First", "edit", "pending"));
        talk.update(call("t2", "Second", "edit", "pending"));
        talk.hears(permission_request(50, "t1", &ALLOW_OR_NOT));
        talk.hears(permission_request(51, "t2", &ALLOW_OR_NOT));
        assert!(talk.plain().contains("Allow \u{201c}First\u{201d}?"));
        assert!(!talk.plain().contains("Allow \u{201c}Second\u{201d}?"));
        talk.types(b"1");
        assert_eq!(talk.sent.last().unwrap()["id"], 50);
        // The next is asked, and the pane still waits.
        assert!(strip_after_erase(&talk.screen).contains("Allow \u{201c}Second\u{201d}?"), "{}", talk.plain());
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
        assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Permission: Second"));
        talk.types(b"3");
        assert_eq!(talk.sent.last().unwrap()["id"], 51);
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    }

    #[test]
    fn the_diff_asked_about_is_not_shown_twice() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
            "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
        }));
        talk.hears(permission_request(60, "e1", &ALLOW_OR_NOT));
        assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"));
        talk.types(b"1");
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
        let after = strip_after_erase(&talk.screen);
        assert!(!after.contains("a.rs") && !after.contains("+ new line"), "{after}");
    }

    #[test]
    fn ctrl_c_stops_the_turn_and_a_second_one_leaves() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "Long thing", "execute", "in_progress"));
        talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
        talk.types(&[0x03]);
        let methods = talk.sent_methods();
        // What was asked of the user is answered with nothing, and the agent is told to stop.
        let n = methods.len();
        assert_eq!(methods[n - 2], "(answer)");
        assert_eq!(talk.sent[n - 2]["result"]["outcome"], json!({"outcome": "cancelled"}));
        assert_eq!(methods[n - 1], "session/cancel");
        assert_eq!(talk.sent[n - 1]["params"]["sessionId"], "s1");
        assert!(talk.sent[n - 1].get("id").is_none());
        assert_eq!(talk.exit, None);
        // It ends the turn, as cancelled; that is a turn that went well enough
        // for a person to go on.
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
        assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Cancelled"));
        assert!(talk.plain().contains("cancelled"));
        assert_eq!(talk.exit, None);
        // Another turn, which does not stop, and is left.
        talk.types(b"again\r");
        talk.types(&[0x03]);
        assert_eq!(talk.exit, None);
        talk.later(Duration::from_secs(11));
        talk.ev(Ev::Tick);
        assert!(talk.plain().contains("it is not stopping"), "{}", talk.plain());
        talk.types(&[0x03]);
        assert_eq!(talk.exit, Some(130));
    }

    #[test]
    fn a_line_is_typed_edited_and_sent_and_the_agent_works_below_it() {
        let mut talk = Talk::new(options(true));
        talk.up();
        talk.types("привет, мир".as_bytes());
        assert!(talk.plain().contains("привет, мир"));
        talk.types(b"\x7f\x7f\x7f");
        talk.types("агент".as_bytes());
        talk.types(b"\r");
        let prompt = talk.sent.last().unwrap();
        assert_eq!(prompt["method"], "session/prompt");
        assert_eq!(prompt["params"]["prompt"][0]["text"], "привет, агент");
        assert_eq!(talk.told.last().unwrap().task.as_deref(), Some("привет, агент"));
        // The next thing written is below the line that was sent.
        talk.update(said("Здравствуйте"));
        assert!(talk.plain().contains("привет, агент\n\nЗдравствуйте"), "{}", talk.plain());
        // What is typed while it works is not a line.
        talk.types(b"more\r");
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
        assert_eq!(talk.sent.len(), 3);
        // And when it is done the prompt is back, to say the next thing.
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        assert!(talk.plain().trim_end().ends_with("\u{203a}"), "{:?}", talk.plain());
        talk.types(b"ok\r");
        assert_eq!(talk.sent.last().unwrap()["id"], 4);
    }

    #[test]
    fn a_pasted_prompt_may_have_lines_and_ctrl_d_leaves() {
        let mut talk = Talk::new(options(true));
        talk.up();
        talk.types(b"\x1b[200~line one\nline two\x1b[201~");
        talk.types(b"\r");
        assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "line one\nline two");
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        talk.types(&[0x04]);
        assert_eq!(talk.exit, Some(0));
    }

    #[test]
    fn at_work_there_is_a_line_that_shows_it_and_it_is_taken_away_for_what_is_written() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "Searching", "search", "in_progress"));
        talk.later(Duration::from_millis(300));
        talk.ev(Ev::Tick);
        assert!(talk.screen.ends_with("Searching \u{b7} <1s\u{1b}[0m") || talk.screen.contains("Searching \u{b7} "), "{:?}", talk.screen);
        let drawn = talk.screen.len();
        talk.update(said("found it"));
        // What is written next starts by taking the line away.
        assert!(talk.screen[drawn..].starts_with("\r\x1b[K"), "{:?}", &talk.screen[drawn..]);
        // Not while there is a question: the list is not to be written over.
        talk.update(call("t2", "Edit", "edit", "pending"));
        talk.hears(permission_request(80, "t2", &ALLOW_OR_NOT));
        let drawn = talk.screen.len();
        talk.later(Duration::from_millis(300));
        talk.ev(Ev::Tick);
        assert_eq!(talk.screen.len(), drawn);
        // And not without a person, who is the one to see it.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.ev(Ev::Tick);
        assert!(!talk.screen.contains("\r\x1b[K"));
    }

    #[test]
    fn the_agent_that_ends_is_an_error_with_what_it_said_last() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.ev(Ev::Log("Error: no API key".into()));
        talk.ev(Ev::Gone(Some(1)));
        let screen = talk.plain();
        assert!(screen.contains("the agent ended (exit code 1)") && screen.contains("no API key"), "{screen}");
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
        assert_eq!(talk.exit, Some(1));
    }

    #[test]
    fn an_agent_that_never_answers_is_not_waited_for_for_ever() {
        let mut talk = Talk::new(options(true));
        talk.ev(Ev::Start);
        talk.later(Duration::from_secs(10));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None);
        talk.ev(Ev::Noise("npm WARN something".into()));
        talk.later(Duration::from_secs(25));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("does it speak the Agent Client Protocol"), "{}", talk.plain());
        assert!(talk.plain().contains("npm WARN something"), "what it printed instead is shown: {}", talk.plain());
    }

    #[test]
    fn another_version_of_the_protocol_is_not_spoken() {
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 2}}));
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("version 2"), "{}", talk.plain());
    }

    #[test]
    fn an_agent_that_wants_signing_in_is_signed_in_or_told_how() {
        let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "authMethods": [{"id": "oauth", "name": "Sign in with Google"}, {"id": "key", "name": "key"}],
        }});
        // Not asked to sign in: the way it fails says how.
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        talk.hears(hello.clone());
        assert_eq!(talk.sent[1]["method"], "session/new");
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
        let screen = talk.plain();
        assert!(screen.contains("--auth: oauth (Sign in with Google), key"), "{screen}");
        assert_eq!(talk.exit, Some(1));
        // Asked to: it does, before the session.
        let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
        talk.ev(Ev::Start);
        talk.hears(hello);
        assert_eq!(talk.sent[1]["method"], "authenticate");
        assert_eq!(talk.sent[1]["params"]["methodId"], "oauth");
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
        assert_eq!(talk.sent[2]["method"], "session/new");
    }

    #[test]
    fn an_agent_that_wants_signing_in_offers_the_ways_to_a_person_who_is_there() {
        let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
            "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
        }});
        let wants = |id: u64| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "API key is missing"}});
        let mut talk = Talk::new(chatty());
        talk.ev(Ev::Start);
        talk.hears(hello.clone());
        assert_eq!(talk.sent[1]["method"], "session/new");
        talk.hears(wants(2));
        // Not the end: the ways are asked, in the window and on the screen, and nothing is sent yet.
        assert_eq!(talk.exit, None);
        assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
        let told = talk.heard();
        let (ask, what, title, offers) = ask_of(&told);
        assert_eq!(what, chat::AskKind::Question);
        assert!(title.starts_with("Sign in to Gemini CLI"), "{title}");
        assert_eq!(offers, ["Log in with Google", "API key"]);
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. } if details == &vec![Detail::Output("API key is missing".into())])),
            "what the agent said goes with the question: {told:?}"
        );
        assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Waiting)), "{:?}", talk.told);
        // The second way: it signs in with it, and goes on to the session when that is done.
        talk.says(chat::Input::Answer { ask, choice: Some(1) });
        let sent = talk.sent.last().unwrap();
        assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
        let id = sent["id"].as_u64().unwrap();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
        assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
        let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
        assert_eq!(talk.exit, None);
        // The rail was told it was at work, while it signed in; once it is up, that is not left said of it.
        assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Signing in\u{2026}")), "{:?}", talk.told);
        assert_eq!(talk.told.last().unwrap().state, None, "{:?}", talk.told);

        // A way that fails is not the end: the ways are asked again, with what went wrong.
        let mut talk = Talk::new(chatty());
        talk.ev(Ev::Start);
        talk.hears(hello.clone());
        talk.hears(wants(2));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice: Some(1) });
        let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "no key in the environment"}}));
        assert_eq!(talk.exit, None);
        let told = talk.heard();
        let (again, _, _, offers) = ask_of(&told);
        assert_ne!(again, ask);
        assert_eq!(offers.len(), 2);
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "signing in failed: no key in the environment")),
            "{told:?}"
        );
        // Given up, it ends, and says how to sign in by hand.
        talk.says(chat::Input::Answer { ask: again, choice: None });
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("--auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());

        // Given up the first time, it ends as it did before there was a question.
        let mut talk = Talk::new(chatty());
        talk.ev(Ev::Start);
        talk.hears(hello.clone());
        talk.hears(wants(2));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice: None });
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("no session: API key is missing; sign in with --auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());
        assert!(!talk.sent_methods().contains(&"authenticate".to_string()));

        // Where nobody is to ask (not at a keyboard), it is said how, as it was.
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        talk.hears(hello);
        talk.hears(wants(2));
        assert_eq!(talk.exit, Some(1));
        assert!(!talk.sent_methods().contains(&"authenticate".to_string()));
    }

    #[test]
    fn what_the_agent_asks_that_this_does_not_do_is_refused_not_ignored() {
        let mut talk = Talk::new(options(false));
        talk.up();
        talk.hears(json!({"jsonrpc": "2.0", "id": "r1", "method": "fs/read_text_file", "params": {"path": "/x"}}));
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], "r1");
        assert_eq!(answer["error"]["code"], -32601);
        // A notice of another session, or one it does not know, is nothing.
        talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "other", "update": said("not for us")}}));
        talk.hears(json!({"jsonrpc": "2.0", "method": "unheard/of", "params": {}}));
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
        assert!(!talk.plain().contains("not for us"));
    }

    #[test]
    fn lines_said_while_it_is_busy_wait_their_turn_and_the_end_of_them_ends_it() {
        let mut talk = Talk::new(options(false));
        talk.ev(Ev::Start);
        // Said before there is a session: kept.
        talk.ev(Ev::Said("first".into()));
        talk.ev(Ev::Said("second".into()));
        talk.ev(Ev::InputEnd);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        assert_eq!(talk.sent[2]["params"]["prompt"][0]["text"], "first");
        // Not sent while the first is worked on.
        assert_eq!(talk.sent.len(), 3);
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        assert_eq!(talk.sent[3]["params"]["prompt"][0]["text"], "second");
        assert_eq!(talk.exit, None);
        talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
        assert_eq!(talk.exit, Some(0));
    }

    #[test]
    fn a_stranger_s_words_are_shown_without_what_could_move_the_screen() {
        // An agent's text is what it is; a plan or a title is cut to what fits.
        let long = "x".repeat(300);
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.update(call("t1", &long, "other", "pending"));
        let screen = talk.plain();
        let line = screen.lines().find(|line| line.starts_with('\u{25cf}')).unwrap();
        assert!(line.chars().count() <= 80, "{}", line.chars().count());
        assert!(line.ends_with('\u{2026}'));
        // The pane is told it in a few words.
        assert!(talk.told.last().unwrap().activity.as_deref().unwrap().len() > 100);
    }

    #[test]
    fn colours_are_there_when_asked_for_and_not_when_not() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), color: true, ..options(false) });
        talk.up();
        talk.update(call("t1", "Read", "read", "pending"));
        assert!(talk.screen.contains("\x1b[36m"));
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
        talk.up();
        talk.update(call("t1", "Read", "read", "pending"));
        assert!(!talk.screen.contains('\x1b'), "{:?}", talk.screen);
    }

    #[test]
    fn a_step_that_was_cancelled_is_not_shown_as_done() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.update(call("t1", "Long", "execute", "in_progress"));
        talk.types(&[0x03]);
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
        assert!(!talk.plain().contains("failed"));
        assert_eq!(talk.exit, None);
    }

    // ---- what is asked by elicitation

    fn elicits(id: u64, message: &str, properties: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
            "mode": "form", "sessionId": "s1", "message": message,
            "requestedSchema": {"type": "object", "properties": properties},
        }})
    }

    /// What omp sends for a question that has answers to choose from, and one with answers of which any may be chosen.
    fn dialog_of_two() -> Value {
        elicits(
            60,
            "Answer 2 questions",
            json!({
                "q0": {"type": "string", "title": "What to work on?", "description": "mp-skills",
                       "oneOf": [{"const": "Clean", "title": "Clean", "description": "Check what is in progress"},
                                 {"const": "Review", "title": "Review"}],
                       "default": "Review"},
                "q0__other": {"type": "string", "title": "Other (type your own)"},
                "q1": {"type": "array", "title": "Which parts?",
                       "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
                "q1__other": {"type": "string", "title": "Other (type your own)"},
            }),
        )
    }

    #[test]
    fn what_is_said_of_the_client_has_the_form_only_where_somebody_can_fill_it_in() {
        let mut talk = Talk::new(options(true));
        talk.ev(Ev::Start);
        assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["elicitation"], json!({"form": {}}));
        let mut talk = Talk::new(Options { once: true, prompt: Some("go".into()), ..options(false) });
        talk.ev(Ev::Start);
        assert!(talk.sent[0]["params"]["clientCapabilities"].get("elicitation").is_none());
    }

    #[test]
    fn a_select_is_a_list_and_a_number_answers_it() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(elicits(61, "Pick one", json!({"value": {"type": "string", "enum": ["alpha", "beta"]}})));
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Waiting));
        assert_eq!(told.message.as_deref(), Some("Question: Pick one"));
        let menu = menu::find(&talk.plain()).expect("a list to choose from");
        assert_eq!(menu.options, ["alpha", "beta"]);
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
        // The rail answers it as it answers any list.
        for press in menu::answer(&menu, 1) {
            talk.types(&press.bytes(false));
        }
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 61);
        assert_eq!(answer["result"], json!({"action": "accept", "content": {"value": "beta"}}));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
        assert!(talk.asks_is_empty());
        assert!(talk.plain().contains("Pick one: beta"), "{}", talk.plain());
    }

    #[test]
    fn a_tool_that_begins_after_the_question_is_asked_does_not_take_the_agent_back_to_work() {
        // What omp really sends: the question first, and then the tool call that is the asking.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(elicits(63, "Which colour?", json!({"value": {"type": "string", "enum": ["Red", "Blue"]}})));
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "q1", "title": "Asking which colour", "kind": "other",
            "status": "pending",
        }));
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Waiting), "it is still waited for");
        assert_eq!(told.message.as_deref(), Some("Question: Which colour?"));
        // Answered, it is at work, and at what it began.
        talk.types(b"2");
        let told = talk.told.last().unwrap();
        assert_eq!(told.state, Some(AgentState::Working));
        assert_eq!(told.activity.as_deref(), Some("Asking which colour"));
    }

    #[test]
    fn a_confirmation_is_a_yes_or_a_no_and_a_line_is_written() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(elicits(62, "Delete it?\n\nIt cannot be undone.", json!({"value": {"type": "boolean"}})));
        let shown = talk.plain();
        assert!(shown.contains("Delete it?") && shown.contains("It cannot be undone.") && shown.contains("1. Yes"), "{shown}");
        talk.types(b"2");
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": false}}));
        assert!(talk.plain().contains("Delete it?: No"), "{}", talk.plain());

        // A line of text: typed, and sent with Return; what is typed is not taken for choosing.
        talk.hears(elicits(63, "What name?", json!({"value": {"type": "string", "description": "for the branch"}})));
        assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
        talk.types(b"12 j");
        assert!(!talk.asks_is_empty(), "typing is not answering");
        talk.types(b"\r");
        assert_eq!(talk.sent.last().unwrap()["id"], 63);
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "12 j"}}));

        // Escape lets go of it, and the agent is told so.
        talk.hears(elicits(64, "What name?", json!({"value": {"type": "string"}})));
        talk.ev(Ev::Key(Key::Esc));
        assert_eq!(talk.sent.last().unwrap()["id"], 64);
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
        assert!(talk.asks_is_empty());
    }

    #[test]
    fn a_number_that_is_not_one_is_asked_again_with_what_was_typed() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(elicits(65, "How many?", json!({"value": {"type": "integer"}})));
        talk.types(b"1.5\r");
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "1.5 is not a whole number");
        assert!(!talk.asks_is_empty());
        // What was typed is there to be mended.
        talk.types(b"\x7f\x7f");
        talk.types(b"\r");
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": 1}}));
    }

    #[test]
    fn the_questions_of_omp_are_asked_one_after_the_other_and_answered_together() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(dialog_of_two());
        let shown = talk.plain();
        assert!(shown.contains("What to work on? (1/2)") && shown.contains("mp-skills"), "{shown}");
        assert!(shown.contains("1. Clean \u{2014} Check what is in progress") && shown.contains("3. Other (type your own)"), "{shown}");
        assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: What to work on?"));
        // The recommended one is where the cursor is.
        assert!(shown.contains("\u{276f} 2. Review"), "{shown}");
        // The rail reads the first of two as one that goes on, so that the card stays for the second.
        let first = menu::find(&shown).expect("a list");
        assert!(first.more && menu::leaves_it_open(&first, 0), "{shown}");
        talk.types(b"1");
        // The next, a list in which more than one can be marked.
        let shown = strip_after_erase(&talk.screen);
        assert!(shown.contains("Which parts? (2/2)") && shown.contains("1. [ ] Docs") && shown.contains("4. Send"), "{shown}");
        // The last of them: a box that is marked leaves it open, and the row that sends does not.
        let second = menu::find(&shown).expect("a list of boxes");
        assert!(!second.more && menu::leaves_it_open(&second, 0) && !menu::leaves_it_open(&second, 3), "{shown}");
        assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: Which parts?"));
        talk.types(b"1");
        talk.types(b"2");
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "marking is not answering");
        talk.types(b"4");
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 60);
        assert_eq!(answer["result"], json!({"action": "accept", "content": {"q0": "Clean", "q1": ["docs", "tests"]}}));
        assert!(talk.asks_is_empty());
        assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    }

    #[test]
    fn words_of_the_users_own_stand_beside_the_choices() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(dialog_of_two());
        // The row that is for them asks for the words, and Escape goes back to the list.
        talk.types(b"3");
        assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
        talk.ev(Ev::Key(Key::Esc));
        assert!(!talk.asks_is_empty());
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "Escape in the words goes back to the list");
        talk.types(b"3");
        talk.types(b"tidy up\r");
        // Docs is marked; the row for their own words is marked, then what is marked is sent.
        talk.types(b"1");
        talk.types(b"3");
        talk.types(b"4");
        talk.types(b"and more\r");
        let answer = talk.sent.last().unwrap();
        // What they wrote is sent beside the field, and the field has no choice in it.
        assert_eq!(
            answer["result"],
            json!({"action": "accept", "content": {"q0__other": "tidy up", "q1": ["docs"], "q1__other": "and more"}})
        );
    }

    #[test]
    fn a_window_answers_a_form_by_clicking_by_picking_and_by_writing() {
        let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.heard();
        talk.hears(dialog_of_two());
        let told = talk.heard();
        let Some(chat::Event::Ask { id, what, title, offers, shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
            panic!("a question in {told:?}");
        };
        assert_eq!((*what, title.as_str()), (chat::AskKind::Question, "What to work on?"));
        // The offers are the choices, with the words that go with them, and no row for words of their own.
        assert_eq!(offers, &["Clean", "Review"]);
        assert_eq!(shape.notes, ["Check what is in progress", ""]);
        assert_eq!((shape.pick, shape.head.as_deref(), shape.step), (Some(1), Some("mp-skills"), Some((0, 2))));
        assert_eq!(shape.free.as_deref(), Some("Other (type your own)"));
        assert!(!shape.multi);
        let first = *id;
        // Words are the answer, where the field lets them be.
        talk.says(chat::Input::Reply { ask: first, text: "something else".into() });
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id: answered, label: Some(label), ok: true } if *answered == first && label == "something else")), "{told:?}");
        let (second, _, title, offers) = ask_of(&told);
        assert_ne!(second, first);
        assert_eq!((title.as_str(), offers.as_slice()), ("Which parts?", &["Docs".to_string(), "Tests".to_string()][..]));
        let Some(chat::Event::Ask { shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
            panic!("a question");
        };
        assert!(shape.multi);
        assert_eq!(shape.step, Some((1, 2)));
        // An answer to what is not asked any more is nothing.
        talk.says(chat::Input::Pick { ask: first, chosen: vec![0], text: None });
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
        talk.says(chat::Input::Pick { ask: second, chosen: vec![1, 0, 1, 9], text: Some("  and docs  ".into()) });
        let answer = talk.sent.last().unwrap();
        assert_eq!(
            answer["result"],
            json!({"action": "accept", "content": {"q0__other": "something else", "q1": ["tests", "docs"], "q1__other": "and docs"}})
        );
        assert!(talk.asks_is_empty());
        // A question of one choice is answered by a click on it, and one that is let go of is let go of.
        talk.hears(elicits(66, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
        let told = talk.heard();
        let (id, _, _, _) = ask_of(&told);
        talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "b"}}));
        talk.hears(elicits(67, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
        let told = talk.heard();
        let (id, _, _, _) = ask_of(&told);
        talk.says(chat::Input::Answer { ask: id, choice: None });
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
        // Words to a question that wants a choice and has no place for words are not an answer.
        talk.hears(elicits(68, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
        let told = talk.heard();
        let (id, _, _, _) = ask_of(&told);
        talk.says(chat::Input::Reply { ask: id, text: "c".into() });
        assert!(!talk.asks_is_empty());
        assert_eq!(talk.sent.last().unwrap()["id"], 67);
    }

    #[test]
    fn a_form_is_given_up_with_the_turn_and_declined_where_nobody_is_or_it_is_not_one() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
        talk.up();
        talk.hears(dialog_of_two());
        talk.types(&[0x03]);
        let answers: Vec<&Value> = talk.sent.iter().filter(|value| value["id"] == 60).collect();
        assert_eq!(answers[0]["result"], json!({"action": "cancel"}));
        assert!(talk.sent_methods().contains(&"session/cancel".to_string()));
        // Nobody to ask: it is declined, and said.
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(elicits(69, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
        assert!(talk.plain().contains("not answered: Pick one (nobody to ask)"), "{}", talk.plain());
        // What is not a form is declined.
        talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "elicitation/create",
            "params": {"mode": "url", "message": "Sign in", "url": "https://example.com"}}));
        assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    }

    // ---- what can be changed in the session

    impl Talk {
        /// Up to the point where it can be asked something, with what the agent says of its session.
        fn up_saying(&mut self, session: Value) {
            self.ev(Ev::Start);
            self.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
                "protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": [],
            }}));
            let mut result = json!({"sessionId": "s1"});
            for (key, value) in session.as_object().expect("an object") {
                result[key] = value.clone();
            }
            self.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
        }
    }

    fn omps_options() -> Value {
        json!({"configOptions": [
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
             "options": [{"value": "default", "name": "Default", "description": "Standard"},
                         {"value": "plan", "name": "Plan", "description": "Read-only planning"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m1",
             "options": [{"group": "g", "name": "Group", "options": [{"value": "m1", "name": "Model One"}, {"value": "m2", "name": "Model Two"}]}]},
            {"id": "verbose", "name": "Verbose", "type": "boolean", "currentValue": true},
        ]})
    }

    fn settings_told(told: &[chat::Event]) -> Vec<chat::Setting> {
        told.iter()
            .rev()
            .find_map(|event| match event {
                chat::Event::Settings { items } => Some(items.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("settings in {told:?}"))
    }

    #[test]
    fn what_can_be_changed_is_told_to_a_window_and_the_user_changes_it() {
        let mut talk = Talk::new(chatty());
        talk.up_saying(omps_options());
        let items = settings_told(&talk.heard());
        // What is a choice among values; the values of a group are in one list; what is a switch is not here.
        assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["mode", "model"]);
        assert_eq!(items[0].current_name(), "Default");
        assert_eq!(items[1].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["m1", "m2"]);
        assert_eq!(items[0].choices[1].note, "Read-only planning");
        // A change is asked of the agent, and the window is told that it is so at once.
        talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
        let asked = talk.sent.last().unwrap().clone();
        assert_eq!(asked["method"], "session/set_config_option");
        assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": "m2"}));
        assert_eq!(settings_told(&talk.heard())[1].current, "m2");
        // What the agent answers is what the settings are.
        let call = asked["id"].clone();
        let mut after = omps_options();
        after["configOptions"][1]["currentValue"] = json!("m2");
        talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": after["configOptions"]}}));
        assert!(talk.plain().contains("model: Model Two"), "{}", talk.plain());
        // A value that is none of the values, and the one that is, are no change.
        let sent = talk.sent.len();
        talk.says(chat::Input::Set { id: "model".into(), value: "nope".into() });
        talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
        talk.says(chat::Input::Set { id: "unknown".into(), value: "x".into() });
        assert_eq!(talk.sent.len(), sent);
        // A window that comes later is told what it is now, with the rest.
        talk.heard();
        talk.says(chat::Input::Resend);
        let told = talk.heard();
        assert_eq!(settings_told(&told)[1].current, "m2");
        assert!(matches!(told[0], chat::Event::Reset), "{told:?}");
    }

    fn commands_told(told: &[chat::Event]) -> Option<Vec<chat::Command>> {
        told.iter().rev().find_map(|event| match event {
            chat::Event::Commands { items } => Some(items.clone()),
            _ => None,
        })
    }

    #[test]
    fn the_commands_of_the_agent_are_told_to_a_window_once_and_again_to_one_that_comes_later() {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.heard();
        let list = json!([
            {"name": "compact", "description": "Free up\n room  by summing up"},
            {"name": "/review", "description": "Review a change", "input": {"hint": "a branch or a commit"}},
            {"name": "two words"},
            {"name": ""},
            {"name": "compact", "description": "the same name again"},
        ]);
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
        let told = commands_told(&talk.heard()).expect("the commands are told");
        // A name is a word without its slash, said once; what it does is on one line; what it takes is its hint.
        assert_eq!(
            told,
            vec![
                chat::Command { name: "compact".into(), about: "Free up room by summing up".into(), hint: None },
                chat::Command { name: "review".into(), about: "Review a change".into(), hint: Some("a branch or a commit".into()) },
            ]
        );
        // The same list again is no news.
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
        assert!(commands_told(&talk.heard()).is_none());
        // A window that comes later is told them after what the agent is, and before the conversation.
        talk.says(chat::Input::Resend);
        let again = talk.heard();
        assert_eq!(commands_told(&again), Some(told));
        assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
        // They are no part of what the screen of the program says.
        assert!(!talk.plain().contains("compact"), "{}", talk.plain());
        // An agent that has none says so, and the window is told that there are none now.
        talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
        assert_eq!(commands_told(&talk.heard()), Some(Vec::new()));
    }

    #[test]
    fn a_change_that_the_agent_refuses_is_undone_and_said() {
        let mut talk = Talk::new(chatty());
        talk.up_saying(omps_options());
        talk.heard();
        talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
        assert_eq!(settings_told(&talk.heard())[0].current, "plan");
        let call = talk.sent.last().unwrap()["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such mode"}}));
        let told = talk.heard();
        assert_eq!(settings_told(&told)[0].current, "default");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("no such mode"))), "{told:?}");
    }

    #[test]
    fn the_older_ways_of_saying_modes_and_models_are_changed_the_older_ways() {
        let mut talk = Talk::new(chatty());
        talk.up_saying(json!({
            "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
            "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}]},
        }));
        let items = settings_told(&talk.heard());
        assert_eq!(items.iter().map(|item| (item.id.as_str(), item.current.as_str())).collect::<Vec<_>>(), [("mode", "ask"), ("model", "a")]);
        talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/set_mode");
        assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modeId": "code"}));
        talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/set_model");
        assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modelId": "b"}));
        // What the agent says of itself changes them too.
        talk.heard();
        talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
        assert_eq!(settings_told(&talk.heard())[0].current, "ask");
        // An agent that says nothing has nothing to change, and a window is told nothing of it.
        let mut talk = Talk::new(chatty());
        talk.up();
        assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Settings { .. })));
    }

    // ---- what a window is told

    fn chatty() -> Options {
        Options { chat: true, ..options(true) }
    }

    impl Talk {
        /// What a window says, as it reaches the program.
        fn says(&mut self, input: chat::Input) {
            let json = serde_json::to_string(&input).expect("JSON");
            self.ev(Ev::Key(Key::Chat(json)));
        }

        /// What it was told since it last looked.
        fn heard(&mut self) -> Vec<chat::Event> {
            std::mem::take(&mut self.chat)
        }
    }

    fn ask_of(told: &[chat::Event]) -> (u64, chat::AskKind, String, Vec<String>) {
        told.iter()
            .rev()
            .find_map(|event| match event {
                chat::Event::Ask { id, what, title, offers, .. } => Some((*id, *what, title.clone(), offers.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("a question in {told:?}"))
    }

    #[test]
    fn a_window_is_told_how_the_conversation_goes() {
        let mut talk = Talk::new(chatty());
        talk.up();
        let told = talk.heard();
        assert!(matches!(&told[0], chat::Event::Hello { ready: false, .. }), "{told:?}");
        assert!(
            told.iter().any(|event| matches!(event,
                chat::Event::Hello { ready: true, who, cwd, session } if who == "Fake Agent 1.2" && cwd == "/work/project" && session.as_deref() == Some("s1"))),
            "{told:?}"
        );
        // What it says is a prompt, and the window hears it was taken up.
        talk.says(chat::Input::Say { text: "fix it".into(), files: vec![] });
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
        assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "fix it");
        assert_eq!(talk.heard(), [chat::Event::User { text: "fix it".into(), queued: false, files: vec![] }, chat::Event::Started]);
        talk.update(said("Looking "));
        talk.update(said("now."));
        talk.update(call("t1", "Read main.rs", "read", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        let told = talk.heard();
        assert_eq!(told[0], chat::Event::Said { text: "Looking ".into(), fresh: false });
        assert_eq!(told[1], chat::Event::Said { text: "now.".into(), fresh: false });
        assert!(
            matches!(&told[2], chat::Event::ToolBegan { id, title, kind } if id == "t1" && title == "Read main.rs" && kind == "read"),
            "{told:?}"
        );
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing == "Read main.rs")),
            "{told:?}"
        );
        assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t1")), "{told:?}");
        assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
        // And the screen of the pane has it all the same.
        assert!(talk.plain().contains("Looking now."), "{}", talk.plain());
    }

    #[test]
    fn what_is_not_asked_for_is_not_said_and_what_a_window_says_is_not_heard() {
        let mut talk = Talk::new(options(true));
        talk.up();
        talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
        talk.says(chat::Input::Resend);
        talk.update(said("Hi"));
        assert!(talk.chat.is_empty(), "{:?}", talk.chat);
        assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
        // Not typed either: the screen has nothing of it.
        assert!(!talk.plain().contains("7701"), "{}", talk.plain());
    }

    #[test]
    fn a_permission_is_asked_of_a_window_and_answered_by_it() {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.update(json!({
            "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
            "status": "pending", "rawInput": {"command": "cargo test"},
        }));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        let told = talk.heard();
        let (ask, what, title, offers) = ask_of(&told);
        assert_eq!(what, chat::AskKind::Permission);
        assert_eq!(title, "Run cargo test");
        assert_eq!(offers, ["Allow once", "Always allow", "Reject"]);
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. }
                if details.contains(&Detail::Output("$ cargo test".into())))),
            "{told:?}"
        );
        // An answer to something else is not the answer.
        talk.says(chat::Input::Answer { ask: ask + 7, choice: Some(0) });
        talk.says(chat::Input::Answer { ask, choice: Some(9) });
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{:?}", talk.sent);
        // The offer at 1 is a yes.
        talk.says(chat::Input::Answer { ask, choice: Some(1) });
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 40);
        assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "always"}));
        assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Always allow".into()), ok: true }]);
        assert!(talk.asks_is_empty());
        // The screen of the pane has said so too.
        assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"), "{}", talk.plain());
    }

    #[test]
    fn a_question_let_go_of_is_a_no() {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
        talk.up();
        talk.update(call("t1", "Run it", "execute", "pending"));
        talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice: None });
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
        assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Reject".into()), ok: false }]);
    }

    #[test]
    fn questions_come_to_a_window_one_after_the_other_each_with_an_id_of_its_own() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.hears(cursor_asks(50, two_questions()));
        let (first, what, title, offers) = ask_of(&talk.heard());
        assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Which mode?"));
        assert_eq!(offers, ["Agent", "Plan"]);
        talk.says(chat::Input::Answer { ask: first, choice: Some(1) });
        let told = talk.heard();
        assert_eq!(told[0], chat::Event::Answered { id: first, label: Some("Plan".into()), ok: true });
        let (second, _, title, offers) = ask_of(&told);
        assert_ne!(first, second);
        assert_eq!((title.as_str(), offers.as_slice()), ("Run the tests?", ["Yes".to_string(), "No".to_string()].as_slice()));
        // What was answered before is no more to answer.
        talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
        assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
        talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 50);
        assert_eq!(
            answer["result"]["outcome"]["answers"],
            json!([
                {"questionId": "mode", "selectedOptionIds": ["plan"]},
                {"questionId": "tests", "selectedOptionIds": ["yes"]},
            ])
        );
    }

    #[test]
    fn a_plan_is_a_message_with_the_choices_of_what_to_do_with_it() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "id": 60, "method": "cursor/create_plan", "params": {
            "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
        }}));
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Said { text, fresh: true }
                if text.contains("Plan: Tidy up") && text.contains("Two small steps.") && text.contains("2. Change"))),
            "{told:?}"
        );
        let (ask, what, ..) = ask_of(&told);
        assert_eq!(what, chat::AskKind::Plan);
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Plan accepted".into()), ok: true }]);
        assert_eq!(talk.sent.last().unwrap()["id"], 60);
    }

    #[test]
    fn what_is_said_while_it_works_waits_and_is_taken_up_in_its_turn() {
        let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
        assert_eq!(talk.heard(), [chat::Event::User { text: "second".into(), queued: true, files: vec![] }]);
        assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1);
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        let told = talk.heard();
        // One that waited is not told again as said: it is taken up.
        assert!(matches!(&told[0], chat::Event::Done { how: chat::How::Fine, .. }), "{told:?}");
        assert_eq!(told[1], chat::Event::Started);
        assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "{told:?}");
        assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 2);
        assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "second");
    }

    /// The words of each prompt that went to the agent, in the order they went.
    fn prompts_sent(talk: &Talk) -> Vec<String> {
        talk.sent
            .iter()
            .filter(|value| value["method"] == "session/prompt")
            .map(|value| value["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn a_message_that_waits_is_taken_back_and_is_then_never_said_to_the_agent() {
        let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
        talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
        talk.heard();
        // It is the place the window says that is taken back, and the window is told.
        talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
        assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 1 }]);
        talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
        talk.heard();
        // The hand was on its way while the one before was taken up: the words find it where it moved to.
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        talk.heard();
        talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
        assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 0 }]);
        // What is not waiting (it is at work, or was taken back already) is nothing to take back.
        talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
        talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
        assert!(talk.heard().is_empty());
        talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
        assert_eq!(prompts_sent(&talk), ["first", "second"]);
    }

    #[test]
    fn stop_drops_what_waits_instead_of_starting_it_at_once() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
        talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
        talk.heard();
        talk.says(chat::Input::Cancel);
        let told = talk.heard();
        assert_eq!(told.iter().filter(|event| **event == chat::Event::Unqueued { at: 0 }).count(), 2, "{told:?}");
        assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
        assert!(talk.plain().contains("2 messages that waited were dropped"), "{}", talk.plain());
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
        let told = talk.heard();
        assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
        assert!(!told.contains(&chat::Event::Started), "the next one is not begun: {told:?}");
        assert_eq!(prompts_sent(&talk), ["go"]);
        // What a window that comes later is told of it leaves nothing waiting.
        talk.says(chat::Input::Resend);
        let mut log = chat::ChatLog::default();
        for event in talk.heard() {
            log.apply(event);
        }
        assert!(!log.items.iter().any(|item| matches!(item, chat::Item::User { queued: true, .. })), "{:?}", log.describe());
        // The agent is free for what comes next: it is taken up at once.
        talk.says(chat::Input::Say { text: "after".into(), files: vec![] });
        assert_eq!(prompts_sent(&talk), ["go", "after"]);
    }

    #[test]
    fn it_says_now_and_then_that_it_is_there_and_does_not_keep_what_it_says_so() {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.heard();
        talk.ev(Ev::Tick);
        assert!(talk.heard().is_empty(), "not yet");
        talk.later(Duration::from_secs(2));
        talk.ev(Ev::Tick);
        assert_eq!(talk.heard(), [chat::Event::Beat]);
        talk.ev(Ev::Tick);
        assert!(talk.heard().is_empty(), "not again at once");
        // What is told again to a window that comes later is the conversation, not this.
        talk.says(chat::Input::Resend);
        let told = talk.heard();
        assert!(matches!(told.first(), Some(chat::Event::Reset)) && !told.contains(&chat::Event::Beat), "{told:?}");
        // A program that has no window to tell says nothing of the kind.
        let mut quiet = Talk::new(options(true));
        quiet.up();
        quiet.later(Duration::from_secs(5));
        quiet.ev(Ev::Tick);
        assert!(quiet.chat.is_empty(), "{:?}", quiet.chat);
    }

    #[test]
    fn what_an_agent_numbers_its_tools_by_may_begin_again_in_the_next_turn() {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
        talk.update(call("t1", "Read a", "read", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        talk.heard();
        talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
        talk.update(call("t1", "Read b", "read", "in_progress"));
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, title, .. } if id == "t1" && title == "Read b")),
            "{told:?}"
        );
    }

    #[test]
    fn a_window_stops_the_agent_and_what_was_asked_is_let_go_of() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.update(call("t1", "Long", "execute", "in_progress"));
        talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Cancel);
        assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
        let told = talk.heard();
        assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing.starts_with("cancelling"))),
            "{told:?}"
        );
        // What it was in the middle of is not left running, and is not said to have failed: it was stopped.
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: false, stopped: true, .. } if id == "t1")),
            "{told:?}"
        );
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
        assert!(matches!(talk.heard().last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })));
    }

    #[test]
    fn a_window_that_comes_late_is_told_it_all_again() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.update(said("One "));
        talk.update(said("two."));
        talk.update(call("t1", "Read", "read", "in_progress"));
        talk.heard();
        talk.later(Duration::from_secs(5));
        talk.says(chat::Input::Resend);
        let told = talk.heard();
        assert_eq!(told[0], chat::Event::Reset);
        assert!(matches!(&told[1], chat::Event::Hello { ready: true, .. }), "{told:?}");
        // What came in pieces is one message now.
        assert!(told.contains(&chat::Event::Said { text: "One two.".into(), fresh: false }), "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
        // And it is at work still, for as long as it has been.
        assert!(
            matches!(told.last(), Some(chat::Event::Working { doing: Some(doing), secs: 5.. }) if doing == "Read"),
            "{told:?}"
        );
        // Replayed on a model, it is what the first window saw.
        let mut log = chat::ChatLog::default();
        for event in told {
            log.apply(event);
        }
        assert!(log.items.iter().any(|item| matches!(item, chat::Item::Said(text) if text == "One two.")));
    }

    #[test]
    fn what_is_kept_for_a_window_that_comes_late_is_bounded() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        let piece = "x".repeat(1000);
        for _ in 0..3000 {
            talk.update(said(&piece));
        }
        // 3 MB of words are kept as a part of 1 MB: with the end of it.
        assert!(talk.engine.chat.size <= MOST_KEPT + MOST_PIECE + 1000, "{}", talk.engine.chat.size);
        assert!(talk.engine.chat.kept.iter().all(|event| match event {
            chat::Event::Said { text, .. } => text.len() <= MOST_PIECE + 1000,
            _ => true,
        }));
        for index in 0..5000 {
            talk.update(call(&format!("t{index}"), "Step", "read", "in_progress"));
        }
        assert!(talk.engine.chat.kept.len() <= MOST_KEPT_EVENTS);
    }

    #[test]
    fn an_agent_that_ends_says_so_to_the_window_too() {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.ev(Ev::Gone(Some(3)));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
        assert_eq!(told.last(), Some(&chat::Event::Over));
    }

    // ---- going back to a session, and files that go along

    /// An agent that has said what it can do, and is asked for nothing yet.
    fn up_with(talk: &mut Talk, capabilities: Value) {
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
            "agentCapabilities": capabilities,
            "authMethods": [],
        }}));
    }

    /// What an agent tells of a session it was asked to load.
    fn in_session(talk: &mut Talk, session: &str, update: Value) {
        talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
    }

    fn user_said(id: &str, text: &str) -> Value {
        json!({"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
    }

    #[test]
    fn a_session_that_is_gone_back_to_is_loaded_and_what_was_said_in_it_is_shown_again() {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        assert_eq!(talk.sent[1]["method"], "session/load");
        assert_eq!((&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]), (&json!("sess-9"), &json!("/work/project")));
        // It tells what was said in it: the user's words in pieces of a message, what it said, what it did.
        in_session(&mut talk, "sess-9", user_said("m1", "fix the "));
        in_session(&mut talk, "sess-9", user_said("m1", "build"));
        in_session(&mut talk, "sess-9", said("Looking."));
        in_session(&mut talk, "sess-9", call("t1", "Read main.rs", "read", "completed"));
        in_session(&mut talk, "sess-9", user_said("m2", "thanks"));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
        let told = talk.heard();
        let users: Vec<&str> = told
            .iter()
            .filter_map(|event| match event {
                chat::Event::User { text, queued: false, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(users, ["fix the build", "thanks"], "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Looking.")), "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
        // What was done long ago is not what is being done: no turn, and the rail is not told it works.
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started)), "{told:?}");
        assert!(talk.told.iter().all(|told| told.state != Some(AgentState::Working)), "{:?}", talk.told);
        // What is said next goes to that session.
        talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
        let prompt = talk.sent.last().unwrap();
        assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("sess-9")));
        let screen = talk.plain();
        assert!(screen.contains("\u{203a} fix the build") && screen.contains("Looking.") && screen.contains("thanks"), "{screen}");
    }

    fn waiting_notes(told: &[chat::Event]) -> usize {
        told.iter()
            .filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("waiting for the program")))
            .count()
    }

    #[test]
    fn a_session_that_another_program_still_holds_is_asked_for_again_until_it_is_let_go_of() {
        let held = json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32600, "message": "Invalid request: This Codex session is in use by another Codex client. (thread x already has an active writer)"}});
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        talk.hears(held);
        // Not the end: it is said that it waits, and nothing was asked yet.
        assert_eq!(talk.exit, None);
        assert!(talk.plain().contains("waiting for the program that has this session open"), "{}", talk.plain());
        // The window is told, so that it does not show a chat that is starting for a minute without a word.
        let told = talk.heard();
        assert_eq!(waiting_notes(&told), 1, "{told:?}");
        assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
        // A moment later it is asked for again, with a new id, and now it is let go of.
        talk.later(Duration::from_millis(500));
        talk.ev(Ev::Tick);
        assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "too early");
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
        assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
        let again = talk.sent.last().unwrap()["id"].as_u64().unwrap();
        talk.hears(json!({"jsonrpc": "2.0", "id": again, "result": {}}));
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
        assert_eq!(talk.exit, None);

        // One that is held for good is given up on, with what the agent said.
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        for id in 2..=u64::from(HELD_RETRIES) + 2 {
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "the session is in use by another client"}}));
            talk.later(HELD_RETRY_AFTER);
            talk.ev(Ev::Tick);
        }
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("no session: the session is in use by another client"), "{}", talk.plain());
        // It was said once that it waits, and not at every try.
        let told = talk.heard();
        assert_eq!(waiting_notes(&told), 1, "{told:?}");
        // What is another kind of failure is not asked again.
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession": true}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "no such session"}}));
        assert_eq!(talk.exit, Some(1));
    }

    #[test]
    fn a_session_is_resumed_where_it_cannot_be_loaded_and_not_at_all_where_it_can_be_neither() {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
        assert_eq!(talk.sent[1]["method"], "session/resume");
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
        talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-9");

        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, json!({}));
        assert_eq!(talk.sent.len(), 1, "{:?}", talk.sent);
        assert_eq!(talk.exit, Some(1));
        assert!(talk.plain().contains("cannot go back to a session"), "{}", talk.plain());
    }

    #[test]
    fn a_session_to_go_back_to_is_named_on_the_command_line() {
        let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
        let options = parse_args(&words("--resume 0f5c-12ab_9 -- agent"), false, false, 80).unwrap();
        assert_eq!(options.resume.as_deref(), Some("0f5c-12ab_9"));
        assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().resume, None);
        for bad in ["--resume", "--resume a;b -- agent", "--resume $(x) -- agent"] {
            assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
        }
    }

    #[test]
    fn files_go_along_with_what_is_said_a_picture_in_itself_and_another_file_as_a_link() {
        let dir = std::env::temp_dir().join(format!("cursio-acp-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (picture, note, gone) = (dir.join("shot one.png"), dir.join("note.md"), dir.join("gone.txt"));
        std::fs::write(&picture, [0x89, b'P', b'N', b'G']).unwrap();
        std::fs::write(&note, "# hello").unwrap();
        let named = |path: &std::path::Path| path.to_string_lossy().into_owned();
        let files = vec![named(&picture), named(&note), named(&gone)];

        // An agent that takes pictures is given the picture.
        let mut talk = Talk::new(chatty());
        up_with(&mut talk, json!({"promptCapabilities": {"image": true}}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        talk.heard();
        talk.says(chat::Input::Say { text: "what is this".into(), files: files.clone() });
        let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
        assert_eq!(prompt[0], json!({"type": "text", "text": "what is this"}));
        assert_eq!((&prompt[1]["type"], &prompt[1]["mimeType"]), (&json!("image"), &json!("image/png")));
        assert_eq!(prompt[1]["data"], crate::mcp::base64(&[0x89, b'P', b'N', b'G']));
        assert_eq!((&prompt[2]["type"], &prompt[2]["name"], &prompt[2]["mimeType"]), (&json!("resource_link"), &json!("note.md"), &json!("text/markdown")));
        assert_eq!(prompt[2]["uri"], format!("file://{}/note.md", dir.display()));
        // A file that is not there is not sent.
        assert_eq!(prompt.as_array().unwrap().len(), 3, "{prompt}");
        // A window is told of it, files and all.
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::User { text, files: sent, .. } if text == "what is this" && sent == &files)),
            "{told:?}"
        );
        assert!(talk.plain().contains("[shot one.png, note.md, gone.txt]"), "{}", talk.plain());

        // An agent that does not is given a link to it, which every agent takes; the address is written out.
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.says(chat::Input::Say { text: String::new(), files: vec![named(&picture)] });
        let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
        assert_eq!(prompt.as_array().unwrap().len(), 1, "{prompt}");
        assert_eq!((&prompt[0]["type"], &prompt[0]["mimeType"]), (&json!("resource_link"), &json!("image/png")));
        assert!(prompt[0]["uri"].as_str().unwrap().ends_with("/shot%20one.png"), "{prompt}");
        // Nothing at all is not a message.
        let before = talk.sent.len();
        talk.says(chat::Input::Say { text: "  ".into(), files: Vec::new() });
        assert_eq!(talk.sent.len(), before);
        std::fs::remove_dir_all(&dir).ok();
    }
}
