//! What the window and the session server say to each other, over a unix
//! socket.
//!
//! A frame is a kind byte, a little-endian length, and the payload. Control
//! messages are JSON: they are rare and easy to look at when something goes
//! wrong. What a program prints and what is typed travel as raw bytes with a
//! pane number in front, since that is where all the traffic is.

use serde::{Deserialize, Serialize};
use std::io::{self, Read};

/// What a program asks a window to do with the panes it shows, and what the window answers (`Request::Arrange`, `Reply::Arrange`).
mod arrange;
pub use arrange::{Arrange, Edge, Goes, Outcome, REFUSED, Resizing, Toward, ZoomTo};
mod automation;
pub use automation::{Automation, AutomationFields};

/// Bumped whenever the conversation changes, so that a window never talks to a
/// server that was started by another build.
pub const VERSION: u32 = 2;

/// A frame bigger than this is a bug or an attack, not a terminal.
const MAX_FRAME: usize = 512 << 20;
/// What is made room for at once when a frame says how long it is.
const READ_AHEAD: usize = 1 << 20;

const CONTROL: u8 = 0;
const INPUT: u8 = 1;
const OUTPUT: u8 = 2;
const SNAPSHOT: u8 = 3;

/// What a coding agent says it is doing in its pane. Said by the agent
/// itself (through a hook, or `cursio status`), which is better than guessing
/// from how long its output has been quiet.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    /// At work: nothing is wanted of the user.
    Working,
    /// Stopped for the user: a question, a permission.
    Waiting,
    /// Has done what it was asked, and is ready for the next thing.
    Done,
    /// Stopped because something went wrong.
    Error,
}

impl AgentState {
    pub fn word(self) -> &'static str {
        match self {
            AgentState::Working => "working",
            AgentState::Waiting => "waiting",
            AgentState::Done => "done",
            AgentState::Error => "error",
        }
    }

    /// What a person or a script would call it.
    pub fn parse(word: &str) -> Option<AgentState> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "working" | "busy" | "running" | "run" | "start" => AgentState::Working,
            "waiting" | "wait" | "input" | "ask" | "asking" | "blocked" => AgentState::Waiting,
            "done" | "idle" | "ready" | "finished" | "ok" => AgentState::Done,
            "error" | "failed" | "fail" | "failure" => AgentState::Error,
            _ => return None,
        })
    }
}

/// An agent's word on how it is, as the server keeps it for the pane.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PaneStatus {
    pub state: AgentState,
    /// What it asks, or what it did, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Counts the times the server was told: a second "done" is news too.
    #[serde(default)]
    pub serial: u64,
    /// What it was asked: the user's last words to it, kept for as long as it
    /// runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// What it did lately, a step or three, oldest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    /// What it is called, when it says: the program in the pane may be only
    /// the one that talks to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The helpers it started for this turn, running or lately done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subagents: Vec<Subagent>,
    /// The session it is in, as the agent knows it by: what it can be told to go back to. Kept for as long as the
    /// agent says anything, and said again with each word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// What it does, in typed words (`activity::Doing`: the step that is going on, what the turn has done so far, what it asks), made
    /// by the server where the hooks arrive. A server that is older says none; the window then says what it can of the state and
    /// of what was said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<crate::activity::Doing>,
}

/// A helper that an agent started to do a part of its work: the agent hands
/// it a task and goes on, or waits for it. Said by the agent (a hook, or
/// what it prints), and kept for the pane for the turn it is in.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Subagent {
    /// What the agent knows it by, which tells it from the others.
    pub id: String,
    /// What it is: `Explore`, `general-purpose`, a name that was given.
    pub name: String,
    /// What it was asked, when that is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// What it did last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    /// It has finished. It stays in sight until the next turn, for the user
    /// to see that it ran.
    #[serde(default)]
    pub done: bool,
}

/// What an agent says of one of its helpers.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct SubagentNote {
    pub id: String,
    pub name: Option<String>,
    pub task: Option<String>,
    pub activity: Option<String>,
    /// It has finished, or failed.
    pub done: bool,
}

/// How many helpers are kept for a pane: the agents that start a dozen in a
/// turn are not shown a dozen rows.
pub const MAX_SUBAGENTS: usize = 12;

/// The longest name, task and step of a helper that are kept.
const MAX_SUB_NAME: usize = 32;
const MAX_SUB_TASK: usize = 80;
const MAX_SUB_STEP: usize = 60;

/// What a helper's note changes in the list kept for the pane. A helper that
/// is not in it is added when the note is not its end: what ended is not
/// news, and one that ended after the turn it belonged to would come back to
/// life in the next.
pub fn note_subagent(list: &mut Vec<Subagent>, note: &SubagentNote) {
    let Some(id) = tidy(&note.id, 80) else {
        return;
    };
    let name = note.name.as_deref().and_then(|name| tidy(name, MAX_SUB_NAME));
    let task = note.task.as_deref().and_then(|task| tidy(task, MAX_SUB_TASK));
    let activity = note.activity.as_deref().and_then(|step| tidy(step, MAX_SUB_STEP));
    if let Some(sub) = list.iter_mut().find(|sub| sub.id == id) {
        if let Some(name) = name {
            sub.name = name;
        }
        if task.is_some() {
            sub.task = task;
        }
        if activity.is_some() {
            sub.activity = activity;
        }
        sub.done = note.done;
        return;
    }
    if note.done {
        return;
    }
    list.push(Subagent { id, name: name.unwrap_or_else(|| "subagent".to_string()), task, activity, done: false });
    while list.len() > MAX_SUBAGENTS {
        // What has finished goes first, and then what has run longest of what an agent says of its own subagents. A helper of Cursio (`pane-N`: the
        // server's note of a pane that its Manager started) stays while it is at work, so that the `N subagents` of the tile says how many are: they are
        // as many as `max_children` lets the Manager start, and with the cap on them a Manager with twenty at work was told to have twelve.
        let Some(at) = list
            .iter()
            .position(|sub| sub.done)
            .or_else(|| list.iter().position(|sub| !is_helper_pane(&sub.id)))
            .or_else(|| (list.len() > MAX_HELPER_NOTES).then_some(0))
        else {
            break;
        };
        list.remove(at);
    }
}

/// The most notes of helper panes that a list keeps when none has ended and no word of an agent's own subagents is left to make room. It is far above
/// any `max_children` a person sets, and it is there because any process in a pane may say a status: words made to look like helpers (`pane-1`, `pane-2` ...)
/// must not make the list, which is sent to every window with each status, grow without end.
const MAX_HELPER_NOTES: usize = 256;

/// Whether a note is the server's own, of a helper pane (`pane-N`), and not an agent's word of one of its subagents.
fn is_helper_pane(id: &str) -> bool {
    id.strip_prefix("pane-").is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The longest message kept: it is shown in a banner and a header.
pub const MAX_MESSAGE: usize = 160;

/// The longest name an agent gives itself.
pub const MAX_AGENT: usize = 40;

/// The longest task kept: it is shown on a card, and may wrap.
pub const MAX_TASK: usize = 240;

/// A character that sets a stretch of text to run the other way round, or apart from its line: the nine of "Trojan Source"
/// (CVE-2021-42574: the embeddings, the overrides, the isolates and their ends). The eye reads another line than the one that is
/// there, so text that somebody else wrote is shown without them: what an agent says of itself, a title, a notification
/// (`tabs::tidy` has always left them out of a tab's name). They are not control characters, so `char::is_control` misses them.
pub fn is_turning(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Whether `text` has a character that turns a line round (`is_turning`). Each of the nine is written with the byte `0xE2` first, so a text without that byte (the plain words of nearly every
/// answer) is cleared by one quick pass over its bytes and is not decoded at all: every event of a Thread asks, and the decoding was most of what an event cost.
pub fn has_turning(text: &str) -> bool {
    text.as_bytes().contains(&0xE2) && text.chars().any(is_turning)
}

/// `text` without the characters that turn a line round (`is_turning`): what somebody else wrote and a person is shown (an agent's command
/// in a card, an address, the label of a choice, what a web page says) reads from the left as it is, and is not more than that (CVE-2021-42574).
/// What has none of them is the same text, not a copy of it.
pub fn without_turning(text: &str) -> std::borrow::Cow<'_, str> {
    if has_turning(text) {
        std::borrow::Cow::Owned(text.chars().filter(|c| !is_turning(*c)).collect())
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// A character that shows nothing and is not a control character: the zero-width space, non-joiner and joiner, the two marks that say which way a
/// line runs when one is the first strong character on it (U+200E and U+200F: `is_turning` does not hold them, they turn no stretch of a line)
/// and the byte order mark. An agent's words may carry them (an error that began with U+200F set the whole footer of a failed turn to run from the
/// right, b781), and `tidy` keeps them in because they are not control characters. `without_unseen` takes them out where the words are an agent's
/// error (`error_line`).
pub fn is_unseen(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}')
}

/// `text` without the characters that show nothing (`is_unseen`). What has none of them is the same text, not a copy of it.
pub fn without_unseen(text: &str) -> std::borrow::Cow<'_, str> {
    if text.chars().any(is_unseen) {
        std::borrow::Cow::Owned(text.chars().filter(|c| !is_unseen(*c)).collect())
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// Text as it is kept: one line, without control characters or characters that turn it round, short.
pub fn tidy(text: &str, most: usize) -> Option<String> {
    let flat: String = text
        .chars()
        .filter(|c| !is_turning(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= most {
        return Some(flat);
    }
    let mut cut = crate::graphemes::head(&flat, most - 1).to_string();
    cut.push('\u{2026}');
    Some(cut)
}

/// A message as it is kept: one line, without control characters, short.
/// The longest name a pane is given.
pub const MAX_NAME: usize = 40;

/// A name for a pane: one short word or two, with nothing in it that could
/// not be typed on a command line, or that would be taken for a number (a
/// pane's number asks for the pane too).
pub fn tidy_name(name: &str) -> Option<String> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !is_turning(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let name = crate::fold::dashed(&name);
    let name = crate::graphemes::head(&name, MAX_NAME).to_string();
    (!name.is_empty() && name.parse::<u32>().is_err()).then_some(name)
}

/// What an agent calls itself, as it is kept: a few words.
pub fn tidy_name_of_agent(text: &str) -> Option<String> {
    tidy(text, MAX_AGENT)
}

pub fn tidy_message(text: &str) -> Option<String> {
    tidy(text, MAX_MESSAGE)
}

/// What an agent said it ended with, as it is kept (the message of a status that says it is done): the words of the answer and not its markup.
/// `tidy_message` makes ONE line of a text by joining its lines, which is right for what an agent asks or fails with but not for an answer:
/// one that began with a table was kept as `| File | Size | |---|---:| | a.md | ...`, and every place that shows the first line of an answer then
/// showed the markup, because the lines were gone before any of them could pass over a table, a fence or a rule (b717). The answer's lines
/// that say words (`facts::plain_lines`) are joined as the lines of any message are, and cut to the same length. An answer that says no words
/// (a table alone, code alone) has no message.
pub fn tidy_answer(text: &str) -> Option<String> {
    let mut words = String::new();
    for line in crate::facts::plain_lines(text) {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(&line);
        // What lies beyond what is kept is not read: an answer may be as long as a book.
        if words.chars().count() > MAX_MESSAGE {
            break;
        }
    }
    tidy(&words, MAX_MESSAGE)
}

/// The message of a status as it is kept, by what the status says: an agent that is done leaves the words of its answer (`tidy_answer`), a
/// failure is the agent's error as one plain line (the marks that show nothing and each escape sequence are gone, `without_unseen` and
/// `escapes::without_escapes`, as `error_line::plain` has it where the engine takes the failure in: a hook of an agent in a terminal says its
/// error here), and whatever else it says (a question, a step) is kept as it was said, in one line (`tidy_message`).
pub fn tidy_said(state: Option<AgentState>, text: &str) -> Option<String> {
    match state {
        Some(AgentState::Done) => tidy_answer(text),
        Some(AgentState::Error) => tidy_message(&without_unseen(&crate::escapes::without_escapes(text))),
        _ => tidy_message(text),
    }
}

/// What the user asked, as it is kept.
pub fn tidy_task(text: &str) -> Option<String> {
    tidy(text, MAX_TASK)
}

/// Starting a new pane.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Spawn {
    pub pane: u32,
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    pub cwd: Option<String>,
    /// Typed into the shell as soon as it is up: how an agent is started.
    pub input: Option<String>,
    pub scrollback: usize,
    /// Whether zsh is told to write each command to its history file as it is
    /// run. A window from before there was a choice does not say, and zsh was
    /// always told.
    #[serde(default = "always")]
    pub history_at_once: bool,
    /// Whether the shell is started so that it says where its prompts and commands are (see `shellint`). A window from before
    /// there was a choice does not say, and it is the way it is by default.
    #[serde(default = "always")]
    pub shell_integration: bool,
    /// Whether the program in the pane is started as a terminal that speaks the Tern Surface Protocol (see `tsp`).
    #[serde(default)]
    pub tsp: bool,
    /// The pane this one takes the place of, which ended with a server before this one: the lines it had on disk (see
    /// `scrollsave`) are shown above the new shell, once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revive: Option<u32>,
    /// The parent pane that spawned this one (when started while `CURSIO_PANE` is set or as a subagent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_pane: Option<u32>,
    /// The program and its words that the pane runs in place of the login shell (`terminal_command`, build104 t5): the first is a path from the root, as
    /// the window found it. A window from before there was one does not say, and the pane is the login shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<Vec<String>>,
}

impl Spawn {
    /// What the pane is asked to run in place of the login shell: a program that begins with a path from the root (nothing is left to a PATH to
    /// look up: the window looked), and never an empty list.
    pub fn program_to_run(&self) -> Option<&[String]> {
        self.program.as_deref().filter(|words| words.first().is_some_and(|first| std::path::Path::new(first).is_absolute()))
    }
}

fn always() -> bool {
    true
}

/// Panes that no window asked for are numbered from here, far above the
/// ones the windows count up from, so that the two never meet.
pub const LAUNCHED_FROM: u32 = 1 << 20;

/// Starting a pane for something that has no window to do it from (`cursio
/// spawn`, an automation): the server picks the pane's number, and every window that
/// is open is told of the pane that has appeared.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Launch {
    pub cwd: Option<String>,
    /// What the pane is called, to be asked for by that name.
    pub name: Option<String>,
    /// Typed into the shell as soon as it is up: how an agent is started.
    pub input: Option<String>,
    /// The parent pane that launched this one (when started while `CURSIO_PANE` is set or via `agent_start`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_pane: Option<u32>,
    /// An idempotence key: repeating the same key and command from the same parent returns the existing pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idem: Option<String>,
}

/// An agent that was not started in a pane of Cursio (in iTerm, in the terminal of an IDE, over ssh), as the server
/// tells the windows of it: what its hooks said last, and how long ago.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Elsewhere {
    /// What makes it one agent: its session when it said one, else where it runs.
    pub key: String,
    /// What it is called: `Claude Code`.
    pub agent: String,
    /// The app that holds its terminal: `iTerm`, `Cursor`, `ssh`.
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    pub state: AgentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    /// The session, as the agent knows it by: what `claude --resume` and `codex resume` are told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Changes when something of it that is to be seen does.
    #[serde(default)]
    pub serial: u64,
    /// How long it has been in this state, when this was said.
    #[serde(default)]
    pub for_secs: u64,
    /// How long it had been without a word, when this was said.
    #[serde(default)]
    pub quiet_ms: u64,
    /// At work and this long without a word, it is shown as quiet.
    #[serde(default)]
    pub stale_after_ms: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Request {
    /// `outside` is a window saying it wants to hear of the agents that run outside Cursio: a server that does not
    /// know the word does not mind it, and says nothing of them.
    ///
    /// `native` is a window that draws the document of a program that speaks the Tern Surface Protocol itself
    /// (`tsp::NATIVE`) and wants to be told it, with `Reply::Surface`: a server that does not know the word does not mind it
    /// and says nothing, and a window that does not say it is told nothing a build before could not read.
    ///
    /// `tabs` is a window that knows `Reply::TabShown` (a program asked it to look at a tab) and wants to be told it: a window or a
    /// command line of an older build cannot read the word, a word that cannot be read ends its conversation, and so it is not told.
    Hello {
        version: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        outside: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        native: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tabs: bool,
    },
    Spawn(Spawn),
    /// A new pane that no window asked for: answered with `Launched`.
    Launch(Launch),
    /// What is in a pane: its screen when `lines` is 0, and else that many
    /// of the last lines, with what has scrolled off. Answered with `Text`.
    /// With `marked`, the buttons on it are marked (see `menu::PICKED`); a
    /// server that does not know of it answers the plain text.
    Read {
        pane: u32,
        lines: usize,
        #[serde(default)]
        marked: bool,
    },
    /// Gives a pane a name, or takes it away.
    Rename { pane: u32, name: Option<String> },
    /// Says something to the program in a pane, as pasting does it; with
    /// `enter` it is ended with Return, a moment later.
    Say {
        pane: u32,
        text: String,
        enter: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        when_idle: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        force: bool,
    },
    /// Presses keys in a pane one after another, by their names (`enter`,
    /// `ctrl-c`, `down`): what the program receives depends on its modes.
    Keys {
        pane: u32,
        keys: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        when_idle: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        force: bool,
    },
    /// Start receiving a pane's output, beginning with its whole screen.
    /// A size of zero means "keep the pane as it is".
    Attach {
        pane: u32,
        cols: u16,
        rows: u16,
        cell_w: u16,
        cell_h: u16,
    },
    Detach { pane: u32 },
    Resize {
        pane: u32,
        cols: u16,
        rows: u16,
        cell_w: u16,
        cell_h: u16,
    },
    /// End a pane: its program gets a hang-up and the pane is forgotten.
    Close { pane: u32 },
    /// The window's colours, which programs may ask for. `dark` is the ground that the window is drawn on (`ground_is_dark` of the colours, b4939): a window that says it says by it that it reads `Reply::ProgramsFor`, which
    /// the server tells to such windows and to no other. A reader from before ignores the key (`Request` has no `deny_unknown_fields`), and a window from before says none.
    Palette {
        colors: Vec<[u8; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dark: Option<bool>,
    },
    List,
    /// An agent in a pane says how it is; no state is it saying it is not
    /// anything in particular any more.
    Status {
        pane: u32,
        state: Option<AgentState>,
        message: Option<String>,
        /// What it was asked, when it was told just now: a new turn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        /// One step it took, to be added to the ones the server keeps.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activity: Option<String>,
        /// What it is called, kept for as long as it says something.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        /// What it says of one of its helpers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<SubagentNote>,
        /// The session it is in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// What it did or asks, typed: a call that began or ended, a question, a request to be allowed (`activity::Note`). A server
        /// that does not know of it does not mind it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        act: Option<crate::activity::Note>,
        /// How many background tasks of the agent still run at the end of its turn (`hooks::Told::background`): said by an agent that keeps a roster of
        /// them, with its `Done`, so that its Manager is told it is done for now. A server that does not know of it does not mind it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        background: Option<u32>,
    },
    /// End the server and everything it runs.
    Shutdown,
    /// An agent that is in no pane of Cursio says how it is, through the hook its own settings have: answered with
    /// `Ok`. A server that does not know of it closes the connection, which the hook does not mind.
    Outside {
        /// What it is called.
        agent: String,
        /// What makes it one agent.
        key: String,
        /// No state is the end of its session.
        state: Option<AgentState>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activity: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        /// The app that holds its terminal.
        #[serde(default)]
        host: String,
        /// Its process, for the server to look for later: an agent that is killed says nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pid: Option<u32>,
    },
    /// Starts a schedule's run now, as if it were due. Answered with `Text` (what was started) or `Error`.
    RunSchedule { name: String },
    /// The runs the schedules of this computer did, from its history file: those that are news for the person (over and
    /// not read, or waiting on an answer) when `news`, else every one that is kept. Answered with `Runs`.
    Runs { news: bool },
    /// The person has read these runs: they are news no more. Answered with `Ok`.
    ReadRuns { ids: Vec<u64> },
    /// Diagnostic explanation of the signals contributing to a pane's current agent state (none: all panes).
    Explain {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waiting_from: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        waiting_on: Vec<u32>,
    },
    /// Terminate a pane and all descendant panes in its subtree cleanly.
    CloseSubtree { pane: u32 },
    /// Marks the agent in `pane` as a manager, or takes the mark away: it is the person's word that this agent leads the panes it
    /// started. The mark changes nothing about the pane but what is shown of it (a badge, and the feed of what its children do).
    /// Answered with `Ok`, and told to every window as `Manager`.
    Manager { pane: u32, on: bool },
    /// Asks for the feed of `pane`: what the panes it started did lately, newest first (the last `manager::FEED_KEPT` the server
    /// remembers, in memory only). Answered with `Feed`. A window that asks is also told each new line as it happens, for as long as it stays connected
    /// and `pane` is marked as a manager.
    Feed { pane: u32 },
    /// Puts `pane` under `parent` after the fact, as if `parent` had started it: the person dragged it onto a manager, or picked
    /// "Add to Manager". Refused for a circle (`parent` is under `pane`, or is `pane`), over `orchestration.max_depth`, and over
    /// `orchestration.max_children` (the helpers at work, which a pane that is not at work does not join, and past them the panes that
    /// `parent` keeps open, four times as many at most); the switch `orchestration.enabled` is not asked, for it says whether agents may
    /// start agents, and this is the person's own doing. Answered with `Ok` and told to every window as `Parent`; a refusal is answered
    /// with `Refused` (its words name the setting), and a pane that is not there with `Error`.
    Adopt { pane: u32, parent: u32 },
    /// Lists all discovered plugins and their current state. Answered with `Plugins`.
    PluginList,
    /// Enables or disables a plugin. Enabling from an agent pane (`from_pane = true`) is refused.
    PluginSetEnabled {
        #[serde(default)]
        id: String,
        #[serde(default)]
        enabled: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_pane: bool,
        /// The `pin` of the plugin in the list (`PluginSummary::pin`) that the person was shown when they said yes to turning it on: the host turns it on only while its folder is still that one, and says
        /// that the plugin changed since you looked at it otherwise, so that the window shows it again. None when the request turns a plugin off, and from a window or a command that does not say (an older
        /// Cursio's): the host then holds the yes as it always did. A server that does not read the key takes the request as it always did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reviewed: Option<String>,
    },
    /// Reloads an enabled, approved plugin. Answered with `Plugins` or `Error`.
    PluginReload {
        #[serde(default)]
        id: String,
    },
    /// Invokes a command declared by a running plugin. Answered with `Text` or `Error`.
    PluginRunCommand {
        #[serde(default)]
        id: String,
        #[serde(default)]
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
    },
    /// Sets a key in `[plugin.<id>]` and reloads or notifies the plugin. Answered with `Plugins` or `Error`.
    PluginSetting {
        #[serde(default)]
        id: String,
        #[serde(default)]
        key: String,
        #[serde(default)]
        value: serde_json::Value,
    },
    /// Lists the active MCP tools (`[[tools]]`) exported by enabled, `Running` plugins.
    /// Answered with `PluginTools`.
    PluginListTools,
    /// Invokes an MCP tool (`[[tools]]`) declared by a running plugin.
    /// Answered with `PluginToolResult` or `Error`.
    PluginTool {
        #[serde(default)]
        id: String,
        #[serde(default)]
        tool: String,
        #[serde(default)]
        arguments: serde_json::Value,
    },
    /// Invokes a CLI subcommand (`[[cli]]`) declared by a running plugin (`cursio plugin run <id> <name> [args...]`).
    /// Answered with `PluginCliResult` or `Error`.
    PluginCli {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// What the person did in a plugin's panel (a click, a key, an edit): the server tells the plugin `input { panel, input }`.
    /// Nothing is answered; the plugin answers with a new document, if it has one.
    PluginInput {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        panel: String,
        input: crate::tsp::Input,
    },
    /// A block of the chat in a language that a plugin declared (`[[fences]]`): the plugin is asked to draw `code`. Answered with
    /// `PluginFence` of the same `id`, which the window gave so that it can tell which block an answer is for.
    PluginFence {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        lang: String,
        #[serde(default)]
        code: String,
        #[serde(default)]
        id: u64,
    },
    /// Install a plugin from `source` (git URL, `owner/repo`, folder, or catalog name).
    PluginInstall {
        #[serde(default)]
        source: String,
        #[serde(default, rename = "ref", alias = "ref_", skip_serializing_if = "Option::is_none")]
        ref_: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        build: bool,
    },
    /// Snapshot, fetch, rebuild and reload a plugin (or `--all` when `id == "--all"`).
    PluginUpdate {
        #[serde(default)]
        id: String,
    },
    /// Restore the newest snapshot of a plugin (or clear its rollback banner when `id` starts with `"clear:"`).
    PluginRollback {
        #[serde(default)]
        id: String,
    },
    /// Check each installed plugin with a `source.json` against its remote (`git ls-remote`).
    PluginOutdated,
    /// `Open with <plugin>` on a file of the Files panel (`[[openers]]`): the plugin is asked to open `path` by the opener `opener`.
    /// Answered with `PluginOpened` for the same three words, whatever becomes of it. Only the path goes: the plugin reads the file.
    /// `pane` is the pane in front when the person chose it (the plugin is told it as it is for a command).
    PluginOpen {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        opener: String,
        #[serde(default)]
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
    },
    /// Starts several programs at once as one tab (`cursio tab new`). Answered with `TabOpened`, and told to every window.
    OpenTab(TabSpec),
    /// Asks every window to look at a tab that `OpenTab` started (`cursio tab go`). A window that its person allowed to goes to the
    /// tab; the others say, with a Go button, that a program opened it. Answered with `TabShown`, which is told to every window.
    ShowTab { tab: u32 },
    /// Ends one pane in place without ending the panes it started (`replace_pane`), moving its children, its parent link, its
    /// manager mark and its feed to `into` when given.
    ReplacePane { pane: u32, into: Option<u32> },
    /// Marks the pane `pane` as parked (`on`), or takes the mark away: its program runs on and the pane is in no tab of any window, a card in
    /// the pile. The server keeps the word so that a window that comes up later, or a second window, does not give the pane a tab of its own
    /// (`PaneInfo::parked`). Answered with `Ok`. Only a server that said `Welcome::park` can read it.
    Park { pane: u32, on: bool },
    /// Says that the pane `pane` floats over its tab in a window (`on`), or does not any more. The server keeps the word so that `cursio ps` and
    /// a window that comes up later can say it (`PaneInfo::floating`); it changes nothing about the pane. Answered with `Ok`. Only a server that
    /// said `float` in `Welcome::reads` can read it.
    Float { pane: u32, on: bool },
    /// Ends the shell of the pane `pane` the way closing a pane does and starts a fresh login shell in the folder the pane was in, as a pane of
    /// its own (a new number) that takes the old one's place, name, parent and helpers; the old screen and history are kept above a quiet
    /// mark. Answered with `Restarted`, and told to every window as `Appeared` for the new pane (`PaneInfo::restarted_from`) before `Gone` for the
    /// old one. A pane that runs an agent or a Thread is refused, in words. Only a server that said `restart` in `Welcome::reads` can read it.
    Restart { pane: u32 },
    /// Asks the windows to show a banner with these words (`cursio notify`): the server makes them plain and cuts them (`notify_verb::plain`),
    /// counts the pane's banners (5 in a minute, `notify_verb::Pace`) and tells the windows that know the word (`Hello::tabs`) as `Banner`; the
    /// window that has `pane` names its tab on the banner and a click goes to it. `pane` is none for a command that runs in no pane of Cursio.
    /// Answered with `Banner` (how many windows were told, or that the banner was dropped), or `Error` for a pane that is not there and for no words.
    /// Only a server that said `notify` in `Welcome::reads` can read it.
    Notify {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
    },
    /// An agent in the pane `pane` says at what level of effort its last turn ran (`cursio hook claude`: the `Stop` of Claude Code words it `effort.level`), or that the turn said none. The
    /// server keeps the word for the pane, as one short word of lower case letters or none, and tells every window that looks at the pane as `Ran`, each time and not only when the word changes:
    /// a report belongs to its turn, and the same word again is a later turn's. Answered with `Ok`; `Error` for a pane that is not there. A server of an earlier build does not know the word and
    /// refuses it, which a hook does not mind.
    Ran {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<String>,
    },
    /// Says when the helper in `pane` wakes the pane that started it (`cursio agent start --notify`, and the row of the helper in a window): `end`, as it always
    /// was, `stuck` or `off` (`WakeMode`). It lowers what a Manager is told and nothing else: the person's windows still see every end. Answered with `Ok`; `Error`
    /// for a pane that is not there, and for one that no pane started (nobody is woken by it). Only a server that said `wake_mode` in `Welcome::reads` can read it.
    WakeMode { pane: u32, mode: WakeMode },
    /// Takes a plugin away for good (`cursio plugin remove`, the Remove button of Settings -> Plugins): the host stops it, takes it out of the config
    /// and deletes its folder, its approval and what it kept. Refused from an agent pane (`from_pane`), as turning one on is. Answered with `Plugins`
    /// (the list without it) or `Error`. Only a server that said `plugin_remove` in `Welcome::reads` can read it.
    PluginRemove {
        #[serde(default)]
        id: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_pane: bool,
    },
    /// The person says `Done anyway` to the hold that a plugin that checks turns put on the end of the turn in `pane` (`Reply::TurnHold`): the Done that
    /// was kept is said now, once, and the turn counts done. It is the one way a hold is let go, besides the agent beginning a new turn: no plugin has a call
    /// that says it. Answered with `Ok`; `Error` for a pane that is not there and for one whose turn is not held.
    TurnRelease { pane: u32 },
    /// A window says that it is away (`away`: it is not the one the person is using, or it is hidden) or back, and by saying it once says that it reads `Reply::Attached`: the server tells
    /// that to the windows that have said this and to no other, since a window of an older build cannot read it. Not answered. Only a server that said `away` in `Welcome::reads` can read it.
    Away { away: bool },
    /// This window draws the questions that plugins ask (`ui.input`, `ui.pick`, b2918): from now on, and until the connection ends, the server asks it too (`Reply::PluginPrompt`). A window says it once
    /// after the welcome, and again when it has mended the connection (the server keeps the word with the connection). If a question is open when it says so, the server tells it that one. Only a server
    /// that said `plugin_prompts` in `Welcome::reads` can read it.
    PluginPrompts,
    /// The person's answer to the question `prompt` of a plugin, in a window that was asked it: what was typed, what was taken from the list, or that the question was closed (`PromptAnswer`). The first
    /// answer that reaches the server is the answer, and the windows are told to close the question (`Reply::PluginPromptClosed`); one that comes after is dropped. Only a server that said `plugin_prompts` in
    /// `Welcome::reads` can read it.
    PluginPromptAnswer { prompt: u64, answer: crate::plugin_proto::prompt::PromptAnswer },
    /// What the screen of `pane` looked like `ago_ms` milliseconds ago, built again from the tape that the server keeps of a pane that an agent is in (`cursio read PANE --at 10m`). Answered
    /// with `Text`; `Error` for a pane that is not there, one with no tape, and a time that the tape does not reach (it says how far back it goes). Only a server that said `read_at` in
    /// `Welcome::reads` can read it.
    ReadAt { pane: u32, ago_ms: u64 },
    /// A workflow run (`workflow_run`, b2778): an agent says where its job stands (`cursio workflow start|phase|done|fail|stop|resume`), a person or a command asks how runs stand
    /// (`status`, `list`), and a window says that it shows the runs (`Watch`): from then on, and until the connection ends, the server tells it the runs again whenever they change
    /// (`Reply::Workflow` with no `id`). `pane` is the pane that the command runs in, whose agent works the run; none is a person's own hand (a window, a command outside any pane),
    /// which names the run it means and may end or move any of them, and starts or takes up none. Answered with `Reply::Workflow` for the run the verb is about (or the list), `Error` for a refusal: the words of the refusal begin
    /// `refused:` when a rule held the command back. Only a server that said `workflow` in `Welcome::reads` can read it.
    Workflow { verb: WorkflowVerb, pane: Option<u32> },
    /// What the tape of `pane` holds and, with `ago_ms`, the screen as it stood that long ago as a picture that a window draws again (the bar under a pane that goes back). With no time it is how far back the tape
    /// reaches and when the program began to print after a quiet stretch. Always answered with `Tape`, which says in `said` what is the matter: an `Error` would reach the pane as a problem of its own. Only a server
    /// that said `tape_at` in `Welcome::reads` can read it.
    TapeAt {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ago_ms: Option<u64>,
    },
    /// A script listens (`cursio events`): from now on, and until the connection ends, the server tells this connection what happens in the panes, each thing as a `Reply::Event` (a pane that appeared or is
    /// gone, an agent whose state changed, a bell, a new title or folder, a program that ended). Answered with `Ok` once the connection is among the listeners; nothing is told of what happened before. Only a
    /// server that said `events` in `Welcome::reads` can read it. `panes` and `kinds` keep the news to those panes (by number) and those kinds; none named is every pane and the first seven kinds (`EventKind::ALL`),
    /// and the kinds that came after them (`EventKind::MORE`, told by a server that said `events_more`) only when they are named. A listener that names `gap` is told how many events it missed where its line was full, and
    /// is kept for half a minute of it; one that does not is closed at the first line that is full. Saying it again changes what the connection is told from then on.
    Events {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        panes: Vec<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<EventKind>,
    },
    /// A command line or a tool asks for panes to be arranged (`cursio pane split|focus|zoom|move|swap|resize|equalize|park|float`, `cursio tab rename|move|pin|unpin|reopen`): the layout is the windows', so the server offers the work to
    /// the windows that said `Arranges`, one at a time, and answers with `Arranged` (`windows: 0` where none is open that can: the command says so and ends 3) or `Error` with the words of the
    /// refusal, which begin `refused:` where a rule held it back (an agent may arrange only its own pane and the helpers it started). `from` is the pane the command runs in, and `agent` that it runs
    /// for an agent whatever its pane is (the MCP server says so). Only a server that said `arrange` in `Welcome::reads` can read it.
    Arrange {
        what: Arrange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        agent: bool,
    },
    /// This window can carry out `Reply::Arrange`: from now on, and until the connection ends, the server offers it work of that kind. A window says it once after the welcome, and again when it has
    /// mended the connection (the server keeps the word with the connection). Not answered. Only a server that said `arrange` in `Welcome::reads` can read it.
    Arranges,
    /// A window's answer to the work `ticket` that it was offered (`Reply::Arrange`). The first answer of the window that was offered it is the answer; one that comes late, or for a ticket that
    /// was not offered to the window, is dropped. Not answered. Only a server that said `arrange` in `Welcome::reads` can read it.
    ArrangeDone { ticket: u64, outcome: Outcome },
    /// A window closed the tab of `pane` and asks the server to keep the pane's program alive, in no window, for `secs` seconds instead of ending it
    /// (`closed_tab_keep_secs`): the pane stays exactly as it is (its program, its screen, the panes it started, its place under the pane that started it)
    /// and every window is told it `Appeared` with `PaneInfo::kept_secs` set, which a window that holds the pane answers by taking it out of its layout
    /// and one that does not hold it ignores. When the seconds are over, or the program has ended by itself, the server ends the pane as a close does (with
    /// the panes it started) and tells every window `Gone`. `secs` of 0 takes the pane back from the keeping (`Reopen Closed Tab`), as an `Attach` does:
    /// it is an ordinary pane again and every window is told it `Appeared` once more. A close that comes while it is kept ends it at once. Answered with
    /// `Ok`; `Error` for a pane that is not there. Only a server that said `keep` in `Welcome::reads` can read it.
    Keep { pane: u32, secs: u32 },
    /// An agent asks for an Automation to be made, changed or taken out (`cursio automation add|edit|remove`, the `automation_*` tools of `cursio mcp`). An agent never writes the config: the server judges the ask
    /// (who asks, whether that one may make this one, what it would start) and puts it to the person as a card in a window, and the file is written when the person says yes. A person's own command is answered
    /// `by_person` and writes the file itself. Answered with `Automation`, or `Error` with the words of the refusal, which begin `refused:` where a rule held it back. `from` is the pane the command runs in,
    /// and `agent` that it runs for an agent whatever its pane is (the MCP server says so). Only a server that said `automation` in `Welcome::reads` can read it.
    Automation {
        what: Automation,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        agent: bool,
    },
    /// This window can carry out the arranging verbs that came after the first seven (`Arrange::is_more`), as `Arranges` says it can the first seven: from now on, and until the connection ends, the
    /// server offers it those too. A window from before them never says it, so the server does not offer it a frame that it cannot read (it would end its link at it) and tells the caller that the window is
    /// older. A window says it once after the welcome, and again when it has mended the connection. Not answered. Only a server that said `arrange_more` in `Welcome::reads` can read it.
    ArrangesMore,
    /// A command line says that it reads `Reply::Queued` and how long, in seconds, it will wait for a place for a helper. From then on, and until the connection ends, a `Launch` of this connection that every place for
    /// helpers refuses (the cap of `orchestration.max_children`) is held by the server and not refused: it is told `Queued`, and the `Launch` is answered when a place is free, when the wait has gone on for `patience_secs` or
    /// when the connection is gone, whichever comes first. A command line that never says it is refused at once, as it was, and waits by itself. Not answered. Only a server that said `queued` in `Welcome::reads` can read it.
    Queues { patience_secs: u32 },
    /// A window says that it reads `Reply::Start` and how long, in seconds, it will wait for a place for a helper. From then on, and until the connection ends, a `Launch` of this connection that carries a key (`idem`) and
    /// names a Manager (`parent_pane`) is made or held by the server in a thread of its own, so that the connection goes on serving the window while a start waits (a wait on the connection itself would stop its typing for as
    /// long as the wait lasts), and it is told by its key, `Reply::Start`, and not answered with `Launched` or `Error`. One start of a connection is held at a time: a second that asks while one waits is made or refused at once.
    /// A `Launch` with no key or no Manager is answered as it always was. Not answered. Only a server that said `queued_apart` in `Welcome::reads` can read it.
    QueuesApart { patience_secs: u32 },
    /// This window can be told that the server is about to turn into another build (`Reply::Swap`): from now on, and until the connection ends, the server tells it first, so that it keeps what is typed meanwhile and
    /// looks for the server again. A window says it once after the welcome, and again when it has mended the connection (the server keeps the word with the connection). Not answered. Only a server that said `upgrade`
    /// in `Welcome::reads` can read it.
    UpgradeNews,
    /// The window of a build that is not the server's asks it to turn into that build in place (`server_swap`): the server runs the program at `binary` over itself, keeping its process, its panes and their programs, and
    /// the windows find it again within a moment. Answered, to the asker only, with `Reply::Swap(SwapNews::Off(why))` where it will not (nothing has changed then); where it will, every window that said `UpgradeNews` is told
    /// `SwapNews::Begins` and the connection ends. Only a server that said `upgrade` in `Welcome::reads` can read it, and only a server on a Unix: where a program cannot be put over a running one it is not said.
    Upgrade { binary: String },
    /// `Say`, held to what the agent in the pane has said: the server types the words only while the status that the pane has is the one numbered `said` (`PaneStatus::serial`), and says
    /// so with `Reply::Error` whose words begin with `SAID_MOVED` (nothing was typed) where it is another or the pane has none. The count is looked at where the server decides whether the
    /// words may be typed, in the same turn of the pane's lock, so an agent that speaks between a command's check and its typing cannot be typed to. A request of the same sender, power and
    /// typing rules as `Say` (a server reads it as the `Say` that it is), never held for idle. With an `intent` the words are typed once for it: the very same reply that is sent again, after a word back
    /// that was lost, is answered `Ok` and not typed a second time, and another reply of the very same words is another intent and is typed (`server_typed_once`). Only a server that said `input_if` in
    /// `Welcome::reads` can read it (and `input_once` for the `intent`), and a command asks first.
    SayIf {
        pane: u32,
        text: String,
        enter: bool,
        said: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        force: bool,
        /// Which reply this is: a number that the sender makes for each reply that a person gives, and sends again unchanged for as long as it is that same reply (a send that no word came back
        /// for). It is made of nothing that was typed, and the server keeps it with the pane and the count, and no words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intent: Option<u64>,
    },
    /// `Keys`, held to what the agent in the pane has said, as `SayIf` holds a `Say`: the keys of an answer are pressed only while the status of the pane is the one that it was picked on. With an `intent` they
    /// are pressed once for it, as the words of `SayIf` are typed.
    KeysIf {
        pane: u32,
        keys: Vec<String>,
        said: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        force: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intent: Option<u64>,
    },
}

/// What a `Request::Workflow` asks.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum WorkflowVerb {
    /// The agent begins a run: its title and, when it has said them, its phases (the first is at work at once).
    Start {
        title: String,
        #[serde(default)]
        phases: Vec<String>,
    },
    /// The run goes to the phase `to`, or to the next that waits when `to` is none; `id` none is the agent's own run that works.
    Phase {
        #[serde(default)]
        id: Option<u64>,
        #[serde(default)]
        to: Option<String>,
    },
    /// The run is done, with the words that the agent gives (`said`).
    Done {
        #[serde(default)]
        id: Option<u64>,
        #[serde(default)]
        said: Option<String>,
    },
    /// The run failed, with the words that the agent gives.
    Fail {
        #[serde(default)]
        id: Option<u64>,
        #[serde(default)]
        said: Option<String>,
    },
    /// The run is stopped: by its agent, or by the person (`pane` none).
    Stop {
        #[serde(default)]
        id: Option<u64>,
    },
    /// The agent takes up a run that a restart interrupted, or that was stopped or failed.
    Resume {
        #[serde(default)]
        id: Option<u64>,
    },
    /// How one run stands: the one named, else the newest of the agent (of any, for a person).
    Status {
        #[serde(default)]
        id: Option<u64>,
    },
    /// The newest runs: the agent's own, or all of them for a person.
    List,
    /// A window says that it shows the runs: it is told them now and whenever they change.
    Watch,
}

/// One phase of a run, as it is told.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WorkflowPhase {
    pub title: String,
    #[serde(default)]
    pub step: crate::workflow_run::Step,
}

/// A helper that a run's agent started while the run worked, as it is told.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WorkflowCall {
    /// Its pane in this server now: none once it is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
    #[serde(default)]
    pub name: String,
    /// The agent's name as the rail says it, or what it called itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The phase that was at work when it began: an index into `WorkflowRun::phases`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<u32>,
    /// How it ended; none while it works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<crate::lineage::End>,
    /// Its last words, in one line with the secrets taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// A workflow run, as a window or a command is told it (`Reply::Workflow`): the record of `workflow_run` and where its agent and its helpers are in this server now.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkflowRun {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub state: crate::workflow_run::State,
    /// The pane of the agent that works the run, in this server now: none where the agent is in no pane (a run that waits to be taken up again, or the agent was closed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
    #[serde(default)]
    pub phases: Vec<WorkflowPhase>,
    #[serde(default)]
    pub calls: Vec<WorkflowCall>,
    /// When it began and, once it is over, when it ended: seconds of the server's clock (`scrollsave::now`).
    #[serde(default)]
    pub began: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
    /// The words it ended with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// A request from the command line or a tool to start several programs at once as one tab.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct TabSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default)]
    pub panes: Vec<Launch>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idem: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f32>,
}

impl Request {
    /// Whether this is a request about plugins. A server from before plugins cannot read one and hangs up, so the window's
    /// session sends none unless the server said in its welcome that it hosts them (`Reply::Welcome::plugins`). A plugin
    /// request that a later slice adds is named here too.
    pub fn is_plugin(&self) -> bool {
        matches!(
            self,
            Request::PluginList
                | Request::PluginSetEnabled { .. }
                | Request::PluginReload { .. }
                | Request::PluginRunCommand { .. }
                | Request::PluginSetting { .. }
                | Request::PluginListTools
                | Request::PluginTool { .. }
                | Request::PluginCli { .. }
                | Request::PluginInput { .. }
                | Request::PluginFence { .. }
                | Request::PluginInstall { .. }
                | Request::PluginUpdate { .. }
                | Request::PluginRollback { .. }
                | Request::PluginOutdated
                | Request::PluginOpen { .. }
                | Request::PluginRemove { .. }
                | Request::PluginPrompts
                | Request::PluginPromptAnswer { .. }
        )
    }
}

impl Request {
    /// Whether only a server that said `Welcome::manager` can read this request. A server from before the managers fails to read it
    /// and hangs up on the connection, and a window that mends the connection and sends it again is in a loop: so the window sends it
    /// to no other server.
    pub fn needs_manager(&self) -> bool {
        matches!(self, Request::Manager { .. } | Request::Feed { .. } | Request::Adopt { .. })
    }

    /// Whether only a server that said `Welcome::park` can read this request: one from before parking hangs up on it, and the window would
    /// send it again once it had mended the link, so no other server is sent it.
    pub fn needs_park(&self) -> bool {
        matches!(self, Request::Park { .. })
    }

    /// The word that a server must have said in `Welcome::reads` before it is sent this request, for the requests that came after the first
    /// release: a server from before them hangs up on what it cannot read, and the window would send it again once it had mended the link.
    pub fn needs_read(&self) -> Option<&'static str> {
        match self {
            Request::Float { .. } => Some(READS_FLOAT),
            Request::Restart { .. } => Some(READS_RESTART),
            Request::Notify { .. } => Some(READS_NOTIFY),
            Request::WakeMode { .. } => Some(READS_WAKE_MODE),
            Request::PluginRemove { .. } => Some(READS_PLUGIN_REMOVE),
            Request::Away { .. } => Some(READS_AWAY),
            Request::PluginPrompts | Request::PluginPromptAnswer { .. } => Some(READS_PLUGIN_PROMPTS),
            Request::ReadAt { .. } => Some(READS_READ_AT),
            Request::Workflow { .. } => Some(READS_WORKFLOW),
            Request::TapeAt { .. } => Some(READS_TAPE_AT),
            Request::Events { .. } => Some(READS_EVENTS),
            Request::Arrange { .. } | Request::Arranges | Request::ArrangeDone { .. } => Some(READS_ARRANGE),
            Request::Keep { .. } => Some(READS_KEEP),
            Request::Automation { .. } => Some(READS_AUTOMATION),
            Request::ArrangesMore => Some(READS_ARRANGE_MORE),
            Request::Queues { .. } => Some(READS_QUEUED),
            Request::QueuesApart { .. } => Some(READS_QUEUED_APART),
            Request::UpgradeNews | Request::Upgrade { .. } => Some(READS_UPGRADE),
            // With an intent the request is read at its own word: a server that does not say it reads the request and drops the intent, and would carry the input out each time it came.
            Request::SayIf { intent: Some(_), .. } | Request::KeysIf { intent: Some(_), .. } => Some(READS_INPUT_ONCE),
            Request::SayIf { .. } | Request::KeysIf { .. } => Some(READS_INPUT_IF),
            _ => None,
        }
    }
}

/// What a server says it reads, in `Welcome::reads`, of the requests that came after the first release (`Request::needs_read`).
pub const READS_FLOAT: &str = "float";
/// A server that says this reads `Request::Restart`.
pub const READS_RESTART: &str = "restart";
/// A server that says this reads `Request::Notify` (`cursio notify`).
pub const READS_NOTIFY: &str = "notify";
/// A server that says this reads `Request::WakeMode` (`cursio agent start --notify`).
pub const READS_WAKE_MODE: &str = "wake_mode";
/// A server that says this reads `Request::PluginRemove` (`cursio plugin remove`).
pub const READS_PLUGIN_REMOVE: &str = "plugin_remove";
/// A server that says this reads `Request::Away` (a window that is away or back) and tells the windows that said it `Reply::Attached`.
pub const READS_AWAY: &str = "away";
/// A server that says this reads `Request::PluginPrompts` and `Request::PluginPromptAnswer`, and asks the windows that said the first the questions of plugins (b2918).
pub const READS_PLUGIN_PROMPTS: &str = "plugin_prompts";
/// A server that says this reads `Request::ReadAt` (`cursio read PANE --at 10m`, the screen of an agent's pane as it stood, from its tape).
pub const READS_READ_AT: &str = "read_at";
/// A server that says this reads `Request::Workflow` (`cursio workflow`, b2778) and tells the windows that said `Watch` the workflow runs.
pub const READS_WORKFLOW: &str = "workflow";
/// A server that says this reads `Request::TapeAt` (the bar under an agent's pane that goes back through its tape: how far the tape reaches, and the screen of a time as a picture).
pub const READS_TAPE_AT: &str = "tape_at";
/// A server that says this reads `Request::Events` (`cursio events`) and tells the connection that asked it `Reply::Event`.
pub const READS_EVENTS: &str = "events";
/// A server that says this reads `Request::Arrange`, `Request::Arranges` and `Request::ArrangeDone` (`cursio pane split|focus|zoom|move|swap|resize`, `cursio tab rename`): it offers the work to the windows that said
/// they can carry it out, and answers what they said.
pub const READS_ARRANGE: &str = "arrange";
/// A server that says this reads `Request::Keep` (a closed tab's programs stay alive for a while, and `Reopen Closed Tab` brings back the same ones).
pub const READS_KEEP: &str = "keep";
/// A server that says this reads `Request::Automation` (`cursio automation add|edit|remove` from an agent): it puts the ask to the person as a card and writes the config when the person says yes.
pub const READS_AUTOMATION: &str = "automation";
/// A server that says this reads the arranging verbs that came after the first seven (`Arrange::is_more`: `cursio pane equalize|park|float`, `cursio pane focus --next|--previous|--left|--right|--up|--down`, `cursio tab move|pin|unpin|reopen`),
/// and `Request::ArrangesMore`, with which a window says that it carries them out: a server offers them only to the windows that said it.
pub const READS_ARRANGE_MORE: &str = "arrange_more";
/// A server that says this tells a listener the kinds of event that came after the first seven (`EventKind::MORE`: a name, a parent, a Manager mark, a tab that opened) and the gap mark of a line that was full.
pub const READS_EVENTS_MORE: &str = "events_more";
/// A server that says this reads `Request::Queues`: a start that every place for helpers refuses is held by the server and told `Reply::Queued`, in the order the starts of one Manager asked, and not refused to be asked for again.
pub const READS_QUEUED: &str = "queued";
/// A server that says this reads `Request::QueuesApart`: a start of a window that every place for helpers refuses is held in a thread of the server's own and told `Reply::Start` by its key, not refused.
pub const READS_QUEUED_APART: &str = "queued_apart";
/// A server that says this reads `Request::Upgrade` and `Request::UpgradeNews`: it turns into the build of the window that asks, in place, with its panes and their programs where they were, and tells the windows that said
/// `UpgradeNews` when it does (`Reply::Swap`). A server of a Windows never says it, and one from before it hangs up on the words, so a window sends them to no other.
pub const READS_UPGRADE: &str = "upgrade";
/// A server that says this reads `Request::SayIf` and `Request::KeysIf`: typed words and the keys of an answer that are held to the status the agent had when they were written, looked at where the
/// server types them. One from before it hangs up on the words, so a command that holds input to a status sends them to no other, and types nothing where the server does not say it.
pub const READS_INPUT_IF: &str = "input_if";
/// A server that says this carries out the input of `Request::SayIf` and `Request::KeysIf` that has an `intent` once for it, and says `input_if` too. One that says only `input_if` reads the same request
/// and does not read the intent, so it would type the words or press the keys each time they came: a window sends an intent to no other, and sends again only what carries one.
pub const READS_INPUT_ONCE: &str = "input_once";
/// How the words of a refusal of `SayIf` and `KeysIf` begin where the agent has said something since: nothing was typed, and what was written was for the question before.
pub const SAID_MOVED: &str = "it asks something else now";

/// All of them: what a server of this build says.
pub fn reads() -> Vec<String> {
    vec![
        READS_FLOAT.to_string(),
        READS_RESTART.to_string(),
        READS_NOTIFY.to_string(),
        READS_WAKE_MODE.to_string(),
        READS_PLUGIN_REMOVE.to_string(),
        READS_AWAY.to_string(),
        READS_PLUGIN_PROMPTS.to_string(),
        READS_READ_AT.to_string(),
        READS_WORKFLOW.to_string(),
        READS_TAPE_AT.to_string(),
        READS_EVENTS.to_string(),
        READS_ARRANGE.to_string(),
        READS_KEEP.to_string(),
        READS_AUTOMATION.to_string(),
        READS_ARRANGE_MORE.to_string(),
        READS_EVENTS_MORE.to_string(),
        READS_QUEUED.to_string(),
        READS_QUEUED_APART.to_string(),
        #[cfg(unix)]
        READS_UPGRADE.to_string(),
        READS_INPUT_IF.to_string(),
        READS_INPUT_ONCE.to_string(),
    ]
}

/// Where the background of a palette is among the colours of `Request::Palette` (`TermPalette::indexed`).
pub const PALETTE_BACKGROUND: usize = 257;

/// Whether the ground that a palette is drawn on is dark: what a window says of itself with the palette it sends (`Request::Palette::dark`, b4939), and the ground that the programs' colours are told as (`Reply::ProgramsFor`).
/// None for colours that stop short of a background: a window that cannot say says nothing, and is told nothing.
pub fn ground_is_dark(colors: &[[u8; 3]]) -> Option<bool> {
    colors.get(PALETTE_BACKGROUND).copied().map(colour_is_dark)
}

/// Whether one colour is a dark one. The weights of Rec. 709 on the plain bytes, and the middle of the range as the line: the same for a window and for the palette that it is compared with.
pub fn colour_is_dark([red, green, blue]: [u8; 3]) -> bool {
    0.2126 * f32::from(red) + 0.7152 * f32::from(green) + 0.0722 * f32::from(blue) < 127.5
}

/// When a helper wakes the Manager that started it: what `cursio agent start --notify` says, and what the row of a helper in a window can change. A wake is the report
/// that the Manager's agent is given (it is typed to it, or starts a turn of it); the person sees the helper's end in the Thread, the roster and the Board either way.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WakeMode {
    /// At every end of a turn, and when it asks or fails: the way it always was.
    #[default]
    End,
    /// Only when it asks or fails, and when it has been quiet for a quarter of an hour: an end that went well is not told.
    Stuck,
    /// Never: the Manager is told nothing of it.
    Off,
}

impl WakeMode {
    /// The word of the command line and the tool: `end`, `stuck`, `off`.
    pub fn word(self) -> &'static str {
        match self {
            WakeMode::End => "end",
            WakeMode::Stuck => "stuck",
            WakeMode::Off => "off",
        }
    }

    /// The mode a word names, in any case and with the room round it that a typed word has.
    pub fn parse(word: &str) -> Option<WakeMode> {
        [WakeMode::End, WakeMode::Stuck, WakeMode::Off].into_iter().find(|mode| mode.word().eq_ignore_ascii_case(word.trim()))
    }

    /// Whether a helper that has come to `state` wakes its Manager in this mode. A helper at work wakes nobody; a quarter of an hour of silence (`server_quiet`) is asked
    /// for with `Working`, which only `off` refuses.
    pub fn wakes(self, state: AgentState) -> bool {
        match self {
            WakeMode::End => true,
            WakeMode::Stuck => state != AgentState::Done,
            WakeMode::Off => false,
        }
    }

    pub(crate) fn as_u8(self) -> u8 {
        self as u8
    }

    pub(crate) fn from_u8(byte: u8) -> WakeMode {
        match byte {
            1 => WakeMode::Stuck,
            2 => WakeMode::Off,
            _ => WakeMode::End,
        }
    }
}

/// Exact diagnostic signals contributing to a pane's current agent state (`cursio agent explain`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct PaneExplain {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_pane: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub child_panes: Vec<u32>,
    pub process: String,
    pub pid: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub child_pids: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<AgentState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_hook_event: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_hook_age_secs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_prompt_match: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ask: Option<String>,
    #[serde(default)]
    pub silence_secs: f64,
    /// For a Thread: the word of the stage it is in (`switch_timeline::Stage::word`), which is the last that the programs of the pane noted of its
    /// start or that the server heard it say (fix209), and how many seconds ago it came. None for a pane that is no Thread, or one whose Thread
    /// has said nothing of its start (an older `cursio acp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_stage_secs: Option<f64>,
}

/// Structured notification emitted to `parent_pane` when a child pane transitions to `Waiting` (`Needs Input`)
/// or finishes (`Done` / `Error`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SubagentWake {
    pub parent_pane: u32,
    pub child_pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_name: Option<String>,
    pub state: AgentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waited: bool,
    /// How many background tasks of the child still run, when this is its `Done`: it is done for now, and they will wake it. Zero for the usual `Done` and
    /// for every other state, which is also all that a server from before says, so a wake with no count is read as the plain one.
    #[serde(default, skip_serializing_if = "no_tasks")]
    pub background: u32,
}

/// Whether a count of background tasks is none, so that it is left out of what is sent.
fn no_tasks(count: &u32) -> bool {
    *count == 0
}

/// What became of a pane that another pane started, as a line of the manager's feed says it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FeedKind {
    /// The pane came up.
    Started,
    /// Its turn is over: it did what it was asked.
    Finished,
    /// It stopped for the person: a question, a permission.
    Waiting,
    /// It stopped because something went wrong.
    Failed,
    /// Its program ended, or the pane was closed.
    Ended,
}

/// One line of a manager's feed: what a pane that it started did, and when. The server keeps the last `manager::FEED_KEPT` for each
/// pane that started others, in memory (`manager::Ring`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct FeedEvent {
    /// Which line of the ring it is: a window that is told the same line twice (as news, and again in the ring it asked for) keeps it
    /// once. The newest has the highest.
    pub n: u64,
    pub pane: u32,
    /// What the pane was called then, if it had a name; the window says what it is called now when the pane is still there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub kind: FeedKind,
    /// How many seconds ago it happened when the server told it: two computers do not agree on the time, so no moment is told.
    pub ago: u64,
    /// For a pane that finished: how long its turn took, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<u64>,
    /// What it asked, or why it failed, redacted and cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// Returns all panes in the subtree rooted at `root` (`[root, ...descendants]`) in breadth-first order.
pub fn subtree_panes(root: u32, relations: &[(u32, Option<u32>)]) -> Vec<u32> {
    let mut order = vec![root];
    let mut cursor = 0;
    while cursor < order.len() {
        let current = order[cursor];
        cursor += 1;
        for &(pane, parent) in relations {
            if parent == Some(current) && !order.contains(&pane) {
                order.push(pane);
            }
        }
    }
    order
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PaneInfo {
    pub id: u32,
    pub pid: u32,
    pub cols: u16,
    pub rows: u16,
    pub scrollback: usize,
    /// What is in the foreground of the pane, and where.
    pub process: String,
    pub cwd: Option<String>,
    pub title: Option<String>,
    /// The exit code, once the program has ended.
    pub exited: Option<i32>,
    /// What an agent in it said last, while it is still the program there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PaneStatus>,
    /// What it was named, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The TCP ports that its programs listen on, sorted (see `procinfo::listening_ports`). A server from before they
    /// were told says none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<u16>,
    /// The pane that started this one (`CURSIO_PANE` or `agent_start`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// The child panes started by this one, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<u32>,
    /// The person marked the agent in this pane as a manager (`Request::Manager`). A server from before says none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manager: bool,
    /// Which tab group (`OpenTab`) this pane belongs to, while that group is alive on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<u32>,
    /// The pane is parked (`Request::Park`): it is in no tab of any window. A server from before parking says none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parked: bool,
    /// The id of the mode that the Thread in this pane says it is in now, as the server heard it in the Thread's `settings` frame (`plan`,
    /// `acceptEdits`): none until the Thread says one, where its agent has no mode, and once the Thread is over. A server from before says none, and
    /// a reader from before ignores the key (`PaneInfo` has no `deny_unknown_fields`). The command line judges a helper's power against it where the
    /// server cannot (`worktree new --agent` and `--machine`: `control::power_verdict_among`, build76).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// A window floats the pane over its tab (`Request::Float`): it is a picture in picture there and no tile of the split. A server from before
    /// says none, and a reader from before ignores the key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub floating: bool,
    /// The pane began as the restart of this one (`Request::Restart`): it is told once, in the `Appeared` that comes just before the `Gone` of the old
    /// pane, so that a window puts it where the old one stood. A pane that is listed afterwards says none. A server from before says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restarted_from: Option<u32>,
    /// How many whole seconds ago the program in the pane last told the server how it stands in its own voice (a hook, or a report on the
    /// terminal's own channel), while a word of it stands: none when it has not, when the word that stands was made from the screen or is a
    /// helper's note (`PaneInner::heard_ago`). The Agents page says it (`Heard 2m ago`). A server from before says none, and a reader from
    /// before ignores the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_secs: Option<u64>,
    /// When this helper wakes the pane that started it, where that is not every end (`Request::WakeMode`): none is `end`. A server from before says none, and a
    /// reader from before ignores the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_mode: Option<WakeMode>,
    /// The server made this pane to run a Thread: it holds the Thread's key (`Pane::chat`), and the Thread has not said that it is over. The command line asks it
    /// where it must tell a Thread from a program in its own screen (`agent start --prompt` and `agent prompt` wait for a Thread's ready line, which a screen does not
    /// print) and used to guess from the name of the program in front, `cursio` or the build that a Computer's link points at. A server from before says false, and the name
    /// is the guess then; a reader from before ignores the key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thread: bool,
    /// The pane's tab was closed in a window and the server keeps its program alive, in no window, for this many more whole seconds (`Request::Keep`): no tab of any window shows
    /// it, and a window that comes up does not give it a tab. 0 only in the news that a pane was taken back from the keeping (`Appeared`): the pane is not new, and no window gives it a
    /// tab for that. None for every other pane, and for a server from before; a reader from before ignores the key and takes a kept pane for a stray, as it takes any pane that no
    /// tab shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_secs: Option<u32>,
    /// The panes that this one took the place of (`Request::ReplacePane`, a restart), the oldest first and only the last few: a Thread where a shell stood, the other
    /// screen of an agent. A window that comes up to a layout that was written before the change names a pane that the server has ended, and takes the place of that pane
    /// for the one that is here now (`config::mend::replaced_by`) instead of showing the new one as a stray at the end of the row. Left out of the line for a pane that replaced
    /// nothing, and so for a server from before; a reader from before ignores the key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced: Vec<u32>,
}

/// What a test says of a pane when it is not what the test is about: a shell with the process id 1, 80 by 24 with a scrollback of 100,
/// and nothing else (no folder, title, status, name, ports, parent, children, tab; not a manager; not exited). A test names only what it
/// cares about, as `PaneInfo { process: "cursio".into(), ..pane_info_for_test(7) }`, and a field that `PaneInfo` gains is said here once
/// and not in each literal. The values are the ones that most of the literals of the tests gave (b91 counted them).
#[cfg(test)]
pub(crate) fn pane_info_for_test(id: u32) -> PaneInfo {
    PaneInfo { pid: 1, cols: 80, rows: 24, scrollback: 100, process: "zsh".into(), ..PaneInfo::bare(id) }
}

impl PaneInfo {
    /// A pane with nothing told of it but its number: no process id, no size, no program, no folder, title, status, name, ports, parent, children or tab; not a manager, parked, floating,
    /// a Thread or kept; not exited. What a window that holds a pane starts from when it says the pane to itself again (`workspace::closed_kept`), with `..PaneInfo::bare(id)`.
    pub fn bare(id: u32) -> PaneInfo {
        PaneInfo {
            id,
            pid: 0,
            cols: 0,
            rows: 0,
            scrollback: 0,
            process: String::new(),
            cwd: None,
            title: None,
            exited: None,
            status: None,
            name: None,
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
            parked: false,
            mode: None,
            floating: false,
            restarted_from: None,
            heard_secs: None,
            wake_mode: None,
            thread: false,
            kept_secs: None,
            replaced: Vec::new(),
        }
    }
}

/// What a card says of a helper whose Worktree changed the same file as another helper's: the other's name and the first path they both changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SameFile {
    pub name: String,
    pub path: String,
}

/// A helper of a Manager that is over, as the Board shows it under the Manager's card (`Reply::Info::closed`, kept by the server in
/// `lineage.json`): who it was, how it ended and, when its agent can be resumed, the line that brings it back. Nothing here is a pane: the
/// pane is gone, and what is kept is what a restart does not take (`lineage`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// The entry's own number in the file, never used again: the row is known by it, and so is the way back that is taken.
    pub id: u64,
    /// What the helper was called: empty when it had no name.
    #[serde(default)]
    pub name: String,
    /// The agent's name as the rail says it (`Claude Code`), or what the helper called itself when no card knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// How it ended.
    pub how: crate::lineage::End,
    /// When, in seconds of the server's clock (`scrollsave::now`): the window counts how long ago from its own clock and this one's reading of
    /// the same moment (`Closed::ago`), so a window on another computer does not trust the two clocks to agree.
    pub at: u64,
    /// What the server's clock said when it told this: the second end of `at`.
    pub told_at: u64,
    /// Its last words, in one line of at most 160 letters, with the secrets taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The folder it worked in, where it is brought back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// What brings it back when typed in a shell, with its Return (`Launch::input`); none when it cannot come back, and then `no_way` says
    /// why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_way: Option<crate::lineage::NoWay>,
}

impl Closed {
    /// How many seconds ago it ended, by the server's own two readings of its clock (never negative).
    pub fn ago(&self) -> u64 {
        self.told_at.saturating_sub(self.at)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Reply {
    Welcome {
        version: u32,
        server_id: u64,
        pid: u32,
        panes: Vec<PaneInfo>,
        /// The server gives the panes that run a chat a key of their own (see `chat::Token`), and says it in `Info`. A server
        /// from before them does not say so, and a window that finds none knows that no chat is to be heard from its panes.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        chat_tokens: bool,
        /// Active `(child_pane, parent_pane)` relationships known to the server at greeting time.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        parent_panes: Vec<(u32, u32)>,
        /// The server hosts plugins: it reads every `Plugin...` request and says `Plugins` and `PluginToast`. A server from
        /// before them does not say so, and it hangs up on a request it cannot read, so a window sends no plugin request
        /// (and shows no plugin) unless this is true.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        plugins: bool,
        /// The server reads `Request::Manager`, `Request::Feed` and `Request::Adopt`. One from before them cannot read such a request
        /// and hangs up on the connection that sent it, which a window then mends and sends it again; so a server that does not say
        /// this one is never sent them (the person is told, where the control is, to start the server again).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        manager: bool,
        /// The hardware and IPv4 broadcast address of the server's main network interface, for Wake-on-LAN.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wake: Option<crate::wake::WakeInfo>,
        /// The server reads `Request::Park`. One from before parking cannot read it and hangs up on the connection that sent it, which a
        /// window then mends and sends it again; so a server that does not say this one is never sent it (the pane is parked in the window
        /// only, and saved in its layout).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        park: bool,
        /// The words of the requests that came after the first release and that this server reads (`Request::needs_read`: `float`). A server from
        /// before them says none, and it hangs up on a request that it cannot read, so a window sends none that is not said here.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        reads: Vec<String>,
        /// The build of this server (`CURSIO_BUILD`: the commit it was made from). An update leaves the server and its panes running, so a new window meets the server of the
        /// build before it, and this is how it can tell which one it has met: where the server reads `upgrade` (`reads`) the window asks it to turn into its own build in place
        /// (`Request::Upgrade`), and where it does not, this is how the row of About says that it is another one. The ids have no order: they say the same or another, never which
        /// is newer. A server from before this word says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<String>,
    },
    Panes(Vec<PaneInfo>),
    Info {
        pane: u32,
        process: String,
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<PaneStatus>,
        /// The ports its programs listen on now.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ports: Vec<u16>,
        /// The key of the pane, when it was started to run a chat: what a window takes a conversation by. It goes to the
        /// windows over this connection only, and to no list or report.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat: Option<crate::chat::Token>,
        /// The pid of the pane's own program, which `PaneInfo` says too but only for the panes that were there when a
        /// window connected: the window learns it here for a pane that it made. A server from before says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pid: Option<u32>,
        /// The pane that began this one (`Launch.parent_pane`, `Spawn.parent_pane`), told at the first look at it, which is
        /// before the server has any wake to send for it. A server from before says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<u32>,
        /// The whole minutes that the pane, a helper at work, has shown nothing, from the limit of 15 (`server_quiet`): what a card says in place
        /// of the state's word. None for a pane that is not quiet, and from a server from before, which never said it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quiet: Option<u64>,
        /// The helper's Worktree changed a file that another helper's Worktree of the same Manager changed too (`server_overlap`): who the other
        /// is and the first path, for what a card says (`Same file as NAME`). It is a field of its own and not a second thing in `quiet`, because a
        /// window from before reads `quiet` as a number and would not read the pane at all: with its own key it is one that such a window passes
        /// over. None for a helper that clashes with none, and from a server from before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        same_file: Option<SameFile>,
        /// The helpers of this pane, a Manager, that are over, newest end first and at most 50 (`server_lineage`, `lineage.json`): the Board shows
        /// them under its card with a way back. Empty for a pane that is no Manager, for one that has none, and from a server from before. It
        /// is a field of its own so that a window from before passes over it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        closed: Vec<Closed>,
        /// Whether the program in the pane waits for a password: its echo is off while the line is still read as a line, which is what `sudo`,
        /// `ssh` and `read -s` do (`pty::waits_for_a_password`, found by `watch_panes`). Secure Keyboard Entry follows it. A field of its own,
        /// the last, and not said while false: a window from before passes over it and a server from before never says it, so each is
        /// read as no password (`wire` pins both ways).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        password: bool,
        /// When this pane, a helper, wakes the pane that started it, where that is not every end (`Request::WakeMode`): `stuck` or `off`. A field of its own and
        /// not said for `end`, so that a window from before passes over it and a server from before never says it: each is read as `end`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wake_mode: Option<WakeMode>,
        /// Which program is in front of the pane, as a number that is another each time another program takes the front and the same for as long as one stays: the server tells one program
        /// from another by what a name cannot say (the group it leads and the moment it began, `server_front`), so a program that took the front of one of the same name, begun at once
        /// after it with no shell between and no mark of its line, is another to a window that compares the numbers. It is the number alone: nothing of the program is said. None before the
        /// server has looked, and from a server from before, which never says it: a window then tells a program by its name and by the lines that the shell marks as over. A window from before
        /// passes over it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        front: Option<u32>,
    },
    /// The Ask dialog that the program in a pane has open over the Tern Surface Protocol, or that it has none now.
    Ask { pane: u32, ask: Option<crate::tsp::Ask> },
    Exited { pane: u32, code: i32 },
    Error { pane: Option<u32>, message: String },
    /// What was asked was done: the answer to a request that has no other.
    Ok,
    /// The answer to `Launch`.
    Launched { pane: u32 },
    /// The answer to `Read`.
    Text { pane: u32, text: String },
    /// A pane that no window asked for has started: told to every window.
    Appeared(PaneInfo),
    /// A pane was given a name, or lost it: told to every window.
    Named { pane: u32, name: Option<String> },
    /// A pane was closed: told to every window.
    Gone { pane: u32 },
    /// The agents that run outside Cursio, all of them as they are now: told to the windows that said they want to
    /// hear of them, when it changes, and once when they join.
    Elsewhere(Vec<Elsewhere>),
    /// The answer to `Runs`: the runs, oldest first.
    Runs(Vec<crate::runs::Run>),
    /// The answer to `Explain`.
    Explained(Vec<PaneExplain>),
    /// Emitted when a child pane transitions to `Waiting` (Needs Input) or finishes (`Done` / `Error`).
    SubagentWake(SubagentWake),
    /// Records or clears the parent pane for `pane`.
    Parent {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<u32>,
    },
    /// What became of the document that the program in `pane` describes (`tsp::Native`): told only to a window that said
    /// `native` in its greeting, first as a snapshot, then change by change.
    Surface { pane: u32, news: crate::tsp::Native },
    /// A start that the caps of `orchestration` refused, told to every window: `parent` is the pane that asked for it, `message` the
    /// server's own words. The row of that pane says it, so that nobody has to find it in what the agent printed. Like `Parent` it
    /// is told to all, and a window of an older build cannot read it.
    Refused { parent: u32, message: String },
    /// The agent in `pane` was marked as a manager, or the mark was taken away (`Request::Manager`): told to every window, so that
    /// all of them show the badge and the feed. Like `Parent` it is told to all, and a window of an older build cannot read it.
    Manager { pane: u32, on: bool },
    /// The feed of `pane`, newest first: all the server remembers of the panes it started (the answer to `Request::Feed`), or the one
    /// new line of a pane that is marked as a manager. Told only to a window that asked for a feed, so a window of an older build,
    /// which never does, is never told it.
    Feed { pane: u32, events: Vec<FeedEvent> },
    /// The discovered plugins and their current state: sent after `Welcome`, on every change, and on `PluginList`.
    Plugins {
        #[serde(default)]
        plugins: Vec<crate::plugin_proto::PluginSummary>,
    },
    /// A toast notification emitted by a running plugin (`ui.toast`).
    PluginToast {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        level: String,
        #[serde(default)]
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<String>,
        /// A button on the message: a label and a command of the plugin. A server from before it never says one, and a window from before it does not read it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action: Option<crate::plugin_proto::ToastAction>,
    },
    /// The active MCP tools (`[[tools]]`) exported by enabled, `Running` plugins.
    PluginTools {
        #[serde(default)]
        tools: Vec<crate::plugin_proto::PluginListedTool>,
    },
    /// The result of a `PluginTool` call (`[[tools]]`).
    PluginToolResult {
        #[serde(default)]
        content: Vec<crate::plugin_proto::ToolContentBlock>,
        #[serde(default)]
        is_error: bool,
    },
    /// The result of a `PluginCli` call (`[[cli]]`).
    PluginCliResult {
        #[serde(default)]
        stdout: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stderr: Option<String>,
        #[serde(default)]
        code: i32,
    },
    /// What one of a plugin's panels now holds, as news of its document (`tsp::Native`, a whole snapshot): told to every window,
    /// and to a window that joins later with what the server kept. A snapshot with no surface says the panel is closed.
    PluginSurface {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        panel: String,
        news: crate::tsp::Native,
    },
    /// The answer to `PluginFence`: the document to draw in the block, or why there is none.
    PluginFence {
        #[serde(default)]
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doc: Option<crate::tsp::Native>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Non-blocking progress or completion of `PluginInstall`, `PluginUpdate`, `PluginRollback`, or `PluginOutdated`.
    PluginProgress {
        #[serde(default)]
        what: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        done: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        error: bool,
    },
    /// The answer to `PluginOpen`: the document that the plugin drew of the file, or why there is none (its words begin with a small
    /// word that says why, as an error of a command's do: `timeout: ...`).
    PluginOpened {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        opener: String,
        #[serde(default)]
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doc: Option<crate::tsp::Native>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// A plugin put words on the composer line of the chat in `pane` (`ui.compose.insert`), told to every window: the one that has
    /// the chat adds them to what is written there, on a new line. They are never sent.
    PluginCompose {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        pane: u32,
        #[serde(default)]
        text: String,
    },
    /// A tab of several panes started by `OpenTab`, answered to the caller and told to every window.
    TabOpened {
        #[serde(default)]
        tab: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default)]
        panes: Vec<PaneInfo>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layout: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ratio: Option<f32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        focus: bool,
    },
    /// A tab that a program asked the windows to look at (`ShowTab`): answered to the caller and told to the windows that said in their
    /// greeting that they know it (`Hello::tabs`), which look at the tab that has these panes. What a window does with it is its own
    /// person's word (`agents_may_focus`), not the server's. `windows` is said to the caller only: how many windows were told, which is
    /// none when no window is open or all of them are of a build that does not know the word.
    TabShown {
        #[serde(default)]
        tab: u32,
        #[serde(default)]
        panes: Vec<u32>,
        #[serde(default)]
        windows: u32,
    },
    /// The answer to `Restart`: the shell of `pane` was ended and `into` is the pane that took its place. Said to the caller only; every window is
    /// told of the new pane as `Appeared` (with `restarted_from`) and of the end of the old one as `Gone`, in that order, before this.
    Restarted { pane: u32, into: u32 },
    /// A banner that a program asked the windows for (`Notify`): told to the windows that said in their greeting that they know the word
    /// (`Hello::tabs`), each of which shows it if it has `pane` (or, for a banner of no pane, says it as the window that is away says a
    /// plugin's message), and answered to the caller. `title` and `text` are what the server made of the words (plain, cut), `windows` and
    /// `dropped` are said to the caller only: how many windows were told (none when no window is open or all are of a build that does not
    /// know the word), and that the pane had already asked for 5 banners in the last minute, so this one was NOT told to any window.
    Banner {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default)]
        text: String,
        #[serde(default)]
        windows: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dropped: bool,
        /// The words are for the Thread of `pane` as well: the window that has it puts them there as a plain note that stays (what became of an Automation that an agent asked for), besides saying them as a banner. A window of an
        /// older build does not read this and says the banner alone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        noted: bool,
    },
    /// The level of effort that the agent in the pane says its last turn ran at, or none where it says none (`Request::Ran`): told to a window when it attaches (if the pane has one) and every
    /// time the agent says it. The window keeps it with the pick that the Thread has at that moment, for a pick made later is no verdict on a turn that ran before it.
    Ran {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<String>,
    },
    /// A plugin that checks turns holds the end of the turn in `pane` (`hold`), or the hold is gone (none): told to every window, which says it under the
    /// last row of the Thread, and told again to a window that joins. The pane itself says it as it says any wait: `Needs you`, with `Held by <plugin>: <reason>`.
    TurnHold {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hold: Option<TurnHold>,
    },
    /// A plugin filled a place of the window (`ui.place.set`), or took what it put there away (no `chip`): told to every window, and told again to a window that joins. Like `TurnHold` it
    /// is told to all, and a window of an older build cannot read it (the case of `Parent` and of `PluginCompose` too).
    PluginPlace {
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        place: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chip: Option<crate::plugin_proto::PlaceChip>,
    },
    /// Who else is attached to this server (`Request::Away`): how many OTHER windows there are (`others`), how many of those said that they are away (`away`), and how long the one that has
    /// been away the longest has been, in milliseconds as of the moment of telling (`away_for_ms`; a length and not a time of day, so that two computers whose clocks differ agree). Told
    /// to each window that has said `Away`, with its own count, when that window says it and whenever another window comes, goes, or says it is away or back; never to a window that has not.
    Attached {
        #[serde(default)]
        others: u32,
        #[serde(default)]
        away: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        away_for_ms: Option<u64>,
    },
    /// The ground that the programs of this server chose their colours for, dark or not (b4939): the ground of the window that sent the palette last (`Request::Palette`). Told to each window that said its own ground with its
    /// palette, when it says it for the first time and whenever the ground changes; never to a window that has not, since one of an older build cannot read it. A window whose own ground is the other raises the contrast of the text of its
    /// terminals until its person uses one.
    ProgramsFor {
        #[serde(default)]
        dark: bool,
    },
    /// A plugin asks the person (`ui.input`, `ui.pick`, b2918): the question `prompt`, to be drawn in the one search. Unlike the replies above it is told only to a window that said
    /// `Request::PluginPrompts`, so a window of an older build is never sent what it cannot read. The window answers with `Request::PluginPromptAnswer` for the same `prompt`.
    PluginPrompt {
        #[serde(default)]
        prompt: u64,
        #[serde(default)]
        plugin: String,
        #[serde(default)]
        spec: crate::plugin_proto::prompt::PromptSpec,
    },
    /// The question `prompt` is over, answered in another window or timed out or gone with its plugin: the window that shows it closes it with no answer. Told to the windows that were told the question.
    PluginPromptClosed {
        #[serde(default)]
        prompt: u64,
    },
    /// Workflow runs (`Request::Workflow`, b2778). As the answer to a command it carries the run that the command is about (`id`) or the list; with no `id` it is the news that a
    /// window which said `Watch` is told whenever the runs change, and it holds every run that is open and the ones that ended in the last day, newest first. `now` is the server's
    /// clock when it was told (`scrollsave::now`), so that a window on another computer does not trust the two clocks to agree.
    Workflow {
        #[serde(default)]
        runs: Vec<WorkflowRun>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
        #[serde(default)]
        now: u64,
    },
    /// The answer to `TapeAt`: how far back the tape of `pane` reaches in milliseconds (none where it holds nothing), how long before now the program began to print after a quiet stretch (newest first; told only to a
    /// question with no time), the screen of the time that was asked for, or in `said` why there is none to give, in the server's words.
    Tape {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reach_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        bursts: Vec<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moment: Option<Moment>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// One thing that happened in a pane, told to a connection that said `Events` and to no other (`server_events`). It is news and the answer to nothing.
    Event(PaneEvent),
    /// Work for a window that said `Request::Arranges`: carry out `what` and answer `Request::ArrangeDone` with the same `ticket`. For a split the window is first asked whether its tab has room
    /// (`new` none), and the window that said yes is then given the pane that was started (`new` some, no answer wanted): every other window is told `Appeared` as it is of any pane.
    Arrange {
        #[serde(default)]
        ticket: u64,
        what: Arrange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new: Option<PaneInfo>,
    },
    /// The answer to `Request::Arrange`, to the caller only: how many windows carried the work out (none where no window that can is open: a server that runs alone has no layout to arrange), the pane that
    /// it made or is about (a split's new pane), and what the window said of it.
    Arranged {
        #[serde(default)]
        windows: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// The answer to `Request::Automation`, to the caller only: `by_person` says that the caller is no agent and nothing was asked (its command line writes the config itself), else the person was asked and `said` is what the
    /// agent is told of it.
    Automation {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_person: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        said: String,
    },
    /// News for a connection that said `Request::Queues`, about the `Launch` that it made and that is held: every place for helpers under the Manager `parent` is taken, so the start waits in the server. `ahead` is how many
    /// starts of that Manager asked before this one and still wait, and `working` how many helpers are at work (none where the server cannot say). It is told when the start begins to wait, again whenever `ahead` changes and
    /// each minute; the answer to the `Launch` itself (`Launched`, or the refusal in the server's words) comes when the wait is over.
    Queued {
        parent: u32,
        #[serde(default)]
        ahead: u32,
        #[serde(default)]
        working: u32,
    },
    /// News about a `Launch` of a connection that said `Request::QueuesApart`, told by the key that the `Launch` carried (`idem`) and the Manager that it names (`parent`): it waits for a place, was made, or was refused.
    /// `Made` and `Refused` end it: nothing more is told of that key until the window asks with it again.
    Start { key: String, parent: u32, what: StartNews },
    /// News of a turn into another build (`Request::Upgrade`), told to a connection that said `Request::UpgradeNews` and, as `SwapNews::Off`, to the one that asked.
    Swap(SwapNews),
}

/// What the server says of turning into another build in place (`Reply::Swap`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum SwapNews {
    /// The server turns into the other build now: its connections end in a moment and it is found again at the same place, as the same server with the same panes. What a person types meanwhile is kept by the window and
    /// said once the server is back.
    Begins,
    /// It did not turn, or will not, and why in one line: nothing has changed, the server and its panes go on as they were.
    Off(String),
}

/// What has become of a start that the server holds apart (`Reply::Start`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum StartNews {
    /// Every place for helpers under the Manager is taken, so the start waits in the server. `ahead` is how many starts of that Manager asked before this one and still wait, and `working` how many helpers are at
    /// work (none where the server cannot say). It is told when the start begins to wait, again whenever `ahead` changes and each minute.
    Waits {
        #[serde(default)]
        ahead: u32,
        #[serde(default)]
        working: u32,
    },
    /// A place came free and the start was made: the pane that it made.
    Made { pane: u32 },
    /// The start was refused, or the wait went on as long as the window said it would and no place came: the server's words.
    Refused { message: String },
}

/// What happened to a pane that a script may listen for (`Request::Events`, `cursio events`): the words are the ones that the command says and takes.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A pane was made, by a window, a command or an agent.
    Appeared,
    /// A pane was closed and is no longer in the server.
    Gone,
    /// What the agent in the pane says of its state changed (`AgentState`), or went away with the agent: the shell is in front again.
    State,
    /// The program rang the terminal bell.
    Bell,
    /// The program set the title of the pane, or took it back.
    Title,
    /// The folder that the pane is in changed.
    Cwd,
    /// The program of the pane ended. The pane stays, with the code, until it is closed.
    Exited,
    // The kinds after these seven are told only to a listener that names them (`EventKind::MORE`, `is_first`): a command of an older build cannot read their words.
    /// The pane was given a name, or lost it.
    Named,
    /// The pane was made the worker of another pane (or of another than it had).
    Parent,
    /// The pane was marked a Manager, or the mark was taken away.
    Manager,
    /// A tab was opened (`cursio tab new`) with this pane in front of it; `tab` says which.
    Tab,
    /// Events were not told because the line of this listener was full: `lost` says how many. It is about no pane, and comes before the next event that the line can take.
    Gap,
}

impl EventKind {
    /// The first seven kinds, in the order that a person is told them: what a listener that names none is told.
    pub const ALL: [EventKind; 7] =
        [EventKind::Appeared, EventKind::Gone, EventKind::State, EventKind::Bell, EventKind::Title, EventKind::Cwd, EventKind::Exited];

    /// The kinds that came after them, in the order that a person is told them. A listener hears one only when it names it.
    pub const MORE: [EventKind; 5] = [EventKind::Named, EventKind::Parent, EventKind::Manager, EventKind::Tab, EventKind::Gap];

    /// Whether this is one of the first seven (`ALL`).
    pub fn is_first(self) -> bool {
        EventKind::ALL.contains(&self)
    }

    /// The word that names it.
    pub fn word(self) -> &'static str {
        match self {
            EventKind::Appeared => "appeared",
            EventKind::Gone => "gone",
            EventKind::State => "state",
            EventKind::Bell => "bell",
            EventKind::Title => "title",
            EventKind::Cwd => "cwd",
            EventKind::Exited => "exited",
            EventKind::Named => "named",
            EventKind::Parent => "parent",
            EventKind::Manager => "manager",
            EventKind::Tab => "tab",
            EventKind::Gap => "gap",
        }
    }

    /// The kind that a word names, as typed: whole words only, in any case.
    pub fn parse(word: &str) -> Option<EventKind> {
        let word = word.trim().to_ascii_lowercase();
        EventKind::ALL.into_iter().chain(EventKind::MORE).find(|kind| kind.word() == word)
    }
}

/// One thing that happened in a pane, as a connection that said `Events` is told it (`Reply::Event`): what it was, and the pane as it stands just after it. The keys are the ones that `cursio ps --json` has
/// for the same things, so that one line says what a script needs to know without asking again.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PaneEvent {
    pub kind: EventKind,
    pub pane: u32,
    /// The name that the pane was given, if it was.
    #[serde(default)]
    pub name: Option<String>,
    /// The program in front of the pane, as `ps` says it.
    #[serde(default)]
    pub program: String,
    /// Where the pane is.
    #[serde(default)]
    pub folder: Option<String>,
    /// The title that the program set, one line.
    #[serde(default)]
    pub title: Option<String>,
    /// What the agent in the pane says of its state, if it says any.
    #[serde(default)]
    pub state: Option<AgentState>,
    /// What the agent said with it.
    #[serde(default)]
    pub message: Option<String>,
    /// The code that the program ended with, once it has.
    #[serde(default)]
    pub exited: Option<i32>,
    /// The pane that started this one.
    #[serde(default)]
    pub parent: Option<u32>,
    /// Whether the pane is marked a Manager now.
    #[serde(default)]
    pub manager: bool,
    /// The tab that opened with this pane in front (`EventKind::Tab`), by the number that `cursio tab ls` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<u32>,
    /// How many events were not told (`EventKind::Gap`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u32>,
}

impl PaneEvent {
    /// The mark that a listener that asked for it is told when its line was full: `lost` events were not told, and this comes before the next that is. It is about no pane (`pane` 0).
    pub fn gap(lost: u32) -> PaneEvent {
        PaneEvent {
            kind: EventKind::Gap,
            pane: 0,
            name: None,
            program: String::new(),
            folder: None,
            title: None,
            state: None,
            message: None,
            exited: None,
            parent: None,
            manager: false,
            tab: None,
            lost: Some(lost),
        }
    }
}

/// The screen of a pane at a time on its tape (`Reply::Tape`): how long before now that was (the time asked for, or the oldest that the tape holds where that was older), the size the screen had, and the escape
/// sequences that draw it on a terminal of its own (`snapshot::screen_snapshot`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Moment {
    #[serde(default)]
    pub ago_ms: u64,
    #[serde(default)]
    pub cols: u16,
    #[serde(default)]
    pub rows: u16,
    #[serde(default)]
    pub screen: String,
}

/// A hold that a plugin put on the end of a turn (`Reply::TurnHold`), as a window is told it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnHold {
    /// The name that the person knows the plugin by.
    #[serde(default)]
    pub plugin: String,
    /// Why, as one line of at most 200 chars; empty where the plugin gave none.
    #[serde(default)]
    pub reason: String,
    /// The plugin asked `Done?`: the Thread has two buttons, `Done anyway` and `Tell the agent`. False is a hold that has no button but the person's own
    /// words to the agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ask: bool,
}

fn frame(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let len: usize = parts.iter().map(|part| part.len()).sum();
    let mut out = Vec::with_capacity(5 + len);
    out.push(kind);
    out.extend_from_slice(&(len as u32).to_le_bytes());
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

pub fn control<T: Serialize>(message: &T) -> Vec<u8> {
    let json = serde_json::to_vec(message).unwrap_or_default();
    frame(CONTROL, &[&json])
}

pub fn input(pane: u32, data: &[u8]) -> Vec<u8> {
    frame(INPUT, &[&pane.to_le_bytes(), data])
}

pub fn output(pane: u32, data: &[u8]) -> Vec<u8> {
    frame(OUTPUT, &[&pane.to_le_bytes(), data])
}

/// The pane that a frame of the program's output (`output`) is of, read from its head, and none for any other frame: what a server needs
/// to let go of the output that a window that cannot keep up would only be shown again by a picture of the pane (b480, `Lag` in `server.rs`).
pub fn output_pane(frame: &[u8]) -> Option<u32> {
    match frame {
        [OUTPUT, _, _, _, _, a, b, c, d, ..] => Some(u32::from_le_bytes([*a, *b, *c, *d])),
        _ => None,
    }
}

pub fn snapshot(pane: u32, cols: u16, rows: u16, data: &[u8]) -> Vec<u8> {
    frame(
        SNAPSHOT,
        &[
            &pane.to_le_bytes(),
            &cols.to_le_bytes(),
            &rows.to_le_bytes(),
            data,
        ],
    )
}

/// A frame as read from the socket, before anyone has looked inside it.
pub struct Raw {
    kind: u8,
    payload: Vec<u8>,
}

pub fn read_raw(reader: &mut impl Read) -> io::Result<Raw> {
    let mut header = [0_u8; 5];
    reader.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    // What the header says the frame holds is not believed until it has come: the buffer follows the bytes that arrive, so
    // that a length of 500 MiB with nothing behind it costs what was sent and not the 500 MiB.
    let mut payload = Vec::with_capacity(len.min(READ_AHEAD));
    reader.by_ref().take(len as u64).read_to_end(&mut payload)?;
    if payload.len() < len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Raw {
        kind: header[0],
        payload,
    })
}

/// What the server reads. One at a time, and handled at once: the size of the largest is not worth a box for every
/// request.
#[allow(clippy::large_enum_variant)]
pub enum Incoming {
    Request(Request),
    Input { pane: u32, data: Vec<u8> },
}

impl Raw {
    pub fn into_incoming(self) -> io::Result<Incoming> {
        match self.kind {
            CONTROL => serde_json::from_slice(&self.payload)
                .map(Incoming::Request)
                .map_err(bad),
            INPUT => {
                let (pane, data) = split_pane(self.payload)?;
                Ok(Incoming::Input { pane, data })
            }
            _ => Err(bad("unexpected frame")),
        }
    }

    pub fn into_outgoing(self) -> io::Result<Outgoing> {
        match self.kind {
            CONTROL => serde_json::from_slice(&self.payload)
                .map(Outgoing::Reply)
                .map_err(bad),
            OUTPUT => {
                let (pane, data) = split_pane(self.payload)?;
                Ok(Outgoing::Output { pane, data })
            }
            SNAPSHOT => {
                let payload = self.payload;
                if payload.len() < 8 {
                    return Err(bad("short snapshot"));
                }
                Ok(Outgoing::Snapshot {
                    pane: u32::from_le_bytes(payload[0..4].try_into().unwrap()),
                    cols: u16::from_le_bytes(payload[4..6].try_into().unwrap()),
                    rows: u16::from_le_bytes(payload[6..8].try_into().unwrap()),
                    data: payload[8..].to_vec(),
                })
            }
            _ => Err(bad("unexpected frame")),
        }
    }
}

/// What the window reads. One at a time, and passed on at once: the size of
/// the largest is not worth a box for every reply.
#[allow(clippy::large_enum_variant)]
pub enum Outgoing {
    Reply(Reply),
    Output { pane: u32, data: Vec<u8> },
    Snapshot {
        pane: u32,
        cols: u16,
        rows: u16,
        data: Vec<u8>,
    },
}

fn split_pane(mut payload: Vec<u8>) -> io::Result<(u32, Vec<u8>)> {
    if payload.len() < 4 {
        return Err(bad("short frame"));
    }
    let pane = u32::from_le_bytes(payload[0..4].try_into().unwrap());
    payload.drain(..4);
    Ok((pane, payload))
}

fn bad(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_from_before_there_was_a_choice_of_history_still_has_zsh_write_it_at_once() {
        let spawn = Spawn {
            pane: 1,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: None,
            input: None,
            scrollback: 100,
            history_at_once: false,
            shell_integration: true,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: None,
        };
        let mut value = serde_json::to_value(&spawn).unwrap();
        assert_eq!(value["history_at_once"], false);
        value.as_object_mut().unwrap().remove("history_at_once");
        let old: Spawn = serde_json::from_value(value).unwrap();
        assert!(old.history_at_once, "it was always told, before");
    }

    #[test]
    fn a_spawn_with_no_program_says_nothing_of_one_and_a_program_travels_whole() {
        let mut spawn = Spawn {
            pane: 1,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: None,
            input: None,
            scrollback: 100,
            history_at_once: true,
            shell_integration: true,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: None,
        };
        let value = serde_json::to_value(&spawn).unwrap();
        assert!(value.get("program").is_none(), "a pane that is the login shell says nothing of a program");
        let old: Spawn = serde_json::from_value(value).unwrap();
        assert_eq!(old.program, None, "a window from before there was one is the login shell");
        assert_eq!(old.program_to_run(), None);
        // A path from the root of the system that runs the test: a drive and backslashes on Windows, where a path that begins with a slash has no drive.
        let fish = if cfg!(windows) { r"C:\Users\me\My Programs\fish.exe" } else { "/Users/me/My Programs/fish" };
        spawn.program = Some(vec![fish.into(), "-l".into(), "two words".into(), String::new()]);
        let back: Spawn = serde_json::from_value(serde_json::to_value(&spawn).unwrap()).unwrap();
        assert_eq!(back, spawn);
        assert_eq!(back.program_to_run().map(<[String]>::len), Some(4));
        // A program that is not a path from the root, and an empty list, are no program to run as they are: what the pane is then is for `server_pane_program` to say.
        for words in [vec![], vec!["fish".to_string()], vec![String::new()], vec!["./fish".to_string()], vec!["~/fish".to_string()]] {
            spawn.program = Some(words.clone());
            assert_eq!(spawn.program_to_run(), None, "{words:?}");
        }
    }

    #[test]
    fn control_messages_round_trip() {
        let request = Request::Spawn(Spawn {
            pane: 4,
            cols: 100,
            rows: 30,
            cell_w: 8,
            cell_h: 17,
            cwd: Some("/tmp".into()),
            input: Some("claude\r".into()),
            scrollback: 10_000,
            history_at_once: false,
            shell_integration: true,
            tsp: false,
            revive: Some(2),
            parent_pane: Some(1),
            program: Some(vec!["/usr/local/bin/fish".into(), "-l".into()]),
        });
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap()
        else {
            panic!("not a request");
        };
        assert_eq!(read, request);
    }

    #[test]
    fn data_frames_keep_every_byte() {
        let bytes: Vec<u8> = (0..=255).collect();
        let frame = input(9, &bytes);
        let Incoming::Input { pane, data } =
            read_raw(&mut &frame[..]).unwrap().into_incoming().unwrap()
        else {
            panic!("not input");
        };
        assert_eq!((pane, data), (9, bytes.clone()));

        let frame = snapshot(3, 120, 40, &bytes);
        let Outgoing::Snapshot { pane, cols, rows, data } =
            read_raw(&mut &frame[..]).unwrap().into_outgoing().unwrap()
        else {
            panic!("not a snapshot");
        };
        assert_eq!((pane, cols, rows, data), (3, 120, 40, bytes));
    }

    #[test]
    fn frames_follow_each_other_on_one_stream() {
        let mut stream = output(1, b"a");
        stream.extend(output(2, b"bc"));
        stream.extend(control(&Reply::Exited { pane: 2, code: 1 }));
        let mut reader = &stream[..];
        let first = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(first, Outgoing::Output { pane: 1, .. }));
        let second = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(second, Outgoing::Output { pane: 2, .. }));
        let third = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(third, Outgoing::Reply(Reply::Exited { pane: 2, code: 1 })));
        assert!(read_raw(&mut reader).is_err());
    }

    fn note(id: &str, name: Option<&str>, task: Option<&str>, activity: Option<&str>, done: bool) -> SubagentNote {
        SubagentNote {
            id: id.into(),
            name: name.map(str::to_string),
            task: task.map(str::to_string),
            activity: activity.map(str::to_string),
            done,
        }
    }

    #[test]
    fn a_helper_is_added_followed_and_ended() {
        let mut list = Vec::new();
        note_subagent(&mut list, &note("a1", Some("Explore"), Some("find the parser"), None, false));
        note_subagent(&mut list, &note("a2", Some("general-purpose"), None, None, false));
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].name.as_str(), list[0].task.as_deref()), ("Explore", Some("find the parser")));
        // A step adds to what is known of it, and keeps the rest.
        note_subagent(&mut list, &note("a1", None, None, Some("Read main.rs"), false));
        assert_eq!(list[0].name, "Explore");
        assert_eq!(list[0].task.as_deref(), Some("find the parser"));
        assert_eq!(list[0].activity.as_deref(), Some("Read main.rs"));
        assert!(!list[0].done);
        // Its end.
        note_subagent(&mut list, &note("a1", None, None, Some("Found it in parser.rs"), true));
        assert!(list[0].done && !list[1].done);
        assert_eq!(list[0].activity.as_deref(), Some("Found it in parser.rs"));
        // One that works again is not done.
        note_subagent(&mut list, &note("a1", None, None, Some("Read lib.rs"), false));
        assert!(!list[0].done);
    }

    #[test]
    fn the_end_of_a_helper_nobody_knows_is_not_news_and_a_note_without_an_id_is_nothing() {
        let mut list = Vec::new();
        note_subagent(&mut list, &note("ghost", Some("Explore"), None, None, true));
        assert!(list.is_empty());
        note_subagent(&mut list, &note("", Some("Explore"), None, None, false));
        note_subagent(&mut list, &note("  ", Some("Explore"), None, None, false));
        assert!(list.is_empty());
        // With no name said, it is a subagent.
        note_subagent(&mut list, &note("a1", None, None, Some("Ran ls"), false));
        assert_eq!(list[0].name, "subagent");
    }

    #[test]
    fn what_a_helper_says_is_kept_short_and_in_one_line() {
        let mut list = Vec::new();
        let long = "x".repeat(300);
        note_subagent(&mut list, &note("a1", Some(&long), Some(&format!("{long}\nline two")), Some(&long), false));
        assert_eq!(list[0].name.chars().count(), 32);
        assert_eq!(list[0].task.as_deref().unwrap().chars().count(), 80);
        assert_eq!(list[0].activity.as_deref().unwrap().chars().count(), 60);
        assert!(!list[0].task.as_deref().unwrap().contains('\n'));
    }

    #[test]
    fn only_so_many_helpers_are_kept_and_what_is_done_goes_first() {
        let mut list = Vec::new();
        for n in 0..MAX_SUBAGENTS {
            note_subagent(&mut list, &note(&format!("a{n}"), Some("Explore"), None, None, false));
        }
        note_subagent(&mut list, &note("a3", None, None, None, true));
        note_subagent(&mut list, &note("new", Some("Plan"), None, None, false));
        assert_eq!(list.len(), MAX_SUBAGENTS);
        // The one that was done made room, not the oldest.
        assert!(list.iter().all(|sub| sub.id != "a3"));
        assert_eq!(list[0].id, "a0");
        assert_eq!(list.last().unwrap().id, "new");
        // None done: the oldest goes.
        note_subagent(&mut list, &note("newer", Some("Plan"), None, None, false));
        assert_eq!(list.len(), MAX_SUBAGENTS);
        assert!(list.iter().all(|sub| sub.id != "a0"));
    }

    #[test]
    fn the_helpers_a_manager_started_are_all_counted_past_the_cap_and_what_is_done_still_goes_first() {
        let mut list = Vec::new();
        // An agent's own subagents are held to the cap, and a Manager that has twenty helpers at work is not told to have twelve.
        for n in 0..20 {
            note_subagent(&mut list, &note(&format!("pane-{}", 1048576 + n), Some("helper"), None, None, false));
        }
        assert_eq!(list.iter().filter(|sub| !sub.done).count(), 20, "every helper at work is counted: {list:?}");
        note_subagent(&mut list, &note("Explore", Some("Explore"), None, None, false));
        assert!(list.iter().all(|sub| sub.id != "Explore"), "an agent's own subagent made no room against twenty helpers: {list:?}");
        // What ended goes first when the list is over the cap: ten more helpers come, ten ended before them, and the ended are the ones that go.
        for n in 0..10 {
            note_subagent(&mut list, &note(&format!("pane-{}", 1048576 + n), None, None, None, true));
        }
        for n in 0..10 {
            note_subagent(&mut list, &note(&format!("pane-{}", 1048700 + n), Some("later"), None, None, false));
        }
        assert_eq!(list.iter().filter(|sub| !sub.done).count(), 20, "ten ended and ten began: {list:?}");
        assert!(list.iter().all(|sub| !sub.done), "what ended was made room of: {list:?}");
        // The id that is not the server's (`pane-x`, `pane-`) is an agent's own word and is held to the cap.
        assert!(!is_helper_pane("pane-x") && !is_helper_pane("pane-") && !is_helper_pane("a-1") && is_helper_pane("pane-7"));
        // Words made to look like helpers, none ever done, do not make the list grow without end: past the bound the oldest goes, the newest stay.
        let mut forged = Vec::new();
        for n in 0..MAX_HELPER_NOTES + 50 {
            note_subagent(&mut forged, &note(&format!("pane-{n}"), Some("forged"), None, None, false));
        }
        assert_eq!(forged.len(), MAX_HELPER_NOTES, "the list is bounded");
        assert!(forged.iter().all(|sub| sub.id != "pane-0") && forged.iter().any(|sub| sub.id == format!("pane-{}", MAX_HELPER_NOTES + 49)));
    }

    #[test]
    fn a_status_travels_and_old_messages_without_one_still_read() {
        let status = PaneStatus {
            state: AgentState::Waiting,
            message: Some("needs a permission".into()),
            serial: 7,
            task: Some("fix the build".into()),
            activity: Some("Ran cargo test".into()),
            agent: Some("Gemini".into()),
            subagents: vec![Subagent {
                id: "a1".into(),
                name: "Explore".into(),
                task: None,
                activity: Some("Read main.rs".into()),
                done: false,
            }],
            session: Some("0b1c-22".into()),
            doing: None,
        };
        let reply = Reply::Info {
            pane: 3,
            process: "claude".into(),
            cwd: None,
            status: Some(status.clone()),
            ports: vec![3000, 5173],
            chat: None,
            pid: Some(4242),
            parent: Some(2),
            quiet: Some(17),
            same_file: None,
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        };
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else {
            panic!("not a reply");
        };
        assert_eq!(read, reply);
        assert!(String::from_utf8_lossy(&bytes).contains(r#""state":"waiting""#));
        // A pane that runs no chat has no key to say, and says none.
        assert!(!String::from_utf8_lossy(&bytes).contains("chat"));
        assert!(String::from_utf8_lossy(&bytes).contains(r#""pid":4242"#) && String::from_utf8_lossy(&bytes).contains(r#""parent":2"#));
        // A pane that nobody began has no parent to say, and one that was told of no pid says none.
        let bare = control(&Reply::Info { pane: 3, process: "zsh".into(), cwd: None, status: None, ports: Vec::new(), chat: None, pid: None, parent: None, quiet: None, same_file: None, closed: Vec::new(), password: false, wake_mode: None, front: None });
        assert!(!String::from_utf8_lossy(&bare).contains("pid") && !String::from_utf8_lossy(&bare).contains("parent"));

        // What a server of the build before this one sends: no key, and no word that it gives them, no pid and no parent.
        let old = br#"{"Info":{"pane":3,"process":"zsh","cwd":null}}"#;
        let read: Reply = serde_json::from_slice(old).unwrap();
        assert_eq!(
            read,
            Reply::Info { pane: 3, process: "zsh".into(), cwd: None, status: None, ports: Vec::new(), chat: None, pid: None, parent: None, quiet: None, same_file: None, closed: Vec::new(), password: false, wake_mode: None, front: None }
        );
        let old = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[]}}"#;
        let Reply::Welcome { chat_tokens, plugins, manager, .. } = serde_json::from_slice(old).unwrap() else { panic!("not a welcome") };
        assert!(!chat_tokens, "a server from before the keys does not give them");
        assert!(!plugins, "a server from before plugins does not host them, and says nothing of it");
        assert!(!manager, "a server from before the managers does not say that it reads their requests");
        // The word is said only by a server that hosts them: what a server of this build says is read back, and what it does
        // not say is not in the bytes.
        let hosting = |plugins: bool| {
            control(&Reply::Welcome {
                version: 2,
                server_id: 7,
                pid: 1,
                panes: Vec::new(),
                chat_tokens: true,
                parent_panes: Vec::new(),
                plugins,
                manager: false,
                wake: None,
                park: false,
                reads: Vec::new(),
                build: None,
            })
        };
        assert!(String::from_utf8_lossy(&hosting(true)).contains(r#""plugins":true"#));
        assert!(!String::from_utf8_lossy(&hosting(false)).contains("plugins"));
        let Outgoing::Reply(Reply::Welcome { plugins, .. }) = read_raw(&mut &hosting(true)[..]).unwrap().into_outgoing().unwrap() else {
            panic!("not a welcome");
        };
        assert!(plugins);
        // The key of a chat pane goes in a reply as the word it is, and what a reply says that is no key does not break the reading.
        let key = crate::chat::Token::parse("00112233445566778899aabbccddeeff");
        let said = control(&Reply::Info {
            pane: 3,
            process: "cursio".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: key.clone(),
            pid: None,
            parent: None,
            quiet: None,
            same_file: None,
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        });
        assert!(String::from_utf8_lossy(&said).contains(r#""chat":"00112233445566778899aabbccddeeff""#));
        let Outgoing::Reply(Reply::Info { chat, .. }) = read_raw(&mut &said[..]).unwrap().into_outgoing().unwrap() else { panic!("not an info") };
        assert_eq!(chat, key);
        let odd: Reply = serde_json::from_slice(br#"{"Info":{"pane":3,"process":"zsh","cwd":null,"chat":"1"}}"#).unwrap();
        assert!(matches!(odd, Reply::Info { chat: Some(word), .. } if !word.is_whole()));
        let old = br#"{"id":1,"pid":2,"cols":80,"rows":24,"scrollback":100,"process":"zsh","cwd":null,"title":null,"exited":null}"#;
        let info: PaneInfo = serde_json::from_slice(old).unwrap();
        assert_eq!(info.status, None);
        // The ports are new: a pane from before has none, and a pane with none does not say so.
        assert!(info.ports.is_empty());
        assert!(!serde_json::to_string(&info).unwrap().contains("ports"));
        let now: PaneInfo = serde_json::from_slice(br#"{"id":1,"pid":2,"cols":80,"rows":24,"scrollback":100,"process":"node","cwd":null,"title":null,"exited":null,"ports":[3000]}"#).unwrap();
        assert_eq!(now.ports, vec![3000]);
        // A status that says nothing of the task or the steps.
        let old = br#"{"state":"working","serial":3}"#;
        let read: PaneStatus = serde_json::from_slice(old).unwrap();
        assert_eq!((read.task, read.activity, read.agent), (None, None, None));
        assert!(read.subagents.is_empty());
        assert_eq!(read.session, None, "a server of the build before this one says no session");
        // And one that has no such thing is not sent with them.
        let bytes = control(&Request::Status {
            background: None,
            pane: 1,
            state: Some(AgentState::Working),
            message: None,
            task: None,
            activity: None,
            agent: None,
            subagent: None,
            session: None,
            act: None,
        });
        assert!(!String::from_utf8_lossy(&bytes).contains("session"));
        assert!(!String::from_utf8_lossy(&bytes).contains("act"), "a word with no step is sent without the field");
        assert!(!String::from_utf8_lossy(&bytes).contains("task"));
        assert!(!String::from_utf8_lossy(&bytes).contains("agent"));
        assert!(!String::from_utf8_lossy(&bytes).contains("subagent"));

        let request = Request::Status {
            background: None,
            pane: 3,
            state: Some(AgentState::Done),
            message: None,
            task: None,
            activity: None,
            agent: Some("Claude".into()),
            subagent: Some(SubagentNote { id: "a1".into(), done: true, ..SubagentNote::default() }),
            session: Some("0b1c-22".into()),
            act: None,
        };
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else {
            panic!("not a request");
        };
        assert_eq!(read, request);
    }

    #[test]
    fn a_status_says_what_the_agent_does_and_one_that_does_not_still_reads() {
        use crate::activity::{Act, Doing, Note, Now, Tracker, Verb};
        // A word of a hook is a typed note, which the server's tracker turns into what the agent does.
        let begin = Note::Begin(Act::new(Verb::Read, "src/lib.rs"));
        let request = Request::Status {
            background: None,
            pane: 3,
            state: Some(AgentState::Working),
            message: None,
            task: None,
            activity: None,
            agent: None,
            subagent: None,
            session: None,
            act: Some(begin.clone()),
        };
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
        assert_eq!(read, request);
        assert!(String::from_utf8_lossy(&bytes).contains(r#""act":{"begin":{"verb":"read","what":"src/lib.rs"}}"#), "{}", String::from_utf8_lossy(&bytes));
        // The server of the build before this one has no such field and does not mind it; a word from a hook of the build before
        // this one has none.
        let old: Request = serde_json::from_slice(br#"{"Status":{"pane":3,"state":"working","message":null}}"#).unwrap();
        assert!(matches!(old, Request::Status { act: None, .. }));

        let mut tracker = Tracker::default();
        tracker.hear(Some(AgentState::Working), None, true, Some(begin));
        let doing = tracker.doing();
        assert!(matches!(doing.now, Some(Now::At { .. })));
        let status = PaneStatus {
            state: AgentState::Working,
            message: None,
            serial: 4,
            task: None,
            activity: None,
            agent: None,
            subagents: Vec::new(),
            session: None,
            doing: Some(doing.clone()),
        };
        let bytes = serde_json::to_vec(&status).unwrap();
        assert_eq!(serde_json::from_slice::<PaneStatus>(&bytes).unwrap(), status);
        assert!(String::from_utf8_lossy(&bytes).contains(r#""doing":{"now":{"at":{"act":{"verb":"read","what":"src/lib.rs"}}}"#));
        // What an older server sends reads, and says nothing of what the agent does; and one that has nothing to say does not say it.
        let old: PaneStatus = serde_json::from_slice(br#"{"state":"working","serial":3,"activity":"Read main.rs"}"#).unwrap();
        assert_eq!(old.doing, None);
        let quiet = PaneStatus { doing: None, ..status };
        assert!(!serde_json::to_string(&quiet).unwrap().contains("doing"));
        assert_eq!(Doing::default(), serde_json::from_str::<Doing>("{}").unwrap());
    }

    #[test]
    fn the_control_requests_and_their_answers_round_trip() {
        let requests = [
            Request::Launch(Launch {
                cwd: Some("/tmp".into()),
                name: Some("review".into()),
                input: Some("claude\r".into()),
                parent_pane: None,
                idem: None,
            }),
            Request::Read { pane: 5, lines: 40, marked: false },
            Request::Read { pane: 5, lines: 0, marked: true },
            Request::ReadAt { pane: 5, ago_ms: 600_000 },
            Request::TapeAt { pane: 5, ago_ms: Some(600_000) },
            Request::TapeAt { pane: 5, ago_ms: None },
            Request::Keep { pane: 5, secs: 600 },
            Request::Keep { pane: 5, secs: 0 },
            Request::Rename { pane: 5, name: Some("build".into()) },
            Request::Rename { pane: 5, name: None },
            Request::Say {
                pane: 2,
                text: "run the tests".into(),
                enter: true,
                from: None,
                when_idle: false,
                force: false,
            },
            Request::Keys {
                pane: 2,
                keys: vec!["down".into(), "enter".into()],
                from: None,
                when_idle: false,
                force: false,
            },
            Request::Hello { version: VERSION, outside: true, native: false, tabs: false },
            Request::Hello { version: VERSION, outside: false, native: false, tabs: false },
            Request::Hello { version: VERSION, outside: true, native: true, tabs: false },
            Request::Hello { version: VERSION, outside: true, native: false, tabs: true },
            outside_word(),
            Request::Runs { news: true },
            Request::Runs { news: false },
            Request::ReadRuns { ids: vec![3, 9] },
            Request::Manager { pane: 3, on: true },
            Request::Manager { pane: 3, on: false },
            Request::Feed { pane: 3 },
            Request::Adopt { pane: 4, parent: 3 },
            Request::OpenTab(TabSpec {
                name: Some("fleet".into()),
                layout: Some("top".into()),
                panes: vec![Launch {
                    cwd: Some("/work".into()),
                    name: None,
                    input: Some("cargo test\r".into()),
                    parent_pane: Some(1),
                    idem: None,
                }],
                focus: false,
                idem: Some("k1".into()),
                ratio: Some(0.4),
            }),
            Request::ShowTab { tab: 4 },
            Request::Restart { pane: 5 },
        ];
        for request in requests {
            let bytes = control(&request);
            let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else {
                panic!("not a request");
            };
            assert_eq!(read, request);
        }
        let info = PaneInfo { pid: 9, cols: 100, rows: 30, name: Some("review".into()), ..pane_info_for_test(1 << 20) };
        let replies = [
            Reply::Launched { pane: 7 },
            Reply::Restarted { pane: 5, into: 9 },
            Reply::Text { pane: 7, text: "$ ls\nfile\n".into() },
            Reply::Tape { pane: 7, reach_ms: Some(600_000), bursts: vec![4_000, 61_000], moment: None, said: None },
            Reply::Tape {
                pane: 7,
                reach_ms: Some(600_000),
                bursts: Vec::new(),
                moment: Some(Moment { ago_ms: 90_000, cols: 80, rows: 24, screen: "\u{1b}c\u{1b}[31mred\u{1b}[0m".into() }),
                said: None,
            },
            Reply::Tape { pane: 7, reach_ms: None, bursts: Vec::new(), moment: None, said: Some("pane 7 has no tape".into()) },
            Reply::Appeared(info.clone()),
            Reply::Appeared(PaneInfo { restarted_from: Some(5), ..info.clone() }),
            Reply::Named { pane: 7, name: None },
            Reply::Gone { pane: 7 },
            Reply::Panes(vec![info]),
            Reply::Elsewhere(vec![elsewhere_row()]),
            Reply::Elsewhere(Vec::new()),
            Reply::Surface {
                pane: 7,
                news: crate::tsp::Native::Snapshot {
                    structured: true,
                    surfaces: vec![crate::tsp::Opened {
                        id: "s:1".into(),
                        mode: "screen".into(),
                        listen: true,
                        applies: Vec::new(),
                        ops: vec![serde_json::json!(["add", "main", "s:1", null, { "id": "main", "k": "col" }])],
                    }],
                },
            },
            Reply::Surface { pane: 7, news: crate::tsp::Native::Frame { sf: "s:1".into(), ops: Vec::new() } },
            Reply::Surface { pane: 7, news: crate::tsp::Native::Close { id: "s:1".into() } },
            Reply::Runs(vec![crate::runs::Run {
                id: 4,
                schedule: "nightly".into(),
                started: 1_760_000_000,
                finished: Some(1_760_000_042),
                status: crate::runs::Status::Failed,
                why: "schedule".into(),
                seats: vec![crate::runs::Seat { pane: 1 << 20, name: "nightly-4/run".into(), machine: None, watch: true }],
                note: Some("exit 3".into()),
                read: false,
                finding: None,
                spent: None,
            }]),
            Reply::Runs(Vec::new()),
            Reply::Refused { parent: 7, message: "refused: pane 7 already started 6 agents; raise `orchestration.max_children`".into() },
            Reply::Manager { pane: 7, on: true },
            Reply::Manager { pane: 7, on: false },
            Reply::Feed { pane: 7, events: Vec::new() },
            Reply::Feed {
                pane: 7,
                events: vec![
                    FeedEvent { n: 2, pane: 9, name: "builder".into(), kind: FeedKind::Finished, ago: 12, took: Some(252), said: None },
                    FeedEvent { n: 1, pane: 9, name: String::new(), kind: FeedKind::Waiting, ago: 300, took: None, said: Some("Run the tests?".into()) },
                ],
            },
            Reply::TabOpened {
                tab: 4,
                name: Some("fleet".into()),
                panes: Vec::new(),
                layout: Some("top".into()),
                ratio: Some(0.5),
                focus: false,
            },
            Reply::TabShown { tab: 4, panes: vec![7, 8], windows: 2 },
        ];
        for reply in replies {
            let bytes = control(&reply);
            let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else {
                panic!("not a reply");
            };
            assert_eq!(read, reply);
        }
        // A server of the build before this one never said a name.
        let old = br#"{"id":1,"pid":2,"cols":80,"rows":24,"scrollback":100,"process":"zsh","cwd":null,"title":null,"exited":null}"#;
        let info: PaneInfo = serde_json::from_slice(old).unwrap();
        assert_eq!(info.name, None);
        assert_eq!(info.parent, None);
        assert!(info.children.is_empty());
        assert_eq!(info.tab, None);

        // PaneInfo.tab is omitted when None and round-trips when Some; OpenTab and TabOpened parse minimal JSON without optional fields.
        let without_tab = serde_json::to_string(&info).unwrap();
        assert!(!without_tab.contains("\"tab\""), "{without_tab}");
        let in_tab = PaneInfo { tab: Some(3), ..info.clone() };
        let encoded_in_tab = serde_json::to_string(&in_tab).unwrap();
        assert!(encoded_in_tab.contains("\"tab\":3"), "{encoded_in_tab}");
        assert_eq!(serde_json::from_str::<PaneInfo>(&encoded_in_tab).unwrap(), in_tab);
        let bare_open: Request = serde_json::from_str(r#"{"OpenTab":{}}"#).unwrap();
        assert_eq!(bare_open, Request::OpenTab(TabSpec::default()));
        let bare_opened: Reply = serde_json::from_str(r#"{"TabOpened":{"tab":2}}"#).unwrap();
        assert_eq!(
            bare_opened,
            Reply::TabOpened { tab: 2, name: None, panes: Vec::new(), layout: None, ratio: None, focus: false }
        );
        // ShowTab and TabShown speak of a tab by its number, and a reply that lists no panes lists none and counts no window.
        let show: Request = serde_json::from_str(r#"{"ShowTab":{"tab":4}}"#).unwrap();
        assert_eq!(show, Request::ShowTab { tab: 4 });
        let shown: Reply = serde_json::from_str(r#"{"TabShown":{"tab":4}}"#).unwrap();
        assert_eq!(shown, Reply::TabShown { tab: 4, panes: Vec::new(), windows: 0 }, "no panes listed is none");
        assert_eq!(
            serde_json::to_string(&Reply::TabShown { tab: 4, panes: vec![7, 8], windows: 0 }).unwrap(),
            r#"{"TabShown":{"tab":4,"panes":[7,8],"windows":0}}"#
        );

        // PaneInfo with parent and children round-trips, and omits them when empty.
        let mut with_family = info.clone();
        with_family.parent = Some(10);
        with_family.children = vec![11, 12];
        let encoded = serde_json::to_string(&with_family).unwrap();
        assert!(encoded.contains("\"parent\":10") && encoded.contains("\"children\":[11,12]"), "{encoded}");
        let decoded: PaneInfo = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, with_family);
        let without_family = serde_json::to_string(&info).unwrap();
        assert!(!without_family.contains("\"parent\"") && !without_family.contains("\"children\""), "{without_family}");

        // The mark of a manager is told only when it is set; a server from before says none.
        assert!(!info.manager && !without_family.contains("manager"), "{without_family}");
        let marked = PaneInfo { manager: true, ..info.clone() };
        let encoded = serde_json::to_string(&marked).unwrap();
        assert!(encoded.contains("\"manager\":true"), "{encoded}");
        assert_eq!(serde_json::from_str::<PaneInfo>(&encoded).unwrap(), marked);

        // A line of the feed says no more than it has: no name, no duration and no words are left out, and read back as none.
        let bare = FeedEvent { n: 1, pane: 4, name: String::new(), kind: FeedKind::Ended, ago: 0, took: None, said: None };
        let encoded = serde_json::to_string(&bare).unwrap();
        assert_eq!(encoded, r#"{"n":1,"pane":4,"kind":"ended","ago":0}"#);
        assert_eq!(serde_json::from_str::<FeedEvent>(&encoded).unwrap(), bare);

        // Launch round-trips with and without idem (backwards-compatible with older frames).
        let old_launch = br#"{"cwd":"/tmp","name":"w","input":"claude\r"}"#;
        let parsed_launch: Launch = serde_json::from_slice(old_launch).unwrap();
        assert_eq!(parsed_launch.parent_pane, None);
        assert_eq!(parsed_launch.idem, None);
        let with_idem = Launch {
            cwd: Some("/tmp".into()),
            name: Some("w".into()),
            input: Some("claude\r".into()),
            parent_pane: Some(1),
            idem: Some("step-1".into()),
        };
        let encoded_launch = serde_json::to_string(&with_idem).unwrap();
        assert!(encoded_launch.contains("\"idem\":\"step-1\""), "{encoded_launch}");
        let decoded_launch: Launch = serde_json::from_str(&encoded_launch).unwrap();
        assert_eq!(decoded_launch, with_idem);
    }

    #[test]
    fn a_welcome_says_that_the_server_reads_the_requests_of_managers_and_an_older_one_says_nothing_of_them() {
        let welcome = |manager| Reply::Welcome {
            version: VERSION,
            server_id: 7,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: vec![(2, 1)],
            plugins: false,
            manager,
            wake: None,
            park: false,
            reads: Vec::new(),
            build: None,
        };
        // The greeting of the server of the build before the managers, as it was on the wire (the keys and the parents were there, the
        // word was not): a window of this build reads it, and takes it for a server that cannot be sent a manager request.
        let before = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[],"chat_tokens":true,"parent_panes":[[2,1]]}}"#;
        let Reply::Welcome { manager, parent_panes, chat_tokens, .. } = serde_json::from_slice(before).unwrap() else { panic!("not a welcome") };
        assert!(!manager && chat_tokens && parent_panes == [(2, 1)]);
        assert_eq!(serde_json::from_slice::<Reply>(before).unwrap(), welcome(false));
        // A server of this build says it, and a window reads it back as it was said.
        let said = control(&welcome(true));
        assert!(String::from_utf8_lossy(&said).contains(r#""manager":true"#), "{}", String::from_utf8_lossy(&said));
        let Outgoing::Reply(read) = read_raw(&mut &said[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
        assert_eq!(read, welcome(true));
        // A greeting that does not have it is not given it, so that what an older window reads is what it always read.
        assert!(!String::from_utf8_lossy(&control(&welcome(false))).contains("manager"));
        // And it stands after what there was: a window that reads the fields by their names is not moved by a new one at the end.
        let text = String::from_utf8_lossy(&said).into_owned();
        assert!(text.find("parent_panes") < text.find("manager"), "{text}");
    }

    fn outside_word() -> Request {
        Request::Outside {
            agent: "Claude Code".into(),
            key: "claude:0b1c-22".into(),
            state: Some(AgentState::Waiting),
            message: Some("Wants to run ls".into()),
            task: Some("fix the build".into()),
            activity: Some("Ran cargo test".into()),
            session: Some("0b1c-22".into()),
            cwd: Some("/work/app".into()),
            host: "iTerm".into(),
            pid: Some(4242),
        }
    }

    fn elsewhere_row() -> Elsewhere {
        Elsewhere {
            key: "claude:0b1c-22".into(),
            agent: "Claude Code".into(),
            host: "iTerm".into(),
            cwd: Some("/work/app".into()),
            state: AgentState::Waiting,
            message: Some("Wants to run ls".into()),
            task: None,
            activity: None,
            session: Some("0b1c-22".into()),
            serial: 9,
            for_secs: 12,
            quiet_ms: 3400,
            stale_after_ms: 90_000,
        }
    }

    /// What a server and a window of the build before this one make of the words that are new.
    #[test]
    fn what_is_new_for_agents_outside_does_not_break_an_old_server_or_an_old_window() {
        // The word is a variant that a server of the build before this has no name for: it cannot decode it, and
        // the connection ends there (`serve` ends on what it cannot read), which the hook does not mind.
        #[derive(Deserialize, Debug)]
        enum OldRequest {
            Hello { version: u32 },
            List,
        }
        let word = serde_json::to_string(&outside_word()).unwrap();
        assert!(word.starts_with(r#"{"Outside":{"#), "{word}");
        assert!(serde_json::from_str::<OldRequest>(&word).is_err());
        // The greeting of a window that does not ask is what every build before this sent, byte for byte; and one that
        // asks says more, which an old server does not mind.
        let plain = serde_json::to_string(&Request::Hello { version: VERSION, outside: false, native: false, tabs: false }).unwrap();
        assert_eq!(plain, format!(r#"{{"Hello":{{"version":{VERSION}}}}}"#));
        let asks = serde_json::to_string(&Request::Hello { version: VERSION, outside: true, native: false, tabs: false }).unwrap();
        assert!(matches!(serde_json::from_str::<OldRequest>(&asks), Ok(OldRequest::Hello { version: VERSION })), "{asks}");
        assert!(matches!(serde_json::from_str::<OldRequest>(&serde_json::to_string(&Request::List).unwrap()), Ok(OldRequest::List)));
        // The greeting of an old window is a window that does not ask.
        assert_eq!(serde_json::from_str::<Request>(&plain).unwrap(), Request::Hello { version: VERSION, outside: false, native: false, tabs: false });
        assert_eq!(serde_json::from_str::<Request>(&asks).unwrap(), Request::Hello { version: VERSION, outside: true, native: false, tabs: false });
        // A window that draws the document says so on top of that, which an old server does not mind either; one that does
        // not say it is not told, whatever the server is.
        let draws = serde_json::to_string(&Request::Hello { version: VERSION, outside: true, native: true, tabs: false }).unwrap();
        assert!(matches!(serde_json::from_str::<OldRequest>(&draws), Ok(OldRequest::Hello { .. })), "{draws}");
        assert_eq!(serde_json::from_str::<Request>(&draws).unwrap(), Request::Hello { version: VERSION, outside: true, native: true, tabs: false });
        // A window that knows what a program says when it asks for a tab to be looked at says so too, and an old server does not mind
        // that; the one that does not say it (an old window, or a command line) is never sent `TabShown`, which it could not read.
        let shows = serde_json::to_string(&Request::Hello { version: VERSION, outside: true, native: false, tabs: true }).unwrap();
        assert!(shows.contains(r#""tabs":true"#), "{shows}");
        assert!(matches!(serde_json::from_str::<OldRequest>(&shows), Ok(OldRequest::Hello { .. })), "{shows}");
        assert_eq!(serde_json::from_str::<Request>(&shows).unwrap(), Request::Hello { version: VERSION, outside: true, native: false, tabs: true });
        // And a word that an old server has no name for ends its conversation with the one who sent it, which is why `cursio tab go`
        // says so in words when the server hangs up on it.
        let go = serde_json::to_string(&Request::ShowTab { tab: 1 }).unwrap();
        assert!(serde_json::from_str::<OldRequest>(&go).is_err(), "{go}");
        // A word with only what it must have is read, and what a later build adds is left.
        let least = r#"{"Outside":{"agent":"Codex","key":"k","state":null}}"#;
        let Request::Outside { agent, state, host, pid, .. } = serde_json::from_str::<Request>(least).unwrap() else {
            panic!("not the word");
        };
        assert_eq!((agent.as_str(), state, host.as_str(), pid), ("Codex", None, "", None));
        let more = r#"{"Outside":{"agent":"Codex","key":"k","state":"done","next_year":1}}"#;
        assert!(serde_json::from_str::<Request>(more).is_ok());
        // A row from a server that counts less is read (what it does not say is nothing).
        let row: Elsewhere = serde_json::from_str(r#"{"key":"k","agent":"Codex","host":"iTerm","state":"working"}"#).unwrap();
        assert_eq!((row.serial, row.quiet_ms, row.stale_after_ms, row.cwd), (0, 0, 0, None));
        // What a window of the build before this does with news it does not know is to stop listening: it is never
        // sent any (a window that did not ask is not told), which is what the greeting is for.
        #[derive(Deserialize, Debug)]
        enum OldReply {
            Ok,
            Gone { pane: u32 },
        }
        let list = serde_json::to_string(&Reply::Elsewhere(vec![elsewhere_row()])).unwrap();
        assert!(serde_json::from_str::<OldReply>(&list).is_err());
        assert!(matches!(serde_json::from_str::<OldReply>(&serde_json::to_string(&Reply::Ok).unwrap()), Ok(OldReply::Ok)));
        assert!(matches!(serde_json::from_str::<OldReply>(&serde_json::to_string(&Reply::Gone { pane: 7 }).unwrap()), Ok(OldReply::Gone { pane: 7 })));
    }

    #[test]
    fn states_are_known_by_the_words_people_use() {
        assert_eq!(AgentState::parse("working"), Some(AgentState::Working));
        assert_eq!(AgentState::parse(" Busy "), Some(AgentState::Working));
        assert_eq!(AgentState::parse("input"), Some(AgentState::Waiting));
        assert_eq!(AgentState::parse("idle"), Some(AgentState::Done));
        assert_eq!(AgentState::parse("FAILED"), Some(AgentState::Error));
        assert_eq!(AgentState::parse("sleepy"), None);
        for state in [AgentState::Working, AgentState::Waiting, AgentState::Done, AgentState::Error] {
            assert_eq!(AgentState::parse(state.word()), Some(state));
        }
    }

    #[test]
    fn a_name_is_one_short_word() {
        assert_eq!(tidy_name("  review  "), Some("review".into()));
        assert_eq!(tidy_name("two words\there"), Some("two-words-here".into()));
        assert_eq!(tidy_name("review/seat"), Some("review/seat".into()));
        assert_eq!(tidy_name(""), None);
        assert_eq!(tidy_name(" \n "), None);
        // A number asks for a pane by its number.
        assert_eq!(tidy_name("12"), None);
        assert_eq!(tidy_name("12a"), Some("12a".into()));
        assert_eq!(tidy_name(&"n".repeat(100)).unwrap().chars().count(), MAX_NAME);
    }

    #[test]
    fn a_message_is_one_short_line() {
        assert_eq!(tidy_message("  needs\n a \x1b[31mpermission\t "), Some("needs a [31mpermission".into()));
        assert_eq!(tidy_message(" \n\t "), None);
        let long = "word ".repeat(100);
        let kept = tidy_message(&long).unwrap();
        assert_eq!(kept.chars().count(), MAX_MESSAGE);
        assert!(kept.ends_with('\u{2026}'));
        // Not cut in the middle of a character.
        let wide = "\u{4e16}".repeat(300);
        assert_eq!(tidy_message(&wide).unwrap().chars().count(), MAX_MESSAGE);
    }

    #[test]
    fn a_length_is_not_believed_until_the_bytes_have_come() {
        // A frame that says it has the most there may be, with a few bytes behind it: the reader is never asked for more than
        // the buffer has grown to, and the frame is a cut one.
        struct Spy {
            sent: Vec<u8>,
            at: usize,
            most_asked: usize,
        }
        impl Read for Spy {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.most_asked = self.most_asked.max(buf.len());
                let n = buf.len().min(self.sent.len() - self.at);
                buf[..n].copy_from_slice(&self.sent[self.at..self.at + n]);
                self.at += n;
                Ok(n)
            }
        }
        let mut sent = vec![OUTPUT];
        sent.extend_from_slice(&(MAX_FRAME as u32).to_le_bytes());
        sent.extend_from_slice(b"a few bytes");
        let mut spy = Spy { sent, at: 0, most_asked: 0 };
        let error = read_raw(&mut spy).err().expect("a cut frame is no frame");
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        assert!(spy.most_asked <= 8 << 20, "the reader was asked for {} bytes at once", spy.most_asked);
        // A big frame that does come whole is read whole.
        let big = vec![7_u8; 3 << 20];
        let frame = output(5, &big);
        let Outgoing::Output { pane, data } = read_raw(&mut &frame[..]).unwrap().into_outgoing().unwrap() else { panic!("not output") };
        assert_eq!((pane, data.len(), data.iter().all(|byte| *byte == 7)), (5, big.len(), true));
    }

    #[test]
    fn a_huge_length_is_refused() {
        let header = [0_u8, 255, 255, 255, 255];
        assert!(read_raw(&mut &header[..]).is_err());
    }

    /// One request of each kind that names a plugin (the enabling three times and the opener twice, one enabling with the pin of what the person read): the round trip below, and the gate test, which fails for a kind that has none here.
    pub(super) fn plugin_requests() -> Vec<Request> {
        vec![
            Request::PluginList,
            Request::PluginSetEnabled {
                id: "git-pulse".into(),
                enabled: true,
                from_pane: false,
                reviewed: None,
            },
            Request::PluginSetEnabled {
                id: "git-pulse".into(),
                enabled: true,
                from_pane: true,
                reviewed: None,
            },
            Request::PluginSetEnabled {
                id: "git-pulse".into(),
                enabled: true,
                from_pane: false,
                reviewed: Some("0a1b:2c3d".into()),
            },
            Request::PluginReload {
                id: "git-pulse".into(),
            },
            Request::PluginRunCommand {
                id: "git-pulse".into(),
                command: "refresh".into(),
                pane: Some(3),
            },
            Request::PluginSetting {
                id: "git-pulse".into(),
                key: "branch".into(),
                value: serde_json::json!("main"),
            },
            Request::PluginListTools,
            Request::PluginTool { id: "git-pulse".into(), tool: "status".into(), arguments: serde_json::json!({ "short": true }) },
            Request::PluginCli { id: "git-pulse".into(), name: "status".into(), args: vec!["--short".into()] },
            Request::PluginInput {
                plugin: "git-pulse".into(),
                panel: "prs".into(),
                input: crate::tsp::Input::Pointer { id: "pr-12/review".into(), act: Some("review:12".into()), button: "left", x: 4.0, y: 2.5 },
            },
            Request::PluginInput {
                plugin: "git-pulse".into(),
                panel: "prs".into(),
                input: crate::tsp::Input::Edit { id: "filter".into(), at: 0, removed: 0, inserted: "a".into(), text: "a".into(), cursor: 1, anchor: 1 },
            },
            Request::PluginFence { plugin: "git-pulse".into(), lang: "graph".into(), code: "a -> b".into(), id: 7 },
            Request::PluginInstall {
                source: "owner/repo".into(),
                ref_: Some("v1.0.0".into()),
                build: false,
            },
            Request::PluginUpdate {
                id: "git-pulse".into(),
            },
            Request::PluginRollback {
                id: "git-pulse".into(),
            },
            Request::PluginOutdated,
            Request::PluginOpen { plugin: "sqlite-peek".into(), opener: "tables".into(), path: "/p/my data/Orders 2024.SQLite".into(), pane: Some(3) },
            Request::PluginRemove { id: "git-pulse".into(), from_pane: false },
            Request::PluginRemove { id: "git-pulse".into(), from_pane: true },
            Request::PluginOpen { plugin: "sqlite-peek".into(), opener: "tables".into(), path: "/p/a.db".into(), pane: None },
            Request::PluginPrompts,
            Request::PluginPromptAnswer { prompt: 7, answer: crate::plugin_proto::prompt::PromptAnswer::Text { value: "main".into() } },
            Request::PluginPromptAnswer {
                prompt: 8,
                answer: crate::plugin_proto::prompt::PromptAnswer::Picked { ids: vec!["a".into(), "b".into()], text: Some("c".into()) },
            },
            Request::PluginPromptAnswer { prompt: 9, answer: crate::plugin_proto::prompt::PromptAnswer::Cancelled },
        ]
    }

    #[test]
    fn plugin_requests_and_replies_round_trip() {
        for req in plugin_requests() {
            let bytes = control(&req);
            let Incoming::Request(decoded) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else {
                panic!("not a request");
            };
            assert_eq!(decoded, req);
            // Every request that names a plugin is held back from a server that does not host them.
            assert!(req.is_plugin(), "{req:?}");
        }
        assert!(!Request::List.is_plugin() && !Request::Shutdown.is_plugin());

        let summary = crate::plugin_proto::PluginSummary {
            id: "git-pulse".into(),
            name: "Git Pulse".into(),
            version: "0.1.0".into(),
            description: "Shows git status".into(),
            dir: "/tmp/plugins/git-pulse".into(),
            enabled: true,
            approved: true,
            status: crate::plugin_proto::PluginStatus::Running,
            pid: Some(4242),
            failures: 0,
            commands: vec![crate::plugin_proto::PluginCommandSpec {
                id: "refresh".into(),
                title: "Refresh Git".into(),
                description: None,
                keywords: vec!["git".into()],
            }],
            rail_chips: vec![],
            panels: vec![],
            fences: vec![],
            blocks: vec![],
            settings: vec![],
            pane_actions: vec![crate::plugin_proto::PluginPaneActionSpec {
                id: "refresh".into(),
                title: "Refresh".into(),
                icon: "reload".into(),
                when: crate::plugin_proto::PaneWhen::Agent,
            }],
            composer_actions: vec![crate::plugin_proto::PluginComposerActionSpec { id: "ask".into(), title: "Ask".into(), icon: String::new() }],
            file_viewers: vec![],
            openers: vec![crate::plugin_proto::PluginOpenerSpec { id: "tables".into(), title: "Tables".into(), glob: vec!["*.sqlite".into()] }],
            message_actions: vec![],
            draft_transforms: vec![],
            last_build: None,
            unknown: vec![],
            ignored_note: None,
            source: None,
            behind: false,
            rolled_back: None,
            build_words: None,
            came_from: None,
            capabilities: vec!["panes.read".into()],
            declares_said: true,
            cannot_turn_on: Some("needs a newer Cursio".into()),
            checks_turns: true,
            kind: crate::plugin_proto::PluginKind::Luau,
            included: true,
            sidebar_lists: vec![crate::plugin_host::sidebar_list::Spec { id: "mine".into(), title: "Mine".into(), description: "A list".into(), api: 1, slots: vec!["icon".into()] }],
            board_sections: vec![crate::plugin_host::board_sections::Spec { id: "waiting".into(), title: "Waiting".into(), description: String::new(), api: 1 }],
            // Not the default, so that the round trip shows that the word travels.
            data_only: true,
            pin: Some("0a1b:2c3d".into()),
        };
        let replies = [
            Reply::Plugins {
                plugins: vec![summary],
            },
            Reply::PluginToast {
                plugin: "git-pulse".into(),
                level: "info".into(),
                title: "Synced".into(),
                sub: Some("main is up to date".into()),
                action: None,
            },
            Reply::PluginToast {
                plugin: "git-pulse".into(),
                level: "warn".into(),
                title: "Pushed".into(),
                sub: None,
                action: Some(crate::plugin_proto::ToastAction { label: "Undo".into(), command: "undo".into() }),
            },
            Reply::PluginSurface {
                plugin: "git-pulse".into(),
                panel: "prs".into(),
                news: crate::tsp::Native::Snapshot {
                    structured: true,
                    surfaces: vec![crate::tsp::Opened {
                        id: "panel".into(),
                        mode: "inline".into(),
                        listen: true,
                        applies: Vec::new(),
                        ops: vec![serde_json::json!(["add", "t", "panel", null, { "id": "t", "k": "text", "p": { "text": "hi" } }])],
                    }],
                },
            },
            Reply::PluginSurface { plugin: "git-pulse".into(), panel: "prs".into(), news: crate::tsp::panel::closing() },
            Reply::PluginFence { id: 7, doc: Some(crate::tsp::panel::closing()), error: None },
            Reply::PluginFence { id: 8, doc: None, error: Some("`git-pulse` does not draw `graph`".into()) },
            Reply::PluginOpened {
                plugin: "sqlite-peek".into(),
                opener: "tables".into(),
                path: "/p/a.sqlite".into(),
                doc: Some(crate::tsp::panel::closing()),
                error: None,
            },
            Reply::PluginOpened {
                plugin: "sqlite-peek".into(),
                opener: "tables".into(),
                path: "/p/a.sqlite".into(),
                doc: None,
                error: Some("timeout: the plugin did not answer in time".into()),
            },
            Reply::PluginCompose { plugin: "git-pulse".into(), pane: 3, text: "Review PR 12".into() },
            Reply::PluginPlace {
                plugin: "git-pulse".into(),
                place: "pane.chip".into(),
                chip: Some(crate::plugin_proto::PlaceChip {
                    text: "3 ahead".into(),
                    icon: "git-branch".into(),
                    tone: Some(crate::plugin_proto::Tone::Warn),
                    command: Some("sync".into()),
                    tip: "Push the branch".into(),
                    picture: Some(crate::plugin_proto::picture::Picture { file: "/d/plugin-pictures/plugin-10-ab.png".into(), width: 16, height: 16 }),
                }),
            },
            Reply::PluginPlace { plugin: "git-pulse".into(), place: "pane.chip".into(), chip: None },
            Reply::PluginPrompt {
                prompt: 7,
                plugin: "git-pulse".into(),
                spec: crate::plugin_proto::prompt::PromptSpec { title: "Branch?".into(), timeout: 300, ..Default::default() },
            },
            Reply::PluginPromptClosed { prompt: 7 },
        ];
        for rep in replies {
            let bytes = control(&rep);
            let Outgoing::Reply(decoded) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else {
                panic!("not a reply");
            };
            assert_eq!(decoded, rep);
        }

        // Older JSON payloads omitting `#[serde(default)]` fields still parse cleanly.
        let older_set_enabled: Request =
            serde_json::from_str(r#"{"PluginSetEnabled":{"id":"git-pulse"}}"#).unwrap();
        assert_eq!(
            older_set_enabled,
            Request::PluginSetEnabled {
                id: "git-pulse".into(),
                enabled: false,
                from_pane: false,
                reviewed: None,
            }
        );
        // What a window or a command of the build before the pin says is read as a yes that says nothing of what it was given for, and one that says nothing is written without the key, so that a
        // server of that build reads what it always read.
        let unsaid = Request::PluginSetEnabled { id: "git-pulse".into(), enabled: true, from_pane: false, reviewed: None };
        assert_eq!(serde_json::to_string(&unsaid).unwrap(), r#"{"PluginSetEnabled":{"id":"git-pulse","enabled":true}}"#);
        let said = Request::PluginSetEnabled { id: "git-pulse".into(), enabled: true, from_pane: false, reviewed: Some("0a1b:2c3d".into()) };
        assert_eq!(serde_json::to_string(&said).unwrap(), r#"{"PluginSetEnabled":{"id":"git-pulse","enabled":true,"reviewed":"0a1b:2c3d"}}"#);
        assert_eq!(serde_json::from_str::<Request>(r#"{"PluginSetEnabled":{"id":"git-pulse","enabled":true}}"#).unwrap(), unsaid);
        let older_run_cmd: Request =
            serde_json::from_str(r#"{"PluginRunCommand":{"id":"git-pulse","command":"refresh"}}"#)
                .unwrap();
        assert_eq!(
            older_run_cmd,
            Request::PluginRunCommand {
                id: "git-pulse".into(),
                command: "refresh".into(),
                pane: None,
            }
        );
        let older_summary: Reply =
            serde_json::from_str(r#"{"Plugins":{"plugins":[{"id":"git-pulse"}]}}"#).unwrap();
        if let Reply::Plugins { plugins } = older_summary {
            assert_eq!(plugins.len(), 1);
            assert_eq!(plugins[0].id, "git-pulse");
            assert_eq!(plugins[0].status, crate::plugin_proto::PluginStatus::Off);
            assert_eq!(plugins[0].pin, None, "a server of the build before the pin lists none, and a window then asks for nothing to be held");
        } else {
            panic!("expected Reply::Plugins");
        }
    }
}

#[cfg(test)]
mod cluster_cut_tests;

#[cfg(test)]
mod answer_tests;

/// Every kind of request against the gates a window keeps for a server of the build before it (`Request::needs_read`, `wire::reads()`).
#[cfg(test)]
mod gate_tests;

/// The build that a welcome names (`Reply::Welcome::build`): read back as said, and none from a server before the word.
#[cfg(test)]
mod welcome_build_tests;

/// The hold that a plugin that checks turns puts on the end of a turn, and the person's `Done anyway` (b1508).
#[cfg(test)]
mod turn_hold_tests;

/// The words that say who else is attached to the server (`Request::Away`, `Reply::Attached`; b3716).
#[cfg(test)]
mod away_tests;

/// What a window says of the ground it is drawn on and what the server tells of the ground that its programs chose for (`Request::Palette::dark`, `Reply::ProgramsFor`; b4939).
#[cfg(test)]
mod ground_tests;

/// The workflow runs (`Request::Workflow`, `Reply::Workflow`; b2778): every verb read back as it was written, and what a peer leaves out.
#[cfg(test)]
mod workflow_tests;

/// The word that says a pane was made to run a Thread (`PaneInfo::thread`; b5050): told only where it is true, read back as said, and read as false from a server before it.
#[cfg(test)]
mod pane_thread_tests;

/// The panes that a pane took the place of (`PaneInfo::replaced`): told only where there are some, read back as said, and read as none from a server before it.
#[cfg(test)]
mod pane_replaced_tests;

/// What a script that listens is sent and told (`Request::Events`, `Reply::Event`): read back as said, the word `events` of the welcome, the words of the kinds, and what a peer leaves out.
#[cfg(test)]
mod events_tests;

/// Input held to what the agent has said (`Request::SayIf`, `Request::KeysIf`): read back as said, waits at the word `input_if` and at no flag.
#[cfg(test)]
mod input_if_tests;

/// The words that arrange panes (`Request::Arrange`, `Reply::Arrange`): every verb read back as said, the gate at the word `arrange`, the words for a side, and what a peer leaves out.
#[cfg(test)]
mod arrange_tests;

/// The words that ask for an Automation (`Request::Automation`, `Reply::Automation`): each verb read back as said, the gate at the word `automation`, and what a peer leaves out.
#[cfg(test)]
mod automation_tests;

/// The arranging verbs that came after the first seven: read back as said, the panes and the word of each, which only a person may ask for, and the two words of the welcome that came with them and with the news.
#[cfg(test)]
mod arrange_more_tests;

/// The kinds of event that came after the first seven, the keys that came with them, and the gap mark.
#[cfg(test)]
mod events_more_tests;

/// A start that waits for a place in the server (`Request::Queues`, `Reply::Queued`): read back as said, the gate at the word `queued`, the place of the word at the end of the welcome, and what a peer leaves out.
#[cfg(test)]
mod queued_tests;

/// A start that a window's server holds in a thread of its own (`Request::QueuesApart`, `Reply::Start`): read back as said, the gate at the word `queued_apart`, the place of the word at the end of the welcome, and what a peer leaves out.
#[cfg(test)]
mod queued_apart_tests;
