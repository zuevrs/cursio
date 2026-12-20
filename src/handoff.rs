//! Handing a piece of work from one agent to another, and forking a session.
//!
//! A hand-off is not a copy of a transcript: it is a brief that the next agent can start from. It says what the person
//! asked (the first thing, and the last few), which files were touched, how far the plan had come, and what the agent
//! last said, with where it all was. What nobody wrote down (the decisions) is not guessed. The brief is Markdown with a
//! size that has a hard limit; what had to be left out to fit it says so at its foot. It is made from the items of a
//! conversation (`chat::Item`) or, for a session that is over, from the file its agent kept (`read_file`), a line at a time:
//! what is kept is small however long the session was.
//!
//! A fork is another thing: the same agent goes on from a session as a session of its own (`fork_route` says how each
//! agent does it, and which cannot).
//!
//! Nothing here touches a window, so the session server that runs on a computer with no screen compiles it too.

use crate::vendors::session_facts::ForkOnScreen;
use crate::acp::plan::{Phase, TodoStatus};
use crate::acp::{Step, StepStatus};
use crate::chat::{Item, ToolState};
use crate::sessions::Product;
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

pub(crate) mod back;
pub(crate) mod payload;
pub(crate) mod recall;
pub(crate) mod waiting;

use payload::{Choices, Part};

/// How long a brief may be unless it is told otherwise, in characters.
pub const DEFAULT_LIMIT: usize = 6_000;
/// How many of the briefs that were written are kept.
pub const MOST_KEPT: usize = 50;
/// How many of the person's last messages the brief has, after the first.
const LAST_ASKS: usize = 5;
/// The most that is kept of the last thing the agent said, in characters.
const LAST_SAID: usize = 1_500;
/// How many files are remembered, however many were touched.
const MOST_TOUCHED: usize = 200;
/// How many steps of a plan are remembered.
const MOST_STEPS: usize = 60;
/// How much of a message is kept at all, in characters: what is longer is cut where it is read.
const MOST_KEPT_TEXT: usize = 4_000;
/// A line of a session file that is longer than this is let go of: it is a picture or a dump, no words of anyone's.
const MOST_LINE: usize = 4 << 20;
/// How much of a session file is read, in bytes: a session of a day is far less, and a bound is a bound.
const MOST_READ: u64 = 512 << 20;

// ---- what a brief is made from -------------------------------------------------------------------------------------

/// Who the session was with, and where: what the brief says before it says what happened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// The agent, as it is called ("Claude Code").
    pub product: String,
    /// The session, by the id that the agent knows it by, when it is known.
    pub session: Option<String>,
    /// The folder it was in.
    pub folder: String,
    /// The branch the folder was on, when it is known.
    pub branch: Option<String>,
}

/// A conversation as a brief is made from it: whom it was with, the things in it, and what git says changed in the folder
/// (for a session whose edits are not among its items).
pub struct View<'a> {
    pub origin: Origin,
    pub items: &'a [Item],
    pub changed: &'a [String],
}

/// What a brief is made of, a piece at a time (see `Builder::finish`).
#[derive(Default)]
pub struct Builder {
    asks: usize,
    first: Option<String>,
    tail: VecDeque<String>,
    touched: Vec<String>,
    seen: HashSet<String>,
    plan: Vec<Step>,
    last: Option<String>,
    last_len: usize,
    /// Every thing that was said, whole, as it was read (`Builder::recording`): what the passages of a Thread are chosen from. None for a brief, which keeps a bounded part of it.
    heard: Option<Vec<Spoken>>,
}

/// The things a brief says, in the order a reader wants them.
#[derive(Clone, Debug, PartialEq)]
pub struct Brief {
    pub origin: Origin,
    /// The first thing the person asked: what the work is for.
    pub goal: String,
    /// What the person asked: the first, and the last five, the oldest first.
    pub asked: Vec<String>,
    /// How many messages the person sent in all.
    pub asks: usize,
    /// The files that were changed, as the folder knows them, in the order they were first touched.
    pub touched: Vec<String>,
    /// How far the plan had come when it ended, step by step.
    pub plan: Vec<Step>,
    /// The first part of what the agent said last, and how long it was.
    pub last: String,
    pub last_len: usize,
}

// ---- how much of a session goes along ------------------------------------------------------------------------------

/// How much of a session a hand-off or a fork takes to the next agent. The person chooses it in the chat (the bar over its field); the
/// brief is made from the choice here, where nothing needs a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HandoffMode {
    /// What a brief has always had: the goal, what was asked after it, the files, the plan and where it stopped.
    #[default]
    Full,
    /// The goal, the plan, where it stopped and the files, with the changes themselves as a git diff.
    SummaryAndDiff,
    /// The goal, the plan and the to-dos, and nothing of what was said.
    PlanOnly,
}

impl HandoffMode {
    pub const ALL: [HandoffMode; 3] = [HandoffMode::Full, HandoffMode::SummaryAndDiff, HandoffMode::PlanOnly];

    /// The word that names the mode in the names of controls: `chat-handoff-mode-full`.
    pub fn key(self) -> &'static str {
        match self {
            HandoffMode::Full => "full",
            HandoffMode::SummaryAndDiff => "summary",
            HandoffMode::PlanOnly => "plan",
        }
    }

    /// What the pill of the mode says (the brief keeps these words as they are; a window that speaks another language says them by `tr!(mode.label())`).
    pub fn label(self) -> &'static str {
        match self {
            HandoffMode::Full => tr_const!("Full Context"),
            HandoffMode::SummaryAndDiff => tr_const!("Summary + Git Diff"),
            HandoffMode::PlanOnly => tr_const!("Plan & To-dos Only"),
        }
    }

    /// What goes along, for the tip of the pill (`tr!(mode.note())` says it in the language of the window).
    pub fn note(self) -> &'static str {
        match self {
            HandoffMode::Full => tr_const!("The goal, what was asked, the files, the plan and where it stopped"),
            HandoffMode::SummaryAndDiff => tr_const!("The goal, the plan and where it stopped, with the uncommitted changes as a git diff"),
            HandoffMode::PlanOnly => tr_const!("The goal, the plan and the to-dos, and nothing of what was said"),
        }
    }

    /// The word that names the mode in the door of a hand-off, in its three-part switch: shorter than `label`, which the brief keeps. The note of a switch keeps it in English
    /// (`Continued with Codex · Everything`); the window says it by `tr!(mode.word())`.
    pub fn word(self) -> &'static str {
        match self {
            HandoffMode::Full => tr_const!("Everything"),
            HandoffMode::SummaryAndDiff => tr_const!("Summary"),
            HandoffMode::PlanOnly => tr_const!("Plan"),
        }
    }

    /// Whether the changes of the folder are read for it.
    pub fn carries_diff(self) -> bool {
        self == HandoffMode::SummaryAndDiff
    }
}

/// What the door of a hand-off says under its switch for the level that is chosen: what the level carries, and, for the one that carries the
/// changes of the folder where the chat is on another computer (`local` is false), that they are not read there, which is what the brief
/// will say of them (`changes_block`): git here would be asked about the wrong folder.
pub fn door_note(mode: HandoffMode, local: bool) -> String {
    if mode.carries_diff() && !local {
        tr_f!("{note}; its git changes are not read on another computer, so the brief says to run git diff", note = tr!(mode.note()))
    } else {
        tr!(mode.note()).to_string()
    }
}

/// What a brief can carry that the items of a conversation do not hold: the changes of the folder as git says them, which a window reads,
/// and the agent's to-do list, which is kept apart from the conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    /// The uncommitted changes of the folder, as a patch (empty where there are none); none where they could not be read.
    pub diff: Option<String>,
    pub todos: Vec<Phase>,
    /// Whether the Thread that takes the brief up has Cursio's tool that reads an earlier Thread (`thread_read`): the foot of a brief that left something
    /// out names the tool only then (b627), for a Thread that was begun with no tools would be sent to one that is not there. Said by the window, which
    /// knows the line that starts the Thread; a brief that is made without it says where the earlier Thread is and nothing of a tool.
    pub reads_threads: bool,
    /// What the person pinned (made whole, never cut) and what they left out, part by part (`payload`).
    pub choices: Choices,
    /// What was written down for this work, and which of it goes along (`recall`): chosen once, by the same function for the card and for the switch, and whole at every level of detail.
    pub recall: recall::Picked,
}

/// The most of a diff that a brief keeps, in bytes: more than this is for the next agent to read with `git diff` itself.
pub const MOST_DIFF: usize = 40_000;

/// A text as it is kept of what was said: control characters (an escape that moves a terminal, a stray byte) are not words, a
/// line has no space at its end, and more than one empty line in a row is one. A text that is too long is cut where it is read.
fn plain(text: &str) -> String {
    let mut kept = String::with_capacity(text.len().min(MOST_KEPT_TEXT * 4));
    let mut blank = 0;
    for line in text.replace("\r\n", "\n").split('\n') {
        let line: String = line.chars().filter(|ch| !ch.is_control() || *ch == '\t').collect();
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        kept.push_str(line);
        kept.push('\n');
        if kept.len() > MOST_KEPT_TEXT * 4 {
            break;
        }
    }
    let kept = kept.trim().to_string();
    cut(&kept, MOST_KEPT_TEXT).0
}

/// The first `most` characters of a text, with a mark where it was cut; whether it was.
fn cut(text: &str, most: usize) -> (String, bool) {
    if text.chars().count() <= most {
        return (text.to_string(), false);
    }
    let head = crate::graphemes::head(text, most.saturating_sub(1));
    (format!("{}\u{2026}", head.trim_end()), true)
}

impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }

    /// A builder that also keeps every thing it is told, whole (`read_spoken`): the words as they were written, with no bound and no secret taken out, for the one who reads them
    /// to choose among. What it makes a brief of is bounded as ever.
    fn recording() -> Builder {
        Builder { heard: Some(Vec::new()), ..Builder::default() }
    }

    /// The person said something.
    pub fn asked(&mut self, text: &str) {
        if let Some(heard) = self.heard.as_mut() {
            heard.push(Spoken { by_person: true, text: text.to_string() });
        }
        let text = crate::report::redact(&plain(text));
        if text.is_empty() {
            return;
        }
        self.asks += 1;
        if self.first.is_none() {
            self.first = Some(text);
            return;
        }
        self.tail.push_back(text);
        while self.tail.len() > LAST_ASKS {
            self.tail.pop_front();
        }
    }

    /// The agent said something: what it says last is what the brief carries.
    pub fn said(&mut self, text: &str) {
        if let Some(heard) = self.heard.as_mut() {
            heard.push(Spoken { by_person: false, text: text.to_string() });
        }
        let text = plain(text);
        if text.is_empty() {
            return;
        }
        self.last_len = text.chars().count();
        self.last = Some(crate::report::redact(&cut(&text, LAST_SAID).0));
    }

    /// A file was changed.
    pub fn edited(&mut self, path: &str) {
        let path = plain(path);
        if path.is_empty() || path.contains('\n') || self.touched.len() >= MOST_TOUCHED || !self.seen.insert(path.clone()) {
            return;
        }
        self.touched.push(path);
    }

    /// The plan is this now (the last word on it is the one that counts).
    pub fn planned(&mut self, steps: &[Step]) {
        self.plan = steps
            .iter()
            .take(MOST_STEPS)
            .map(|step| Step { what: crate::report::redact(&cut(&plain(&step.what), 160).0), status: step.status })
            .collect();
    }

    /// One thing of a conversation.
    pub fn push(&mut self, item: &Item) {
        match item {
            // The pointer that opens a Thread that was continued is what the window told the agent, not what the person asked: where the work
            // before it is in the rows it stands for those asks, and counting it too would make a third agent read it as one (and a Thread that
            // went on twice lists the first pointer among its last asks). With nothing asked above it, it is all there is of where the work came from.
            Item::User { text, queued: false, .. } if self.first.is_some() && carried_from(text).is_some() => {}
            // A message of pictures or files with no words is still something the person asked: the agent answered it, and a brief that said "Nothing was
            // asked" would send the next agent to a goal that was never given. It is told by the names of the files, never their paths (a path is a place on this
            // computer, and the picture may be gone by the time the brief is read).
            Item::User { text, queued: false, files } if text.trim().is_empty() && !files.is_empty() => self.asked(&attached(files)),
            Item::User { text, queued: false, .. } => self.asked(text),
            Item::Said(text) => self.said(text),
            Item::Plan(steps) => self.planned(steps),
            Item::Tool(tool) if !matches!(tool.state, ToolState::Failed | ToolState::Stopped) => {
                if let Some(path) = path_of_edit(&tool.kind, &tool.title, &tool.details) {
                    self.edited(&path);
                }
            }
            _ => {}
        }
    }

    /// The brief: where it was, and what was gathered.
    pub fn finish(self, origin: Origin, changed: &[String]) -> Brief {
        let mut builder = self;
        for path in changed {
            builder.edited(path);
        }
        let Builder { asks, first, tail, touched, plan, last, last_len, .. } = builder;
        let goal = first.clone().unwrap_or_default();
        let asked: Vec<String> = first.into_iter().chain(tail).collect();
        let relative = |path: String| match crate::os_paths::inside(&path, &origin.folder) {
            Some(inside) if !inside.is_empty() => inside.to_string(),
            _ => path,
        };
        Brief {
            origin: origin.clone(),
            goal,
            asked,
            asks,
            touched: touched.into_iter().map(relative).collect(),
            plan,
            last: last.unwrap_or_default(),
            last_len,
        }
    }
}

/// What a message of files alone says to the next agent: the names of the files, as `(attached: shot-1.png)`.
fn attached(files: &[String]) -> String {
    let names: Vec<&str> = files.iter().filter_map(|file| Path::new(file).file_name().and_then(|name| name.to_str())).collect();
    format!("(attached: {})", names.join(", "))
}

/// The file a call of a tool changed, when it is one that changes a file: what the call said, else the last word of its title if that
/// is a path (`Edit src/main.rs`, and on Windows `Edit C:\proj\Makefile`: what a path looks like is the one rule of `os_paths::looks_like_a_path`, in which
/// a `\` is a separator there and a letter of a name on a Unix) or a name with a dot in it (`Edit Cargo.toml`).
pub(crate) fn path_of_edit(kind: &str, title: &str, details: &[crate::acp::Detail]) -> Option<String> {
    if !matches!(kind, "edit" | "write" | "delete" | "move") {
        return None;
    }
    let told = details.iter().find_map(|detail| match detail {
        crate::acp::Detail::File(path) => Some(path.clone()),
        _ => None,
    });
    told.or_else(|| {
        title.split_whitespace().last().filter(|word| crate::os_paths::looks_like_a_path(word) || word.contains('.')).map(str::to_string)
    })
}

/// The files that the tool calls of a conversation changed, in the order they were first changed, without the files of a turn that was undone and not taken back
/// (b909, `fix204` t4). A turn is what lies between one message of the person and the next; the checkpoint under its footer (`Item::Checkpoint`) names it by its
/// number and the session's scope, and an undo (`Item::Undone`) names the same two, `again` being the taking back of an undo, which brings the turn's changes back.
/// A turn that made no checkpoint cannot be undone (nothing names it), and a turn that was undone in part says only how many files it restored, so it is taken
/// out whole: the next agent is told of fewer files than the turn changed and never of one that the undo put back, and what the folder says is changed now
/// (`View::changed`) comes in again at `Builder::finish`.
fn files_of_standing_turns(items: &[Item]) -> Vec<String> {
    #[derive(Default)]
    struct Turn {
        files: Vec<String>,
        kept: Vec<(u32, String)>,
    }
    let mut turns = vec![Turn::default()];
    let mut undone: HashSet<(u32, String)> = HashSet::new();
    for item in items {
        match item {
            Item::User { queued: false, .. } => turns.push(Turn::default()),
            Item::Tool(tool) if !matches!(tool.state, ToolState::Failed | ToolState::Stopped) => {
                if let Some(path) = path_of_edit(&tool.kind, &tool.title, &tool.details)
                    && let Some(turn) = turns.last_mut()
                {
                    turn.files.push(path);
                }
            }
            Item::Checkpoint { turn, scope, .. } => {
                if let Some(last) = turns.last_mut() {
                    last.kept.push((*turn, scope.clone()));
                }
            }
            Item::Undone { turn, scope, again, .. } => {
                let key = (*turn, scope.clone());
                if *again {
                    undone.remove(&key);
                } else {
                    undone.insert(key);
                }
            }
            _ => {}
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut files = Vec::new();
    for turn in turns.iter().filter(|turn| !turn.kept.iter().any(|key| undone.contains(key))) {
        for path in &turn.files {
            if seen.insert(path.clone()) {
                files.push(path.clone());
            }
        }
    }
    files
}

impl Brief {
    /// The brief of a conversation.
    pub fn from(view: &View) -> Brief {
        let mut builder = Builder::new();
        for item in view.items {
            // The files that the calls changed are told by the turn (`files_of_standing_turns`), so that the files of a turn that was undone are not among them.
            if !matches!(item, Item::Tool(_)) {
                builder.push(item);
            }
        }
        for path in files_of_standing_turns(view.items) {
            builder.edited(&path);
        }
        builder.finish(view.origin.clone(), view.changed)
    }
}

// ---- the words of it -----------------------------------------------------------------------------------------------

/// How much of each part a brief keeps. A brief that is too long for its limit is made again with the next of these, which keeps
/// less, and what was left out is said at its foot.
struct Level {
    goal: usize,
    ask: usize,
    tail: usize,
    last: usize,
    files: usize,
    steps: usize,
}

const LEVELS: [Level; 6] = [
    Level { goal: 800, ask: 400, tail: 5, last: LAST_SAID, files: 30, steps: 20 },
    Level { goal: 500, ask: 250, tail: 4, last: 900, files: 15, steps: 12 },
    Level { goal: 300, ask: 160, tail: 3, last: 500, files: 8, steps: 8 },
    Level { goal: 200, ask: 100, tail: 2, last: 250, files: 4, steps: 5 },
    Level { goal: 120, ask: 70, tail: 1, last: 120, files: 2, steps: 3 },
    Level { goal: 60, ask: 40, tail: 0, last: 60, files: 0, steps: 0 },
];

/// What a part that the person pinned is made at, whatever the level of the rest: as much of it as is kept at all.
static WHOLE: Level = Level { goal: MOST_KEPT_TEXT, ask: MOST_KEPT_TEXT, tail: LAST_ASKS, last: LAST_SAID, files: MOST_TOUCHED, steps: MOST_STEPS };

/// The level that `part` is made at: its own, whole, where it was pinned, else the level that the brief is being fitted at.
fn level_for<'a>(level: &'a Level, part: Part, choices: &Choices) -> &'a Level {
    if choices.pinned.contains(&part) { &WHOLE } else { level }
}

/// Every line of a text as a quotation: what the person or the agent wrote cannot then be taken for a heading of the brief.
fn quote(text: &str) -> String {
    text.lines().map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// An item of a numbered list: the lines after the first are under the first.
fn numbered(n: usize, text: &str) -> String {
    let mut lines = text.lines();
    let mut item = format!("{n}. {}", lines.next().unwrap_or_default());
    for line in lines {
        item.push_str("\n   ");
        item.push_str(line);
    }
    item
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// The text that `render` makes at the first level of detail that is in `limit` characters. Where not even the least fits, the head of
/// the least that there is, and the cut said.
fn fit(limit: usize, render: impl Fn(&Level) -> String) -> String {
    fit_at(limit, render).text
}

/// How a brief was fitted to its limit: its words, the place in `LEVELS` of the level that fit (the last where none did), whether even the least level was cut at the end
/// (`cut`), and how long that least level is (`least`), which is what a person who pinned parts is told they need.
pub(crate) struct Fitted {
    pub text: String,
    pub level: usize,
    pub cut: bool,
    pub least: usize,
}

/// `fit`, saying how it fitted.
fn fit_at(limit: usize, render: impl Fn(&Level) -> String) -> Fitted {
    for (at, level) in LEVELS.iter().enumerate() {
        let text = render(level);
        let len = text.chars().count();
        if len <= limit {
            return Fitted { text, level: at, cut: false, least: len };
        }
    }
    let last = LEVELS.len() - 1;
    let text = render(&LEVELS[last]);
    let least = text.chars().count();
    let mark = format!("\n\n[cut: the rest of the brief did not fit in {limit} characters]");
    let room = limit.saturating_sub(mark.chars().count());
    let head = crate::graphemes::head(&text, room);
    let mut text = format!("{head}{mark}");
    if text.chars().count() > limit {
        text = crate::graphemes::head(&text, limit).to_string();
    }
    Fitted { text, level: last, cut: true, least }
}

impl Brief {
    /// The brief as Markdown, in at most `limit` characters. What does not fit is cut, the oldest and the least first, and the
    /// foot of the brief says what.
    pub fn to_markdown(&self, limit: usize) -> String {
        fit(limit, |level| self.render(level, false, &Choices::default(), &recall::Picked::default()))
    }

    /// The brief for a hand-off of this `mode`: the whole of it as `to_markdown` makes it, or less of the talk and the changes themselves,
    /// or the plan and the to-dos alone. The words are in at most `limit` characters; the diff of `SummaryAndDiff` has room of its own
    /// (`MOST_DIFF`) after them, as it is what the mode is for.
    pub fn to_markdown_for(&self, mode: HandoffMode, extras: &Extras, limit: usize) -> String {
        self.fitted(mode, extras, limit).text
    }

    /// The same, and how it was fitted: which level of detail the rest of the brief had to be made at, and whether even the least was cut (`payload` says so to the person).
    pub(crate) fn fitted(&self, mode: HandoffMode, extras: &Extras, limit: usize) -> Fitted {
        let mut fitted = if mode == HandoffMode::Full {
            fit_at(limit, |level| self.render(level, extras.reads_threads, &extras.choices, &extras.recall))
        } else {
            fit_at(limit, |level| self.render_lean(mode, extras, level))
        };
        if mode.carries_diff() && !extras.choices.removed.contains(&Part::Diff) {
            fitted.text.push_str(&changes_block(extras.diff.as_deref()));
        }
        fitted
    }

    /// What every brief says first: whom it is from and where.
    fn push_head(&self, out: &mut String, what: &str) {
        let origin = &self.origin;
        out.push_str("# Handoff brief\n\n");
        out.push_str(&format!(
            "You are picking up work that was started in {}. This is {what} and not a transcript: look at the files yourself before you rely on it.\n\n",
            origin.product
        ));
        out.push_str(&format!("- Folder: {}\n", origin.folder));
        if let Some(branch) = &origin.branch {
            out.push_str(&format!("- Branch: {branch}\n"));
        }
        match &origin.session {
            Some(session) => out.push_str(&format!("- Came from: {}, session {session}\n", origin.product)),
            None => out.push_str(&format!("- Came from: {}\n", origin.product)),
        }
    }

    fn push_goal(&self, out: &mut String, level: &Level, left: &mut Vec<String>) {
        out.push_str("\n## Goal\n\n");
        if self.goal.is_empty() {
            out.push_str("Nothing was asked in the session.\n");
        } else {
            let (goal, was_cut) = cut(&self.goal, level.goal);
            out.push_str(&quote(&goal));
            out.push('\n');
            if was_cut {
                left.push("the first message was cut".to_string());
            }
        }
    }

    fn push_files(&self, out: &mut String, level: &Level, left: &mut Vec<String>) {
        out.push_str("\n## Files touched\n\n");
        if self.touched.is_empty() {
            out.push_str("None were seen.\n");
        } else {
            for path in self.touched.iter().take(level.files) {
                out.push_str(&format!("- {}\n", cut(path, 120).0));
            }
            if self.touched.len() > level.files {
                let more = self.touched.len() - level.files;
                out.push_str(&format!("- and {} more\n", count(more, "file", "files")));
                left.push(format!("{} not listed", count(more, "file", "files")));
            }
        }
    }

    fn push_plan(&self, out: &mut String, level: &Level, left: &mut Vec<String>) {
        out.push_str("\n## Plan\n\n");
        if self.plan.is_empty() {
            out.push_str("No plan was kept.\n");
        } else {
            for step in self.plan.iter().take(level.steps) {
                let mark = match step.status {
                    StepStatus::Done => "[x]",
                    StepStatus::Doing => "[~]",
                    StepStatus::Pending => "[ ]",
                };
                let note = if step.status == StepStatus::Doing { " (in progress)" } else { "" };
                out.push_str(&format!("- {mark} {}{note}\n", step.what));
            }
            if self.plan.len() > level.steps {
                let more = self.plan.len() - level.steps;
                out.push_str(&format!("- and {} more\n", count(more, "step", "steps")));
                left.push(format!("{} of the plan not listed", count(more, "step", "steps")));
            }
        }
    }

    fn push_last(&self, out: &mut String, level: &Level, left: &mut Vec<String>) {
        out.push_str(&format!("\n## Where it stopped\n\nThe last thing {} said:\n\n", self.origin.product));
        if self.last.is_empty() {
            out.push_str("> (it said nothing)\n");
        } else {
            let (last, was_cut) = cut(&self.last, level.last);
            out.push_str(&quote(&last));
            out.push('\n');
            if was_cut || self.last_len > self.last.chars().count() {
                left.push(format!("the last message is cut ({} characters in all)", crate::diff::thousands_en(self.last_len)));
            }
        }
    }

    fn render(&self, level: &Level, reads_threads: bool, choices: &Choices, recall: &recall::Picked) -> String {
        let mut left: Vec<String> = Vec::new();
        let mut out = String::new();
        self.push_head(&mut out, "a brief");
        if !choices.removed.contains(&Part::Goal) {
            self.push_goal(&mut out, level_for(level, Part::Goal, choices), &mut left);
        }

        if self.asks > 1 && !choices.removed.contains(&Part::Asked) {
            let asked = level_for(level, Part::Asked, choices);
            out.push_str("\n## What was asked after that, in order\n\n");
            let later: Vec<&String> = self.asked.iter().skip(1).collect();
            let shown = later.len().min(asked.tail);
            let between = self.asks - 1 - shown;
            if between > 0 {
                out.push_str(&format!("({} in between left out)\n", count(between, "message", "messages")));
                left.push(format!("{between} of the person's {} messages", self.asks));
            }
            let first_shown = later.len() - shown;
            let mut cut_any = false;
            for (at, ask) in later.iter().skip(first_shown).enumerate() {
                let (words, was_cut) = cut(ask, asked.ask);
                cut_any |= was_cut;
                out.push_str(&numbered(self.asks - shown + at + 1, &words));
                out.push('\n');
            }
            if cut_any {
                left.push("some messages were cut".to_string());
            }
        }

        match recall.section() {
            Some(section) => out.push_str(&format!("\n## Decisions\n\n{section}")),
            None => out.push_str(&format!("\n## Decisions\n\n{}", recall::NONE_RECORDED)),
        }
        if !choices.removed.contains(&Part::Files) {
            self.push_files(&mut out, level_for(level, Part::Files, choices), &mut left);
        }
        if !choices.removed.contains(&Part::Plan) {
            self.push_plan(&mut out, level_for(level, Part::Plan, choices), &mut left);
        }
        if !choices.removed.contains(&Part::Last) {
            self.push_last(&mut out, level_for(level, Part::Last, choices), &mut left);
        }
        push_left(&mut out, &left, &payload::left_by_person(HandoffMode::Full, choices), &self.origin, reads_threads);
        out
    }

    /// The brief of the two lean modes: the goal and the plan in both; with the to-dos, which the plan only has by itself, and with where it
    /// stopped and the files, which the summary has (its changes come after, in `changes_block`).
    fn render_lean(&self, mode: HandoffMode, extras: &Extras, level: &Level) -> String {
        let mut left: Vec<String> = Vec::new();
        let mut out = String::new();
        let what = if mode.carries_diff() { "a summary of it, with the changes it made" } else { "the plan of it and its to-dos" };
        let choices = &extras.choices;
        let kept = |part: Part| !choices.removed.contains(&part);
        self.push_head(&mut out, what);
        out.push_str(&format!("- Carries: {}\n", mode.label()));
        if kept(Part::Goal) {
            self.push_goal(&mut out, level_for(level, Part::Goal, choices), &mut left);
        }
        // What was written down for this work goes along at every level: it is not what was said in the session, and a rule is told whatever the person chose to carry of the rest.
        if let Some(section) = extras.recall.section() {
            out.push_str(&format!("\n## Decisions\n\n{section}"));
        }
        if kept(Part::Plan) {
            self.push_plan(&mut out, level_for(level, Part::Plan, choices), &mut left);
        }
        if kept(Part::Todos) {
            push_todos(&mut out, &extras.todos, level_for(level, Part::Todos, choices), !mode.carries_diff(), &mut left);
        }
        if mode.carries_diff() {
            if kept(Part::Last) {
                self.push_last(&mut out, level_for(level, Part::Last, choices), &mut left);
            }
            if kept(Part::Files) {
                self.push_files(&mut out, level_for(level, Part::Files, choices), &mut left);
            }
        } else {
            out.push_str("\nWhat was said in the session is not in this brief, and neither are the changes it made.\n");
        }
        push_left(&mut out, &left, &payload::left_by_person(mode, choices), &self.origin, extras.reads_threads);
        out
    }
}

/// The foot of a brief that had to leave something out. It says too where the whole of it is: the earlier Thread, by the id that its agent
/// knows it by. Where the Thread that takes the brief up has the tool that reads it (`thread_read`, `reads_threads`) the foot names the tool, so that the
/// agent can look up what it had no room for; where it has none (a Thread begun with no Cursio tools, which is what `chat_tools` says unless it is
/// switched on) the foot says where the earlier Thread is, its agent, its session and its folder, and nothing of a tool that is not there (b627). Only an
/// id that the tool takes is said, and a brief that left nothing out says none of it. The words of the first message (`first_prompt`) stay as they are:
/// `carried_from` reads them back.
fn push_left(out: &mut String, left: &[String], by_person: &[Part], origin: &Origin, reads_threads: bool) {
    if left.is_empty() && by_person.is_empty() {
        return;
    }
    if !left.is_empty() {
        out.push_str("\n## Left out to fit\n\n");
        for note in left {
            out.push_str(&format!("- {note}\n"));
        }
    }
    // What the person asked to leave out is said apart from what did not fit: the next agent is not to think that it was too long.
    if !by_person.is_empty() {
        out.push_str("\n## Left out at the person's request\n\n");
        for part in by_person {
            out.push_str(&format!("- {}\n", part.brief_name()));
        }
    }
    let Some(session) = origin.session.as_deref().filter(|session| crate::project::threads::fit_id(session)) else {
        return;
    };
    if reads_threads {
        out.push_str(&format!("- Earlier Thread, session {session}: read it with the `thread_read` tool\n"));
    } else if origin.folder.is_empty() {
        out.push_str(&format!("- Earlier Thread: {}, session {session}\n", origin.product));
    } else {
        out.push_str(&format!("- Earlier Thread: {}, session {session}, in {}\n", origin.product, origin.folder));
    }
}

/// The agent's to-do list, phase by phase, as far as the level of detail has room: `always` says it even where there is none.
fn push_todos(out: &mut String, todos: &[Phase], level: &Level, always: bool, left: &mut Vec<String>) {
    let total: usize = todos.iter().map(|phase| phase.tasks.len()).sum();
    if total == 0 {
        if always {
            out.push_str("\n## To-dos\n\nNo to-dos were kept.\n");
        }
        return;
    }
    out.push_str("\n## To-dos\n");
    let mut room = level.steps.max(1);
    for phase in todos {
        if room == 0 {
            break;
        }
        out.push_str(&format!("\n### {}\n\n", crate::report::redact(&cut(&plain(&phase.name), 120).0)));
        for task in phase.tasks.iter().take(room) {
            let (mark, note) = match task.status {
                TodoStatus::Completed => ("[x]", String::new()),
                TodoStatus::InProgress => ("[~]", " (in progress)".to_string()),
                TodoStatus::Pending => ("[ ]", String::new()),
                TodoStatus::Abandoned => ("[-]", " (given up)".to_string()),
                TodoStatus::Blocked => ("[!]", task.blocker.as_ref().map_or(" (blocked)".to_string(), |why| format!(" (blocked: {})", cut(&plain(why), 80).0))),
            };
            out.push_str(&format!("- {mark} {}{note}\n", crate::report::redact(&cut(&plain(&task.content), 200).0)));
        }
        room = room.saturating_sub(phase.tasks.len());
    }
    let shown = level.steps.max(1).min(total);
    if total > shown {
        let more = total - shown;
        out.push_str(&format!("- and {} more\n", count(more, "to-do", "to-dos")));
        left.push(format!("{more} of the to-dos not listed"));
    }
}

/// How the changes of the folder come into a brief: as a git diff, secrets taken out, in a fence that no line of it can end, cut at a line
/// where it is longer than `MOST_DIFF`. Where they could not be read, or there are none, it says so.
fn changes_block(diff: Option<&str>) -> String {
    let mut out = String::from("\n## Changes (git diff)\n\n");
    match diff {
        None => out.push_str("The changes could not be read here: run `git diff` in the folder to see them.\n"),
        Some(patch) if patch.trim().is_empty() => out.push_str("Nothing is uncommitted in the folder.\n"),
        Some(patch) => {
            let (kept, more) = clip_lines(&crate::report::redact(patch), MOST_DIFF);
            let longest = kept.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
            let fence = "`".repeat(longest.max(2) + 1);
            out.push_str(&format!("{fence}diff\n{}\n{fence}\n", kept.trim_end()));
            if more > 0 {
                out.push_str(&format!("\n[the diff goes on: {} left out to fit]\n", count(more, "more line", "more lines")));
            }
        }
    }
    out
}

/// The first lines of a text that are in `most` bytes, and how many lines are left out after them. Bytes, so that a patch of text
/// that is not Latin cannot be four times as long as its limit says in the message that carries it (a chat refuses a long one).
fn clip_lines(text: &str, most: usize) -> (String, usize) {
    if text.len() <= most {
        return (text.to_string(), 0);
    }
    let mut kept = String::new();
    let mut used = 0;
    let mut lines = text.lines();
    for line in lines.by_ref() {
        let width = line.len() + 1;
        if used + width > most && !kept.is_empty() {
            return (kept, 1 + lines.count());
        }
        kept.push_str(line);
        kept.push('\n');
        used += width;
    }
    (kept, 0)
}

// ---- the first thing the next agent is told ------------------------------------------------------------------------

/// Where the next agent reads the brief.
pub enum Where<'a> {
    /// In a file, on the computer it runs on.
    File(&'a Path),
    /// In the words of the first message itself: for an agent that cannot read a file of this computer.
    Inline(&'a str),
}

/// The first message of the agent that goes on with the work. A file is named in one line, which can be typed or sent anywhere;
/// the inline form has the brief after a line of its own.
pub fn first_prompt(from: &str, folder: &str, brief: Where) -> String {
    let lead = format!("You are continuing work that was started in {from}, in {folder}.");
    let care = "It is a brief and not a transcript, so look at the files yourself before you rely on it. Then carry on from where it stopped.";
    match brief {
        Where::File(path) => format!(
            "{lead} Read the handoff brief at {} first: it says what was asked, which files were touched, the plan and where it stopped. {care}",
            path.display()
        ),
        Where::Inline(text) => format!("{lead} The handoff brief follows: it says what was asked, which files were touched, the plan and where it stopped. {care}\n\n{text}"),
    }
}

/// The pointer that a NEW Thread of the same agent begins from, in the place of one whose session the agent no longer has: what the rows of the old Thread say, made as a
/// switch of agent makes it (`first_prompt`), with the brief in the words of the message because the agent has no file of that session to point to. None where nothing was
/// asked in the Thread and the agent said nothing (there is nothing to go on from: the new Thread begins blank, as it always did). The window keeps it back for the person's
/// own first words (`quiet_prelude`) and never says it by itself.
pub fn gone_session_prompt(who: &str, folder: &str, session: Option<&str>, items: &[Item]) -> Option<String> {
    let origin = Origin { product: who.to_string(), session: session.map(str::to_string), folder: folder.to_string(), branch: None };
    let brief = Brief::from(&View { origin, items, changed: &[] });
    if brief.asks == 0 && brief.last.is_empty() {
        return None;
    }
    Some(first_prompt(who, folder, Where::Inline(&brief.to_markdown(DEFAULT_LIMIT))))
}

/// What the first message of a Thread says of where its work came from, read back out of the words that `first_prompt` wrote: the agent the work
/// was started in, the folder, and the file the brief is in where the message names one (an inline brief has none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub from: String,
    pub folder: String,
    pub file: Option<PathBuf>,
}

/// The words that the quiet note of a switch begins with, `Continued with Codex · Summary`: the divider that a Thread that went on with another
/// agent in its own pane has between the old messages and the new, and that the card of the pointer after it is told by (`chat_ui::carried`). A
/// conversation that is seeded again (a third agent, a rewind) keeps the notes that begin so (`chat_restart::seed`).
pub const CONTINUED: &str = "Continued with ";

/// Whether a note is the divider of a switch of agent: the words of `CONTINUED`, or the note of a return to an agent that was in the Thread before (`back::is_note`), which says which
/// session it went on in. A conversation that is seeded again keeps every one of them, and the Thread finds where a stay began by the last.
pub fn is_seam(text: &str) -> bool {
    text.starts_with(CONTINUED) || back::is_note(text)
}

/// How `first_prompt` begins, and the words that stand round the path of the file in its first form and after the folder in its second.
const CARRIED_LEAD: &str = "You are continuing work that was started in ";
const CARRIED_FILE_MARK: &str = ". Read the handoff brief at ";
const CARRIED_FILE_END: &str = " first: it says what was asked,";
const CARRIED_INLINE_MARK: &str = ". The handoff brief follows:";
/// The longest name of an agent that is taken for one: a line that goes on is some other text that began the same way.
const CARRIED_NAME_MAX: usize = 80;

/// Whether `text` is the first message that `first_prompt` makes, and what it says. The window shows such a message as a small card when the work
/// was continued in the pane it is in (`chat_ui::carried`), and it must not take a message of a person's for one: every word of the form has to
/// be there, in order, or it is none. Never panics, whatever the text.
pub fn carried_from(text: &str) -> Option<Carried> {
    let rest = text.strip_prefix(CARRIED_LEAD)?;
    let (from, rest) = rest.split_once(", in ")?;
    if from.trim().is_empty() || from.chars().count() > CARRIED_NAME_MAX || from.contains('\n') {
        return None;
    }
    // The form is the one whose words come first: the brief that follows the second form may itself hold an earlier pointer, with the words of
    // the first, and that must not turn the message into one that names a file.
    let (file_at, inline_at) = (rest.find(CARRIED_FILE_MARK), rest.find(CARRIED_INLINE_MARK));
    match (file_at, inline_at) {
        (Some(file), Some(inline)) if inline < file => Some(Carried { from: from.to_string(), folder: rest[..inline].to_string(), file: None }),
        (Some(file), _) => {
            let after = &rest[file + CARRIED_FILE_MARK.len()..];
            let (path, _) = after.split_once(CARRIED_FILE_END)?;
            if path.trim().is_empty() || path.contains('\n') {
                return None;
            }
            Some(Carried { from: from.to_string(), folder: rest[..file].to_string(), file: Some(PathBuf::from(path)) })
        }
        (None, Some(inline)) => Some(Carried { from: from.to_string(), folder: rest[..inline].to_string(), file: None }),
        (None, None) => None,
    }
}

/// How many lines at the top of a brief are looked at for the line that says the session it came from (`push_head` writes it within the first nine, and an inline brief has the
/// pointer's own sentences before them).
const BRIEF_HEAD_LINES: usize = 20;
/// How many bytes of a brief's file are read to find that line: its head is a few hundred.
const BRIEF_HEAD_BYTES: u64 = 8 * 1024;

/// The session that a brief says the work came from: the id in its line `- Came from: omp, session 01a2...` (`Brief::push_head`), read from the top of the markdown. None for
/// a brief that names no session (the agent had not said one) and for a word that cannot be an id (`sessions::valid_session_id`: it is a word of a person's, not of the window).
pub fn session_of_brief(markdown: &str) -> Option<String> {
    markdown.lines().take(BRIEF_HEAD_LINES).find_map(|line| {
        let (_, id) = line.strip_prefix("- Came from: ")?.rsplit_once(", session ")?;
        let id = id.trim();
        (crate::sessions::valid_session_id(id) && id.len() <= 200).then(|| id.to_string())
    })
}

/// The sessions that the work of a Thread was continued from, read back out of the messages that stand above its own session, for a Thread that was continued before the
/// window kept them (`chat_kept::Kept::carried`): each pointer among them (`carried_from`) names the brief of its own switch, and the brief's head says the session it came
/// from. The oldest first, each once. A brief that is in the words of the pointer (an inline one) is read from them; one in a file is read only when the file is in `folder`
/// (the one the briefs are saved in: the words of a message that look like a pointer send the window to no other file) and only its first bytes; one that is gone, or
/// says no session, adds nothing.
pub fn sessions_before<'a>(messages: impl IntoIterator<Item = &'a str>, folder: &Path) -> Vec<String> {
    use std::io::Read as _;
    let mut found: Vec<String> = Vec::new();
    for text in messages {
        let Some(pointer) = carried_from(text) else { continue };
        let session = match pointer.file {
            None => session_of_brief(text),
            Some(file) => {
                if file.parent() != Some(folder) {
                    continue;
                }
                let mut head = Vec::new();
                let read = std::fs::File::open(&file).and_then(|opened| opened.take(BRIEF_HEAD_BYTES).read_to_end(&mut head));
                if read.is_err() {
                    continue;
                }
                session_of_brief(&String::from_utf8_lossy(&head))
            }
        };
        if let Some(session) = session
            && !found.contains(&session)
        {
            found.push(session);
        }
    }
    found
}

/// What stands between the pointer to a brief and the person's own words where a switch did not say the pointer at once (`workspace::quiet_switch`,
/// `fix176_thread_across_agents` t7): the pointer goes as the first part of the person's next message. The line is for the agent, who reads it as
/// the end of the brief; the window reads it as the place to cut the message in two, the card of the pointer and the person's words (`split_pointer`).
pub const FIRST_WORDS_MARK: &str = "\n\n---\nThe person's first message to you follows.";

/// The prelude of a quiet switch: the pointer and the line that says that the person's words come after it (`chat_restart::take_prelude` adds them).
pub fn quiet_prelude(pointer: &str) -> String {
    format!("{pointer}{FIRST_WORDS_MARK}")
}

/// The pointer inside a prelude that `quiet_prelude` made, and none for any other text (the brief that an arrow back puts in front of a message
/// is a prelude too, and it has no pointer).
pub fn pointer_of_prelude(prelude: &str) -> Option<&str> {
    let pointer = prelude.strip_suffix(FIRST_WORDS_MARK)?;
    carried_from(pointer).map(|_| pointer)
}

/// A message that went with the pointer of a quiet switch, in its two parts: the pointer and the person's own words. None for every other message,
/// and for one with no words of the person's after the line (it is the pointer alone, which the window shows as it always showed it).
pub fn split_pointer(text: &str) -> Option<(&str, &str)> {
    let (pointer, rest) = text.split_once(FIRST_WORDS_MARK)?;
    carried_from(pointer)?;
    let words = rest.strip_prefix("\n\n").unwrap_or(rest);
    (!words.trim().is_empty()).then_some((pointer, words))
}

/// The fewest letters of a title that can be taken for a cut of a pointer: a shorter one says too little to be told from any other text.
pub const CUT_LEAST: usize = 16;

/// The most letters of a title, and of the beginning of a message, that are looked at for a cut: a title is a line, and a brief that a pointer carries
/// inline is not read for it.
const CUT_LOOKED_AT: usize = 4096;

/// Whether `title` is a CUT of the pointer in one of `messages` (`b715`): what an agent that names its session after its first message makes of a first
/// message that is the pointer of a switch, its first letters and an ellipsis (`You are continuing work that was started in omp, in /Users/ann Read the
/// h...`), whether the pointer went alone or with the person's first words after it. There is ONE reading of what a pointer is, `carried_from`: only a
/// message that it reads, the lead and the place and the form that names the brief, counts, and so only among the messages that this Thread's own switch made.
/// A message of the person's that merely begins with the same words is none of them, and a title that is a cut of it is a title. The words are compared
/// with each run of spaces and line breaks made one space (an agent that names a session makes one line of it), a cut of fewer than `CUT_LEAST` letters is
/// not looked at, and no text makes it panic.
pub fn is_cut_of_a_pointer<'a>(title: &str, messages: impl IntoIterator<Item = &'a str>) -> bool {
    let cut = squashed(title.trim().trim_end_matches(['\u{2026}', '.']));
    if !(CUT_LEAST..=CUT_LOOKED_AT).contains(&cut.chars().count()) {
        return false;
    }
    messages
        .into_iter()
        .filter(|text| carried_from(text).is_some())
        .any(|text| squashed(&text.chars().take(CUT_LOOKED_AT * 2).collect::<String>()).starts_with(&cut))
}

/// The words of `text` with each run of spaces and line breaks made one space, and none at either end.
fn squashed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A word as a shell takes it: as it is when it is plain, else in single quotes. That is the spelling of sh, bash, zsh and the shells that read as they
/// do; PowerShell and `cmd` read a word in another way (`word_in`).
pub fn shell_word(word: &str) -> String {
    let plain = |ch: char| ch.is_ascii_alphanumeric() || "_@%+=:,./-".contains(ch);
    if !word.is_empty() && word.chars().all(plain) { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// `word` as one word of a line that is typed into a shell of this `dialect`: `shell_word` for sh, and for PowerShell and `cmd` the spelling that
/// `os_shell::Typed` has of them (what `os_shell::start_line_in` spells the prompt of a plugin's `agents.start` by): a `'` is written twice in PowerShell, and
/// `cmd` has the `"` only. None where the shell has no spelling of the word: a line break is a key to the line editor of those two, and `cmd` has none of a `"`.
pub(crate) fn word_in(dialect: crate::os_shell::Dialect, word: &str) -> Option<String> {
    use crate::os_shell::{Cmd, Dialect, PowerShell, Typed as _};
    match dialect {
        Dialect::Posix => Some(shell_word(word)),
        Dialect::PowerShell => PowerShell.quote(word),
        Dialect::Cmd => Cmd.quote(word),
    }
}

/// The dialect of the shell that a new tab of the window starts with, which is the one a line typed into it is spelt for: on a Unix the POSIX one
/// always, as every line of the hand-off was written; on Windows that of the shell the pane is started with (`pty::user_shell`), so that what is typed
/// into a PowerShell tab is not spelt for sh.
pub(crate) fn tab_dialect() -> crate::os_shell::Dialect {
    #[cfg(windows)]
    {
        crate::os_shell::dialect_of(Path::new(&crate::pty::user_shell()))
    }
    #[cfg(not(windows))]
    {
        crate::os_shell::Dialect::Posix
    }
}

/// `command`, a line that is typed in a shell to start an agent, with the flag that keeps the agent in `folder` where its card says it would leave
/// it (`vendors::launch_folder`: omp started in the person's home folder works in `/tmp`). It is the last word of the line, so a first message that is
/// put after it still comes last. The line as it is for a program that no card has the fact for, for a folder that is not the home, for a line that
/// names the flag already, and for one that has a `--` in it. The flag is one word of the shell it is typed into (`word_in`), so a folder with a space or an
/// apostrophe in its name is one word in each; where that shell has no spelling of it, the flag is left out, which is the line as it was before there was one.
pub(crate) fn command_kept_in_for(dialect: crate::os_shell::Dialect, command: &str, folder: &Path) -> String {
    let words: Vec<String> = command.split_whitespace().map(str::to_string).collect();
    let Some(spec) = words.first().and_then(|program| crate::vendors::by_binary(program)).map(|vendor| vendor.spec()) else { return command.to_string() };
    match spec.launch_folder.flag_for(&words, folder, crate::procinfo::home().as_deref()) {
        Some(flag) if !words.iter().any(|word| word == "--") => match word_in(dialect, &flag) {
            Some(word) => format!("{command} {word}"),
            None => command.to_string(),
        },
        _ => command.to_string(),
    }
}

/// What is typed in a shell of this `dialect` to start an agent in its own screen (`command`, as the list of agents has it) with a first message: the
/// agent takes it as its first message when it starts, so nothing is typed into its screen before its prompt is there. The message is one word of that shell
/// (`word_in`); None where the shell has no spelling of it, and nothing can be typed.
pub(crate) fn terminal_with_prompt_for(dialect: crate::os_shell::Dialect, product: Product, command: &str, prompt: &str) -> Option<String> {
    let word = word_in(dialect, prompt)?;
    let flag = product
        .spec()
        .initial_prompt_flag
        .or_else(|| crate::agents::first_words_flag(product.key()))
        .unwrap_or_default();
    Some(format!("{command} {flag}{word}"))
}

/// `command_kept_in_for` for sh, the spelling that the pins of the hand-off hold.
#[cfg(test)]
pub fn command_kept_in(command: &str, folder: &Path) -> String {
    command_kept_in_for(crate::os_shell::Dialect::Posix, command, folder)
}

/// `terminal_with_prompt_for` for sh, which has a spelling of every text.
#[cfg(test)]
pub fn terminal_with_prompt(product: Product, command: &str, prompt: &str) -> String {
    terminal_with_prompt_for(crate::os_shell::Dialect::Posix, product, command, prompt).expect("sh has a spelling of every text")
}

/// The most bytes of a line that are typed into a fresh shell as they are. The line is typed when the shell's terminal is first seen without echo, and no
/// later than 2.5 s after the start (`pty::wait_for_prompt`), so on a loaded Mac it often comes before the shell has read a byte of its startup files, and
/// the terminal holds what is typed for it in a queue of 1,024 bytes. Measured with a shell that sleeps 3 s: a text on one line of 1,023 bytes reached the
/// agent and one of 1,046 bytes never started it (the line is never completed); a text of several lines arrived whole at 1,000 bytes and was garbled now and
/// then at 1,500 (`fix201`, `early_typing.py`). What is longer goes by a file.
pub const MOST_TYPED_LINE: usize = 1_000;

/// How a shell is told to take the text of a file as ONE word, which is what a first message is (`b913`: `fix201` wrote the one line there was, for the
/// shells that read `"$(...)"`, and fish before 3.4, csh and tcsh were given a line they cannot read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileReader {
    /// `"$(cat FILE; rm -f FILE)"`: sh, bash, zsh, dash, ksh and the shells made like them.
    Posix,
    /// `(string join \n (cat FILE; rm -f FILE))`: fish's own substitution, which every version reads (`$(...)` only from 3.4). Fish cuts what a substitution
    /// prints into a word for each line, and `string join` puts the lines back together as one word.
    Fish,
    /// `` "`cat FILE; rm -f FILE`" ``: the backquotes of csh and tcsh, which have no `$(...)`. Inside double quotes they still cut the output into a word
    /// for each LINE, so they carry a text of one line and no other (`takes`).
    Csh,
}

impl FileReader {
    /// Whether this shell gives `text` to the agent as one word, as it is. Only csh cannot take a text with a line break in it.
    pub fn takes(self, text: &str) -> bool {
        self != FileReader::Csh || !text.contains(['\n', '\r'])
    }
}

/// The reader of a shell by its name (`pty::shell_name`: `zsh`; a path, and the dash that a login shell has in front of its name, are not part of it), and
/// none for a shell that has no line to read a file with: nu, xonsh, elvish, PowerShell, `cmd`, and any name that is not known. The text of those is typed
/// whole, as a short one is: a line that is not read is worse than one that is long.
pub fn file_reader_of(shell: &str) -> Option<FileReader> {
    let name = Path::new(shell.trim()).file_name()?.to_str()?.trim_start_matches('-');
    match name {
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash" | "mksh" | "rbash" | "yash" | "posh" => Some(FileReader::Posix),
        "fish" => Some(FileReader::Fish),
        "csh" | "tcsh" => Some(FileReader::Csh),
        _ => None,
    }
}

/// Whether a line that reads `text` from a file can be typed into `shell`.
pub fn reads_from_file(shell: &str, text: &str) -> bool {
    file_reader_of(shell).is_some_and(|reader| reader.takes(text))
}

/// The line typed in a fresh shell to start `command` with the text of `file` as its first message: the shell reads the file and removes it in the same
/// word, so the line is a hundred bytes however long the text is, and nothing is left in the folder once the agent has the text. The agent gets the text
/// whole (the shell takes it as one word, line breaks and all). The line is written the way `reader` reads it. None where the agent has no way to take a
/// first message on its command line.
pub fn start_line_from_file(command: &str, file: &Path, reader: FileReader) -> Option<String> {
    let program = crate::agents::binary_of(command)?;
    let name = Path::new(program).file_name()?.to_str()?;
    let flag = crate::agents::first_words_flag(name)?;
    let file = shell_word(&file.display().to_string());
    Some(match reader {
        FileReader::Posix => format!("{command} {flag}\"$(cat {file}; rm -f {file})\""),
        FileReader::Fish => format!("{command} {flag}(string join \\n (cat {file}; rm -f {file}))"),
        FileReader::Csh => format!("{command} {flag}\"`cat {file}; rm -f {file}`\""),
    })
}

/// `typed`, the line that starts `command` with `text` as its first message, when it is short enough to be typed as it is (`MOST_TYPED_LINE`); else a line that
/// reads `text` from a file that is written in `dir` (`save`: a file only its owner reads, named `<time>-<why>-to-<agent>.md`), written for `shell`, the one
/// that will read the line (`pty::shell_name`). A shell that has no line for it (`reads_from_file`) is given `typed`, and no file is written. A file that
/// cannot be written leaves `typed` too: a line that may arrive changed is better than an agent that is not started.
pub fn typed_or_from_file(command: &str, typed: String, text: &str, why: &str, dir: &Path, now: u64, shell: &str) -> String {
    if typed.len() <= MOST_TYPED_LINE {
        return typed;
    }
    let agent = crate::agents::binary_of(command).and_then(|program| Path::new(program).file_name().and_then(|name| name.to_str()));
    // Nothing is written for an agent that has no way to take a first message, or for a shell that has no line to read the file with: it would stay.
    let reader = file_reader_of(shell).filter(|reader| reader.takes(text));
    let from_file = agent
        .filter(|agent| crate::agents::first_words_flag(agent).is_some())
        .zip(reader)
        .and_then(|(agent, reader)| save(dir, why, agent, text, now).ok().and_then(|file| start_line_from_file(command, &file, reader)));
    from_file.unwrap_or(typed)
}

/// Whether a line of `line_len` bytes was typed whole although it is too long to be (`MOST_TYPED_LINE`) because `shell` has no line to read `text` from a
/// file with (`reads_from_file`): a person is told of it (`typed_whole_words`). A line that is long because a file could not be written is not this.
pub fn went_whole_for_the_shell(line_len: usize, shell: &str, text: &str) -> bool {
    line_len > MOST_TYPED_LINE && !reads_from_file(shell, text)
}

/// What a person is told when `went_whole_for_the_shell`: which shell it is and what it may come to. `who` is what is started on the text, as the window calls it.
pub fn typed_whole_words(shell: &str, who: &str) -> String {
    let name = Path::new(shell.trim()).file_name().and_then(|name| name.to_str()).map(|name| name.trim_start_matches('-')).filter(|name| !name.is_empty());
    let name = name.unwrap_or("The shell");
    format!("{name} cannot read a long text from a file, so the text is typed in whole: if {who} does not start, the line was too long for {name}")
}

/// The branch that the folder is on, read from the repository's HEAD file where it is (a worktree has a `.git` file that says where
/// its own is), and none for a folder that is no repository or a HEAD that is on no branch. Git itself is not asked: this is read
/// where a menu is opened.
pub fn branch_of(folder: &Path) -> Option<String> {
    let mut dir = Some(folder);
    while let Some(at) = dir {
        let dot = at.join(".git");
        let git_dir = if dot.is_dir() {
            Some(dot)
        } else if dot.is_file() {
            let said = crate::os_fs::read_note(&dot)?;
            let target = said.lines().find_map(|line| line.strip_prefix("gitdir:"))?.trim();
            Some(if Path::new(target).is_absolute() { PathBuf::from(target) } else { at.join(target) })
        } else {
            None
        };
        if let Some(git_dir) = git_dir {
            let head = crate::os_fs::read_note(&git_dir.join("HEAD"))?;
            return head.trim().strip_prefix("ref: refs/heads/").map(str::to_string).filter(|name| !name.is_empty());
        }
        dir = at.parent();
    }
    None
}

// ---- the file it is kept in ----------------------------------------------------------------------------------------

/// A name made of letters and digits for a file: `Claude Code` is `claude-code`. At most `MOST_SLUG` letters: the name of an agent is a
/// person's own text where it is one of theirs (an ACP agent can be called anything), and a file's name is at most 255 bytes, so a long
/// one made the brief a file that could not be made (and the hand-over went on with no brief, and no word of it).
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let joined = words.join("-");
    let cut = joined.get(..MOST_SLUG).unwrap_or(&joined).trim_end_matches('-');
    if cut.is_empty() { "agent".to_string() } else { cut.to_string() }
}

/// How many letters of an agent's name the file of a brief keeps (the name is there twice, with the time and the words between).
const MOST_SLUG: usize = 48;

/// Writes a brief where only the user can read it, as `<time>-<from>-to-<to>.md` in `dir`, and keeps the newest `MOST_KEPT` of the
/// briefs there. Where it is.
pub fn save(dir: &Path, from: &str, to: &str, markdown: &str, now: u64) -> std::io::Result<PathBuf> {
    use std::io::Write;
    use crate::os_fs::{DirBuilderExt, OpenOptionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let stem = format!("{}-{}-to-{}", crate::report::stamp(now), slug(from), slug(to));
    let mut tries = 0;
    let (path, mut file) = loop {
        let name = if tries == 0 { format!("{stem}.md") } else { format!("{stem}-{}.md", tries + 1) };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(file) => break (path, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && tries < 99 => tries += 1,
            Err(error) => return Err(error),
        }
    };
    if let Err(error) = file.write_all(markdown.as_bytes()) {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    prune(dir, MOST_KEPT);
    Ok(path)
}

/// The oldest briefs in `dir` go until `keep` are left: their names begin with the time, so the names are the order.
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut names: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "md") && path.is_file())
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(keep);
    for path in names.into_iter().take(extra) {
        std::fs::remove_file(path).ok();
    }
}

// ---- reading the file of a session that is over ----------------------------------------------------------------------

/// The text of the content of a message: it is a string, or a list of parts of which the ones that are words count.
pub(crate) fn words_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| matches!(part.get("type").and_then(Value::as_str), Some("text" | "input_text" | "output_text")))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// What the summary that Claude Code puts where it compacted a session begins with.
const COMPACT_SUMMARY: &str = "This session is being continued from a previous conversation";

/// Whether what a "user" line says is something a program added, and not the person: a wrapper in angle brackets, the
/// instructions of a folder that an agent puts in front of its first message, or the summary of a compacted session (a line that
/// has the flag `isCompactSummary` is known by `is_unsaid`, and one that was written before the flag is known by these words).
pub(crate) fn is_added(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with('<') || text.starts_with("# AGENTS.md") || text.starts_with("Caveat: The messages below") || text.starts_with(COMPACT_SUMMARY)
}

/// Whether a line of a Claude Code session is words that nobody of this session said: a helper's (`isSidechain`), a note that is meant for
/// the agent (`isMeta`), or the summary that stands where the session was compacted (`isCompactSummary`). The line that marks the place of the
/// cut (`system`, `subtype: compact_boundary`) is no message and the readers pass it by with the other lines that are not of the person or the agent.
pub(crate) fn is_unsaid(line: &Value) -> bool {
    ["isSidechain", "isMeta", "isCompactSummary"].iter().any(|flag| line.get(*flag).and_then(Value::as_bool) == Some(true))
}

/// The steps of a todo list in the words of any of the agents.
pub(crate) fn steps_in(list: &Value) -> Vec<Step> {
    list.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let what = ["content", "step", "title", "text"].iter().find_map(|key| item.get(*key).and_then(Value::as_str))?;
                    let status = match item.get("status").and_then(Value::as_str) {
                        Some("completed" | "done") => StepStatus::Done,
                        Some("in_progress" | "doing") => StepStatus::Doing,
                        _ => StepStatus::Pending,
                    };
                    Some(Step { what: what.to_string(), status })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The files that the lines of a patch name (`*** Update File: path`).
pub(crate) fn patched_files(text: &str, into: &mut Builder) {
    for line in text.lines() {
        if let Some(path) = ["*** Add File: ", "*** Update File: ", "*** Delete File: "].iter().find_map(|head| line.strip_prefix(head)) {
            into.edited(path.trim());
        }
    }
}

/// Every string in a piece of JSON, in the order they come (the ones that are far down are not looked for).
pub(crate) fn strings_in<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => out.push(text),
        Value::Array(items) => items.iter().take(20).for_each(|item| strings_in(item, out)),
        Value::Object(map) => map.values().take(20).for_each(|item| strings_in(item, out)),
        _ => {}
    }
}

/// What one line of a session file adds to a brief.
fn line_of(product: Product, line: &Value, into: &mut Builder) {
    let store = product.spec().sessions.unwrap_or(&crate::vendors::omp::SESSIONS);
    store.handoff_line(line, into);
}

/// Every line of the session whose newest file is `path` that is JSON, in order (see `for_each_line`). A thread of Codex that went on in a
/// second file after a rewind is the first file up to where the rewind was and then the second, and that is what is read.
fn for_each_line_of(product: Product, path: &Path, mut each: impl FnMut(&Value)) -> Option<()> {
    for_each_line_of_while(product, path, |value| {
        each(value);
        true
    })
}

/// `for_each_line_of` that stops when `each` says it has enough (false): a reader that keeps what it reads within a bound does not read what it would drop.
fn for_each_line_of_while(product: Product, path: &Path, mut each: impl FnMut(&Value) -> bool) -> Option<()> {
    if product != Product::Codex {
        return for_each_line_while(path, None, each);
    }
    // The newest file is the last, and the one that has to open: an earlier one was found to be there.
    let mut read = None;
    for piece in crate::sessions::codex::pieces(path) {
        read = for_each_line_while(&piece.path, piece.limit, &mut each);
    }
    read
}

/// Every line of a session file that is JSON, in order, with the bounds that reading a session has: a line that is not JSON, or is more
/// than a few megabytes, is let go of, and so are bytes that are not UTF-8 (the words around them are kept). Only the first `limit` bytes
/// of the file are read when it says. None where the file cannot be opened or read. The file is opened as a regular one only (a pipe that is named like a session
/// file is none, and is not waited for), and one that Codex packed is read as what it unpacks to.
pub(crate) fn for_each_line(path: &Path, limit: Option<u64>, mut each: impl FnMut(&Value)) -> Option<()> {
    for_each_line_while(path, limit, |value| {
        each(value);
        true
    })
}

/// `for_each_line` that stops at the line after which `each` says false: the lines that follow are not read.
fn for_each_line_while(path: &Path, limit: Option<u64>, mut each: impl FnMut(&Value) -> bool) -> Option<()> {
    let most = limit.map_or(MOST_READ, |limit| limit.min(MOST_READ));
    let mut reader = std::io::BufReader::new(crate::sessions::codex::open_rollout_within(path, most)?.take(most));
    let mut line: Vec<u8> = Vec::new();
    loop {
        line.clear();
        // One byte over the bound: a line that is longer than it is let go of to its end.
        let read = (&mut reader).take(MOST_LINE as u64 + 1).read_until(b'\n', &mut line).ok()?;
        if read == 0 {
            break;
        }
        if line.len() > MOST_LINE && line.last() != Some(&b'\n') {
            loop {
                let mut skipped = Vec::new();
                let more = (&mut reader).take(1 << 20).read_until(b'\n', &mut skipped).ok()?;
                if more == 0 || skipped.last() == Some(&b'\n') {
                    break;
                }
            }
            continue;
        }
        crate::os_fs::drop_mark(&mut line);
        let text = String::from_utf8_lossy(&line);
        if let Ok(value) = serde_json::from_str::<Value>(text.trim())
            && !each(&value)
        {
            break;
        }
    }
    Some(())
}

/// The brief of a session that its agent kept in a file, read a line at a time (`for_each_line`). None where the file cannot be
/// opened.
pub fn read_file(product: Product, path: &Path, origin: Origin, changed: &[String]) -> Option<Brief> {
    let mut builder = Builder::new();
    for_each_line_of(product, path, |value| line_of(product, value, &mut builder))?;
    Some(builder.finish(origin, changed))
}

/// One thing of a session that is over, as `read_rows` gives it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// What the person asked.
    Person(String),
    /// What the agent said.
    Agent(String),
    /// A file the agent changed, as its folder names it.
    Edited(String),
}

/// The last rows of a session, and how many it had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// The last `keep` rows, the oldest first.
    pub last: Vec<Row>,
    /// How many rows the session has in all.
    pub total: usize,
    /// How many of them are the person's.
    pub asks: usize,
}

/// The last `keep` rows of a session that its agent kept in a file: what the person asked, what the agent said, and the files it
/// changed, in the order they came, from the same lines and with the same bounds as `read_file` reads them (a line is made into a
/// brief of its own, so the secrets and the control characters that a brief leaves out are left out here too). Nothing else of the file
/// is kept: no tool output, no picture. A file that is changed again right after itself is one row. Memory is bounded by `keep`, however
/// long the session was. None where the file cannot be opened; `folder` is where the session was, so that a file is named from it.
pub fn read_rows(product: Product, path: &Path, folder: &str, keep: usize) -> Option<Rows> {
    let mut rows = Rows::default();
    let mut last: VecDeque<Row> = VecDeque::new();
    let origin = Origin { folder: folder.to_string(), ..Origin::default() };
    for_each_line_of(product, path, |value| {
        let mut one = Builder::new();
        line_of(product, value, &mut one);
        let brief = one.finish(origin.clone(), &[]);
        let made = [(!brief.goal.is_empty()).then_some(Row::Person(brief.goal)), (!brief.last.is_empty()).then_some(Row::Agent(brief.last))]
            .into_iter()
            .flatten()
            .chain(brief.touched.into_iter().map(Row::Edited));
        for row in made {
            if matches!(row, Row::Edited(_)) && last.back() == Some(&row) {
                continue;
            }
            rows.total += 1;
            rows.asks += usize::from(matches!(row, Row::Person(_)));
            last.push_back(row);
            if last.len() > keep {
                last.pop_front();
            }
        }
    })?;
    rows.last = last.into();
    Some(rows)
}

/// One thing that the person or the agent said in a session, whole, as it was written: nothing cut, nothing taken out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spoken {
    /// Whether it was the person's (the agent's otherwise).
    pub by_person: bool,
    pub text: String,
}

/// What a file that carries one passage of an earlier Thread says first, up to who said it (`quote_voice`): the agent is told what it is given. These words are for the agent and not for the
/// window, so they are English in every language of the window, as the brief of a hand-off is.
pub const QUOTE_HEAD: &str = "A passage that the user quoted from an earlier conversation, said by ";

/// Who said a passage that is quoted, as `QUOTE_HEAD` goes on.
pub fn quote_voice(by_person: bool) -> &'static str {
    if by_person { "the user" } else { "the agent" }
}

/// What `read_spoken` read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// What was said, oldest first.
    pub spoken: Vec<Spoken>,
    /// The session has more than the bound allowed: what is here is its beginning, and what came after it was not read.
    pub cut: bool,
}

/// Everything that the person and the agent said in a session that its agent kept in a file, oldest first, whole: the same lines and the same bounds on a line as
/// `read_file` reads them, and the same judgement of what is said and what a program added (the agent's own reader of a line). No tool output and no picture is kept, and no
/// reasoning. The words are not shortened and no secret is taken out of them: whoever chooses among them sees them as they are. At most `most` bytes of words are kept;
/// a session that has more is read to where the bound was reached and says so (`Told::cut`), which keeps what is first the same whatever came after. None where the file cannot be opened.
pub fn read_spoken(product: Product, path: &Path, most: usize) -> Option<Told> {
    let mut told = Told::default();
    let mut bytes = 0usize;
    for_each_line_of_while(product, path, |value| {
        if told.cut {
            return false;
        }
        let mut one = Builder::recording();
        line_of(product, value, &mut one);
        for spoken in one.heard.take().unwrap_or_default() {
            if spoken.text.trim().is_empty() {
                continue;
            }
            bytes += spoken.text.len();
            if bytes > most {
                told.cut = true;
                return false;
            }
            told.spoken.push(spoken);
        }
        true
    })?;
    Some(told)
}

// ---- forking -------------------------------------------------------------------------------------------------------

/// What an agent said it can do, as far as it matters for forking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// `sessionCapabilities.fork` was in what it answered to `initialize`.
    pub fork: bool,
}

/// How an agent forks a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// Over ACP, in a chat: `session/fork`, and the chat goes on in the session that it makes.
    AcpFork,
    /// The agent's own screen, with these words after its name (`claude --resume ID --fork-session`).
    ResumeFlag(Vec<String>),
    /// The agent's own screen, started by a command of its own (`codex fork ID`).
    Subcommand(Vec<String>),
}

/// How `product` forks the session `id`, or none where it cannot.
///
/// `chat` is what a conversation that is going on knows: what the agent said it can do. The agent's own screen, and the row of a
/// session that is over, ask nothing of it (`None`): they go by what each agent's own program offers.
/// - Claude Code: `--resume ID --fork-session`, in its own screen. A chat of it (the adapter) forks only if it says it can.
/// - Codex: `codex fork ID`, in its own screen; a chat of it only if it says it can.
/// - omp: over ACP (`session/fork`, which it states), in a chat. Its own screen has no flag for it (it has `--resume` and `--continue`).
/// - pi: `pi --fork ID` on its own screen (its card), and in a chat over its own protocol, where its bridge answers `session/fork` with pi's `clone`.
/// - Cursor Agent: where the program on this computer is the unified one (`vendors::cursor::kind`), `--resume ID --fork-session` in its own screen, which its help lists beside `--resume`; its handshake
///   says it does not fork over ACP, so a chat of it forks from a brief. Cursor's own older program has no such word.
/// - OpenCode: nothing that is known of its own screen; a chat of it forks if it says it can, and the row of a session that is over has no Fork for it.
///
/// `kind` is the program that `cursor-agent` is on the computer that runs the session: `vendors::cursor::kind::here` for this computer, `vendors::cursor::kind::on` for another, whose own program
/// is the one that forks its sessions.
pub fn fork_route_on(product: Product, chat: Option<Capabilities>, id: &str, kind: crate::vendors::cursor::kind::ProgramKind) -> Option<Route> {
    // Only an id that the agent could have written is put in a command (see `Product::resume`).
    product.resume(id)?;
    match chat {
        Some(said) => said.fork.then_some(Route::AcpFork),
        None => {
            // The words of the card, with the session where `{id}` stands.
            let with_id = |words: &[&str]| -> Vec<String> { words.iter().map(|word| if *word == "{id}" { id.to_string() } else { word.to_string() }).collect() };
            match product.spec().fork_for(kind) {
                ForkOnScreen::ResumeFlag(words) => Some(Route::ResumeFlag(with_id(words))),
                ForkOnScreen::Subcommand(words) => Some(Route::Subcommand(with_id(words))),
                ForkOnScreen::Acp => Some(Route::AcpFork),
                ForkOnScreen::No => None,
            }
        }
    }
}

/// `fork_route_on` for the program on this computer, as the tests of the routes ask it.
#[cfg(test)]
pub fn fork_route(product: Product, chat: Option<Capabilities>, id: &str) -> Option<Route> {
    fork_route_on(product, chat, id, crate::vendors::cursor::kind::here())
}

impl Route {
    /// What is typed in a shell to fork the session `id` of `product` by this route.
    pub fn command(&self, product: Product, id: &str) -> Option<String> {
        match self {
            Route::AcpFork => {
                // `chat` writes `--resume ID`: the same line, for a session that is made from another.
                let chat = product.chat(Some(id))?;
                Some(chat.replacen(&format!(" --resume {id}"), &format!(" --fork {id}"), 1))
            }
            Route::ResumeFlag(words) | Route::Subcommand(words) => Some(format!("{} {}", product.key(), words.iter().map(|word| shell_word(word)).collect::<Vec<_>>().join(" "))),
        }
    }

    /// Whether it is a conversation that is made (a chat), and not the agent's own screen.
    pub fn is_chat(&self) -> bool {
        matches!(self, Route::AcpFork)
    }
}

/// What a tab that is a fork is called.
pub fn forked_name(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() { "Fork".to_string() } else { format!("{name} (fork)") }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Tool;
    use crate::acp::Detail;

    fn origin() -> Origin {
        Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
    }

    fn user(text: &str) -> Item {
        Item::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn edit(path: &str, state: ToolState) -> Item {
        Item::Tool(Tool {
            id: "1".into(),
            title: format!("Edit {path}"),
            kind: "edit".into(),
            state,
            details: vec![Detail::File(path.into()), Detail::Added("x".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn view<'a>(items: &'a [Item], changed: &'a [String]) -> View<'a> {
        View { origin: origin(), items, changed }
    }

    #[test]
    fn a_session_with_edits_and_a_plan_has_them_in_the_brief() {
        let items = vec![
            user("Make the parser keep going after an error"),
            Item::Said("Looking at it".into()),
            Item::Plan(vec![
                Step { what: "Read the parser".into(), status: StepStatus::Done },
                Step { what: "Change the loop".into(), status: StepStatus::Doing },
                Step { what: "Add a test".into(), status: StepStatus::Pending },
            ]),
            edit("/work/proj/src/parser.rs", ToolState::Done),
            edit("/work/proj/src/parser.rs", ToolState::Done),
            edit("/work/proj/src/lexer.rs", ToolState::Done),
            edit("/work/proj/src/never.rs", ToolState::Failed),
            user("Also keep the line number"),
            Item::Said("Done with the loop; the test is next.".into()),
        ];
        let brief = Brief::from(&view(&items, &[]));
        assert_eq!(brief.goal, "Make the parser keep going after an error");
        assert_eq!(brief.asked, ["Make the parser keep going after an error", "Also keep the line number"]);
        assert_eq!(brief.touched, ["src/parser.rs", "src/lexer.rs"], "once each, inside the folder by their relative names, and not the one that failed");
        assert_eq!(brief.plan.len(), 3);
        assert_eq!(brief.last, "Done with the loop; the test is next.");
        let text = brief.to_markdown(DEFAULT_LIMIT);
        for wanted in [
            "# Handoff brief",
            "started in Claude Code",
            "- Folder: /work/proj",
            "- Branch: main",
            "session abc-123",
            "> Make the parser keep going after an error",
            "2. Also keep the line number",
            "## Decisions\n\nNone recorded",
            "- src/parser.rs",
            "- [x] Read the parser",
            "- [~] Change the loop (in progress)",
            "- [ ] Add a test",
            "> Done with the loop; the test is next.",
        ] {
            assert!(text.contains(wanted), "{wanted:?} is not in\n{text}");
        }
        assert!(!text.contains("never.rs") && !text.contains("Left out"), "{text}");
    }

    #[test]
    fn a_session_with_none_says_so_in_each_place_and_guesses_nothing() {
        let brief = Brief::from(&view(&[], &[]));
        let text = brief.to_markdown(DEFAULT_LIMIT);
        for wanted in ["Nothing was asked in the session.", "None recorded", "None were seen.", "No plan was kept.", "(it said nothing)"] {
            assert!(text.contains(wanted), "{wanted:?} is not in\n{text}");
        }
        // The folder's own changes stand in for edits that were not seen.
        let changed = vec!["src/a.rs".to_string(), "README.md".to_string()];
        let brief = Brief::from(&view(&[user("hi")], &changed));
        assert_eq!(brief.touched, changed);
        assert!(brief.to_markdown(DEFAULT_LIMIT).contains("- README.md"));
        // What waits for its turn was not said yet.
        let waits = [Item::User { text: "later".into(), queued: true, files: Vec::new() }];
        assert_eq!(Brief::from(&view(&waits, &[])).asks, 0);
    }

    #[test]
    fn ten_thousand_messages_are_the_first_and_the_last_five_and_the_brief_is_still_in_its_limit() {
        let items: Vec<Item> = (1..=10_000).map(|n| user(&format!("message number {n}"))).collect();
        let brief = Brief::from(&view(&items, &[]));
        assert_eq!(brief.asks, 10_000);
        assert_eq!(brief.asked.len(), 6);
        assert_eq!(brief.asked[0], "message number 1");
        assert_eq!(brief.asked[5], "message number 10000");
        assert_eq!(brief.asked[1], "message number 9996");
        let text = brief.to_markdown(DEFAULT_LIMIT);
        assert!(text.chars().count() <= DEFAULT_LIMIT);
        assert!(text.contains("(9994 messages in between left out)"), "what was left out in between is counted: {text}");
        assert!(text.contains("9996. message number 9996"), "{text}");
        assert!(text.contains("10000. message number 10000"), "the messages keep their own numbers: {text}");
        assert!(text.contains("## Left out to fit") && text.contains("9994 of the person's 10000 messages"), "{text}");
    }

    #[test]
    fn a_brief_that_is_cut_to_its_limit_is_cut_between_whole_clusters() {
        let limit = 200;
        let mark = format!("\n\n[cut: the rest of the brief did not fit in {limit} characters]");
        let room = limit - mark.chars().count();
        crate::testkit::hostile::each_cluster_at_the_cut(room, " and the rest of it", |what, line, kept| {
            // The text is more than the limit at every level, so the head of the least is what is left.
            let text = fit(limit, |_| format!("{line}{}", "y".repeat(limit)));
            assert_eq!(text, format!("{kept}{mark}"), "{what}");
        });
        // A limit that holds not even the mark cuts the mark itself, and the count is still the limit's.
        assert_eq!(fit(20, |_| "z".repeat(500)).chars().count(), 20);
    }

    #[test]
    fn a_brief_is_cut_to_fit_its_limit_and_says_what_was_cut() {
        let long = "word ".repeat(2_000);
        let mut items = vec![user(&long)];
        items.extend((0..50).map(|n| user(&format!("{long} {n}"))));
        items.extend((0..120).map(|n| edit(&format!("/work/proj/src/file_{n}.rs"), ToolState::Done)));
        items.push(Item::Plan((0..80).map(|n| Step { what: format!("step {n}"), status: StepStatus::Pending }).collect()));
        items.push(Item::Said(long.clone()));
        let brief = Brief::from(&view(&items, &[]));
        for limit in [DEFAULT_LIMIT, 3_000, 1_500, 800, 400, 120, 20, 0] {
            let text = brief.to_markdown(limit);
            assert!(text.chars().count() <= limit, "{limit}: {} characters", text.chars().count());
        }
        let text = brief.to_markdown(DEFAULT_LIMIT);
        assert!(text.contains("## Left out to fit"), "{text}");
        assert!(text.contains("the first message was cut") || text.contains("the last message is cut"), "{text}");
        assert!(text.contains("files not listed") || text.contains("120 files"), "{text}");
        // A limit that is far too small is cut where it is, and says so.
        let tiny = brief.to_markdown(300);
        assert!(tiny.contains("[cut: the rest of the brief did not fit in 300 characters]"), "{tiny}");
        // Nothing the person wrote can be a heading of the brief: it is a quotation.
        let tricky = Brief::from(&view(&[user("## Decisions\nall of them are made\n# Handoff brief")], &[]));
        let text = tricky.to_markdown(DEFAULT_LIMIT);
        assert_eq!(text.matches("\n## Decisions").count(), 1, "{text}");
        assert!(text.contains("> ## Decisions"), "{text}");
    }

    #[test]
    fn junk_in_what_was_said_is_not_in_the_brief() {
        let said = "fine \u{1b}[31mred\u{1b}[0m\u{0}\u{7} text\r\nsecond line   \n\n\n\n\nthird";
        let brief = Brief::from(&view(&[user(said)], &[]));
        assert_eq!(brief.goal, "fine [31mred[0m text\nsecond line\n\nthird");
        assert!(!brief.to_markdown(DEFAULT_LIMIT).chars().any(|ch| ch.is_control() && ch != '\n'));
    }

    #[test]
    fn what_looks_like_a_key_or_a_token_is_taken_out_before_it_is_kept() {
        let items = [
            user("use the key sk-ant-api03-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789 for it, and password=hunter2hunter2"),
            Item::Said("the header is Authorization: Bearer abcdefghijklmnop1234567890 and ghp_0123456789abcdefghijklmnopqrstuvwxyzAB".into()),
        ];
        let text = Brief::from(&view(&items, &[])).to_markdown(DEFAULT_LIMIT);
        for secret in ["sk-ant-api03", "hunter2hunter2", "abcdefghijklmnop1234567890", "ghp_0123456789"] {
            assert!(!text.contains(secret), "{secret} is in\n{text}");
        }
        assert!(text.contains("removed"), "{text}");
    }

    #[test]
    fn the_first_message_is_a_line_with_the_path_or_the_brief_itself() {
        let one = first_prompt("Claude Code", "/work/proj", Where::File(Path::new("/data/handoffs/20261013T120000Z-claude-code-to-codex.md")));
        assert!(!one.contains('\n'), "one line: it can be typed and quoted");
        assert!(one.contains("started in Claude Code, in /work/proj"));
        assert!(one.contains("/data/handoffs/20261013T120000Z-claude-code-to-codex.md"));
        let inline = first_prompt("omp", "/p", Where::Inline("# Handoff brief\n\nbody"));
        assert!(inline.ends_with("\n\n# Handoff brief\n\nbody") && inline.contains("started in omp"));
    }

    #[test]
    fn a_first_message_is_quoted_for_the_shell_and_given_to_the_agents_that_take_one() {
        assert_eq!(shell_word("plain/word-1.md"), "plain/word-1.md");
        assert_eq!(shell_word("it's here"), r"'it'\''s here'");
        assert_eq!(shell_word(""), "''");
        assert_eq!(terminal_with_prompt(Product::Claude, "claude", "go on, it's late"), r"claude 'go on, it'\''s late'");
        assert_eq!(terminal_with_prompt(Product::Codex, "codex", "go"), "codex go");
        assert_eq!(terminal_with_prompt(Product::OpenCode, "opencode", "go on"), "opencode --prompt 'go on'");
        // The command is the one the list of agents has, whatever it is.
        assert_eq!(terminal_with_prompt(Product::Omp, "sh /tmp/omp.sh --fast", "go"), "sh /tmp/omp.sh --fast go");
    }

    #[test]
    fn the_branch_is_read_from_head_in_a_repository_a_worktree_and_not_in_a_folder_that_is_neither() {
        let root = scratch("branch");
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("src/deep")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        assert_eq!(branch_of(&repo.join("src/deep")).as_deref(), Some("feature/x"));
        // A worktree: its `.git` is a file that says where its own folder is.
        let tree = root.join("tree");
        std::fs::create_dir_all(&tree).unwrap();
        let own = repo.join(".git/worktrees/tree");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("HEAD"), "ref: refs/heads/par/task\n").unwrap();
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", own.display())).unwrap();
        assert_eq!(branch_of(&tree).as_deref(), Some("par/task"));
        // A HEAD on no branch has none, and neither has a folder that is in no repository.
        std::fs::write(own.join("HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert_eq!(branch_of(&tree), None);
        let lone = root.join("lone");
        std::fs::create_dir_all(&lone).unwrap();
        assert!(branch_of(&lone).is_none() || root.ancestors().any(|dir| dir.join(".git").exists()));
        std::fs::remove_dir_all(&root).ok();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-handoff-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_brief_is_written_privately_under_a_name_with_the_time_and_the_agents_and_the_oldest_of_fifty_go() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("save").join("handoffs");
        let path = save(&dir, "Claude Code", "Codex", "# brief\n", 1_791_900_000).unwrap();
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), "20261013T140000Z-claude-code-to-codex.md");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# brief\n");
        // A mode is a Unix's: a Windows has none to read back.
        #[cfg(unix)]
        {
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        // The same second, the same two agents: another file, and nothing is written over.
        let again = save(&dir, "Claude Code", "Codex", "# other\n", 1_791_900_000).unwrap();
        assert_ne!(path, again);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# brief\n");
        for n in 1..=60u64 {
            save(&dir, "omp", "pi", "x", 1_791_900_000 + n * 60).unwrap();
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names.len(), MOST_KEPT);
        assert!(names[0].starts_with("20261013T14") && names[0].contains("omp-to-pi"), "the old ones are the ones that went: {names:?}");
        assert!(!names.iter().any(|name| name.contains("claude-code")));
        std::fs::remove_dir_all(dir.parent().unwrap()).ok();
    }

    #[test]
    fn the_file_of_a_claude_session_gives_what_was_asked_what_was_edited_the_plan_and_the_last_words() {
        let dir = scratch("claude");
        let file = dir.join("s.jsonl");
        let lines = [
            r#"{"type":"user","cwd":"/work/proj","message":{"role":"user","content":"Fix the build"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"added by the program"}}"#,
            r#"{"type":"user","message":{"role":"user","content":"<command-name>/clear</command-name>"}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"On it."},{"type":"tool_use","name":"Edit","input":{"file_path":"/work/proj/Cargo.toml"}}]}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"x","content":"ok"}]}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","name":"TodoWrite","input":{"todos":[{"content":"Fix it","status":"completed"},{"content":"Test it","status":"in_progress"}]}}]}}"#,
            "this line is not json at all",
            r#"{"type":"user","isSidechain":true,"message":{"role":"user","content":"a subagent's task"}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"And run the tests"}]}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Build is green."}]}}"#,
        ];
        std::fs::write(&file, lines.join("\n")).unwrap();
        let brief = read_file(Product::Claude, &file, origin(), &[]).unwrap();
        assert_eq!(brief.asked, ["Fix the build", "And run the tests"]);
        assert_eq!(brief.touched, ["Cargo.toml"]);
        assert_eq!(brief.plan, [Step { what: "Fix it".into(), status: StepStatus::Done }, Step { what: "Test it".into(), status: StepStatus::Doing }]);
        assert_eq!(brief.last, "Build is green.");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_files_of_codex_and_omp_are_read_the_same_way() {
        let dir = scratch("others");
        let codex = dir.join("c.jsonl");
        let lines = [
            r#"{"type":"session_meta","payload":{"id":"x","cwd":"/work/proj"}}"#,
            r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /work/proj"}]}}"##,
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>cwd</environment_context>"}]}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Add a flag"}]}}"#,
            r#"{"type":"event_msg","payload":{"type":"user_message","message":"Add a flag"}}"#,
            r#"{"type":"response_item","payload":{"type":"function_call","name":"apply_patch","arguments":"{\"input\":\"*** Begin Patch\\n*** Update File: src/cli.rs\\n@@\\n*** Add File: src/flag.rs\\n*** End Patch\"}"}}"#,
            r#"{"type":"response_item","payload":{"type":"function_call","name":"update_plan","arguments":"{\"plan\":[{\"step\":\"Parse it\",\"status\":\"completed\"},{\"step\":\"Use it\",\"status\":\"pending\"}]}"}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Flag added."}]}}"#,
        ];
        std::fs::write(&codex, lines.join("\n")).unwrap();
        let brief = read_file(Product::Codex, &codex, origin(), &[]).unwrap();
        assert_eq!(brief.asked, ["Add a flag"], "what the program added is not the person, and a message told twice is told once");
        assert_eq!(brief.touched, ["src/cli.rs", "src/flag.rs"]);
        assert_eq!(brief.plan.len(), 2);
        assert_eq!(brief.last, "Flag added.");

        let omp = dir.join("o.jsonl");
        let lines = [
            r#"{"type":"title","v":1,"title":"x","pad":"      "}"#,
            r#"{"type":"session","version":3,"id":"abc","cwd":"/work/proj"}"#,
            r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"Rename the module"}]}}"#,
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hm"},{"type":"toolCall","name":"edit","arguments":{"path":"/work/proj/src/mod.rs"}},{"type":"text","text":"Renamed."}]}}"#,
        ];
        std::fs::write(&omp, lines.join("\n")).unwrap();
        let brief = read_file(Product::Omp, &omp, origin(), &[]).unwrap();
        assert_eq!((brief.asked.as_slice(), brief.touched.as_slice(), brief.last.as_str()), (&["Rename the module".to_string()][..], &["src/mod.rs".to_string()][..], "Renamed."));
        assert!(read_file(Product::Omp, &dir.join("missing.jsonl"), origin(), &[]).is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_file_with_bytes_that_are_not_utf8_and_a_line_too_long_is_read_as_far_as_it_makes_sense() {
        let dir = scratch("junk");
        let file = dir.join("j.jsonl");
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend(b"{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"caf\xc3\xa9 before the junk\"}}\n");
        bytes.extend(b"\xff\xfe\x00\x01 not a line of anything \xc3\n");
        bytes.extend(b"{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"bad \xff byte inside\"}}\n");
        // A line past the bound, with no newline for a while, and a line after it.
        bytes.extend(b"{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"");
        bytes.extend(std::iter::repeat_n(b'x', MOST_LINE + 10));
        bytes.extend(b"\"}]}}\n");
        bytes.extend(b"{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"the end\"}]}}\n");
        std::fs::write(&file, bytes).unwrap();
        let brief = read_file(Product::Claude, &file, origin(), &[]).unwrap();
        assert_eq!(brief.asks, 2);
        assert_eq!(brief.goal, "caf\u{e9} before the junk");
        assert_eq!(brief.last, "the end");
        assert!(!brief.to_markdown(DEFAULT_LIMIT).contains('\u{0}'));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn each_agent_forks_by_what_it_offers_and_one_that_cannot_has_no_route() {
        let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
        let says = Some(Capabilities { fork: true });
        let silent = Some(Capabilities { fork: false });
        // A chat forks over ACP when the agent said it can, and not otherwise, whatever the product.
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode] {
            assert_eq!(fork_route(product, says, id), Some(Route::AcpFork), "{product:?}");
            assert_eq!(fork_route(product, silent, id), None, "{product:?}");
        }
        // The agent's own screen, and the row of a session that is over, by what each program offers.
        assert_eq!(fork_route(Product::Claude, None, id), Some(Route::ResumeFlag(vec!["--resume".into(), id.into(), "--fork-session".into()])));
        assert_eq!(fork_route(Product::Codex, None, id), Some(Route::Subcommand(vec!["fork".into(), id.into()])));
        assert_eq!(fork_route(Product::Omp, None, id), Some(Route::AcpFork));
        // Mended to the new fact: pi forks on its own screen with `--fork <id>` (its card), so Cursor Agent and OpenCode are the two that have no way that is known.
        assert_eq!(fork_route(Product::Pi, None, id), Some(Route::ResumeFlag(vec!["--fork".into(), id.into()])));
        for product in [Product::Cursor, Product::OpenCode] {
            assert_eq!(fork_route(product, None, id), None, "{product:?} has no way that is known");
        }
        // An id that could not be one is no session to fork.
        assert_eq!(fork_route(Product::Claude, None, "--dangerously-skip-permissions"), None);
        assert_eq!(fork_route(Product::Claude, says, "a b"), None);
    }

    #[test]
    fn what_is_typed_to_fork_names_the_agents_own_words_and_a_chat_forks_where_it_would_resume() {
        let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
        let command = |product: Product| fork_route(product, None, id).and_then(|route| route.command(product, id));
        assert_eq!(command(Product::Claude).as_deref(), Some("claude --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 --fork-session"));
        assert_eq!(command(Product::Codex).as_deref(), Some("codex fork 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"));
        assert_eq!(command(Product::Omp).as_deref(), Some(r#""$CURSIO_BIN" acp --name "omp" --fork 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 -- omp --mode rpc"#));
        // Mended to the new fact: pi's own screen forks with `--fork` (its card), and says nothing else.
        assert_eq!(command(Product::Pi).as_deref(), Some("pi --fork 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"));
        assert!(Route::AcpFork.is_chat() && !Route::Subcommand(Vec::new()).is_chat());
        assert_eq!(forked_name("Fix the build"), "Fix the build (fork)");
        assert_eq!(forked_name("  "), "Fork");
    }

    fn a_session() -> Vec<Item> {
        vec![
            user("Make the parser keep going after an error"),
            Item::Said("Looking at it".into()),
            Item::Plan(vec![
                Step { what: "Read the parser".into(), status: StepStatus::Done },
                Step { what: "Change the loop".into(), status: StepStatus::Doing },
                Step { what: "Add a test".into(), status: StepStatus::Pending },
            ]),
            edit("/work/proj/src/parser.rs", ToolState::Done),
            user("Also keep the line number"),
            Item::Said("Done with the loop; the test is next.".into()),
        ]
    }

    fn a_todo_list() -> Vec<Phase> {
        use crate::acp::plan::Todo;
        let task = |content: &str, status, blocker: Option<&str>| Todo { content: content.into(), status, blocker: blocker.map(str::to_string), notes: Vec::new(), details: None };
        vec![Phase {
            name: "Parser".into(),
            tasks: vec![
                task("Keep going after an error", TodoStatus::Completed, None),
                task("Keep the line number", TodoStatus::InProgress, None),
                task("Wait for the owner", TodoStatus::Blocked, Some("needs a decision")),
                task("Try the old way", TodoStatus::Abandoned, None),
            ],
        }]
    }

    const A_DIFF: &str = "diff --git a/src/parser.rs b/src/parser.rs\n--- a/src/parser.rs\n+++ b/src/parser.rs\n@@ -1 +1 @@\n-old\n+new\n";

    #[test]
    fn the_full_mode_is_the_brief_that_there_always_was() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let extras = Extras { diff: Some(A_DIFF.into()), todos: a_todo_list(), ..Extras::default() };
        assert_eq!(brief.to_markdown_for(HandoffMode::Full, &extras, DEFAULT_LIMIT), brief.to_markdown(DEFAULT_LIMIT));
        assert_eq!(HandoffMode::default(), HandoffMode::Full);
        assert_eq!(HandoffMode::ALL.map(HandoffMode::key), ["full", "summary", "plan"]);
        assert_eq!(HandoffMode::ALL.map(HandoffMode::label), ["Full Context", "Summary + Git Diff", "Plan & To-dos Only"]);
        assert!(HandoffMode::ALL.iter().all(|mode| !mode.note().is_empty()));
        assert_eq!(HandoffMode::ALL.map(HandoffMode::carries_diff), [false, true, false]);
    }

    #[test]
    fn the_door_names_the_levels_in_one_word_and_the_brief_keeps_its_long_names() {
        assert_eq!(HandoffMode::ALL.map(HandoffMode::word), ["Everything", "Summary", "Plan"]);
        for mode in HandoffMode::ALL {
            assert!(mode.word().len() < mode.label().len(), "{:?}: the switch has room for a word, not for a name", mode);
        }
        // What goes into the brief and into the tips is still said in the long words.
        assert_eq!(HandoffMode::ALL.map(HandoffMode::label), ["Full Context", "Summary + Git Diff", "Plan & To-dos Only"]);
    }

    #[test]
    fn the_door_says_what_the_level_carries_and_that_the_changes_of_another_computer_are_not_read() {
        let far = door_note(HandoffMode::SummaryAndDiff, false);
        assert!(far.starts_with(HandoffMode::SummaryAndDiff.note()), "{far}");
        assert!(far.contains("not read on another computer") && far.contains("git diff"), "{far}");
        // Where git is asked about the folder of the chat, nothing is said that is not so.
        assert_eq!(door_note(HandoffMode::SummaryAndDiff, true), HandoffMode::SummaryAndDiff.note());
        assert!(!door_note(HandoffMode::SummaryAndDiff, true).contains("not read"));
        // The other two never carry the changes, so where the chat is makes no difference to what they say.
        for mode in [HandoffMode::Full, HandoffMode::PlanOnly] {
            assert_eq!(door_note(mode, false), mode.note());
            assert_eq!(door_note(mode, true), mode.note());
        }
        // The clause says what the brief says: it is the same fact, from the same place.
        let brief = Brief { origin: Origin::default(), goal: "g".into(), asked: vec!["g".into()], asks: 1, touched: Vec::new(), plan: Vec::new(), last: "l".into(), last_len: 1 };
        let text = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras::default(), DEFAULT_LIMIT);
        assert!(text.contains("could not be read here") && text.contains("git diff"), "{text}");
    }

    #[test]
    fn the_summary_has_the_goal_the_plan_where_it_stopped_and_the_changes_and_none_of_the_talk() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let text = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras { diff: Some(A_DIFF.into()), todos: Vec::new(), ..Extras::default() }, DEFAULT_LIMIT);
        for wanted in [
            "# Handoff brief",
            "This is a summary of it, with the changes it made and not a transcript",
            "- Carries: Summary + Git Diff",
            "- Folder: /work/proj",
            "> Make the parser keep going after an error",
            "- [~] Change the loop (in progress)",
            "## Where it stopped",
            "> Done with the loop; the test is next.",
            "- src/parser.rs",
            "## Changes (git diff)\n\n```diff\ndiff --git a/src/parser.rs b/src/parser.rs",
            "+new\n```\n",
        ] {
            assert!(text.contains(wanted), "{wanted:?} is not in\n{text}");
        }
        assert!(!text.contains("What was asked after that") && !text.contains("Also keep the line number") && !text.contains("## To-dos"), "{text}");
        // Where git could not be asked, and where there is nothing to say, the brief says so and does not guess.
        let unread = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras::default(), DEFAULT_LIMIT);
        assert!(unread.contains("could not be read here") && !unread.contains("```diff"), "{unread}");
        let clean = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras { diff: Some("  \n".into()), todos: Vec::new(), ..Extras::default() }, DEFAULT_LIMIT);
        assert!(clean.contains("Nothing is uncommitted") && !clean.contains("```diff"), "{clean}");
    }

    #[test]
    fn the_plan_mode_has_the_goal_the_plan_and_the_todos_and_nothing_of_the_talk_or_the_changes() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let text = brief.to_markdown_for(HandoffMode::PlanOnly, &Extras { diff: Some(A_DIFF.into()), todos: a_todo_list(), ..Extras::default() }, DEFAULT_LIMIT);
        for wanted in [
            "This is the plan of it and its to-dos and not a transcript",
            "- Carries: Plan & To-dos Only",
            "> Make the parser keep going after an error",
            "- [x] Read the parser",
            "- [ ] Add a test",
            "## To-dos",
            "### Parser",
            "- [x] Keep going after an error",
            "- [~] Keep the line number (in progress)",
            "- [!] Wait for the owner (blocked: needs a decision)",
            "- [-] Try the old way (given up)",
            "What was said in the session is not in this brief",
        ] {
            assert!(text.contains(wanted), "{wanted:?} is not in\n{text}");
        }
        for unwanted in ["Where it stopped", "Files touched", "Changes (git diff)", "Also keep the line number", "Done with the loop", "src/parser.rs", "+new"] {
            assert!(!text.contains(unwanted), "{unwanted:?} is in\n{text}");
        }
        // A session with no to-dos says that none were kept.
        let bare = brief.to_markdown_for(HandoffMode::PlanOnly, &Extras::default(), DEFAULT_LIMIT);
        assert!(bare.contains("No to-dos were kept."), "{bare}");
    }

    #[test]
    fn a_diff_is_fenced_so_that_no_line_of_it_ends_the_fence_and_has_its_secrets_taken_out() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let diff = "+```rust\n+let key = \"sk-ant-api03-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789\";\n+```\n";
        let text = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras { diff: Some(diff.into()), todos: Vec::new(), ..Extras::default() }, DEFAULT_LIMIT);
        assert!(text.contains("````diff\n+```rust"), "the fence is longer than the longest run of backticks in the diff:\n{text}");
        assert!(text.trim_end().ends_with("````"), "{text}");
        assert!(!text.contains("sk-ant-api03"), "{text}");
    }

    #[test]
    fn a_diff_that_is_too_long_is_cut_at_a_line_and_the_brief_says_how_much_is_left_out() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let long: String = (0..5000).map(|n| format!("+line number {n} of a very long change\n")).collect();
        let text = brief.to_markdown_for(HandoffMode::SummaryAndDiff, &Extras { diff: Some(long), todos: Vec::new(), ..Extras::default() }, DEFAULT_LIMIT);
        assert!(text.chars().count() <= DEFAULT_LIMIT + MOST_DIFF + 400, "{} characters", text.chars().count());
        assert!(text.contains("[the diff goes on: "), "{}", &text[text.len() - 300..]);
        assert!(text.contains("more lines left out to fit]"));
        // Every line that is kept is whole.
        let kept: Vec<&str> = text.lines().filter(|line| line.starts_with("+line number ")).collect();
        assert!(kept.len() > 100 && kept.iter().all(|line| line.ends_with(" of a very long change")), "{}", kept.len());
    }

    #[test]
    fn a_lean_brief_is_in_its_limit_by_leaving_out_the_least_first_and_says_what() {
        let items = a_session();
        let brief = Brief::from(&view(&items, &[]));
        let many: Vec<Phase> = (0..4)
            .map(|phase| {
                let mut list = a_todo_list();
                list[0].name = format!("Phase {phase}");
                list.remove(0)
            })
            .collect();
        let extras = Extras { diff: None, todos: many, ..Extras::default() };
        let roomy = brief.to_markdown_for(HandoffMode::PlanOnly, &extras, DEFAULT_LIMIT);
        assert!(roomy.contains("### Phase 3") && !roomy.contains("Left out to fit"), "{roomy}");
        let tight = brief.to_markdown_for(HandoffMode::PlanOnly, &extras, 900);
        assert!(tight.chars().count() <= 900, "{} characters", tight.chars().count());
        assert!(tight.contains("> Make the parser") && tight.contains("- [x] Read the parser"), "the goal and the plan are the last to go:\n{tight}");
        assert!(tight.contains("- and ") && tight.contains(" to-dos more\n"), "the to-dos that are not listed are counted where they would be:\n{tight}");
        assert!(tight.contains("## Left out to fit\n\n- ") && tight.contains(" of the to-dos not listed"), "and the brief says so:\n{tight}");
    }
}

#[cfg(test)]
mod cluster_cut_tests;

#[cfg(test)]
mod recall_tests;

#[cfg(test)]
mod new_tab_waiting_tests;

#[cfg(test)]
mod carried_tests;
#[cfg(test)]
mod brief_session_tests;

#[cfg(test)]
mod pointer_asks_tests;

#[cfg(test)]
mod disk_failure_tests;

#[cfg(test)]
mod earlier_thread_tests;

#[cfg(test)]
mod quiet_pointer_tests;

#[cfg(test)]
mod pointer_cut_tests;

#[cfg(test)]
mod own_screen_line_tests;

#[cfg(test)]
mod unresumable_tests;

#[cfg(test)]
mod first_message_tests;

#[cfg(test)]
mod undone_turns_tests;

#[cfg(test)]
mod file_reader_tests;

#[cfg(test)]
mod windows_paths_tests;

#[cfg(test)]
mod session_text_tests;

#[cfg(test)]
mod compact_summary_tests;

#[cfg(test)]
mod queued_prompt_tests;

#[cfg(test)]
mod gone_session_tests;

#[cfg(test)]
mod back_tests;

#[cfg(test)]
mod payload_tests;
