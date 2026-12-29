//! One picture of what an agent is doing, in the same words wherever it is shown (the rail, the Board, a tab's hover, a Sessions
//! row, a notification, the chat's fold line), made from two kinds of source and with no window: the typed steps that hooks tell
//! the server (`hooks`: tool names and what they were given), and the items of a chat (`chat::Item`).
//!
//! The pieces, small to large: an `Act` is a verb and what it was done to; a `Tally` counts what a turn did (`Edited 2 files,
//! explored 4 files, 2 searches, ran 1 command +18 -3`, Cursor's words, which the chat's fold line says too: `fold_words` lives here); a
//! `Tracker` takes the words of a hook, one by one, and keeps what runs now; a `Doing` is what the tracker (or a chat) comes to
//! and travels over the wire; a `View` is a `Doing` seen with how the agent stands, and says it in three sizes (`chip` at most 16
//! characters, `line` at most 40, `card` two lines). `Stand` and `rank` are the one order of what a person looks at first.

use crate::acp::Detail;
use crate::chat::{Ask, AskKind, Item, Tool, ToolState};
use crate::deed_voice::Call;
use crate::facts::{cut_chars, cut_middle};
use crate::wire::AgentState;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Duration;

// The shell and the folder that are put before a command, and the commands that only look (a cat, an ls, an rg): `command_words` and the rows.
mod command_failed;
pub use command_failed::says_it_failed;
mod inspect;
pub use inspect::{Looks, inspection};
mod script_title;
pub use script_title::script_title;

/// The kind that says a call starts a child agent (see `acp::child`).
pub const SUBAGENT: &str = "subagent";

/// The kind that says a call searches the web (Claude Code's `WebSearch`, Codex's `web_search`, OpenCode's `websearch`): the agents say `fetch` of it, and
/// a search of the web is no page fetched, so `acp::dialect::canonical_kind` gives it a kind of its own. It counts as a search everywhere.
pub const WEB_SEARCH: &str = "web_search";

/// The kind of the row that says what a slash command replied (`/context`): omp's `command_output` is told as a call of this kind, titled with the command, whose
/// lines are the reply as it came. No tool ran, so no count of a turn has it (`count_tool`), and the Thread draws it as a card of its own (`chat_ui::rich`).
pub const SLASH: &str = "slash";

/// The title that a call which updates the agent's to-do list is given when it has none of its own (`acp::dialect`), and the beginning of the
/// words the agents give such a call (`Update todos`, `Update TODOs: write the parser`): the list is drawn by the plan card, so the call is no row.
pub const TODO_UPDATE: &str = "Update todos";

/// Seconds after the last word at which what an agent "does now" stops being known: a step that ended, or a guess at thinking.
/// An agent that says nothing for this long while it works is at work, and that is all that is said of it.
pub const LAPSE: u32 = 30;

/// The most characters of a chip, and of a line.
pub const CHIP: usize = 16;
pub const LINE: usize = 40;

/// The most characters of what an act was done to that is kept: the rest is for a window to cut, and the wire to be spared.
const KEPT: usize = 160;
/// How many calls at once a tracker knows of.
const RUNNING: usize = 8;
/// How many letters of the name of a file the line of a batch says (`Edited foo.rs`) before it cuts the name: the line has the other parts of the batch to say after it.
const NAME_MOST: usize = 48;
/// How far back a chat is read for its last turn: the items of a turn are few; a pathological one is not read to its start.
const TURN: usize = 4096;

// ---- what a call is ----------------------------------------------------------------------------------------------------

/// What a call of a tool is, one set for the kinds an ACP agent gives its tools and for the names of the tools of hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    Think,
    Read,
    Search,
    Fetch,
    Run,
    Edit,
    Agent,
    Other,
}

impl Verb {
    /// The verb of the kind that an ACP agent gives a tool (`execute`, `read`, `edit` ...). What is not known is `Other`.
    pub fn of_kind(kind: &str) -> Verb {
        match kind {
            "read" => Verb::Read,
            "search" | WEB_SEARCH => Verb::Search,
            "fetch" => Verb::Fetch,
            "execute" => Verb::Run,
            "edit" | "write" | "delete" | "move" => Verb::Edit,
            SUBAGENT => Verb::Agent,
            "think" => Verb::Think,
            _ => Verb::Other,
        }
    }

    /// The verb of the name of a tool of a hook (`Bash`, `Read`, `apply_patch` ...), and none for a tool that is no work to be told
    /// of (a plan being kept).
    pub fn of_tool(tool: &str) -> Option<Verb> {
        Some(match tool {
            "apply_patch" | "Edit" | "MultiEdit" | "NotebookEdit" | "Write" => Verb::Edit,
            "Bash" | "BashOutput" | "PowerShell" | "exec_command" | "shell" | "shell_command" | "write_stdin" => Verb::Run,
            "Read" | "read_file" | "view_image" => Verb::Read,
            "Grep" | "Glob" | "grep_files" | "search_query" | "list_dir" | "WebSearch" | "web_search" => Verb::Search,
            "WebFetch" => Verb::Fetch,
            "Task" | "Agent" | "spawn_agent" | "spawnAgent" => Verb::Agent,
            "TodoWrite" | "TaskCreate" | "TaskUpdate" | "TaskList" | "update_plan" | "ExitPlanMode" | "AskUserQuestion"
            | "request_user_input" => return None,
            _ => Verb::Other,
        })
    }

    /// What it says while it is going on: `Reading`.
    fn going(self) -> &'static str {
        match self {
            Verb::Think => tr!("Thinking"),
            Verb::Read => tr!("Reading"),
            Verb::Search => tr!("Searching"),
            Verb::Fetch => tr!("Fetching"),
            Verb::Run | Verb::Agent => tr!("Running"),
            Verb::Edit => tr!("Editing"),
            Verb::Other => tr!("Using"),
        }
    }

    /// What several of them at once are: `3 files`.
    fn several(self, n: u32) -> String {
        match self {
            Verb::Think => tr_n!(n, "{n} thought", "{n} thoughts"),
            Verb::Read | Verb::Edit => tr_n!(n, "{n} file", "{n} files"),
            Verb::Search => tr_n!(n, "{n} pattern", "{n} patterns"),
            Verb::Fetch => tr_n!(n, "{n} page", "{n} pages"),
            Verb::Run => tr_n!(n, "{n} command", "{n} commands"),
            Verb::Agent => tr_n!(n, "{n} subagent", "{n} subagents"),
            Verb::Other => tr_n!(n, "{n} tool", "{n} tools"),
        }
    }
}

/// One thing an agent does: a verb and what it is done to (a path, a pattern, a command, an address, the kind of a helper; empty when
/// the agent did not say).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub verb: Verb,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
}

impl Act {
    pub fn new(verb: Verb, what: &str) -> Act {
        Act { verb, what: one_line(what, KEPT) }
    }

    /// The act of a call in a chat: by its kind, and what its title says it was done to. A call of one agent to another is kept as the call it is (`deed_voice`), and said in
    /// its words by every place that tells it (`going_words`).
    pub fn of_tool(tool: &Tool) -> Act {
        if let Some(call) = Call::of_tool(tool) {
            return Act::new(Verb::Other, &call.what());
        }
        Act::new(Verb::of_kind(&tool.kind), &object_of(&tool.kind, &tool.title))
    }
}

/// What a title of a tool call says the call was done to: the title without the word that the agent put first when that word is the
/// verb of the call (`Read src/main.rs` is `src/main.rs`; agents word the verb as they like), and a command without the quotes
/// that the agent may have put round it and without the assignments that its script begins with (`command_words`).
pub fn object_of(kind: &str, title: &str) -> String {
    let title = title.trim();
    let verbs: &[&str] = match kind {
        "execute" => &["run", "running", "ran", "bash", "shell", "execute", "terminal", "$"],
        "read" => &["read", "reading", "view", "open", "cat"],
        "edit" | "write" => &[
            "edit", "editing", "edited", "write", "writing", "wrote", "create", "creating", "created", "update", "updating", "modify",
            "patch", "apply",
        ],
        "delete" => &["delete", "deleting", "remove", "removing", "rm"],
        "move" => &["move", "moving", "rename", "renaming", "mv"],
        "search" => &["grep", "glob", "search", "searching", "searched", "find", "list", "ls", "websearch"],
        "fetch" => &["fetch", "fetching", "fetched", "webfetch", "web"],
        _ => &[],
    };
    let first = title.split_whitespace().next().map(|word| word.trim_end_matches(':').to_lowercase());
    let object = match first {
        Some(word) if verbs.contains(&word.as_str()) => title[title.find(char::is_whitespace).unwrap_or(title.len())..].trim(),
        _ => title,
    };
    let said;
    let object = match kind {
        "execute" => command_words(object),
        "search" => {
            said = search_words(object);
            said.as_str()
        }
        // A search of the web is said as what it is for, where the agent says it: `the web for "rust gpui"`.
        WEB_SEARCH => {
            said = match web_query(title) {
                query if query.is_empty() => tr!("the web").to_string(),
                query => tr_f!("the web for {query}", query = query),
            };
            said.as_str()
        }
        _ => object,
    };
    if object.is_empty() { title } else { object }.to_string()
}

/// How many letters of the query of a search of the web are said: it is a line, and the row has the width of one.
const MOST_QUERY: usize = 300;

/// What the title of a search of the web begins with when it says that and not the query, longest first: Codex words it `Web search: ...`, Gemini
/// `Searching the web for: ...`, and the agents that name only the tool give `websearch`.
const WEB_HEADS: [&str; 9] = [
    "searching the web for",
    "search the web for",
    "searched the web for",
    "web search for",
    "searching the web",
    "search the web",
    "searched the web",
    "web search",
    "websearch",
];

/// The query of a search of the web as its row says it: in quotes, once, and cut at `MOST_QUERY` letters. The agents give the query itself as the
/// title (Claude Code, in quotes of its own) or word the call round it (`Web search: rust gpui`, `Searching the web for: "rust gpui"`), and say
/// nothing of it where all they say is that the web is searched (`Searching the web`, a bare `websearch`): then there are no words, and the verb
/// says it all. Only the first letters of the title are read for the head, never the whole of a title that is a megabyte long.
pub fn web_query(title: &str) -> String {
    let title = title.trim();
    let front: String = title.chars().take(24).collect::<String>().to_ascii_lowercase();
    let mut query = title;
    for head in WEB_HEADS {
        if !front.starts_with(head) {
            continue;
        }
        let rest = &title[head.len()..];
        if rest.chars().next().is_none_or(|c| c.is_whitespace() || matches!(c, ':' | '-' | '\u{2014}')) {
            query = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '-' | '\u{2014}'));
            break;
        }
    }
    let query = query.trim();
    for (open, close) in [('"', '"'), ('\'', '\''), ('\u{201c}', '\u{201d}'), ('`', '`')] {
        if let Some(inner) = query.strip_prefix(open).and_then(|rest| rest.strip_suffix(close)) {
            let inner = inner.trim();
            return if inner.is_empty() { String::new() } else { format!("\"{}\"", crate::graphemes::head(inner, MOST_QUERY)) };
        }
    }
    if query.is_empty() {
        String::new()
    } else {
        format!("\"{}\"", crate::graphemes::head(query, MOST_QUERY))
    }
}

/// What a search was for and where, as a person says it: the pattern, then `in` and the place (`HashMap in src/`). Claude Code words a grep as the
/// command line it ran (`-n "HashMap" src/`: flags and quotes in) and a glob with its pattern in backticks (`` `src/**/*.rs` ``); the flags are not
/// what was asked, and the quotes and the backticks are the agent's own, so a row, a pill and the live line said `Searched -n "HashMap" src/`. Words
/// that begin with neither a flag, a quote nor a backtick (`HashMap in src/`, `TODO`, a path) are left as they are, and so is anything that does not
/// read as a pattern and its places (a quote that does not close, flags and no pattern, an empty pattern) and a title of more than `LONGEST_SEARCH`
/// bytes, which no person says: the work here is read once from the front and never more than that.
pub fn search_words(object: &str) -> String {
    let object = object.trim();
    if object.len() > LONGEST_SEARCH {
        return object.to_string();
    }
    if object.starts_with('`') {
        return unticked(object);
    }
    if !object.starts_with(['-', '"', '\'']) {
        return object.to_string();
    }
    grep_words(object).unwrap_or_else(|| object.to_string())
}

/// The longest title that `search_words` reads (a command line of a search, at most: a longer one is shown as it came).
const LONGEST_SEARCH: usize = 4096;

/// `text` without the backticks that stand round a word or a run of words (`` `src/**/*.rs` in `docs` `` is `src/**/*.rs in docs`): a backtick that
/// opens at the start of a word and closes at the end of one. One that does not close stays, and so does one inside a word.
fn unticked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let (before, after) = rest.split_at(open);
        let opens_a_word = before.chars().next_back().is_none_or(char::is_whitespace);
        let inner = &after[1..];
        let closes = opens_a_word
            .then(|| inner.match_indices('`').map(|(at, _)| at).find(|&at| inner[at + 1..].chars().next().is_none_or(char::is_whitespace)))
            .flatten();
        match closes {
            Some(at) if at > 0 => {
                out.push_str(before);
                out.push_str(&inner[..at]);
                rest = &inner[at + 1..];
            }
            _ => {
                out.push_str(before);
                out.push('`');
                rest = inner;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The flags of `grep` and `rg` that are followed by a value of their own, which is not the pattern and not a place.
fn takes_a_value(flag: &str) -> bool {
    matches!(
        flag,
        "-A" | "-B" | "-C" | "-m" | "-g" | "-t" | "-T" | "-j" | "-M" | "-d" | "--glob" | "--iglob" | "--type" | "--type-not" | "--max-count"
            | "--context" | "--after-context" | "--before-context" | "--max-columns" | "--include" | "--exclude" | "--threads" | "--max-depth"
            | "--max-filesize" | "--sort" | "--sortr" | "--file" | "-f"
    )
}

/// The words of a command line of a search that begins with a flag or a quote (`-n "HashMap" src/`): the pattern and the places, none of the flags.
fn grep_words(object: &str) -> Option<String> {
    let words = shell_words(object)?;
    let is_flag = |(word, quoted): &(String, bool)| !quoted && word.len() > 1 && word.starts_with('-') && word != "--";
    let mut at = 0;
    let mut pattern: Option<String> = None;
    while let Some(word) = words.get(at).filter(|word| is_flag(word)) {
        at += 1;
        if matches!(word.0.as_str(), "-e" | "--regexp") {
            pattern = words.get(at).map(|(text, _)| text.clone());
            at += 1;
        } else if takes_a_value(&word.0) {
            at += 1;
        }
    }
    if words.get(at).is_some_and(|(word, quoted)| !quoted && word == "--") {
        at += 1;
    }
    let pattern = match pattern {
        Some(pattern) => pattern,
        None => {
            at += 1;
            words.get(at - 1)?.0.clone()
        }
    };
    if pattern.trim().is_empty() {
        return None;
    }
    let mut places: Vec<&str> = Vec::new();
    while let Some(word) = words.get(at) {
        at += 1;
        if is_flag(word) {
            at += usize::from(takes_a_value(&word.0));
        } else if !(places.is_empty() && !word.1 && word.0 == "in" && at < words.len()) {
            places.push(&word.0);
        }
    }
    Some(if places.is_empty() { pattern } else { format!("{pattern} in {}", places.join(", ")) })
}

/// The words of a shell line, each with whether a quote was in it: single quotes keep everything, double quotes keep it but for a backslash before
/// a quote, a backslash, a dollar or a backtick, and a backslash outside quotes takes the next character as it is. None where a quote does not close.
fn shell_words(line: &str) -> Option<Vec<(String, bool)>> {
    let mut words: Vec<(String, bool)> = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut has) = (false, false);
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => {
                quoted = true;
                has = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        other => word.push(other),
                    }
                }
            }
            '"' => {
                quoted = true;
                has = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            escaped @ ('"' | '\\' | '$' | '`') => word.push(escaped),
                            other => {
                                word.push('\\');
                                word.push(other);
                            }
                        },
                        other => word.push(other),
                    }
                }
            }
            '\\' => {
                has = true;
                word.push(chars.next()?);
            }
            ch if ch.is_whitespace() => {
                if has {
                    words.push((std::mem::take(&mut word), quoted));
                    (quoted, has) = (false, false);
                }
            }
            other => {
                has = true;
                word.push(other);
            }
        }
    }
    if has {
        words.push((word, quoted));
    }
    Some(words)
}

/// `text` without the backticks that an adapter put round a command: `` `ls -la` `` is `ls -la`, and a command in a fence of three is the command. Only as many backticks go as stand at
/// BOTH ends together, so a command that ends in a substitution (`` ls `pwd` ``) or begins with one keeps the backtick that is part of it; `trim_matches` took every backtick off both
/// ends and left `ls `pwd` with a dangling one to Copy command and Open in Terminal pane. A text of nothing but backticks says nothing.
pub fn without_wrapping_ticks(text: &str) -> &str {
    let inner = text.trim_start_matches('`');
    if inner.is_empty() {
        return "";
    }
    let leading = text.len() - inner.len();
    let trailing = text.len() - text.trim_end_matches('`').len();
    let wrap = leading.min(trailing);
    &text[wrap..text.len() - wrap]
}

/// The words of a shell command that say what it does: the command without the quotes that the agent may have put round it, without the shell
/// that was started only to run it (`/bin/zsh -lc 'ls'` is `ls`: Codex words every command so), without the folder it was sent to first
/// (`cd /Users/me/p && rg x` is `rg x`) and without the assignments that a script begins with (`rounds='/Users/me/rounds'; python3 report.py`
/// is `python3 report.py`, `CI=1 cargo test` is `cargo test`). A wrapper, a folder and an assignment set the script up and say nothing of what
/// it does: a row, a pill and a line that began with one said `Ran rounds='/Users/...'` and a person could not tell what had run (b720). The
/// row of the Thread, the pill over the field, the live line and the hooks' words all ask this one function; the command as it was worded is
/// what the card of the row opens to. A script of many lines is read the same way line by line: the lines that only set it up (a blank one, a comment, `set -e`,
/// `export CI=1`, `cd DIR`, a bare assignment) are not what it does (`script_title`). A command that is nothing but these, or that goes on in a way that is not read here (a pipe, a `&` or a
/// bracket after an assignment, a shell line that takes arguments or is put together from pieces), is left whole.
pub fn command_words(command: &str) -> &str {
    let whole = without_wrapping_ticks(command.trim()).trim();
    let mut rest = whole;
    loop {
        if let Some(script) = inspect::unwrapped(rest) {
            rest = script.trim();
        } else if let Some(after) = inspect::after_cd(rest) {
            rest = after;
        } else if let Some(after) = after_assignment(rest) {
            let after = after.trim_start();
            rest = after.strip_prefix("&&").or_else(|| after.strip_prefix(';')).unwrap_or(after).trim_start();
        } else if let Some(after) = script_title::after_setup_lines(rest) {
            rest = after;
        } else {
            break;
        }
    }
    if rest.is_empty() || rest.starts_with(['|', '&', ';', ')', '<', '>']) { whole } else { rest }
}

/// What follows the assignment (`NAME=value`) that `text` begins with, or none where it begins with no assignment. The value is one shell word:
/// quotes, a backslash, `$( ... )` and backticks keep it going; white space, `;`, `&`, `|` and a closing bracket outside them end it.
fn after_assignment(text: &str) -> Option<&str> {
    let name = text.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_').count();
    if name == 0 || text.as_bytes()[0].is_ascii_digit() || text.as_bytes().get(name) != Some(&b'=') {
        return None;
    }
    let value = &text[name + 1..];
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut chars = value.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            (Some('"'), '\\') | (None, '\\') => {
                chars.next();
            }
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(ch),
            (None, '$') if chars.peek().is_some_and(|(_, next)| *next == '(') => {
                chars.next();
                depth += 1;
            }
            (None, '(') if depth > 0 => depth += 1,
            (None, ')') if depth > 0 => depth -= 1,
            (None, _) if depth == 0 && (ch.is_whitespace() || matches!(ch, ';' | '&' | '|' | ')')) => return Some(&value[at..]),
            _ => {}
        }
    }
    // The value runs to the end of the text: an assignment that is closed, and nothing after it.
    (quote.is_none() && depth == 0).then_some("")
}

// ---- what a turn did ----------------------------------------------------------------------------------------------------

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

fn one() -> u32 {
    1
}

/// A path told by eight bytes, so that a file is counted once however many calls changed it, and a turn of ten thousand files costs eighty thousand bytes and not their paths
/// (`Tally::edit`). The hash has no key of its own, so the same path is the same key in every run; two paths that came to one key would be counted as one file, which for a
/// thousand files is a chance of about one in forty trillion.
fn path_key(path: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    hasher.finish()
}

/// What a turn did, counted, in the words the chat's fold line has always used. The sizes of the edits are those that were told: an
/// edit that did not tell its size is counted as a file edited and has no `+ -`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub read: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub searched: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fetched: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ran: u32,
    /// Calls that changed files.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub edited: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub agents: u32,
    /// What was said to the helpers that were started in the run, and their ends: Codex words each step of a child's life as a call of its own (`Interact with subagent`,
    /// `Complete subagent`), a row under the head that counts the children. Counted only beside the agents, so that the head says the rows that stand under it (`Started 2 agents, 4 steps`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub steps: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub other: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub thoughts: u32,
    /// Lines added and taken away by the edits whose size was told, and how many files the edits were in.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub added: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub removed: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub files: u32,
    /// Calls of a chat that did not go well (`went_badly`), each once and also in its own kind: a command that failed is a command that
    /// was run. The fold line does not say it (Cursor's way, `fix7_thread_look`: nothing about a failure is drawn red or counted in the words
    /// of a run); only the dump of the Thread does. What hooks tell does not say whether a call failed, so it is 0 for them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub failed: u32,
    /// The files that the edits changed, each by `path_key`, to count each once whatever their number; not sent: the count is.
    #[serde(skip)]
    changed: HashSet<u64>,
    /// The path of the first file that was changed, for the line that says the one file by its name (`Edited foo.rs`); not sent: the count is.
    #[serde(skip)]
    first_edit: Option<String>,
    /// The path of the first file that was read, for the line that says the one file by its name (`Explored foo.rs`); not sent: the count is.
    #[serde(skip)]
    first_read: Option<String>,
}

impl Tally {
    /// The counts of a list of tool kinds, as the fold line of a run of tools has them.
    #[cfg(any(test, test_support))]
    pub fn of_kinds(kinds: &[&str]) -> Tally {
        let mut tally = Tally::default();
        for kind in kinds {
            tally.note(Verb::of_kind(kind));
        }
        tally
    }

    pub fn is_empty(&self) -> bool {
        *self == Tally::default()
    }

    /// Nothing was done but thinking (or nothing at all): the time of a run says that, and its words need not.
    pub fn only_thinking(&self) -> bool {
        // Not a sum: the counts come over the wire as numbers a peer wrote, and a sum of them can wrap round to nothing.
        [self.read, self.searched, self.fetched, self.ran, self.edited, self.agents, self.other].iter().all(|count| *count == 0)
    }

    /// One more call of this kind. A call that changed files is `edit`, which knows which and how much.
    pub fn note(&mut self, verb: Verb) {
        match verb {
            Verb::Think => self.thoughts += 1,
            Verb::Read => self.read += 1,
            Verb::Search => self.searched += 1,
            Verb::Fetch => self.fetched += 1,
            Verb::Run => self.ran += 1,
            Verb::Edit => self.edited += 1,
            Verb::Agent => self.agents += 1,
            Verb::Other => self.other += 1,
        }
    }

    /// One more file read, which is told by its path: the path of the first of them is kept (as far as `KEPT` letters of it, and never what the file holds), so that the line
    /// can say the one file by its name for as long as it is the only one (`phrase_as`).
    pub fn note_read(&mut self, path: &str) {
        self.note(Verb::Read);
        let path = path.trim();
        if self.read == 1 && !path.is_empty() {
            self.first_read = Some(crate::graphemes::head(path, KEPT).to_string());
        }
    }

    /// A call that changed these files (each once, however often), by this many lines added and taken away when it said.
    pub fn edit(&mut self, paths: &[&str], size: Option<(u32, u32)>) {
        self.edited += 1;
        for path in paths.iter().filter(|path| !path.is_empty()) {
            // Every file is told apart, so that a turn of a hundred files says a hundred and not the most that a list could hold.
            if self.changed.insert(path_key(path)) {
                self.files += 1;
                self.first_edit.get_or_insert_with(|| (*path).to_string());
            }
        }
        if let Some((added, removed)) = size {
            self.added = self.added.saturating_add(added);
            self.removed = self.removed.saturating_add(removed);
        }
    }

    /// The files that the edits changed, as the line of a batch counts them: each once where the paths were told, else the calls that changed
    /// files. None where nothing was edited.
    fn edited_files(&self) -> Option<u32> {
        let edited = self.edited > 0 || self.files > 0 || self.added > 0 || self.removed > 0;
        edited.then(|| if self.files > 0 { self.files } else { self.edited.max(1) })
    }

    /// The name of the one file that the edits changed, where they changed one and told which (not where the count came over the wire without the paths).
    fn lone_edit(&self) -> Option<String> {
        match (self.edited_files(), self.first_edit.as_deref()) {
            (Some(1), Some(path)) => name_of_file(path),
            _ => None,
        }
    }

    /// The name of the one file that was read, where it was one and its path was told.
    fn lone_read(&self) -> Option<String> {
        self.first_read.as_deref().filter(|_| self.read == 1).and_then(name_of_file)
    }

    /// What was done, as Cursor's batch line says it (`Phrase`): what was CHANGED first, then what was looked at, what was run and who was
    /// started, in one order whatever the order the calls came in, and what the edits came to at the end, `Edited 4 files, explored 4 files, 2
    /// searches, ran 95 commands +26`. The verb that leads is the one of the first part (the edit, else the looking, else the commands, else
    /// the agents); `open` says that the batch is still open, and the verb is the present one then (`Running 69 commands`, `Editing 8 files,
    /// explored 5 files, ran 92 commands +17`) and turns to the past, in place, when it settles. Only the verb of the line moves: the parts after it
    /// keep their own words (`explored`, `ran`). Thinking is not counted when anything else was done (the time of the run says it); it is the
    /// line when it is all there is. Nothing done is an empty line.
    /// A call that failed is counted in its kind and not told apart here: the line of a run does not say `, 4 failed` (Cursor's way).
    pub fn phrase(&self, open: bool) -> Phrase {
        self.phrase_as(open, Files::Counted)
    }

    /// `phrase`, saying the one file by its name where `files` is `Named`: the one that was changed (`Edited foo.rs`) and the one that was read where it leads the line
    /// (`Explored foo.rs`). Where there are more files the line counts them (`Edited 2 files`), as it does for the one where the Thread has no room for a name.
    pub fn phrase_as(&self, open: bool, files: Files) -> Phrase {
        let named = files == Files::Named;
        let mut parts: Vec<(Part, String)> = Vec::new();
        if let Some(count) = self.edited_files() {
            let name = self.lone_edit().filter(|_| named);
            parts.push((Part::Edit, name.unwrap_or_else(|| tr_n!(count, "{n} file", "{n} files"))));
        }
        if self.read > 0 {
            // What leads the line is said by its name; a file that was read after edits is one of the things looked at, and is counted.
            let name = self.lone_read().filter(|_| named && parts.is_empty());
            parts.push((Part::Look, name.unwrap_or_else(|| tr_n!(self.read, "{n} file", "{n} files"))));
        }
        // The part that counts tools has the chip of a tool before it where the line is drawn (`Phrase::chip`, as Cursor's part of kind `mcpTools` does).
        let mut chip_part = None;
        for (n, is_tool, said) in [
            (self.searched, false, tr_n!(self.searched, "{n} search", "{n} searches")),
            (self.fetched, false, tr_n!(self.fetched, "{n} fetch", "{n} fetches")),
            (self.other, true, tr_n!(self.other, "{n} tool", "{n} tools")),
        ] {
            if n > 0 {
                if is_tool {
                    chip_part = Some(parts.len());
                }
                parts.push((Part::Look, said));
            }
        }
        if self.ran > 0 {
            parts.push((Part::Run, tr_n!(self.ran, "{n} command", "{n} commands")));
        }
        if self.agents > 0 {
            parts.push((Part::Start, tr_n!(self.agents, "{n} agent", "{n} agents")));
            // The rows under the head that are not a child's start are said too, so that the head counts all of them (b3987).
            if self.steps > 0 {
                parts.push((Part::Start, tr_n!(self.steps, "{n} step", "{n} steps")));
            }
        }
        let Some(&(lead, _)) = parts.first() else {
            let details = if self.thoughts > 1 { tr_n!(self.thoughts, "{n} time", "{n} times") } else { String::new() };
            return if self.thoughts > 0 { Phrase { action: tr!("Thought").to_string(), details, ..Phrase::default() } } else { Phrase::default() };
        };
        let mut details: Vec<String> = Vec::new();
        let (mut chip, mut offset) = (None, 0);
        for (at, (part, words)) in parts.iter().enumerate() {
            let before = at.checked_sub(1).map(|before| parts[before].0);
            let said = match part {
                _ if at == 0 => words.clone(),
                // After an edit the first of the things that were looked at takes the word that says what they are.
                Part::Look if before != Some(Part::Look) => tr_f!("explored {words}", words = words),
                Part::Run => tr_f!("ran {words}", words = words),
                _ => words.clone(),
            };
            if chip_part == Some(at) {
                chip = Some(offset);
            }
            offset += said.len() + ", ".len();
            details.push(said);
        }
        let agents = if lead == Part::Start { self.agents } else { 0 };
        // A verb that is still going on heads its count with a colon in Russian (`Чтение: 3 файла`), so that the nouns keep the case that `Изменено 3 файла` has; English has none.
        let action = if open { tr_f!("{verb}", verb = lead.verb(true)) } else { lead.verb(false).to_string() };
        Phrase { head: None, action, details: details.join(", "), added: self.added, removed: self.removed, agents, chip }
    }

    /// What was done, in a line, in Cursor's words and the way it has settled: `Edited 4 files, explored 4 files, ran 95 commands +26`
    /// (`phrase`). The batch that is still open says `Editing 4 files, ...`: `phrase(true)`.
    pub fn words(&self) -> String {
        self.phrase(false).plain()
    }

    /// The most that fits a line of 40 characters: what was changed when that is known (`edited 2 files +18 -3`), else the first of what was done.
    fn short(&self) -> Option<String> {
        let phrase = self.phrase(false);
        let first = phrase.details.split(", ").next().unwrap_or("");
        let said = lower(&format!("{} {first}", phrase.action)).trim().to_string();
        match (said.is_empty(), phrase.stat()) {
            (true, _) => None,
            (false, Some(stat)) => Some(format!("{said} {stat}")),
            (false, None) => Some(said),
        }
    }
}

/// How the line of a batch says the one file that it is about: by its name, as Cursor's does where the room is (`Edited foo.rs`), or counted (`Edited 1 file`), as the
/// places that have no room for a name say it and as the line says it where the batch did more than one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    Counted,
    Named,
}

/// The kinds of what a batch did that stand each as a part of its line, in the order of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// Files that were changed.
    Edit,
    /// What was looked at: files, searches, fetches and the tools of no other kind.
    Look,
    Run,
    /// Agents that were started.
    Start,
}

impl Part {
    /// The verb of the line when this part leads it.
    fn verb(self, open: bool) -> &'static str {
        match (self, open) {
            (Part::Edit, false) => tr!("Edited"),
            (Part::Edit, true) => tr!("Editing"),
            (Part::Look, false) => tr!("Explored"),
            (Part::Look, true) => tr!("Exploring"),
            (Part::Run, false) => tr!("Ran"),
            (Part::Run, true) => tr!("Running"),
            (Part::Start, false) => tr!("Started"),
            (Part::Start, true) => tr!("Starting"),
        }
    }
}

/// What a batch says of itself, in Cursor's parts so that a place that draws it can set each in its own ink: the ACTION (`Edited`, `Explored`,
/// `Ran`; the present verb while the batch is open), the DETAILS (`4 files, explored 4 files, ran 95 commands`) and the STAT of the edits
/// (`+26 -3`: a side that is nothing is left out). A line that begins with what is told of the turn as it is, its time (`Worked for 45s`) or the
/// title of a thought, has it as the `head`, and what was done follows after a dot. The line ends at the stat. `plain` is the whole as one text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Phrase {
    pub head: Option<String>,
    pub action: String,
    pub details: String,
    pub added: u32,
    pub removed: u32,
    /// How many agents the line counts where it is led by them (`Starting 6 agents`), else 0: a place that knows how they stand can say it in the details instead.
    pub agents: u32,
    /// Where in `details` the chip of the tools stands, as a byte offset: before the words that count them (`Explored 2 searches, ` and then the chip and `1 tool`), as Cursor
    /// draws the icon of a server's tools before their count. None where the line counts no tools. Only the line that is drawn in parts has it (`rows::batch_words`);
    /// the words of `plain` do not change, and a place that sets the details anew has no chip to keep.
    pub chip: Option<usize>,
}

impl Phrase {
    /// A line that says this text as it is and nothing else.
    pub fn said(text: String) -> Phrase {
        Phrase { head: Some(text), ..Phrase::default() }
    }

    /// Nothing is said.
    pub fn is_empty(&self) -> bool {
        self.head.is_none() && self.action.is_empty() && self.details.is_empty() && self.stat().is_none()
    }

    /// The lines added, `+18`, when there were.
    pub fn plus(&self) -> Option<String> {
        (self.added > 0).then(|| format!("+{}", self.added))
    }

    /// The lines taken away, `-3`, when there were.
    pub fn minus(&self) -> Option<String> {
        (self.removed > 0).then(|| format!("-{}", self.removed))
    }

    /// What the edits came to: `+18 -3`, `+68` or `-5`. None where nothing was told.
    pub fn stat(&self) -> Option<String> {
        match (self.plus(), self.minus()) {
            (Some(plus), Some(minus)) => Some(format!("{plus} {minus}")),
            (plus, minus) => plus.or(minus),
        }
    }

    /// What was done, the verb and the details with no stat: after the head, in the words of a part of the line (`Worked for 45s · ran 4 commands`).
    pub fn words(&self) -> String {
        let done = match (self.action.is_empty(), self.details.is_empty()) {
            (_, true) => self.action.clone(),
            (true, false) => self.details.clone(),
            (false, false) => format!("{} {}", self.action, self.details),
        };
        match &self.head {
            Some(head) if done.is_empty() => head.clone(),
            Some(head) => format!("{head} \u{b7} {}", lower(&done)),
            None => done,
        }
    }

    /// The whole line as one text: `Edited 4 files, ran 86 commands +68`.
    pub fn plain(&self) -> String {
        match (self.words(), self.stat()) {
            (words, None) => words,
            (words, Some(stat)) if words.is_empty() => stat,
            (words, Some(stat)) => format!("{words} {stat}"),
        }
    }
}

/// What a run of tools did, from the kinds of the tools: the words of the chat's fold line (`Explored 4 files, ran 1 command`).
#[cfg(any(test, test_support))]
pub fn fold_words(kinds: &[&str]) -> String {
    Tally::of_kinds(kinds).words()
}

/// What the line of a folded run of a chat says: how long the agent worked when that is told (`Worked for 45s`), joined with what
/// its tools did (`Worked for 45s · ran 4 commands, explored 2 files`) when the run had tools other than thinking, or what the tools
/// did alone when the turn had more than one run or is still going. `worked` is the words of the time.
/// Calls that failed in the run are not told (Cursor's way, `fix7_thread_look`): the line of a run in which some did is the line of one
/// in which none did (`Worked for 1s · explored 1 file, ran 4 commands +1 -1`), and the number is in `Tally::failed`.
/// The Thread's own lines ask for it with no time (b2499: what a line says is what was done, and how long the turn took is the title of the stamp under its answer).
/// The text of `fold_phrase`, which is what the window draws; the tests read this.
#[cfg(any(test, test_support))]
pub fn fold_line(worked: Option<String>, tally: &Tally) -> String {
    fold_phrase(worked, tally, false).plain()
}

/// `fold_line` in its parts, for the place that draws it (`Phrase`): `open` says that the batch is still open, and its verb is the present one then.
pub fn fold_phrase(worked: Option<String>, tally: &Tally, open: bool) -> Phrase {
    fold_phrase_as(worked, tally, open, Files::Counted)
}

/// `fold_phrase` for a Thread that has room for the name of the one file that its batch is about (`Tally::phrase_as`).
pub fn fold_phrase_as(worked: Option<String>, tally: &Tally, open: bool, files: Files) -> Phrase {
    let phrase = tally.phrase_as(open, files);
    match worked {
        Some(time) if !tally.only_thinking() && !phrase.is_empty() => Phrase { head: Some(time), ..phrase },
        Some(time) => Phrase::said(time),
        None => phrase,
    }
}

/// What the fold header of a run of thoughts only says, as a single thought row words its header: the last title first and the seconds after it, `Mapping the loader 4s` (the
/// title alone where there are no seconds: Cursor's titled thought says no time under half a second either), or `Thought 4s` when no thought had a title, and `Thought briefly`
/// where the window saw the thoughts end in under a second (`secs` is `Some(0)`, b4871: Cursor's thinking line always says how long, `3s` or `briefly`). The bare `Thought` is only for a
/// time that is not known (`None`), and the caller (`fold_words_of_run`) says the count of the thoughts then.
pub fn thought_fold_line(secs: Option<u64>, title: Option<&str>) -> String {
    let time = secs.filter(|&s| s > 0).map(crate::elapsed::took_secs);
    match (title.map(str::trim).filter(|t| !t.is_empty()), time, secs) {
        (Some(title), Some(time), _) => format!("{title} {time}"),
        (Some(title), None, _) => title.to_string(),
        (None, Some(time), _) => format!("{} {time}", tr!("Thought")),
        (None, None, Some(_)) => tr!("Thought briefly").to_string(),
        (None, None, None) => tr!("Thought").to_string(),
    }
}

/// The name of the file at `path`, for the line of a batch that says its one file (`Edited foo.rs`): what stands after the last separator (a name and never a path), cut between letters at
/// `NAME_MOST` with the sign of the cut after it. None where the path ends in a separator or says nothing.
fn name_of_file(path: &str) -> Option<String> {
    let name = crate::os_paths::name_of(path.trim());
    if name.is_empty() {
        return None;
    }
    let kept = crate::graphemes::head(name, NAME_MOST);
    Some(if kept.len() < name.len() { format!("{kept}\u{2026}") } else { kept.to_string() })
}

fn lower(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The first line of a text, its blanks made single and the whole cut to `most` characters.
fn one_line(text: &str, most: usize) -> String {
    // What turns the text round is left out (`wire::is_turning`): this is what a command or a path of a call is said to be.
    let text: String = text.chars().filter(|c| !crate::wire::is_turning(*c)).collect();
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    cut_chars(&line, most)
}

/// What a person reads of what an agent said it ended with. The engine tells a turn that was stopped `Cancelled`: that is the protocol's
/// word and stays what a script reads (`ps --json`), while the feed of the chat says `Stopped`. A person is told the one word wherever
/// the words are read, so that a stop is not two things.
pub fn said_words(said: &str) -> std::borrow::Cow<'_, str> {
    if said.trim().eq_ignore_ascii_case("cancelled") || said.trim().eq_ignore_ascii_case("canceled") {
        std::borrow::Cow::Borrowed(tr!("Stopped"))
    } else {
        std::borrow::Cow::Borrowed(said)
    }
}

/// Whether the words that an agent that is done ended with say that its turn was stopped, and not that it finished: the engine's `Cancelled`, which a person reads as `Stopped`, and the
/// lines that begin with that word (`Stopped: out of tokens`, `Stopped to send your message`). What a stopped agent ended with is no answer, and no place says that it is done.
pub fn is_stop_words(said: &str) -> bool {
    let said = said_words(said);
    said.starts_with("Stopped") || said.starts_with(tr!("Stopped"))
}

/// What a stopped agent's words say of why, after the word `Stopped`: `out of tokens` for `Stopped: out of tokens`, `to send your message` for `Stopped to send your message`, and none for the
/// plain stop (`Cancelled`, `Stopped`). None too for words that are not of a stop.
pub fn stop_reason(said: &str) -> Option<String> {
    if !is_stop_words(said) {
        return None;
    }
    let said = said_words(said);
    let rest = said.strip_prefix("Stopped").or_else(|| said.strip_prefix(tr!("Stopped")))?;
    let rest = rest.trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    (!rest.is_empty()).then(|| rest.to_string())
}

// ---- what is done now, and what a turn came to --------------------------------------------------------------------------

/// What an agent does now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Now {
    /// Between steps, or at a step that nothing was told of.
    Thinking,
    /// At a step: the one that began last, and how many of that verb go on at once (1 for one alone).
    At {
        act: Act,
        #[serde(default = "one", skip_serializing_if = "is_one")]
        same: u32,
    },
    /// It asks the user something: the question.
    Asks(String),
    /// It asks to be allowed something: what it means to do (`run cargo test`).
    Approval(String),
}

/// What an agent does and what its turn has done: what travels over the wire to a window (`PaneStatus.doing`), made by a `Tracker`
/// where hooks arrive or by `of_items` from a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Now>,
    /// What this turn has done so far; what the last one did when the agent is done.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub tally: Tally,
    /// After this many seconds without a word `now` is no longer what is known (a step that ended, a guess at thinking); a step that
    /// is going on, and a question, are true until the next word and have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapse: Option<u32>,
}

impl Doing {
    /// The act it is at, or was last at, in words: `Reading src/lib.rs`, for the list of a tab's last steps. Thinking is no step, and
    /// what it asks is said by the card of what asks.
    pub fn act_words(&self) -> Option<String> {
        act_words_of(self.now.as_ref())
    }
}

/// `Doing::act_words`, of what is going on (`now_of_items`) where the rest of the doing is not asked.
pub fn act_words_of(now: Option<&Now>) -> Option<String> {
    match now? {
        now @ Now::At { .. } => Some(now_words(now, Size::Card)),
        _ => None,
    }
}

/// What a hook said about a tool call or a question, in the typed form that the server's tracker takes (`Request::Status.act`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Note {
    /// A tool call began.
    Begin(Act),
    /// A tool call ended (it did, or failed), with how many lines it added and took away when it was an edit that told.
    End {
        act: Act,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<(u32, u32)>,
    },
    /// The agent asks the user something.
    Asks(String),
    /// The agent asks to be allowed something.
    Approval(String),
}

/// The words of the hooks of one agent, taken one by one, and what they come to: what is going on now and what the turn has done.
/// Bounded: a tab that has worked all day holds no more than one that has just begun.
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    state: Option<AgentState>,
    /// Calls that began and have not ended, oldest first.
    running: Vec<Act>,
    /// The call that ended last.
    last: Option<Act>,
    /// The agent says when a call begins: what is not going on is then thinking, and not the step that ended.
    begins: bool,
    asks: Option<Now>,
    tally: Tally,
}

impl Tracker {
    /// An agent said how it is: `state` (none: it is nothing in particular now), what it said (`message`), whether this is a new turn
    /// (`fresh`: what it was asked came with it), and the typed `note` of a call or a question when it had one.
    pub fn hear(&mut self, state: Option<AgentState>, message: Option<&str>, fresh: bool, note: Option<Note>) {
        let before = self.state;
        let at_work = state == Some(AgentState::Working);
        // A turn begins with what the user asked, or with work after an agent that was done, failed or was nothing: the counts of
        // the last one are not of this one. Work after a question is the turn going on.
        if fresh || (at_work && matches!(before, None | Some(AgentState::Done | AgentState::Error))) {
            *self = Tracker::default();
        }
        self.state = state;
        match state {
            None | Some(AgentState::Done | AgentState::Error) => {
                // What ran is over: a call that never said it ended is not still going on.
                self.running.clear();
                self.asks = None;
                if state.is_none() {
                    *self = Tracker::default();
                }
            }
            Some(AgentState::Working) => self.asks = None,
            Some(AgentState::Waiting) => {
                self.asks = Some(match &note {
                    Some(Note::Approval(what)) => Now::Approval(one_line(what, KEPT)),
                    Some(Note::Asks(question)) => Now::Asks(one_line(question, KEPT)),
                    _ => Now::Asks(message.map(|said| one_line(said, KEPT)).unwrap_or_default()),
                });
            }
        }
        match note {
            Some(Note::Begin(act)) => {
                self.begins = true;
                if self.running.len() == RUNNING {
                    self.running.remove(0);
                }
                self.running.push(act);
            }
            Some(Note::End { act, size }) => {
                let at = self.running.iter().rposition(|going| *going == act).or_else(|| self.running.iter().rposition(|going| going.verb == act.verb));
                if let Some(at) = at {
                    self.running.remove(at);
                }
                match act.verb {
                    Verb::Edit if crate::acp::omp_rpc::is_omp_uri(&act.what) => self.tally.note(Verb::Other),
                    // An agent's own file (its plan) is not a change of the person's: the call is not counted.
                    Verb::Edit if crate::vendors::own_files::is_agents_own(&act.what, "") => {}
                    Verb::Edit => self.tally.edit(&[act.what.as_str()], size),
                    Verb::Read if crate::acp::omp_rpc::is_omp_uri(&act.what) => {}
                    Verb::Read => self.tally.note_read(&act.what),
                    verb => self.tally.note(verb),
                }
                self.last = Some(act);
            }
            Some(Note::Asks(_) | Note::Approval(_)) | None => {}
        }
    }

    /// What the words so far come to.
    pub fn doing(&self) -> Doing {
        let (now, lapse) = match self.state {
            None | Some(AgentState::Done | AgentState::Error) => (None, None),
            Some(AgentState::Waiting) => (self.asks.clone(), None),
            Some(AgentState::Working) => match self.running.last() {
                Some(act) => {
                    let same = self.running.iter().filter(|going| going.verb == act.verb).count() as u32;
                    (Some(Now::At { act: act.clone(), same }), None)
                }
                None if self.begins => (Some(Now::Thinking), Some(LAPSE)),
                None => match &self.last {
                    Some(act) => (Some(Now::At { act: act.clone(), same: 1 }), Some(LAPSE)),
                    None => (None, None),
                },
            },
        };
        Doing { now, tally: self.tally.clone(), lapse }
    }
}

// ---- what a chat is doing ------------------------------------------------------------------------------------------------

/// What a chat is doing, from the items of its last turn (and no further back: the transcript is not read): what is going on, what
/// the turn has done, what is asked. `working` is whether the agent is at work.
pub fn of_items(items: &[Item], working: bool) -> Doing {
    let from = items.len().saturating_sub(TURN);
    let turn = &items[from..];
    let start = turn.iter().rposition(|item| matches!(item, Item::User { .. })).map_or(0, |at| at + 1);
    let turn = &turn[start..];
    let mut tally = Tally::default();
    let mut running: Vec<Act> = Vec::new();
    let mut asks: Option<Now> = None;
    let refused = refused_calls(turn);
    for item in turn {
        match item {
            // A call whose permission was refused never ran: the Thread has the line of the refusal for it and no row of it, and the words of the turn do not count it, nor say it runs.
            Item::Tool(tool) if refused.contains(tool.id.as_str()) => {}
            Item::Tool(tool) if tool.parent.is_none() => {
                if tool.state == ToolState::Running {
                    running.push(Act::of_tool(tool));
                } else {
                    count_tool(&mut tally, tool);
                }
            }
            Item::Thought(_) => tally.note(Verb::Think),
            Item::Ask(ask) if ask.answer.is_none() => asks = Some(now_asking(turn, ask)),
            _ => {}
        }
    }
    if running.len() > RUNNING {
        running.drain(..running.len() - RUNNING);
    }
    let now = match (asks, running.last()) {
        (Some(ask), _) => Some(ask),
        (None, Some(act)) => {
            let same = running.iter().filter(|going| going.verb == act.verb).count() as u32;
            Some(Now::At { act: act.clone(), same })
        }
        (None, None) if working => Some(Now::Thinking),
        (None, None) => None,
    };
    Doing { now, tally, lapse: None }
}

/// What an agent says it does while it waits for the answer to `ask`, which stands in `turn`.
fn now_asking(turn: &[Item], ask: &Ask) -> Now {
    match ask.what {
        AskKind::Permission => match Call::of_ask(turn, ask) {
            Some(call) => Now::Approval(one_line(&call.what(), KEPT)),
            None => Now::Approval(one_line(&ask.title, KEPT)),
        },
        AskKind::Question => Now::Asks(one_line(&ask.title, KEPT)),
        AskKind::Plan => Now::Asks(tr!("approve the plan").to_string()),
    }
}

/// What `of_items` says is going on (`Doing::now`) and nothing of what the turn has done: the question that waits for its answer, else the call that began last of those that go on. It is read
/// from the end of the turn and counts none of the calls that ended, so a turn of a thousand calls asks the allocator for no more than one of ten. The line under the rows, the pill over the
/// field and the chips ask it in every frame, and none of them says what the turn has done.
pub fn now_of_items(items: &[Item], working: bool) -> Option<Now> {
    let from = items.len().saturating_sub(TURN);
    let turn = &items[from..];
    let start = turn.iter().rposition(|item| matches!(item, Item::User { .. })).map_or(0, |at| at + 1);
    let turn = &turn[start..];
    let waiting = turn.iter().rev().find_map(|item| match item {
        Item::Ask(ask) if ask.answer.is_none() => Some(ask),
        _ => None,
    });
    if let Some(ask) = waiting {
        return Some(now_asking(turn, ask));
    }
    let refused = refused_calls(turn);
    let mut going: Vec<&Tool> = Vec::new();
    for item in turn.iter().rev() {
        if let Item::Tool(tool) = item
            && tool.parent.is_none()
            && tool.state == ToolState::Running
            && !refused.contains(tool.id.as_str())
        {
            going.push(tool);
            if going.len() == RUNNING {
                break;
            }
        }
    }
    match going.first() {
        Some(last) => {
            let act = Act::of_tool(last);
            let same = going.iter().filter(|tool| Act::of_tool(tool).verb == act.verb).count() as u32;
            Some(Now::At { act, same })
        }
        None if working => Some(Now::Thinking),
        None => None,
    }
}

/// The ids of the calls of `turn` that a refused permission stands for: the agent asked leave to run them and the answer was no (`Skip`, Escape, `Reject`), so they did not run. The window pairs
/// a permission with its call (`ask.call()`, filled in by the log when the agent's protocol does not say it), and it is the call that the permission names that is left out. The select of an
/// extension (`head`) is a question and not a permission to run a call: what a person picked there is theirs.
fn refused_calls(turn: &[Item]) -> std::collections::HashSet<&str> {
    turn.iter()
        .filter_map(|item| match item {
            Item::Ask(ask) if ask.what == AskKind::Permission && ask.shape.head.is_none() && ask.answer.as_ref().is_some_and(|answer| !answer.ok) => ask.call(),
            _ => None,
        })
        .collect()
}

/// True when a `read` tool call targets an omp internal URI or built-in device docs (`Reading agent_start docs`, `Read xd://...`)
/// rather than a file on disk.
fn is_non_file_read(tool: &Tool) -> bool {
    let has_file_detail = tool
        .details
        .iter()
        .any(|d| matches!(d, Detail::File(p) if !p.trim().is_empty() && !crate::acp::omp_rpc::is_omp_uri(p)));
    if has_file_detail {
        return false;
    }
    let obj = object_of(&tool.kind, &tool.title);
    let obj = obj.trim();
    if crate::acp::omp_rpc::is_omp_uri(obj) {
        return true;
    }
    if let Some(stem) = obj.strip_suffix(" docs").map(str::trim)
        && !stem.is_empty()
        && !stem.contains('.')
    {
        return true;
    }
    false
}

/// Whether a call updates the agent's to-do list: the plan card draws the list, so the call has no row and is no tool used. `title` and `kind` are
/// what the call was told with (`Tool::title` and `Tool::kind`): a call of the kind `other` whose words begin with `Update todo`, in any case.
pub fn is_todo_update(title: &str, kind: &str) -> bool {
    const HEAD: &str = "update todo";
    matches!(kind, "other" | "") && title.trim().get(..HEAD.len()).is_some_and(|head| head.eq_ignore_ascii_case(HEAD))
}

/// Whether a call is work of its turn, a tool that ran. This is the ONE rule that the words of a fold and the rows that the list folds go by: `count_tool` counts the calls that pass it,
/// and `chat_ui::list_slots::works_with` takes in the items that pass it, so that a fold has no row that its words leave out and no run is a line with nothing to say. A call that never ran
/// is not one: the abort of the run came before it, and the agent says so in its result (`is_never_ran_details`, of the call or of the whole that it was made from). The reply to a slash
/// command is not one either. Each of them is the card that it is, on its own.
pub fn is_tool_that_ran(tool: &Tool) -> bool {
    tool.kind != SLASH && !crate::acp::omp_rpc::is_never_ran_details(&tool.details) && !crate::acp::omp_rpc::is_never_ran_details(&tool.whole)
}

/// One more call of a tool of a chat in a tally: an edit by the files it changed and by how much, any other by its kind. The chat's
/// fold line and what a window says of the whole turn count a call in this one way.
///
/// A command that only looks (`cat`, `ls`, `rg`, through the shell or not) is counted as what its row says it is, a file read or a search (`looks_as`), and not as a run: a
/// turn whose rows say `Read`, `Listed` and `Searched` does not say `ran 7 commands` of them. A call that is no tool that ran (`is_tool_that_ran`: a slash command's reply, a call that
/// never ran) is not counted at all, and nor is an update of the to-do list, which the plan card draws.
pub fn count_tool(tally: &mut Tally, tool: &Tool) {
    if !is_tool_that_ran(tool) || is_todo_update(&tool.title, &tool.kind) {
        return;
    }
    match Verb::of_kind(&tool.kind) {
        Verb::Run => tally.note(looks_as(tool).unwrap_or(Verb::Run)),
        Verb::Edit => {
            let paths = edit_paths(tool);
            if paths.is_empty() {
                return;
            }
            tally.edit(&paths.iter().map(String::as_str).collect::<Vec<_>>(), edit_size(tool));
        }
        Verb::Read if is_non_file_read(tool) => return,
        // A file that was read is told by its path, which the line of a batch of one read says by its name.
        Verb::Read => tally.note_read(&read_path(tool)),
        // Codex words each step of a child's life as a call of its own; what is sent to a child and its end are not more children,
        // and not more calls that failed. They are rows of the run all the same, and the head says them beside the children it counts (`Tally::steps`).
        Verb::Agent if crate::acp::stage_of(&tool.title).is_some_and(|(stage, _)| stage != crate::acp::Stage::Started) => {
            if tally.agents > 0 {
                tally.steps += 1;
            }
            return;
        }
        verb => tally.note(verb),
    }
    if went_badly(tool) {
        tally.failed += 1;
    }
}

/// The file that a call of a read tool read: the one its details name, else the one its title says (one word, so that the title of a call that names no file is none). Empty where the
/// call says none.
fn read_path(tool: &Tool) -> String {
    let named = tool.details.iter().find_map(|detail| match detail {
        Detail::File(path) if !path.trim().is_empty() && !crate::acp::omp_rpc::is_omp_uri(path) => Some(path.trim().to_string()),
        _ => None,
    });
    named.unwrap_or_else(|| {
        let object = object_of(&tool.kind, &tool.title);
        if object.contains(char::is_whitespace) { String::new() } else { object }
    })
}

/// What a command that only looks counts as, as its row says it (`chat_tools::said`, which takes the same two steps): a read for `cat`, `head` and `sed -n`, a search for a
/// listing as for `rg`, as the tools of an agent's own that list and that search are counted (`Verb::of_kind`). None for any other call of a command, and for one that did not
/// go well: its row says the command that ran, with its code, so the count does.
fn looks_as(tool: &Tool) -> Option<Verb> {
    if tool.kind != "execute" || went_badly(tool) {
        return None;
    }
    command_looks(&tool.title)
}

/// How many commands `command_looks` keeps the answer for, and the longest title that it keeps one for: a window of a turn holds a few thousand calls, and a script of many lines is not one that is asked again.
const COMMANDS_KEPT: usize = 8192;
const LONGEST_KEPT: usize = 512;

thread_local! {
    /// What a command that was asked about says it is (`command_looks`), by its title.
    static COMMANDS: std::cell::RefCell<std::collections::HashMap<String, Option<Verb>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// What the title of a command call says it does, where it only looks (`looks_as`). The words of a title do not change, and the turn that is at work is read again for every call that comes (the
/// counts of the rail, the kinds of the tools it ran): the same few thousand titles were taken apart each time, a dozen requests of the allocator for each. They are taken apart once.
fn command_looks(title: &str) -> Option<Verb> {
    let looks = |title: &str| {
        inspection(&object_of("execute", title)).map(|(looks, _)| match looks {
            Looks::Read => Verb::Read,
            Looks::List | Looks::Search => Verb::Search,
        })
    };
    if title.len() > LONGEST_KEPT {
        return looks(title);
    }
    COMMANDS.with(|kept| {
        if let Some(known) = kept.borrow().get(title) {
            return *known;
        }
        let said = looks(title);
        let mut kept = kept.borrow_mut();
        if kept.len() >= COMMANDS_KEPT {
            kept.clear();
        }
        kept.insert(title.to_string(), said);
        said
    })
}

/// What a call did, for the one question of whether it could have changed anything on the disk: the kind that the agent gave it (`read`, `edit`, `execute` ...), where a command that
/// only looks is the read or the search that its row says it is (`looks_as`, as `count_tool` counts it). None for a call that is no work of the turn: one that never ran, and the update
/// of the to-do list, which the plan card draws.
pub fn work_kind(tool: &Tool) -> Option<&str> {
    if !is_tool_that_ran(tool) || is_todo_update(&tool.title, &tool.kind) {
        return None;
    }
    Some(match looks_as(tool) {
        Some(Verb::Read) => "read",
        Some(Verb::Search) => "search",
        _ => tool.kind.as_str(),
    })
}

/// The kinds of the calls that the last turn ran (`work_kind`), each once, in the order that they first came: what the turn did, as far as a question of what it could have changed
/// needs to know. A call whose permission was refused did not run and is not here. A turn so long that its beginning is past what is looked through (`TURN`) has a call of the kind `other`
/// in it, for what came before cannot be seen and is taken to have done anything.
pub fn turn_kinds(items: &[Item]) -> Vec<String> {
    let from = items.len().saturating_sub(TURN);
    let turn = &items[from..];
    let began = turn.iter().rposition(|item| matches!(item, Item::User { queued: false, .. }));
    let turn = &turn[began.map_or(0, |at| at + 1)..];
    let refused = refused_calls(turn);
    let mut kinds: Vec<String> = Vec::new();
    if began.is_none() && from > 0 {
        kinds.push("other".to_string());
    }
    for item in turn {
        let Item::Tool(tool) = item else { continue };
        if refused.contains(tool.id.as_str()) {
            continue;
        }
        if let Some(kind) = work_kind(tool)
            && !kinds.iter().any(|known| known == kind)
        {
            kinds.push(kind.to_string());
        }
    }
    kinds
}

/// Whether a call of a chat did not go well, as its row says it: the agent said that it failed, or a command ended with a code that was
/// not 0 (OpenCode says `completed` of such a command, and the code is what tells). A command that an agent called done, and told no code of,
/// whose last lines are the shell's words for a command that did not run is told as failed before it gets here (`says_it_failed`, asked where the call ends).
/// A call that has not ended is not one that failed, and
/// one that was stopped was the person's stop: the footer of the turn says that, and no row of it is counted as a failure.
pub fn went_badly(tool: &Tool) -> bool {
    match tool.state {
        ToolState::Failed => true,
        ToolState::Done => matches!(tool.details.last(), Some(Detail::Exit(code)) if *code != 0),
        ToolState::Running | ToolState::Stopped => false,
    }
}

/// The files that a call of an edit tool changed: those its details name, else the one its title says. A file that is the agent's own (the
/// plan that its Plan mode writes into its home folder, `vendors::own_files`) is not the person's work and is not one of them, so a call that
/// wrote nothing else is not counted as an edit at all. Tools of a Thread are told with no folder here: a relative path is the project's.
fn edit_paths(tool: &Tool) -> Vec<String> {
    let named: Vec<String> = tool
        .details
        .iter()
        .filter_map(|detail| match detail {
            Detail::File(path) if !path.trim().is_empty() && !crate::acp::omp_rpc::is_omp_uri(path) => Some(path.trim().to_string()),
            _ => None,
        })
        .collect();
    let mut paths = if named.is_empty() {
        let obj = object_of(&tool.kind, &tool.title);
        if crate::acp::omp_rpc::is_omp_uri(&obj) {
            Vec::new()
        } else {
            vec![obj]
        }
    } else {
        named
    };
    paths.retain(|path| !crate::vendors::own_files::is_agents_own(path, ""));
    paths
}

/// How many lines an edit added and took away, when what is shown of the change tells all of it (a change of which some is not in sight, and is
/// not counted, has no size to give; the lines that a cut change leaves out are counted in the words that say so, `Detail::Cut`).
fn edit_size(tool: &Tool) -> Option<(u32, u32)> {
    let sized = tool.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    if !sized || tool.details.iter().any(|detail| matches!(detail, Detail::More(_))) {
        return None;
    }
    let (mut added, mut removed) = (0u32, 0u32);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    for detail in &tool.details {
        match detail {
            Detail::Added(_) => added = added.saturating_add(1),
            Detail::Removed(_) => removed = removed.saturating_add(1),
            Detail::Cut { added: more, removed: fewer, .. } => {
                added = added.saturating_add(count(*more));
                removed = removed.saturating_add(count(*fewer));
            }
            _ => {}
        }
    }
    Some((added, removed))
}

// ---- how it is said ------------------------------------------------------------------------------------------------------

/// The five words for how an agent stands, which the rail, the Board, the Sessions panel and the tabs all use: none is an agent that
/// runs and has said nothing.
pub fn state_word(state: Option<AgentState>) -> &'static str {
    match state {
        Some(AgentState::Working) => tr!("Working"),
        Some(AgentState::Waiting) => tr!("Needs you"),
        Some(AgentState::Done) => tr!("Done"),
        Some(AgentState::Error) => tr!("Failed"),
        None => tr!("Idle"),
    }
}

/// A path cut in the middle to at most `most` characters, keeping the name of the file whole when it can be: `src/…/lexer.rs`. A path of Windows is cut
/// between its folders as well, and the cut puts back the letter that the path has between its names (`C:\code\…\lexer.rs`). The slash that an absolute
/// path begins with (two of a share) is no folder and stays, for `Users/me` and `/Users/me` are two places: `/Users/…/lexer.rs`, and `/…/lexer.rs` where
/// no folder fits beside it. Where the root and the name cannot both stand, the name does (`…/lexer.rs`).
pub fn cut_path(path: &str, most: usize) -> String {
    if path.chars().count() <= most {
        return path.to_string();
    }
    let separators = crate::os_paths::separators();
    let (folder, name, slash) = match path.rfind(separators) {
        Some(at) if at + 1 < path.len() => (&path[..at], &path[at + 1..], &path[at..=at]),
        _ => return cut_middle(path, most),
    };
    let name_len = name.chars().count();
    // `…/` stands for what is left out, and `/…/` when a head of the folders is kept.
    if name_len + 2 > most {
        return cut_middle(name, most);
    }
    let below = folder.trim_start_matches(separators);
    let root = &folder[..folder.len() - below.len()];
    let root_len = root.chars().count();
    let room = most.saturating_sub(name_len + 3 + root_len);
    let mut head = String::new();
    for part in below.split(separators) {
        let next = if head.is_empty() { part.to_string() } else { format!("{head}{slash}{part}") };
        if next.chars().count() > room {
            break;
        }
        head = next;
    }
    if !head.is_empty() {
        format!("{root}{head}{slash}\u{2026}{slash}{name}")
    } else if root_len + name_len + 2 <= most {
        format!("{root}\u{2026}{slash}{name}")
    } else {
        format!("\u{2026}{slash}{name}")
    }
}

/// The last part of a path, which a person calls the file.
fn base(path: &str) -> &str {
    crate::os_paths::name_of(path)
}

/// What an act says while it is going on, in at most `room` characters when `room` is given; the chip says the least that is telling.
/// `same` is how many of its verb go on at once.
fn going_words(act: &Act, same: u32, room: Option<usize>, chip: bool) -> String {
    let verb = act.verb.going();
    if same > 1 {
        // Russian puts a colon after the verb (`Чтение: 3 файла`), the count being in the case it has when it stands alone.
        return tr_f!("{verb} {things}", verb = verb, things = act.verb.several(same));
    }
    // A call of one agent to another says the deed it is and who it is for, the same in every place and in either kind of agent (`deed_voice`).
    if act.verb == Verb::Other
        && let Some(call) = Call::of_what(&act.what)
    {
        return call.going(room, chip);
    }
    let what = act.what.trim();
    let object: String = match act.verb {
        Verb::Think => return verb.to_string(),
        Verb::Agent if chip => return tr!("Subagent").to_string(),
        Verb::Agent if what.is_empty() => return tr!("Running a subagent").to_string(),
        Verb::Agent => return cut_chars(&tr_f!("Running the {what} subagent", what = what), room.unwrap_or(usize::MAX)),
        Verb::Search if chip => return verb.to_string(),
        Verb::Read | Verb::Edit if chip => base(what).to_string(),
        Verb::Run | Verb::Other if chip => what.split_whitespace().next().unwrap_or("").to_string(),
        _ => what.to_string(),
    };
    if object.is_empty() {
        return verb.to_string();
    }
    let searching = act.verb == Verb::Search;
    let head = if searching { tr_f!("Searching for {object}", object = "").trim_end().to_string() } else { verb.to_string() };
    let object = match room {
        Some(room) => {
            let left = room.saturating_sub(head.chars().count() + 1);
            if matches!(act.verb, Verb::Read | Verb::Edit) && !chip { cut_path(&object, left) } else { cut_chars(&object, left) }
        }
        None => object,
    };
    match (object.is_empty(), searching) {
        (true, _) => verb.to_string(),
        (false, true) => tr_f!("Searching for {object}", object = object),
        (false, false) => format!("{head} {object}"),
    }
}

fn now_words(now: &Now, size: Size) -> String {
    match (now, size) {
        (Now::Thinking, _) => tr!("Thinking").to_string(),
        (Now::At { act, same }, Size::Chip) => cut_middle(&going_words(act, *same, None, true), CHIP),
        (Now::At { act, same }, Size::Line) => going_words(act, *same, Some(LINE), false),
        (Now::At { act, same }, Size::Card) => going_words(act, *same, Some(CARD_HEAD), false),
        (Now::Asks(_), Size::Chip) => tr!("Needs you").to_string(),
        // A hold that a plugin that checks turns put on the end of a turn says itself (`Held by Tests: the suite is red`): the chip says `Needs you` already, and
        // the words before it would take a quarter of the line (b1508).
        (Now::Asks(question), Size::Line) if crate::turn_check::is_hold_line(question) => cut_chars(question.trim(), LINE),
        (Now::Asks(question), Size::Card) if crate::turn_check::is_hold_line(question) => cut_chars(question.trim(), CARD_HEAD),
        (Now::Asks(question), Size::Line) => asked(tr!("Needs you"), question, LINE),
        (Now::Asks(question), Size::Card) => asked(tr!("Needs you"), question, CARD_HEAD),
        (Now::Approval(_), Size::Chip) => tr!("Needs approval").to_string(),
        (Now::Approval(what), Size::Line) => asked(tr!("Needs approval"), &approval_words(what), LINE),
        (Now::Approval(what), Size::Card) => asked(tr!("Needs approval"), &approval_words(what), CARD_HEAD),
    }
}

/// What an approval asks, in words: the deed that a call of one agent to another is (`Start a worker Ada`, which the hooks and the chat both keep as `Call::what`, with no word of a
/// language in it), and any other approval as it came (`run cargo test`).
fn approval_words(what: &str) -> std::borrow::Cow<'_, str> {
    match Call::of_what(what) {
        Some(call) => call.asks().into(),
        None => what.into(),
    }
}

/// `Needs you: Allow Bash(git push)?`, cut to `most` characters at the end of the question.
fn asked(head: &str, question: &str, most: usize) -> String {
    let question = question.trim();
    if question.is_empty() {
        return head.to_string();
    }
    let left = most.saturating_sub(head.chars().count() + 2);
    if left < 4 {
        return head.to_string();
    }
    format!("{head}: {}", cut_chars(question, left))
}

/// The most characters of the first line of a card.
const CARD_HEAD: usize = 72;
/// The most characters of the second.
const CARD_MORE: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Chip,
    Line,
    Card,
}

/// How an agent is, with what it does and what it said, ready to be said in three sizes. `doing` is none for a server that does not
/// say (an older one) and for an agent that has no hooks: the words are then made of the state and of what it said.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    /// None is an agent that runs and has said nothing.
    pub state: Option<AgentState>,
    pub doing: Option<&'a Doing>,
    /// What it asks, what failed, what it ended with, or what it says it is at.
    pub message: Option<&'a str>,
    /// How long it has been since a word of it was heard.
    pub quiet: Duration,
}

/// A card: its first line, which says how it stands or what it does, and the second, which says more of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub head: String,
    pub more: Option<String>,
}

impl Card {
    /// The card of what asks, or failed: `word` and what it says go on one line when they fit whole (`line`, which has them cut), and
    /// else the word is the head and what it says, whole, is under it.
    fn asking(word: &str, text: Option<&str>, line: String) -> Card {
        match text.map(|text| one_line(text, CARD_MORE)).filter(|text| !text.is_empty()) {
            Some(text) if line.ends_with(text.as_str()) => Card { head: line, more: None },
            Some(text) => Card { head: word.to_string(), more: Some(text) },
            None => Card { head: line, more: None },
        }
    }

    /// Both lines, one under the other.
    pub fn text(&self) -> String {
        match &self.more {
            Some(more) => format!("{}\n{more}", self.head),
            None => self.head.clone(),
        }
    }

}

impl View<'_> {
    /// What is going on, when it is known and still true: not a step that ended long ago.
    fn live(&self) -> Option<&Now> {
        let doing = self.doing?;
        let now = doing.now.as_ref()?;
        match (self.state, now) {
            (Some(AgentState::Working), Now::Thinking | Now::At { .. }) => {}
            (Some(AgentState::Waiting), Now::Asks(_) | Now::Approval(_)) => {}
            _ => return None,
        }
        doing.lapse.is_none_or(|lapse| self.quiet.as_secs() < u64::from(lapse)).then_some(now)
    }

    fn said(&self, most: usize) -> Option<String> {
        self.message.map(|said| one_line(&said_words(said), most)).filter(|said| !said.is_empty())
    }

    /// What an agent that is done says of how its turn ended, when it was stopped: `Stopped`, or `Stopped: out of tokens`.
    fn stopped(&self) -> Option<String> {
        if !matches!(self.state, Some(AgentState::Done)) {
            return None;
        }
        // The engine says `Stopped: out of tokens` in English whatever the window speaks, and `said_words` says the window's own word for a plain stop.
        self.said(LINE).filter(|said| said.starts_with("Stopped") || said.starts_with(tr!("Stopped")))
    }

    fn size(&self, size: Size) -> String {
        let word = state_word(self.state);
        match self.state {
            Some(AgentState::Working) => match self.live() {
                Some(now) => now_words(now, size),
                None if size == Size::Chip => word.to_string(),
                // What it says it is at is what is known of an agent that says nothing of its steps (or whose step is old); one
                // that says nothing at all is at work, and that is all that is said.
                None => self.said(if size == Size::Line { LINE } else { CARD_HEAD }).unwrap_or_else(|| word.to_string()),
            },
            Some(AgentState::Waiting) => match (self.live(), size) {
                (Some(now), size) => now_words(now, size),
                (None, Size::Chip) => word.to_string(),
                (None, size) => {
                    let most = if size == Size::Line { LINE } else { CARD_HEAD };
                    let said = self.message.unwrap_or("");
                    // A Thread says what it does from its own items and has no question for a hold: the hold is what the server said (b1508).
                    if crate::turn_check::is_hold_line(said) { cut_chars(said.trim(), most) } else { asked(word, said, most) }
                }
            },
            Some(AgentState::Done) => {
                let tally = self.doing.map(|doing| &doing.tally);
                match (size, tally) {
                    (Size::Chip, _) => word.to_string(),
                    (Size::Line, Some(tally)) => match tally.short() {
                        Some(short) => cut_chars(&format!("{word} \u{b7} {short}"), LINE),
                        None => word.to_string(),
                    },
                    (Size::Card, Some(tally)) if !tally.is_empty() => format!("{word} \u{b7} {}", lower(&tally.words())),
                    _ => word.to_string(),
                }
            }
            Some(AgentState::Error) => match (size, self.said(if size == Size::Line { LINE } else { CARD_HEAD })) {
                (Size::Chip, _) | (_, None) => word.to_string(),
                (size, Some(said)) => asked(word, &said, if size == Size::Line { LINE } else { CARD_HEAD }),
            },
            None => word.to_string(),
        }
    }

    /// At most 16 characters: where there is little room. `Reading lexer.rs`, `Needs you`, `Done`.
    pub fn chip(&self) -> String {
        self.size(Size::Chip)
    }

    /// At most 40 characters: one line of a list. `Reading src/…/lexer.rs`, `Needs you: Allow Bash(git push)?`.
    pub fn line(&self) -> String {
        self.size(Size::Line)
    }

    /// Two lines: what it says and a little more. What it does with what the turn has done so far; what it asks with the question
    /// whole; what it ended with after what it did.
    pub fn card(&self) -> Card {
        let head = self.size(Size::Card);
        match self.state {
            Some(AgentState::Working) => {
                let more = self.doing.map(|doing| doing.tally.words()).filter(|words| !words.is_empty());
                Card { head, more }
            }
            Some(AgentState::Waiting) => {
                let (word, text) = match self.live() {
                    Some(Now::Approval(what)) => {
                        let words = approval_words(what);
                        return Card::asking(tr!("Needs approval"), Some(words.as_ref()), head);
                    }
                    Some(Now::Asks(question)) => (tr!("Needs you"), Some(question.as_str())),
                    _ => (tr!("Needs you"), self.message),
                };
                Card::asking(word, text, head)
            }
            Some(AgentState::Error) => Card::asking(tr!("Failed"), self.message, head),
            Some(AgentState::Done) => {
                // What it ended with, under what it did.
                let more = self.said(CARD_MORE);
                Card { head, more }
            }
            None => Card { head, more: None },
        }
    }

    /// For a place that has room for a sentence and not for two lines: what is going on or asked as `line` says it, but not cut to
    /// a line: `Needs you: Which branch should the fix go on?`, `Reading src/parser/lexer.rs`, and after a turn `Done · edited 2
    /// files, explored 2 files, 1 search +18 -3`.
    pub fn sentence(&self) -> String {
        let card = self.card();
        match (self.state, card.more) {
            (Some(AgentState::Waiting | AgentState::Error), Some(more)) => format!("{}: {more}", card.head),
            _ => card.head,
        }
    }

    /// `sentence`, when it says more than how the agent stands in a word: a place that has something better to say of an agent that
    /// says no more than that (what it was asked, what it said last) says it.
    pub fn telling(&self) -> Option<String> {
        let said = self.sentence();
        (said != state_word(self.state)).then_some(said)
    }

    /// What an agent that waits for the person asks, without the word that says it waits: for a place that is called `Needs you` itself (a lane of the Board), where `telling` would say
    /// that word a second time. It is `sentence` with the word and its colon left off, so what is asked is the same text in both, whole to a line of `CARD_MORE` characters. None for an agent
    /// that is not waiting, for one that waits to be allowed something (`Needs approval` is a word of its own, and no lane says it) and for one that has been asked nothing.
    pub fn question(&self) -> Option<String> {
        if !matches!(self.state, Some(AgentState::Waiting)) {
            return None;
        }
        let asked = match self.live() {
            Some(Now::Approval(_)) => return None,
            Some(Now::Asks(question)) => question.as_str(),
            _ => self.message?,
        };
        Some(one_line(asked, CARD_MORE)).filter(|asked| !asked.is_empty())
    }

    /// What an agent that failed says went wrong, without the word that says it failed: for a card of the Board, which says that in a place of its own (`stopped` at its foot, or `Failed`
    /// at the end of its title under a head), where `telling` would say it a third time (`Failed: Build failed: ...`). It is `sentence` without its first two words, as `question` is for
    /// a wait. None for an agent that did not fail and for one that said nothing of what went wrong.
    pub fn failure(&self) -> Option<String> {
        if !matches!(self.state, Some(AgentState::Error)) {
            return None;
        }
        self.said(CARD_MORE)
    }

    /// What a card of the Board says of its agent under its name: the facts that the card does not say anywhere else, and no word of the state that its lane, its foot or the end of its
    /// title says already. A question in the lane that is called `Needs you` and what went wrong for a failure come without their words; an approval, a hold, and what an agent does or ended
    /// with are as `telling` says them.
    pub fn on_a_card(&self, in_the_lane_that_asks: bool) -> Option<String> {
        let question = if in_the_lane_that_asks { self.question() } else { None };
        question.or_else(|| self.failure()).or_else(|| self.telling())
    }

    /// `line`, when it says more than how the agent stands in a word: for a list that names a row by what the agent does. An agent that
    /// is done and was stopped says so: that is more than that it is done.
    pub fn telling_line(&self) -> Option<String> {
        let said = self.line();
        if said != state_word(self.state) {
            return Some(said);
        }
        self.stopped()
    }

    /// What it does now and what its turn has done, apart from what it said: `Reading src/…/lexer.rs · Explored 2 files, 1 search`, and
    /// after the turn, or when it stopped to ask, `Edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3`. None when there is
    /// no more than how it stands.
    pub fn work(&self) -> Option<String> {
        let tally = self.doing.map(|doing| doing.tally.words()).filter(|words| !words.is_empty());
        match self.state {
            Some(AgentState::Working) => match (self.live().map(|now| now_words(now, Size::Card)), tally) {
                (Some(now), Some(tally)) => Some(format!("{now} \u{b7} {tally}")),
                (now, tally) => now.or(tally),
            },
            Some(AgentState::Waiting | AgentState::Done | AgentState::Error) => tally,
            None => None,
        }
    }
}

/// What a place that knows how an agent stands and what it said, and no more, says of it: `Needs you: <what it asked>`, `Failed: <what
/// failed>`, `Done`. A notification of an agent outside Cursio, or of a far computer that was not heard on a pane, is made of it.
pub fn say(state: AgentState, message: Option<&str>) -> String {
    View { state: Some(state), doing: None, message, quiet: Duration::ZERO }.sentence()
}

// ---- the one order -------------------------------------------------------------------------------------------------------

/// How an agent stands for the purpose of order: what a person should look at first comes first (Cursor's order: it needs
/// attention, it failed, it finished while they were away, it is at work, it is a draft, it is done and was seen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stand {
    NeedsYou,
    Failed,
    Unread,
    Running,
    Draft,
    Done,
}

impl Stand {
    /// How an agent that says `state` stands, when what it ended with has not been looked at if `unseen`. None is an agent that runs
    /// and has said nothing (a draft); with `unseen` it is a pane that rang for the user.
    pub fn of(state: Option<AgentState>, unseen: bool) -> Stand {
        match state {
            Some(AgentState::Waiting) => Stand::NeedsYou,
            Some(AgentState::Error) => Stand::Failed,
            Some(AgentState::Done) if unseen => Stand::Unread,
            Some(AgentState::Done) => Stand::Done,
            Some(AgentState::Working) => Stand::Running,
            None if unseen => Stand::Unread,
            None => Stand::Draft,
        }
    }

    /// Lower is more pressing.
    pub fn rank(self) -> u8 {
        self as u8
    }

    /// Whether it wants a look: it asks, it failed, or it ended while the user was away.
    pub fn wants_a_look(self) -> bool {
        self <= Stand::Unread
    }
}

/// The rank of an agent: the one number that every list of agents is put in order by.
pub fn rank(state: Option<AgentState>, unseen: bool) -> u8 {
    Stand::of(state, unseen).rank()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod shell_words_hostile_tests;
#[cfg(test)]
mod command_words_tests;
#[cfg(test)]
mod inspect_tests;
#[cfg(test)]
mod count_looks_tests;
#[cfg(test)]
mod named_files_tests;
#[cfg(test)]
mod never_ran_tests;
#[cfg(test)]
mod batch_words_tests;
#[cfg(test)]
mod windows_paths_tests;
#[cfg(test)]
mod wire_tests;
#[cfg(test)]
mod windows_commands_tests;
#[cfg(test)]
mod leading_slash_tests;
#[cfg(test)]
mod ru_tests;
#[cfg(test)]
mod refused_asks_tests;
#[cfg(test)]
mod stop_words_tests;
#[cfg(test)]
mod wrap_ticks_tests;
#[cfg(test)]
mod script_title_tests;
#[cfg(test)]
mod files_told_apart_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Ask;

    fn act(verb: Verb, what: &str) -> Act {
        Act::new(verb, what)
    }

    fn begin(verb: Verb, what: &str) -> Option<Note> {
        Some(Note::Begin(act(verb, what)))
    }

    fn end(verb: Verb, what: &str) -> Option<Note> {
        Some(Note::End { act: act(verb, what), size: None })
    }

    fn working() -> Option<AgentState> {
        Some(AgentState::Working)
    }

    /// The three sizes of how a tracker stands, as a window would say them `quiet` after the last word.
    fn said(tracker: &Tracker, state: Option<AgentState>, message: Option<&str>, quiet: u64) -> (String, String, String) {
        let doing = tracker.doing();
        let view = View { state, doing: Some(&doing), message, quiet: Duration::from_secs(quiet) };
        (view.chip(), view.line(), view.card().text())
    }

    // ---- the chat's fold line: the words are these, wherever they come from

    #[test]
    fn the_fold_line_says_what_a_run_did_in_one_order() {
        assert_eq!(fold_words(&["execute", "execute", "read", "execute", "read", "execute"]), "Explored 2 files, ran 4 commands");
        assert_eq!(fold_words(&["read", "read", "search", "search", "execute"]), "Explored 2 files, 2 searches, ran 1 command");
        assert_eq!(fold_words(&["edit", "move", "delete"]), "Edited 3 files");
        // Mended to the new fact (b2488, Cursor's words): the fetches and the tools of no other kind are counted as `N fetches` and `N tools`.
        assert_eq!(fold_words(&["search", "fetch", "think", "other", "mcp"]), "Explored 1 search, 1 fetch, 2 tools");
        assert_eq!(fold_words(&["think"]), "Thought");
        assert_eq!(fold_words(&["think", "think"]), "Thought 2 times", "thinking is said only when it is all that was done");
        // Mended to the new fact (b2488): the helpers are `N agents`.
        assert_eq!(fold_words(&["subagent", "subagent"]), "Started 2 agents");
        assert_eq!(fold_words(&[]), "");
    }

    // Mended to the new fact (b2488, Cursor's way): the edit LEADS the line, the size of the changes is its stat at the end (`+18 -3`: a side that is nothing is left
    // out, no dot before it and no `in 2 files`), and the files that were changed are the first part, `Edited 2 files`.
    #[test]
    fn the_edit_leads_the_line_and_the_size_of_the_changes_is_the_stat_at_its_end() {
        let mut tally = Tally::of_kinds(&["read", "read", "read", "read", "search", "search", "execute"]);
        tally.edit(&["src/a.rs"], Some((10, 2)));
        tally.edit(&["src/b.rs"], Some((8, 1)));
        tally.edit(&["src/a.rs"], None);
        assert_eq!(tally.words(), "Edited 2 files, explored 4 files, 2 searches, ran 1 command +18 -3");
        let mut only = Tally::default();
        only.edit(&["x"], Some((1, 0)));
        assert_eq!(only.words(), "Edited 1 file +1");
        let mut unsized_edit = Tally::default();
        unsized_edit.edit(&["x"], None);
        unsized_edit.edit(&["y"], None);
        assert_eq!(unsized_edit.words(), "Edited 2 files", "an edit that told no size is a file edited");
    }

    #[test]
    fn the_fold_line_joins_the_time_with_what_was_done() {
        let tally = Tally::of_kinds(&["execute", "execute", "read"]);
        assert_eq!(fold_line(Some("Worked for 45s".into()), &tally), "Worked for 45s \u{b7} explored 1 file, ran 2 commands");
        let thoughts = Tally::of_kinds(&["think", "think"]);
        assert_eq!(fold_line(Some("Worked for 12s".into()), &thoughts), "Worked for 12s");
        assert_eq!(fold_line(None, &Tally::of_kinds(&["execute", "read"])), "Explored 1 file, ran 1 command");
        assert_eq!(fold_line(None, &thoughts), "Thought 2 times");
        assert_eq!(fold_line(Some("Worked for 3s".into()), &Tally::default()), "Worked for 3s");
    }

    // ---- a stop is one word for a person

    #[test]
    fn a_stop_is_one_word_wherever_a_person_reads_it_and_what_failed_keeps_its_words() {
        // The engine's word and the feed's word are read as one; what else was said of how a turn ended is as it was said.
        assert_eq!(said_words("Cancelled"), "Stopped");
        assert_eq!(said_words(" cancelled\n"), "Stopped");
        assert_eq!(said_words("Canceled"), "Stopped");
        for kept in ["Stopped to send your message", "Stopped: out of tokens", "It refused", "Done", "", "Cancelled by the build"] {
            assert_eq!(said_words(kept), kept);
        }
        // Each place says it with the same word: the card (the rail, the Board, a notification), the row of a list, the sentence.
        let stopped = View { state: Some(AgentState::Done), doing: None, message: Some("Cancelled"), quiet: Duration::ZERO };
        assert_eq!(stopped.chip(), "Done", "how the agent stands is a word of its own");
        assert_eq!(stopped.line(), "Done");
        assert_eq!(stopped.card().text(), "Done\nStopped");
        assert_eq!(stopped.sentence(), "Done");
        assert_eq!(stopped.telling_line().as_deref(), Some("Stopped"), "a row that is named by what the agent did is not named by the protocol");
        assert_eq!(say(AgentState::Done, Some("Cancelled")), "Done");
        // An agent that is done and was not stopped says no more than that it is done.
        let fine = View { message: Some("Fixed."), ..stopped };
        assert_eq!(fine.telling_line(), None);
        assert_eq!(fine.card().text(), "Done\nFixed.");
        // A stop for a message that went first, and one of the engine's other reasons, say their own words.
        let hurried = View { message: Some("Stopped to send your message"), ..stopped };
        assert_eq!(hurried.card().text(), "Done\nStopped to send your message");
        assert_eq!(hurried.telling_line().as_deref(), Some("Stopped to send your message"));
        let out = View { message: Some("Stopped: out of tokens"), ..stopped };
        assert_eq!(out.telling_line().as_deref(), Some("Stopped: out of tokens"));
        // Only an agent that is done was stopped: one that failed says what failed, whatever the words.
        let failed = View { state: Some(AgentState::Error), message: Some("Cancelled by the proxy"), ..stopped };
        assert_eq!(failed.telling_line().as_deref(), Some("Failed: Cancelled by the proxy"));
        assert_eq!(failed.card().text(), "Failed: Cancelled by the proxy");
        let working = View { state: working(), ..stopped };
        assert_eq!(working.telling_line().as_deref(), Some("Stopped"), "an agent that says no more than its words is as it said");
    }

    // ---- a table of what hooks say, and the words of it

    #[test]
    fn a_table_of_events_and_the_words_they_come_to() {
        // (what was heard, the chip, the line, the card) at once, for an agent that says when a tool begins.
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, None);
        assert_eq!(said(&tracker, working(), None, 0).1, "Working");
        tracker.hear(working(), None, false, begin(Verb::Read, "src/parser/lexer.rs"));
        assert_eq!(said(&tracker, working(), None, 1), ("Reading lexer.rs".to_string(), "Reading src/parser/lexer.rs".to_string(), "Reading src/parser/lexer.rs".to_string()));
        tracker.hear(working(), None, false, end(Verb::Read, "src/parser/lexer.rs"));
        // Between two tools it thinks.
        assert_eq!(said(&tracker, working(), None, 1).1, "Thinking");
        tracker.hear(working(), None, false, begin(Verb::Edit, "src/lib.rs"));
        assert_eq!(said(&tracker, working(), None, 1).0, "Editing lib.rs");
        assert_eq!(said(&tracker, working(), None, 1).1, "Editing src/lib.rs");
        tracker.hear(working(), None, false, Some(Note::End { act: act(Verb::Edit, "src/lib.rs"), size: Some((18, 3)) }));
        tracker.hear(working(), None, false, begin(Verb::Run, "cargo test --workspace"));
        assert_eq!(said(&tracker, working(), None, 1).0, "Running cargo");
        assert_eq!(said(&tracker, working(), None, 1).1, "Running cargo test --workspace");
        tracker.hear(working(), None, false, begin(Verb::Search, "TODO"));
        assert_eq!(said(&tracker, working(), None, 1).0, "Searching");
        assert_eq!(said(&tracker, working(), None, 1).1, "Searching for TODO");
        // The card says the turn so far under what is going on.
        // Mended to the new fact (b2488): the edit leads the words of the turn, and its size is the stat at the end.
        assert_eq!(said(&tracker, working(), None, 1).2, "Searching for TODO\nEdited 1 file, explored 1 file +18 -3");
        tracker.hear(Some(AgentState::Done), Some("Fixed the lexer."), false, None);
        let done = said(&tracker, Some(AgentState::Done), Some("Fixed the lexer."), 1);
        assert_eq!(done.0, "Done");
        assert_eq!(done.1, "Done \u{b7} edited 1 file +18 -3");
        // The head of a finished card is the words of the chat's fold line, and what the agent ended with is under it.
        assert_eq!(done.2, "Done \u{b7} edited 1 file, explored 1 file +18 -3\nFixed the lexer.");
    }

    #[test]
    fn a_question_is_the_sentence_without_the_word_that_a_lane_of_that_name_says_already() {
        let waiting = |tracker: &Tracker, message: Option<&str>| {
            let doing = tracker.doing();
            let view = View { state: Some(AgentState::Waiting), doing: Some(&doing), message, quiet: Duration::ZERO };
            (view.question(), view.sentence())
        };
        // A short one, and a long one that the line cuts but the card has whole: in both the question is what follows `Needs you: ` in the sentence.
        let mut tracker = Tracker::default();
        tracker.hear(Some(AgentState::Waiting), Some("Drop it?"), false, Some(Note::Asks("Drop the legacy table?".into())));
        assert_eq!(waiting(&tracker, Some("Drop it?")), (Some("Drop the legacy table?".to_string()), "Needs you: Drop the legacy table?".to_string()));
        let long = "Which of the three branches that the review named should the fix for the lexer go on, and should it be rebased first?";
        tracker.hear(Some(AgentState::Waiting), None, false, Some(Note::Asks(long.into())));
        let (question, sentence) = waiting(&tracker, None);
        assert_eq!((question.as_deref(), sentence), (Some(long), format!("Needs you: {long}")));
        // A Thread has no question of its own to hear: what the server said it waits on is the question.
        let thread = View { state: Some(AgentState::Waiting), doing: Some(&Doing::default()), message: Some("Which branch should the fix go on?"), quiet: Duration::ZERO };
        assert_eq!(thread.question().as_deref(), Some("Which branch should the fix go on?"));
        assert_eq!(thread.sentence(), "Needs you: Which branch should the fix go on?");
        // What is asked of a person is his; what is asked for approval keeps its own word, and a wait that asked nothing has no question to say.
        tracker.hear(Some(AgentState::Waiting), Some("Wants to run git push"), false, Some(Note::Approval("run git push".into())));
        assert_eq!(waiting(&tracker, Some("Wants to run git push")), (None, "Needs approval: run git push".to_string()));
        let silent = View { state: Some(AgentState::Waiting), doing: Some(&Doing::default()), message: Some("  "), quiet: Duration::ZERO };
        assert_eq!((silent.question(), silent.sentence().as_str()), (None, "Needs you"));
        // An agent that is not waiting is asked nothing, however it says what it did.
        for state in [AgentState::Working, AgentState::Error, AgentState::Done] {
            let view = View { state: Some(state), doing: Some(&Doing::default()), message: Some("Build failed"), quiet: Duration::ZERO };
            assert_eq!(view.question(), None, "{state:?}");
        }
    }

    #[test]
    fn what_went_wrong_is_the_sentence_without_the_word_that_a_card_says_at_its_foot_and_a_card_says_each_fact_once() {
        let doing = Doing::default();
        let failed = |message: Option<&str>| {
            let view = View { state: Some(AgentState::Error), doing: Some(&doing), message, quiet: Duration::ZERO };
            (view.failure(), view.sentence(), view.on_a_card(false), view.on_a_card(true))
        };
        // What it says went wrong is what follows `Failed: ` in the sentence, in a lane that asks as in one that does not.
        let (failure, sentence, card, card_in_the_lane) = failed(Some("Build failed: missing semicolon in settings.rs"));
        assert_eq!(failure.as_deref(), Some("Build failed: missing semicolon in settings.rs"));
        assert_eq!(sentence, "Failed: Build failed: missing semicolon in settings.rs");
        assert_eq!((card.as_deref(), card_in_the_lane.as_deref()), (failure.as_deref(), failure.as_deref()));
        // A failure that said nothing of what went wrong has nothing to say under the name: the foot of the card says that it stopped.
        let (failure, _, card, card_in_the_lane) = failed(None);
        assert_eq!((failure, card, card_in_the_lane), (None, None, None));
        assert_eq!(failed(Some("  ")).0, None);
        // `cancelled` is `Stopped` here as it is in every place that says it.
        assert_eq!(failed(Some("cancelled")).0.as_deref(), Some("Stopped"));
        // Only a failure has it: a question comes without its words in the lane that asks and with them where it does not, and an agent at work or done is told as `telling` tells it.
        let asking = View { state: Some(AgentState::Waiting), doing: Some(&doing), message: Some("Which branch should the fix go on?"), quiet: Duration::ZERO };
        assert_eq!(asking.failure(), None);
        assert_eq!(asking.on_a_card(true).as_deref(), Some("Which branch should the fix go on?"));
        assert_eq!(asking.on_a_card(false).as_deref(), Some("Needs you: Which branch should the fix go on?"));
        for state in [AgentState::Working, AgentState::Done] {
            let view = View { state: Some(state), doing: Some(&doing), message: Some("Fixed the lexer."), quiet: Duration::ZERO };
            assert_eq!((view.failure(), view.on_a_card(true), view.on_a_card(false)), (None, view.telling(), view.telling()), "{state:?}");
        }
    }

    #[test]
    fn a_question_and_an_approval_say_what_they_ask() {
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, begin(Verb::Run, "git push"));
        tracker.hear(Some(AgentState::Waiting), Some("Wants to run git push"), false, Some(Note::Approval("run git push".into())));
        let words = said(&tracker, Some(AgentState::Waiting), Some("Wants to run git push"), 40);
        assert_eq!(words.0, "Needs approval");
        assert_eq!(words.1, "Needs approval: run git push");
        assert_eq!(words.2, "Needs approval: run git push", "the card does not say it twice when the head has it whole");
        tracker.hear(Some(AgentState::Waiting), Some("Which branch?"), false, Some(Note::Asks("Which branch should the fix go on?".into())));
        let words = said(&tracker, Some(AgentState::Waiting), Some("Which branch?"), 400);
        assert_eq!(words.0, "Needs you");
        assert_eq!(words.1, "Needs you: Which branch should the fix\u{2026}", "a line has 40 characters, and the question is cut at its end, not after a space");
        assert!(words.1.chars().count() <= LINE);
        assert_eq!(words.2, "Needs you: Which branch should the fix go on?");
        // A question that is long is whole on the second line of the card.
        let long = "Which of the three branches that the review named should the fix for the lexer go on, and should it be rebased first?";
        tracker.hear(Some(AgentState::Waiting), None, false, Some(Note::Asks(long.into())));
        let doing = tracker.doing();
        let card = View { state: Some(AgentState::Waiting), doing: Some(&doing), message: None, quiet: Duration::ZERO }.card();
        assert_eq!((card.head.as_str(), card.more.as_deref()), ("Needs you", Some(long)));
        // The answer came: the call that was asked for goes on, and nothing is asked.
        tracker.hear(working(), None, false, None);
        assert_eq!(said(&tracker, working(), None, 0).1, "Running git push");
    }

    #[test]
    fn a_hold_that_a_plugin_put_on_a_turn_is_said_in_its_own_words_and_the_chip_stays_needs_you() {
        let mut tracker = Tracker::default();
        let held = "Held by Tests: the suite is red";
        tracker.hear(Some(AgentState::Waiting), Some(held), false, Some(Note::Asks(held.into())));
        let words = said(&tracker, Some(AgentState::Waiting), Some(held), 400);
        assert_eq!(words.0, "Needs you", "the word of the state is the one of every wait: no new state, no new colour");
        // A Thread has no question of its own to say: what the server said is the message, and the rail says that as it is.
        let thread = View { state: Some(AgentState::Waiting), doing: Some(&Doing::default()), message: Some(held), quiet: Duration::ZERO };
        assert_eq!((thread.chip().as_str(), thread.line().as_str(), thread.sentence().as_str()), ("Needs you", held, held));
        assert_eq!(words.1, held, "the line says the hold, with no `Needs you: ` before it that would spend a quarter of its forty characters");
        assert_eq!(words.2, held, "the card says it once, on one line, where it fits");
        // A hold that is longer than the line is cut at the end of its reason, and is whole on the second line of the card.
        let long = "Held by Linter: 14 files have lines that are longer than the limit of the project and the turn left them so";
        tracker.hear(Some(AgentState::Waiting), Some(long), false, Some(Note::Asks(long.into())));
        let words = said(&tracker, Some(AgentState::Waiting), Some(long), 400);
        assert!(words.1.starts_with("Held by Linter: 14 files") && words.1.ends_with('\u{2026}') && words.1.chars().count() <= LINE, "{}", words.1);
        let doing = tracker.doing();
        let card = View { state: Some(AgentState::Waiting), doing: Some(&doing), message: None, quiet: Duration::ZERO }.card();
        assert_eq!((card.head.as_str(), card.more.as_deref()), ("Needs you", Some(long)));
        // A question that only looks a little like one is asked as every question is.
        tracker.hear(Some(AgentState::Waiting), None, false, Some(Note::Asks("Who held it?".into())));
        assert_eq!(said(&tracker, Some(AgentState::Waiting), None, 0).1, "Needs you: Who held it?");
    }

    #[test]
    fn a_question_that_a_hook_did_not_type_is_what_it_said() {
        let mut tracker = Tracker::default();
        tracker.hear(Some(AgentState::Waiting), Some("Codex wants to run cargo test"), false, None);
        let words = said(&tracker, Some(AgentState::Waiting), Some("Codex wants to run cargo test"), 3);
        assert_eq!(words.1, "Needs you: Codex wants to run cargo test");
        // An older server says nothing of what it does: the words are made of the state and of what was said.
        let view = View { state: Some(AgentState::Waiting), doing: None, message: Some("Codex wants to run cargo test"), quiet: Duration::ZERO };
        assert_eq!(view.line(), "Needs you: Codex wants to run cargo test");
        assert_eq!(view.chip(), "Needs you");
        let nothing = View { state: Some(AgentState::Waiting), doing: None, message: None, quiet: Duration::ZERO };
        assert_eq!((nothing.chip(), nothing.line()), ("Needs you".to_string(), "Needs you".to_string()));
    }

    #[test]
    fn calls_that_overlap_are_counted_and_end_one_by_one() {
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, begin(Verb::Read, "a.rs"));
        tracker.hear(working(), None, false, begin(Verb::Read, "b.rs"));
        tracker.hear(working(), None, false, begin(Verb::Read, "c.rs"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Reading 3 files");
        assert_eq!(said(&tracker, working(), None, 0).0, "Reading 3 files");
        tracker.hear(working(), None, false, end(Verb::Read, "b.rs"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Reading 2 files", "two are still going on");
        tracker.hear(working(), None, false, end(Verb::Read, "a.rs"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Reading c.rs", "and now the one that is left");
        // Of calls of two kinds the one that began last is said.
        tracker.hear(working(), None, false, begin(Verb::Run, "cargo build"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Running cargo build");
        tracker.hear(working(), None, false, end(Verb::Run, "cargo build"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Reading c.rs", "the call that is left is said again");
        tracker.hear(working(), None, false, end(Verb::Read, "c.rs"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Thinking");
        assert_eq!(tracker.doing().tally.words(), "Explored 3 files, ran 1 command");
        // The end of a call that began under another way of wording it still ends the call of its kind.
        tracker.hear(working(), None, false, begin(Verb::Edit, "src/a.rs"));
        tracker.hear(working(), None, false, end(Verb::Edit, "/abs/src/a.rs"));
        assert_eq!(said(&tracker, working(), None, 0).1, "Thinking");
    }

    #[test]
    fn what_is_done_now_lapses_after_thirty_seconds_without_a_word() {
        // An agent that says only when a call ended: the step stays for a while and then it is at work.
        let mut ends = Tracker::default();
        ends.hear(working(), None, true, None);
        ends.hear(working(), None, false, end(Verb::Read, "src/lib.rs"));
        assert_eq!(said(&ends, working(), None, 29).1, "Reading src/lib.rs");
        assert_eq!(said(&ends, working(), None, 30).1, "Working");
        assert_eq!(said(&ends, working(), None, 30).0, "Working");
        assert_eq!(said(&ends, working(), None, 900).2, "Working\nExplored 1 file");
        // One that says when a call begins is thinking between two, and that lapses too; a call that goes on does not.
        let mut begins = Tracker::default();
        begins.hear(working(), None, true, begin(Verb::Run, "cargo test"));
        assert_eq!(said(&begins, working(), None, 600).1, "Running cargo test");
        begins.hear(working(), None, false, end(Verb::Run, "cargo test"));
        assert_eq!(said(&begins, working(), None, 5).1, "Thinking");
        assert_eq!(said(&begins, working(), None, 31).1, "Working");
        // A question does not lapse.
        begins.hear(Some(AgentState::Waiting), None, false, Some(Note::Asks("Go on?".into())));
        assert_eq!(said(&begins, Some(AgentState::Waiting), None, 3600).1, "Needs you: Go on?");
    }

    #[test]
    fn a_new_turn_forgets_the_last_and_a_finished_one_keeps_what_it_did() {
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, None);
        tracker.hear(working(), None, false, end(Verb::Read, "a.rs"));
        tracker.hear(Some(AgentState::Done), Some("ok"), false, None);
        let done = tracker.doing();
        assert_eq!(done.now, None);
        assert_eq!(done.tally.words(), "Explored 1 file");
        // A call that never said it ended is not going on after the turn is over.
        tracker.hear(working(), None, true, begin(Verb::Run, "sleep 100"));
        tracker.hear(Some(AgentState::Done), None, false, None);
        assert_eq!(tracker.doing().now, None);
        // Work that comes after "done" (an agent without a prompt hook) is a new turn, and the counts begin again.
        tracker.hear(working(), None, false, end(Verb::Search, "x"));
        assert_eq!(tracker.doing().tally.words(), "Explored 1 search");
        // Work after a question is the same turn.
        tracker.hear(Some(AgentState::Waiting), None, false, Some(Note::Approval("run ls".into())));
        tracker.hear(working(), None, false, end(Verb::Run, "ls"));
        assert_eq!(tracker.doing().tally.words(), "Explored 1 search, ran 1 command");
        // Nothing in particular: all is forgotten.
        tracker.hear(None, None, false, None);
        assert_eq!(tracker.doing(), Doing::default());
    }

    #[test]
    fn many_tabs_and_a_long_day_hold_what_is_bounded() {
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, None);
        for n in 0..10_000 {
            tracker.hear(working(), None, false, begin(Verb::Read, &format!("f{n}.rs")));
        }
        assert!(tracker.running.len() <= RUNNING);
        for n in 0..10_000 {
            let mut size = Some((1, 1));
            if n % 2 == 0 {
                size = None;
            }
            tracker.hear(working(), None, false, Some(Note::End { act: act(Verb::Edit, &format!("f{n}.rs")), size }));
        }
        let doing = tracker.doing();
        // Mended to the new fact: a turn says every file that it changed, ten thousand as well as two, and what the tracker keeps of them is eight bytes each and not their paths.
        assert_eq!(doing.tally.edited, 10_000);
        assert_eq!(doing.tally.files, 10_000);
        assert_eq!(tracker.tally.changed.len(), 10_000);
        // Two hundred tabs, each in its own state, come out in one order that does not depend on the order they were met in.
        let states = [Some(AgentState::Working), Some(AgentState::Waiting), Some(AgentState::Done), Some(AgentState::Error), None];
        let mut tabs: Vec<(usize, u8)> = (0..200).map(|tab| (tab, rank(states[tab % 5], tab % 3 == 0))).collect();
        tabs.sort_by_key(|(tab, rank)| (*rank, *tab));
        assert!(tabs.windows(2).all(|pair| pair[0].1 <= pair[1].1));
        assert_eq!(tabs[0].1, 0, "what asks is first");
    }

    // ---- the sizes, the cuts

    #[test]
    fn sizes_are_kept_and_paths_are_cut_in_the_middle() {
        let long = "crates/very_long_name/src/parser/expression_lexer_with_a_long_name.rs";
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, begin(Verb::Read, long));
        let (chip, line, card) = said(&tracker, working(), None, 0);
        assert!(chip.chars().count() <= CHIP, "{chip}");
        assert!(line.chars().count() <= LINE, "{line}");
        assert!(line.starts_with("Reading ") && line.contains('\u{2026}') && line.ends_with(".rs"), "{line}");
        // The card has more room, and the name of the file is whole in both.
        assert_eq!(card, "Reading crates/very_long_name/src/\u{2026}/expression_lexer_with_a_long_name.rs");
        assert!(card.chars().count() <= CARD_HEAD);
        assert_eq!(cut_path("src/parser/lexer.rs", 40), "src/parser/lexer.rs");
        assert_eq!(cut_path("src/parser/expression/lexer.rs", 19), "src/\u{2026}/lexer.rs");
        assert_eq!(cut_path("a/b/c/d/e/f/lexer.rs", 15), "a/b/\u{2026}/lexer.rs");
        assert_eq!(cut_path("a/b/c/d/e/f/lexer.rs", 10), "\u{2026}/lexer.rs");
        assert_eq!(cut_path("lexer.rs", 3), "l\u{2026}s");
        // A name with no folder is cut as a word is.
        assert!(cut_path("a_really_quite_long_file_name_without_a_folder.rs", 20).chars().count() <= 20);
        // A command is cut at its end, where the least of it is.
        let mut run = Tracker::default();
        run.hear(working(), None, true, begin(Verb::Run, "cargo test --workspace --all-features -- --nocapture --test-threads=1"));
        let (chip, line, _) = said(&run, working(), None, 0);
        assert_eq!(chip, "Running cargo");
        assert!(line.starts_with("Running cargo test --workspace") && line.chars().count() <= LINE && line.ends_with('\u{2026}'), "{line}");
        // The chip of a call of several is the same words as its line.
        let mut many = Tracker::default();
        many.hear(working(), None, true, begin(Verb::Edit, "a"));
        many.hear(working(), None, false, begin(Verb::Edit, "b"));
        assert_eq!(said(&many, working(), None, 0).0, "Editing 2 files");
    }

    #[test]
    fn plurals_are_right_and_no_words_end_in_dots() {
        assert_eq!(fold_words(&["read"]), "Explored 1 file");
        assert_eq!(fold_words(&["read", "read"]), "Explored 2 files");
        assert_eq!(fold_words(&["search"]), "Explored 1 search");
        assert_eq!(fold_words(&["execute"]), "Ran 1 command");
        // Mended to the new fact (b2488): a fetch is one of the things that were looked at, `N fetches`.
        assert_eq!(fold_words(&["fetch", "fetch"]), "Explored 2 fetches");
        let mut tally = Tally::default();
        tally.edit(&["a"], Some((1, 1)));
        assert_eq!(tally.words(), "Edited 1 file +1 -1");
        tally.edit(&["b"], Some((1, 1)));
        assert_eq!(tally.words(), "Edited 2 files +2 -2");
        for act in [Verb::Think, Verb::Read, Verb::Search, Verb::Fetch, Verb::Run, Verb::Edit, Verb::Agent, Verb::Other] {
            for what in ["", "src/lib.rs", "x y z"] {
                let mut tracker = Tracker::default();
                tracker.hear(working(), None, true, begin(act, what));
                let (chip, line, card) = said(&tracker, working(), None, 0);
                for text in [chip, line, card] {
                    assert!(!text.ends_with('.') && !text.contains("..."), "{text}");
                    assert!(text.chars().all(|c| (c as u32) < 0x2000 || c == '\u{2026}' || c == '\u{b7}'), "no emoji: {text}");
                }
            }
        }
    }

    #[test]
    fn what_an_agent_without_hooks_says_is_what_it_says() {
        // The stand-ins of the scenes say a state and a few words, and no more.
        let at_work = View { state: Some(AgentState::Working), doing: None, message: Some("Refactoring the parser"), quiet: Duration::ZERO };
        assert_eq!((at_work.chip(), at_work.line()), ("Working".to_string(), "Refactoring the parser".to_string()));
        // A server that says what it does and nothing of a step says the same: what it said is what it is at.
        let known = Doing::default();
        let hook = View { state: Some(AgentState::Working), doing: Some(&known), message: Some("Refactoring the parser"), quiet: Duration::ZERO };
        assert_eq!(hook.line(), "Refactoring the parser");
        let silent = View { state: Some(AgentState::Working), doing: Some(&known), message: None, quiet: Duration::ZERO };
        assert_eq!(silent.line(), "Working");
        let done = View { state: Some(AgentState::Done), doing: None, message: Some("Updated the docs"), quiet: Duration::ZERO };
        assert_eq!(done.card(), Card { head: "Done".into(), more: Some("Updated the docs".into()) });
        let failed = View { state: Some(AgentState::Error), doing: None, message: Some("cargo build failed: 3 errors"), quiet: Duration::ZERO };
        assert_eq!(failed.line(), "Failed: cargo build failed: 3 errors");
        assert_eq!(failed.chip(), "Failed");
        let idle = View { state: None, doing: None, message: None, quiet: Duration::ZERO };
        assert_eq!((idle.chip(), idle.line(), idle.card().text()), ("Idle".to_string(), "Idle".to_string(), "Idle".to_string()));
    }

    // ---- a chat

    fn tool(id: &str, kind: &str, title: &str, state: ToolState) -> Item {
        Item::Tool(Tool {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            state,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn edit(id: &str, title: &str, lines: &[Detail]) -> Item {
        let Item::Tool(mut tool) = tool(id, "edit", title, ToolState::Done) else { unreachable!() };
        tool.details = lines.to_vec();
        Item::Tool(tool)
    }

    fn user() -> Item {
        Item::User { text: "go".into(), queued: false, files: Vec::new() }
    }

    #[test]
    fn a_chat_is_read_for_its_last_turn_only() {
        let items = vec![
            user(),
            tool("1", "execute", "ls", ToolState::Done),
            Item::Said("done".into()),
            user(),
            tool("2", "read", "Read src/lib.rs", ToolState::Done),
            tool("3", "read", "Read src/main.rs", ToolState::Running),
            Item::Thought("hm".into()),
        ];
        let doing = of_items(&items, true);
        assert_eq!(doing.tally.words(), "Explored 1 file");
        assert_eq!(doing.now, Some(Now::At { act: act(Verb::Read, "src/main.rs"), same: 1 }));
        // Nothing runs and it works: it thinks. Nothing runs and it does not: nothing is going on.
        let between = vec![user(), tool("1", "read", "Read a", ToolState::Done)];
        assert_eq!(of_items(&between, true).now, Some(Now::Thinking));
        assert_eq!(of_items(&between, false).now, None);
        // A step of a child agent is not a step of this one.
        let Item::Tool(mut child) = tool("c", "execute", "ls", ToolState::Running) else { unreachable!() };
        child.parent = Some("1".into());
        assert_eq!(of_items(&[user(), Item::Tool(child)], true).now, Some(Now::Thinking));
    }

    #[test]
    fn a_chat_that_asks_says_what_it_asks() {
        let ask = |what, title: &str| {
            Item::Ask(Box::new(Ask { id: 1, what, title: title.into(), details: Vec::new(), offers: Vec::new(), shape: Default::default(), answer: None }))
        };
        let permission = of_items(&[user(), ask(AskKind::Permission, "run cargo test")], true);
        assert_eq!(permission.now, Some(Now::Approval("run cargo test".into())));
        let question = of_items(&[user(), ask(AskKind::Question, "Which branch?")], true);
        let view = View { state: Some(AgentState::Waiting), doing: Some(&question), message: None, quiet: Duration::ZERO };
        assert_eq!(view.line(), "Needs you: Which branch?");
        let answered = Item::Ask(Box::new(Ask {
            id: 1,
            what: AskKind::Question,
            title: "Which branch?".into(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Default::default(),
            answer: Some(crate::chat::Answer { label: None, ok: true }),
        }));
        assert_eq!(of_items(&[user(), answered], false).now, None);
    }

    /// Every list of up to `most` rows of `alphabet`.
    fn lists_of(alphabet: &[Item], most: usize) -> Vec<Vec<Item>> {
        let mut all: Vec<Vec<Item>> = vec![Vec::new()];
        let mut last: Vec<Vec<Item>> = vec![Vec::new()];
        for _ in 0..most {
            last = last.iter().flat_map(|list| alphabet.iter().map(move |next| list.iter().cloned().chain([next.clone()]).collect())).collect();
            all.extend(last.iter().cloned());
        }
        all
    }

    #[test]
    fn what_is_going_on_is_the_same_whether_the_turn_is_read_whole_or_from_its_end() {
        let ask = |what: AskKind, call: Option<&str>, answer: Option<bool>| {
            Item::Ask(Box::new(Ask {
                id: 1,
                what,
                title: "run cargo test".into(),
                details: Vec::new(),
                offers: Vec::new(),
                shape: crate::chat::Shape { call: call.map(str::to_string), ..Default::default() },
                answer: answer.map(|ok| crate::chat::Answer { label: None, ok }),
            }))
        };
        let Item::Tool(mut child) = tool("c1", "execute", "ls", ToolState::Running) else { unreachable!() };
        child.parent = Some("a1".into());
        let alphabet = vec![
            user(),
            Item::User { text: "later".into(), queued: true, files: Vec::new() },
            tool("r1", "read", "Read a.rs", ToolState::Running),
            tool("r2", "execute", "cargo test", ToolState::Running),
            tool("a1", SUBAGENT, "Task", ToolState::Running),
            tool("d1", "read", "Read b.rs", ToolState::Done),
            Item::Tool(child),
            ask(AskKind::Permission, Some("r2"), None),
            ask(AskKind::Permission, Some("r2"), Some(false)),
            ask(AskKind::Question, None, None),
            Item::Thought("hm".into()),
            Item::Said("text".into()),
        ];
        let mut says = std::collections::HashSet::new();
        for items in lists_of(&alphabet, 4) {
            for working in [true, false] {
                let now = now_of_items(&items, working);
                assert_eq!(now, of_items(&items, working).now, "working {working}, after {items:?}");
                says.insert(now.as_ref().map(std::mem::discriminant));
            }
        }
        assert!(says.len() >= 4, "the rows made few kinds of what is going on: {}", says.len());
        // A turn that is longer than what is read of a chat is read through its last rows, and what goes on in them is what is said.
        let mut long: Vec<Item> = vec![tool("far", "read", "Read far.rs", ToolState::Running)];
        long.extend((0..TURN).map(|n| tool(&format!("t{n}"), "read", "Read a.rs", ToolState::Done)));
        long.push(tool("near", "execute", "cargo build", ToolState::Running));
        assert_eq!(now_of_items(&long, true), of_items(&long, true).now);
        assert_eq!(now_of_items(&long, true), Some(Now::At { act: act(Verb::Run, "cargo build"), same: 1 }));
    }

    #[test]
    fn what_is_going_on_asks_the_allocator_for_the_same_in_a_turn_of_any_length() {
        use crate::testkit::alloc::asked_in;
        let turn = |calls: usize| -> Vec<Item> {
            let mut items = vec![user()];
            items.extend((0..calls).map(|n| tool(&format!("t{n}"), "execute", &format!("cargo build -p crate{n}"), ToolState::Done)));
            items.push(tool("last", "read", "Read src/lib.rs", ToolState::Running));
            items
        };
        let ask_of = |calls: usize| {
            let items = turn(calls);
            let (now, asked) = asked_in(|| now_of_items(&items, true));
            assert_eq!(now, Some(Now::At { act: act(Verb::Read, "src/lib.rs"), same: 1 }));
            asked
        };
        let (short, long) = (ask_of(20), ask_of(2000));
        assert!(long.requests <= short.requests && long.bytes <= short.bytes + 64, "a turn of 2000 calls asks for more than one of 20: {short:?} against {long:?}");
    }

    #[test]
    fn the_kinds_of_a_turn_that_was_read_before_are_found_again_without_taking_its_commands_apart() {
        use crate::testkit::alloc::asked_in;
        let turn = |calls: usize| -> Vec<Item> {
            let mut items = vec![user()];
            items.extend((0..calls).map(|n| tool(&format!("t{n}"), "execute", &format!("cargo build -p crate{n}"), ToolState::Done)));
            items.push(tool("look", "execute", "rg -n needle src", ToolState::Done));
            items.push(tool("edit", "edit", "Edit src/lib.rs", ToolState::Done));
            items
        };
        let kinds_of = |calls: usize| {
            let items = turn(calls);
            let (first, cold) = asked_in(|| turn_kinds(&items));
            let (again, warm) = asked_in(|| turn_kinds(&items));
            assert_eq!(first, ["execute", "search", "edit"]);
            assert_eq!(again, first);
            (cold, warm)
        };
        let ((cold_short, warm_short), (cold_long, warm_long)) = (kinds_of(20), kinds_of(1000));
        assert!(cold_long.requests > cold_short.requests + 500, "each command is taken apart once: {cold_short:?} then {cold_long:?}");
        assert!(warm_long.requests <= warm_short.requests && warm_long.bytes <= warm_short.bytes, "a turn of 1000 calls asks for more than one of 20 once it was read: {warm_short:?} against {warm_long:?}");
    }

    #[test]
    fn a_turn_of_a_chat_and_a_turn_of_hooks_come_to_the_same_words() {
        // One turn, as a chat has it and as hooks tell it.
        let diff = [Detail::File("src/lib.rs".into()), Detail::Removed("a".into()), Detail::Added("b".into()), Detail::Added("c".into())];
        let items = vec![
            user(),
            tool("1", "read", "Read src/lib.rs", ToolState::Done),
            tool("2", "read", "Read src/main.rs", ToolState::Done),
            tool("3", "search", "Grep TODO", ToolState::Done),
            edit("4", "Edit src/lib.rs", &diff),
            tool("5", "execute", "`cargo test`", ToolState::Done),
        ];
        let chat = of_items(&items, false);
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, None);
        for (verb, what) in [(Verb::Read, "src/lib.rs"), (Verb::Read, "src/main.rs"), (Verb::Search, "TODO")] {
            tracker.hear(working(), None, false, begin(verb, what));
            tracker.hear(working(), None, false, end(verb, what));
        }
        tracker.hear(working(), None, false, Some(Note::End { act: act(Verb::Edit, "src/lib.rs"), size: Some((2, 1)) }));
        tracker.hear(working(), None, false, end(Verb::Run, "cargo test"));
        let hooks = tracker.doing();
        assert_eq!(chat.tally, hooks.tally);
        // Mended to the new fact (b2488): the edit leads, and its size is the stat at the end of the words.
        assert_eq!(chat.tally.words(), "Edited 1 file, explored 2 files, 1 search, ran 1 command +2 -1");
        // And a finished agent of either says them the same under the one word.
        for doing in [&chat, &hooks] {
            let view = View { state: Some(AgentState::Done), doing: Some(doing), message: None, quiet: Duration::ZERO };
            assert_eq!(view.card().head, "Done \u{b7} edited 1 file, explored 2 files, 1 search, ran 1 command +2 -1");
        }
        // The chat's own fold line has the words too.
        assert_eq!(
            fold_line(Some("Worked for 45s".into()), &chat.tally),
            "Worked for 45s \u{b7} edited 1 file, explored 2 files, 1 search, ran 1 command +2 -1"
        );
    }

    #[test]
    fn the_object_of_a_title_is_what_the_row_of_the_tool_says() {
        assert_eq!(object_of("read", "Read src/main.rs"), "src/main.rs");
        assert_eq!(object_of("read", "src/main.rs"), "src/main.rs");
        assert_eq!(object_of("execute", "`cargo test`"), "cargo test");
        assert_eq!(object_of("execute", "Run `cargo test`"), "cargo test");
        assert_eq!(object_of("edit", "Editing: src/lib.rs"), "src/lib.rs");
        assert_eq!(object_of("search", "Grep TODO"), "TODO");
        assert_eq!(object_of("read", "Read"), "Read", "a title that is only the verb is left whole");
        assert_eq!(object_of("other", "Using github"), "Using github");
    }

    // ---- the order and the wire

    #[test]
    fn one_order_puts_what_asks_first_and_what_is_done_and_seen_last() {
        let order = [
            Stand::of(Some(AgentState::Waiting), false),
            Stand::of(Some(AgentState::Error), true),
            Stand::of(Some(AgentState::Done), true),
            Stand::of(Some(AgentState::Working), false),
            Stand::of(None, false),
            Stand::of(Some(AgentState::Done), false),
        ];
        assert_eq!(order, [Stand::NeedsYou, Stand::Failed, Stand::Unread, Stand::Running, Stand::Draft, Stand::Done]);
        assert!(order.windows(2).all(|pair| pair[0] < pair[1] && pair[0].rank() < pair[1].rank()));
        assert_eq!(rank(None, true), Stand::Unread.rank(), "a shell that rang is unread");
        assert!(Stand::Unread.wants_a_look() && !Stand::Running.wants_a_look());
    }

    #[test]
    fn a_doing_goes_over_the_wire_small_and_an_old_shape_still_reads() {
        let mut tracker = Tracker::default();
        tracker.hear(working(), None, true, begin(Verb::Read, "src/lib.rs"));
        let doing = tracker.doing();
        let json = serde_json::to_string(&doing).unwrap();
        assert_eq!(json, r#"{"now":{"at":{"act":{"verb":"read","what":"src/lib.rs"}}}}"#);
        assert_eq!(serde_json::from_str::<Doing>(&json).unwrap(), doing);
        assert_eq!(serde_json::from_str::<Doing>("{}").unwrap(), Doing::default());
        let mut done = Tracker::default();
        done.hear(working(), None, true, Some(Note::End { act: act(Verb::Edit, "a"), size: Some((4, 1)) }));
        done.hear(Some(AgentState::Done), None, false, None);
        let json = serde_json::to_string(&done.doing()).unwrap();
        let back: Doing = serde_json::from_str(&json).unwrap();
        assert_eq!(back.tally.words(), "Edited 1 file +4 -1", "the count of files crosses the wire, the list of them does not");
        let note = Note::End { act: act(Verb::Run, "ls"), size: None };
        assert_eq!(serde_json::from_str::<Note>(&serde_json::to_string(&note).unwrap()).unwrap(), note);
        assert_eq!(serde_json::to_string(&Note::Asks("x?".into())).unwrap(), r#"{"asks":"x?"}"#);
    }

    #[test]
    fn a_question_from_a_far_computer_is_said_as_one_here_is() {
        // What a far server sends (the question came in its `Reply::Info`) and what this window makes of it.
        let far: Doing = serde_json::from_str(r#"{"now":{"asks":"Allow Bash(git push --force)?"}}"#).unwrap();
        let view = View { state: Some(AgentState::Waiting), doing: Some(&far), message: Some("Claude needs your permission"), quiet: Duration::from_secs(90) };
        assert_eq!(view.line(), "Needs you: Allow Bash(git push --force)?");
        assert_eq!(view.chip(), "Needs you");
        // A far server that is older says the state and a message: the same head, the message for the rest.
        let old = View { state: Some(AgentState::Waiting), doing: None, message: Some("Allow Bash(git push --force)?"), quiet: Duration::from_secs(90) };
        assert_eq!(old.line(), view.line());
    }

    #[test]
    fn what_codex_does_to_a_child_after_it_started_is_not_another_child_in_the_count() {
        let done = |id: &str, title: &str| tool(id, "subagent", title, ToolState::Done);
        // One child: started, sent a word, finished. It was one subagent, and it is said once.
        let one = [user(), done("1", "Start subagent codex"), done("2", "Interact with subagent codex"), done("3", "Complete subagent codex")];
        // Mended to the new fact (b2488): the helpers are `N agents`.
        // Mended to the new fact (b3987): what was done to a child after it started is a row under the head as the child is, and the head says it beside the children (`, 2 steps`): one child is still one.
        assert_eq!(of_items(&one, false).tally.words(), "Started 1 agent, 2 steps");
        // Two children, and the end of the first.
        let two = [user(), done("1", "Start subagent a"), done("2", "Start subagent b"), done("3", "Interrupt subagent a"), done("4", "Complete subagent b")];
        assert_eq!(of_items(&two, false).tally.words(), "Started 2 agents, 2 steps");
        // How the others word a child is as it was: every call that starts one is counted.
        let others = [user(), done("1", "Task"), done("2", "Delegating audit")];
        assert_eq!(of_items(&others, false).tally.words(), "Started 2 agents");
    }
}

/// The calls that failed: counted once in the tally of a turn, and told in no line of the window (Cursor's way; the dump of the Thread has the count).
#[cfg(test)]
mod fold_failures {
    use super::*;

    fn call(id: &str, kind: &str, title: &str, state: ToolState, details: Vec<Detail>) -> Tool {
        Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
    }

    /// A turn that explored a file, ran four commands and changed one file by a line each way, of whose commands `failed` failed.
    fn a_turn(failed: u32) -> Tally {
        let mut tally = Tally::of_kinds(&["read", "execute", "execute", "execute", "execute"]);
        tally.edit(&["src/a.rs"], Some((1, 1)));
        tally.failed = failed;
        tally
    }

    #[test]
    fn a_call_that_did_not_go_well_is_counted_once_and_in_its_own_kind_too() {
        let output = || Detail::Output("boom".into());
        let cases: [(&str, ToolState, Vec<Detail>, u32); 8] = [
            ("went well", ToolState::Done, vec![output()], 0),
            ("still at work", ToolState::Running, vec![output()], 0),
            ("failed", ToolState::Failed, vec![], 1),
            ("failed with a code is one failure and not two", ToolState::Failed, vec![output(), Detail::Exit(101)], 1),
            ("completed with a code (OpenCode words a command that ended with 1 so)", ToolState::Done, vec![output(), Detail::Exit(1)], 1),
            ("completed with a code that is 0", ToolState::Done, vec![Detail::Exit(0)], 0),
            ("stopped by the person", ToolState::Stopped, vec![output()], 0),
            ("stopped, with the code of the signal that did it", ToolState::Stopped, vec![Detail::Exit(143)], 0),
        ];
        for (name, state, details, failed) in cases {
            let mut tally = Tally::default();
            count_tool(&mut tally, &call("1", "execute", "cargo test", state, details));
            assert_eq!((tally.ran, tally.failed), (1, failed), "{name}");
        }
    }

    #[test]
    fn a_failed_edit_is_an_edit_that_failed_and_what_codex_does_to_a_child_is_not_more_failures() {
        let mut tally = Tally::default();
        count_tool(&mut tally, &call("1", "edit", "Edit src/a.rs", ToolState::Failed, vec![]));
        assert_eq!((tally.edited, tally.failed), (1, 1));
        let mut child = Tally::default();
        for title in ["Start subagent a", "Interact with subagent a", "Complete subagent a"] {
            count_tool(&mut child, &call("c", "subagent", title, ToolState::Failed, vec![]));
        }
        assert_eq!((child.agents, child.failed), (1, 1), "a child is one call that starts it; the words sent to it and its end are not more calls");
    }

    #[test]
    fn a_chat_turn_counts_the_calls_that_failed_in_it_and_not_those_of_the_turn_before() {
        let items = vec![
            user(),
            Item::Tool(call("1", "execute", "cargo build", ToolState::Failed, vec![])),
            user(),
            Item::Tool(call("2", "read", "Read src/lib.rs", ToolState::Done, vec![])),
            Item::Tool(call("3", "execute", "cargo test", ToolState::Failed, vec![Detail::Exit(101)])),
            Item::Tool(call("4", "execute", "rg nothing", ToolState::Done, vec![Detail::Exit(1)])),
            Item::Tool(call("5", "execute", "ls", ToolState::Done, vec![])),
        ];
        let tally = of_items(&items, false).tally;
        // Mended to the new fact (b1814): the `ls` that went well only looks, so the fold line counts it as the listing its row says it is (with the searches) and not as a
        // third run; the two commands that did not go well are the runs that failed, as their rows say.
        assert_eq!((tally.ran, tally.searched, tally.failed), (2, 1, 2), "two of the three commands of the last turn did not go well, and the third only looked");
    }

    // Cursor's way (fix7_thread_look): a failure is not drawn red. The line of a run does not count the calls that failed, though the tally does.
    #[test]
    fn the_fold_line_does_not_say_how_many_calls_failed_though_the_tally_counts_them() {
        let worked = || Some("Worked for 1s".to_string());
        // Mended to the new fact (b2488): the edit leads the words, and its size is the stat at their end.
        let line = "Worked for 1s \u{b7} edited 1 file, explored 1 file, ran 4 commands +1 -1";
        for failed in [0, 1, 3] {
            let turn = a_turn(failed);
            assert_eq!(fold_line(worked(), &turn), line, "{failed} failed: the same line as one in which none did");
            assert_eq!(turn.failed, failed, "and the number is kept");
        }
        assert_eq!(fold_line(None, &a_turn(2)), "Edited 1 file, explored 1 file, ran 4 commands +1 -1", "a line with no time says nothing of it either");
        let mut one = Tally::of_kinds(&["execute"]);
        one.failed = 1;
        assert_eq!(fold_line(worked(), &one), "Worked for 1s \u{b7} ran 1 command");
        let mut edits = Tally::default();
        edits.edit(&["a"], None);
        edits.failed = 1;
        assert_eq!(fold_line(None, &edits), "Edited 1 file");
    }

    #[test]
    fn a_turn_in_which_nothing_failed_has_the_line_it_always_had_to_the_letter() {
        let none = a_turn(0);
        assert_eq!(fold_line(Some("Worked for 1s".into()), &none), "Worked for 1s \u{b7} edited 1 file, explored 1 file, ran 4 commands +1 -1");
        assert_eq!(fold_line(None, &none), none.words());
        let thoughts = Tally::of_kinds(&["think", "think"]);
        assert_eq!(fold_line(Some("Worked for 12s".into()), &thoughts), "Worked for 12s");
        assert_eq!(fold_line(Some("Worked for 3s".into()), &Tally::default()), "Worked for 3s");
    }

    #[test]
    fn the_other_places_that_say_what_a_turn_did_keep_their_words_and_do_not_count_the_failures() {
        // The card of a finished agent (Sessions, the Board, a notification) is made of `words`, which is what the fold line was before.
        let tally = a_turn(2);
        assert_eq!(tally.words(), "Edited 1 file, explored 1 file, ran 4 commands +1 -1");
        let doing = Doing { tally, ..Doing::default() };
        let view = View { state: Some(AgentState::Done), doing: Some(&doing), message: None, quiet: Duration::ZERO };
        assert_eq!(view.card().head, "Done \u{b7} edited 1 file, explored 1 file, ran 4 commands +1 -1");
        assert_eq!(view.work().as_deref(), Some("Edited 1 file, explored 1 file, ran 4 commands +1 -1"));
    }

    #[test]
    fn the_count_of_failures_crosses_the_wire_only_when_there_is_one_and_an_older_sender_says_none() {
        let json = serde_json::to_string(&a_turn(0)).unwrap();
        assert!(!json.contains("failed"), "{json}");
        let json = serde_json::to_string(&a_turn(2)).unwrap();
        assert!(json.contains(r#""failed":2"#), "{json}");
        assert_eq!(serde_json::from_str::<Tally>(&json).unwrap().failed, 2);
        assert_eq!(serde_json::from_str::<Tally>(r#"{"ran":1}"#).unwrap().failed, 0);
    }

    /// Mended to the new fact (Cursor's thinking line): the last heading comes first and the seconds after it, as a single thought's line says them.
    #[test]
    fn thought_fold_line_says_the_last_heading_first_and_the_seconds_after_it() {
        assert_eq!(thought_fold_line(Some(4), Some("Mapping the loader")), "Mapping the loader 4s");
        assert_eq!(thought_fold_line(Some(4), None), "Thought 4s");
        assert_eq!(thought_fold_line(None, Some("Mapping the loader")), "Mapping the loader");
        assert_eq!(thought_fold_line(Some(0), Some("Mapping the loader")), "Mapping the loader");
        assert_eq!(thought_fold_line(Some(394), Some("  Mapping the loader ")), "Mapping the loader 6m 34s", "a heading is trimmed");
        assert_eq!(thought_fold_line(None, Some("   ")), "Thought", "a heading of blanks is none");
        assert_eq!(thought_fold_line(None, None), "Thought", "a time that is not known is not said to be short");
        assert_eq!(thought_fold_line(Some(0), None), "Thought briefly", "b4871: thoughts seen to end in under a second say so, as Cursor's thinking line does");
        assert_eq!(thought_fold_line(Some(0), Some("   ")), "Thought briefly");
    }

    fn user() -> Item {
        Item::User { text: "go".into(), queued: false, files: Vec::new() }
    }
}
