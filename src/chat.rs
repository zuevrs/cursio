//! The conversation with an agent that speaks the Agent Client Protocol, as
//! a window can show it: messages, what the agent did, what it asks, instead
//! of a screen of text.
//!
//! `cursio acp` runs in a pane like any program, and keeps writing its
//! conversation on the screen of the pane, so that whatever shows a terminal
//! shows it. Beside that it says what happens in words that a program can
//! read: an operating system command, `ESC ] 7700 ; {json} BEL`, for each
//! thing that happens (`Event`). A window that knows of them shows the
//! conversation in its own way, and answers with `ESC ] 7701 ; {json} BEL`
//! (`Input`), which `cursio acp` reads where it reads keys. A terminal that
//! does not know of them ignores them, and nothing is lost.
//!
//! What `cursio acp` has said is kept by it, so that a window that comes
//! later (the first one was closed, the pane is on another computer) can ask
//! for it again with `Input::Resend`.

use crate::acp::{Detail, Step};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// What a pane's environment has when its window hears an `Event`: `cursio acp`
/// says its conversation in these words only where it is set.
pub const PANE_VARIABLE: &str = "CURSIO_CHAT";

/// Whether the window of the pane this program runs in may hear an `Event`. The panes of a session server that
/// is older than this have `CURSIO_PANE` only (they are in a window all the same, and a window that does not
/// know the words ignores them).
pub fn window_may_hear() -> bool {
    [PANE_VARIABLE, "CURSIO_PANE"].iter().any(|name| std::env::var_os(name).is_some())
}
/// The operating system command that carries an `Event`.
pub const EVENT_CODE: &str = "7700";
/// The one that carries an `Input`.
pub const INPUT_CODE: &str = "7701";

/// What the answer to a question of the agent is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    /// It wants to do something, and asks to be let.
    Permission,
    /// It asks the user to choose.
    Question,
    /// It shows a plan, and asks if that is what is to be done.
    Plan,
}

/// How a turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// As it should: the agent said all it had to.
    Fine,
    /// It was stopped, or stopped by itself (out of room, out of steps).
    Stopped,
    /// It failed, or refused.
    Failed,
}

fn yes() -> bool {
    true
}

/// What happens in a conversation, told in the order it happens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Event {
    /// What came before is not to be kept: what follows is all of it, told
    /// again.
    Reset,
    /// The agent: who it is and where it works. It is not ready to be talked
    /// to until it says so.
    Hello {
        who: String,
        cwd: String,
        #[serde(default = "yes")]
        ready: bool,
    },
    /// What the user said. `queued` when the agent was busy, and it waits.
    User {
        text: String,
        #[serde(default)]
        queued: bool,
    },
    /// A piece of what the agent says, in Markdown; `fresh` when a new
    /// message begins with it.
    Said { text: String, fresh: bool },
    /// A piece of what it thinks.
    Thought { text: String },
    /// It began something.
    ToolBegan { id: String, title: String, kind: String },
    /// It ended something.
    ToolEnded {
        id: String,
        title: String,
        ok: bool,
        #[serde(default)]
        details: Vec<Detail>,
        /// It was cut short because the user stopped the turn: that is not a failure of its own.
        #[serde(default)]
        stopped: bool,
    },
    /// What it means to do, as it is now.
    Plan { steps: Vec<Step> },
    /// It asks something of the user, and waits.
    Ask {
        id: u64,
        what: AskKind,
        title: String,
        #[serde(default)]
        details: Vec<Detail>,
        offers: Vec<String>,
    },
    /// What was asked is answered, by someone: with this (nothing, when it
    /// was let go of).
    Answered {
        id: u64,
        #[serde(default)]
        label: Option<String>,
        ok: bool,
    },
    /// It took up what it was asked: the oldest of what waited, if some did.
    Started,
    /// It is at work on what it was asked, at this, and has been for so long.
    Working {
        #[serde(default)]
        doing: Option<String>,
        #[serde(default)]
        secs: u64,
    },
    /// What it was asked is done, well or not, in so long.
    Done { how: How, words: String, secs: u64 },
    /// Something to be said that is neither.
    Note {
        text: String,
        #[serde(default)]
        bad: bool,
    },
    /// The program has ended: nothing more will be said.
    Over,
    /// The program is there, and speaks these words: said now and then, even when there is nothing to tell, so that
    /// a window that comes later knows whom it may ask (what is written to a program that does not speak them is
    /// taken for what the user typed). It is no part of the conversation.
    Beat,
}

/// What the window says to the program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Input {
    /// Something for the agent: as if it was typed and ended with Return.
    Say { text: String },
    /// The answer to what was asked (`Event::Ask::id`): one of the offers, or
    /// none, which is saying no.
    Answer {
        ask: u64,
        #[serde(default)]
        choice: Option<usize>,
    },
    /// Stop what it is doing.
    Cancel,
    /// Tell all of it again.
    Resend,
}

/// An event as it is written on the screen, where only a window that knows of
/// it will read it.
pub fn event_command(event: &Event) -> String {
    command(EVENT_CODE, &serde_json::to_string(event).unwrap_or_default())
}

/// An input as it is written to the program.
pub fn input_command(input: &Input) -> String {
    command(INPUT_CODE, &serde_json::to_string(input).unwrap_or_default())
}

fn command(code: &str, json: &str) -> String {
    format!("\x1b]{code};{json}\x07")
}

// ---- what a window knows of who tells it ---------------------------------------------

/// What a window is to do with what it hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Take it into the conversation.
    Take,
    /// It is no part of it, or it is not the time for it.
    Skip,
    /// Ask the program to say all of it again, and take nothing until it does.
    Ask,
}

/// What a window knows of the program that tells it a conversation: whether it speaks at all, and whether what
/// the window has of it is all of it. A window that is there from the start hears all of it. A window that comes
/// later (or finds the connection again) has not: it is told so by the first thing it hears, and asks for the
/// rest, once. It asks only a program that has spoken, so that nothing is written to one that does not know what
/// it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hearing {
    /// The program has said something in these words.
    speaks: bool,
    /// What the window has is all of what it said (or it was asked to say it again).
    whole: bool,
    /// It was asked, and has not begun again: what comes first is not part of what is asked for.
    waits: bool,
}

impl Hearing {
    /// What to do with an event that came.
    pub fn hear(&mut self, event: &Event) -> Next {
        self.speaks = true;
        if self.waits {
            if *event == Event::Reset {
                self.waits = false;
                self.whole = true;
                return Next::Take;
            }
            return Next::Skip;
        }
        if !self.whole {
            self.whole = true;
            // What begins at the beginning is all of it; anything else is a part.
            if !matches!(event, Event::Reset | Event::Hello { ready: false, .. }) {
                self.waits = true;
                return Next::Ask;
            }
        }
        if *event == Event::Beat { Next::Skip } else { Next::Take }
    }

    /// The connection to the program was lost and is back: what was said in between is not known. Whether to ask
    /// for it now: only a program that has spoken is asked.
    pub fn reconnected(&mut self) -> bool {
        self.waits = self.speaks;
        self.whole = self.speaks;
        self.speaks
    }
}

// ---- what a window keeps -------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
    /// The user stopped it.
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub state: ToolState,
    pub details: Vec<Detail>,
}

/// How a question was answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub label: Option<String>,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub what: AskKind,
    pub title: String,
    pub details: Vec<Detail>,
    pub offers: Vec<String>,
    pub answer: Option<Answer>,
}

/// One thing in the conversation, as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    User { text: String, queued: bool },
    /// What the agent says, in Markdown.
    Said(String),
    Thought(String),
    Tool(Tool),
    Plan(Vec<Step>),
    Ask(Ask),
    /// How a turn ended.
    Footer { how: How, words: String, secs: u64 },
    Note { text: String, bad: bool },
}

/// What the agent is busy with.
#[derive(Clone, Debug)]
pub struct Working {
    pub doing: Option<String>,
    began: Instant,
}

impl Working {
    pub fn for_how_long(&self) -> Duration {
        self.began.elapsed()
    }
}

/// The conversation as a window has been told of it.
#[derive(Default)]
pub struct ChatLog {
    pub who: String,
    pub cwd: String,
    /// The agent can be talked to.
    pub ready: bool,
    pub items: Vec<Item>,
    pub working: Option<Working>,
    /// The program ended: nothing more is said, and nothing can be asked.
    pub over: bool,
    /// Counts what was told, to know that something changed.
    pub told: u64,
}

impl ChatLog {
    /// Takes in what happened.
    pub fn apply(&mut self, event: Event) {
        if event == Event::Beat {
            return;
        }
        self.told += 1;
        match event {
            Event::Reset => {
                *self = ChatLog { told: self.told, ..ChatLog::default() };
            }
            Event::Hello { who, cwd, ready } => {
                self.who = who;
                self.cwd = cwd;
                self.ready = ready;
            }
            Event::User { text, queued: true } => {
                // It waits at the end, behind what the agent is still saying.
                self.items.push(Item::User { text, queued: true });
            }
            Event::User { text, queued: false } => self.add(Item::User { text, queued: false }),
            Event::Said { text, fresh } => match self.last_mut() {
                Some(Item::Said(said)) if !fresh => said.push_str(&text),
                _ => self.add(Item::Said(text)),
            },
            Event::Thought { text } => match self.last_mut() {
                Some(Item::Thought(thought)) => thought.push_str(&text),
                _ => self.add(Item::Thought(text)),
            },
            Event::ToolBegan { id, title, kind } => {
                match self.tool_mut(&id) {
                    Some(tool) => {
                        tool.title = title;
                        tool.kind = kind;
                    }
                    None => self.add(Item::Tool(Tool { id, title, kind, state: ToolState::Running, details: Vec::new() })),
                }
            }
            Event::ToolEnded { id, title, ok, details, stopped } => {
                let state = match (ok, stopped) {
                    (true, _) => ToolState::Done,
                    (false, true) => ToolState::Stopped,
                    (false, false) => ToolState::Failed,
                };
                match self.tool_mut(&id) {
                    Some(tool) => {
                        tool.title = title;
                        tool.state = state;
                        tool.details = details;
                    }
                    None => self.add(Item::Tool(Tool { id, title, kind: "other".to_string(), state, details })),
                }
            }
            Event::Plan { steps } => {
                // A plan that is told again as it changes is the same plan: it
                // is the one of this turn, which is after what the user last said.
                let turn = self.turn_start();
                match self.items[turn..].iter().rposition(|item| matches!(item, Item::Plan(_))) {
                    Some(at) => self.items[turn + at] = Item::Plan(steps),
                    None => self.add(Item::Plan(steps)),
                }
            }
            Event::Ask { id, what, title, details, offers } => {
                if self.ask_mut(id).is_none() {
                    self.add(Item::Ask(Ask { id, what, title, details, offers, answer: None }));
                }
            }
            Event::Answered { id, label, ok } => {
                if let Some(ask) = self.ask_mut(id) {
                    ask.answer = Some(Answer { label, ok });
                }
            }
            Event::Started => {
                // What waited its turn is no longer waiting.
                if let Some(Item::User { queued, .. }) = self.items.iter_mut().find(|item| matches!(item, Item::User { queued: true, .. })) {
                    *queued = false;
                }
                self.working = Some(Working { doing: None, began: Instant::now() });
            }
            Event::Working { doing, secs } => {
                let began = Instant::now().checked_sub(Duration::from_secs(secs)).unwrap_or_else(Instant::now);
                match &mut self.working {
                    Some(working) => {
                        working.doing = doing;
                        // What it was told of is the better clock.
                        working.began = began;
                    }
                    None => self.working = Some(Working { doing, began }),
                }
            }
            Event::Done { how, words, secs } => {
                self.working = None;
                self.add(Item::Footer { how, words, secs });
            }
            Event::Note { text, bad } => self.add(Item::Note { text, bad }),
            Event::Over => {
                self.over = true;
                self.working = None;
            }
            Event::Beat => {}
        }
    }

    /// Where what is new goes: at the end, but before what waits its turn, which stays the last until it is taken
    /// up.
    fn tail(&self) -> usize {
        let mut at = self.items.len();
        while at > 0 && matches!(self.items[at - 1], Item::User { queued: true, .. }) {
            at -= 1;
        }
        at
    }

    fn add(&mut self, item: Item) {
        let at = self.tail();
        self.items.insert(at, item);
    }

    /// What was told last, not counting what waits.
    fn last_mut(&mut self) -> Option<&mut Item> {
        let at = self.tail();
        at.checked_sub(1).map(|last| &mut self.items[last])
    }

    /// Where the turn that is going on began: after what the user said that it answers. What was said while it
    /// goes on (and waits) is not what it answers.
    fn turn_start(&self) -> usize {
        self.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1)
    }

    /// A tool of this turn: what an agent numbers its tools by is its own, and may begin again with the next
    /// turn, which is not the same tool.
    fn tool_mut(&mut self, id: &str) -> Option<&mut Tool> {
        let turn = self.turn_start();
        self.items[turn..].iter_mut().rev().find_map(|item| match item {
            Item::Tool(tool) if tool.id == id => Some(tool),
            _ => None,
        })
    }

    fn ask_mut(&mut self, id: u64) -> Option<&mut Ask> {
        self.items.iter_mut().rev().find_map(|item| match item {
            Item::Ask(ask) if ask.id == id => Some(ask),
            _ => None,
        })
    }

    /// The question that waits for an answer, if there is one.
    pub fn asked(&self) -> Option<&Ask> {
        self.items.iter().rev().find_map(|item| match item {
            Item::Ask(ask) if ask.answer.is_none() => Some(ask),
            _ => None,
        })
    }

    /// Whether the user is waited for: the agent asks, or it has nothing to do.
    #[cfg(test)]
    pub fn waits_for_the_user(&self) -> bool {
        self.ready && !self.over && (self.asked().is_some() || self.working.is_none())
    }

    /// What the conversation is, a line to each thing, for a test to read.
    pub fn describe(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for item in &self.items {
            lines.push(match item {
                Item::User { text, queued } => format!("user{}: {}", if *queued { " (queued)" } else { "" }, one_line(text)),
                Item::Said(said) => format!("said: {}", one_line(said)),
                Item::Thought(thought) => format!("thought: {}", one_line(thought)),
                Item::Tool(tool) => format!(
                    "tool {}: {} [{}]{}",
                    match tool.state {
                        ToolState::Running => "running",
                        ToolState::Done => "done",
                        ToolState::Failed => "failed",
                        ToolState::Stopped => "stopped",
                    },
                    tool.title,
                    tool.kind,
                    if tool.details.is_empty() { String::new() } else { format!(" +{} lines", tool.details.len()) }
                ),
                Item::Plan(steps) => format!(
                    "plan {}/{}",
                    steps.iter().filter(|step| step.status == crate::acp::StepStatus::Done).count(),
                    steps.len()
                ),
                Item::Ask(ask) => format!(
                    "ask {} {}: {} [{}]{}",
                    ask.id,
                    match ask.what {
                        AskKind::Permission => "permission",
                        AskKind::Question => "question",
                        AskKind::Plan => "plan",
                    },
                    ask.title,
                    ask.offers.join(" | "),
                    match &ask.answer {
                        None => String::new(),
                        Some(answer) => format!(" => {}", answer.label.as_deref().unwrap_or("(none)")),
                    }
                ),
                Item::Footer { how, words, secs } => format!(
                    "footer {}: {words} {secs}s",
                    match how {
                        How::Fine => "fine",
                        How::Stopped => "stopped",
                        How::Failed => "failed",
                    }
                ),
                Item::Note { text, bad } => format!("note{}: {}", if *bad { " (bad)" } else { "" }, one_line(text)),
            });
        }
        if let Some(working) = &self.working {
            lines.push(format!("working: {}", working.doing.as_deref().unwrap_or("-")));
        }
        if self.over {
            lines.push("over".to_string());
        }
        lines
    }
}

fn one_line(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 90 {
        return flat;
    }
    let mut short: String = flat.chars().take(89).collect();
    short.push('\u{2026}');
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::StepStatus;

    fn said(text: &str, fresh: bool) -> Event {
        Event::Said { text: text.to_string(), fresh }
    }

    fn log(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    #[test]
    fn what_is_said_in_pieces_is_one_message_until_a_new_one_begins() {
        let log = log(vec![said("Hel", true), said("lo ", false), said("there", false), said("Second", true)]);
        assert_eq!(log.items, vec![Item::Said("Hello there".to_string()), Item::Said("Second".to_string())]);
    }

    #[test]
    fn what_is_said_after_something_was_done_is_a_message_of_its_own() {
        let log = log(vec![
            said("Looking", true),
            Event::ToolBegan { id: "1".into(), title: "Read a file".into(), kind: "read".into() },
            said("Found it", false),
        ]);
        assert_eq!(log.items.len(), 3, "{:?}", log.items);
        assert_eq!(log.items[2], Item::Said("Found it".to_string()));
    }

    #[test]
    fn a_tool_that_ends_is_the_one_that_began() {
        let log = log(vec![
            Event::ToolBegan { id: "7".into(), title: "Edit it".into(), kind: "edit".into() },
            Event::ToolEnded { id: "7".into(), title: "Edit src/main.rs".into(), ok: true, details: vec![Detail::File("src/main.rs".into())], stopped: false },
        ]);
        assert_eq!(log.items.len(), 1);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!((tool.state, tool.title.as_str(), tool.kind.as_str()), (ToolState::Done, "Edit src/main.rs", "edit"));
        assert_eq!(tool.details.len(), 1);
    }

    #[test]
    fn a_tool_that_was_not_told_of_beginning_is_shown_when_it_ends() {
        let log = log(vec![Event::ToolEnded { id: "9".into(), title: "Ran it".into(), ok: false, details: vec![], stopped: false }]);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!(tool.state, ToolState::Failed);
    }

    #[test]
    fn a_tool_of_the_same_name_in_the_next_turn_is_another_tool() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false },
            Event::ToolBegan { id: "s1".into(), title: "Think hard".into(), kind: "think".into() },
            Event::ToolEnded { id: "s1".into(), title: "Think hard".into(), ok: true, details: vec![], stopped: false },
            Event::User { text: "two".into(), queued: false },
            Event::ToolBegan { id: "s1".into(), title: "Think harder".into(), kind: "think".into() },
        ]);
        let tools: Vec<_> = log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }).collect();
        assert_eq!(tools.len(), 2, "{:?}", log.items);
        assert_eq!((tools[0].state, tools[1].state), (ToolState::Done, ToolState::Running));
    }

    #[test]
    fn what_is_said_while_the_agent_works_does_not_begin_a_turn_before_it_is_taken_up() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false },
            Event::ToolBegan { id: "t".into(), title: "Run it".into(), kind: "execute".into() },
            Event::User { text: "two".into(), queued: true },
            Event::ToolEnded { id: "t".into(), title: "Run it".into(), ok: true, details: vec![], stopped: false },
        ]);
        let tools = log.items.iter().filter(|item| matches!(item, Item::Tool(_))).count();
        assert_eq!(tools, 1, "{:?}", log.items);
    }

    #[test]
    fn what_waits_for_its_turn_stays_at_the_end_while_the_turn_goes_on() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false },
            Event::Said { text: "a ".into(), fresh: true },
            Event::User { text: "two".into(), queued: true },
            Event::Said { text: "b".into(), fresh: false },
            Event::ToolBegan { id: "t".into(), title: "Run it".into(), kind: "execute".into() },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Started,
            Event::Said { text: "c".into(), fresh: true },
        ]);
        let lines = log.describe();
        assert_eq!(lines, vec!["user: one", "said: a b", "tool running: Run it [execute]", "footer fine: done 1s", "user: two", "said: c", "working: -"], "{lines:?}");
    }

    #[test]
    fn a_window_that_was_there_from_the_start_takes_it_all_and_one_that_came_later_asks_once() {
        let hello = |ready| Event::Hello { who: "A".into(), cwd: "/".into(), ready };
        let mut early = Hearing::default();
        assert_eq!(early.hear(&hello(false)), Next::Take);
        assert_eq!(early.hear(&Event::Said { text: "x".into(), fresh: true }), Next::Take);
        assert_eq!(early.hear(&Event::Beat), Next::Skip);
        // One that came in the middle of it hears a part of it first: it asks, and takes nothing until the program
        // begins again.
        let mut late = Hearing::default();
        assert_eq!(late.hear(&Event::Beat), Next::Ask);
        assert_eq!(late.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
        assert_eq!(late.hear(&Event::Beat), Next::Skip);
        assert_eq!(late.hear(&Event::Reset), Next::Take);
        assert_eq!(late.hear(&hello(true)), Next::Take);
        assert_eq!(late.hear(&Event::Beat), Next::Skip);
        assert_eq!(late.hear(&Event::Said { text: "y".into(), fresh: true }), Next::Take);
    }

    #[test]
    fn a_program_that_has_not_spoken_is_not_asked_when_the_connection_comes_back() {
        let mut quiet = Hearing::default();
        assert!(!quiet.reconnected());
        let mut spoke = Hearing::default();
        spoke.hear(&Event::Hello { who: "A".into(), cwd: "/".into(), ready: false });
        assert!(spoke.reconnected());
        // What comes before the program begins again is not taken.
        assert_eq!(spoke.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
        assert_eq!(spoke.hear(&Event::Reset), Next::Take);
    }

    #[test]
    fn a_beat_is_no_part_of_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Beat);
        assert_eq!(log.told, 0);
        assert!(log.items.is_empty());
        let old: Event = serde_json::from_str(r#"{"t":"beat"}"#).unwrap();
        assert_eq!(old, Event::Beat);
    }

    #[test]
    fn a_tool_that_the_user_stopped_did_not_fail() {
        let log = log(vec![
            Event::ToolBegan { id: "3".into(), title: "Think hard".into(), kind: "think".into() },
            Event::ToolEnded { id: "3".into(), title: "Think hard".into(), ok: false, details: vec![], stopped: true },
        ]);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!(tool.state, ToolState::Stopped);
        assert!(log.describe()[0].starts_with("tool stopped:"), "{:?}", log.describe());
        // A window of an older kind says nothing of it, and the tool is what it was: failed.
        let old: Event = serde_json::from_str(r#"{"t":"tool_ended","id":"3","title":"x","ok":false}"#).unwrap();
        assert!(matches!(old, Event::ToolEnded { stopped: false, ok: false, .. }));
    }

    #[test]
    fn a_plan_that_is_told_again_is_one_plan_in_its_turn_and_the_next_turn_has_its_own() {
        let step = |what: &str, status| Step { what: what.to_string(), status };
        let log = log(vec![
            Event::User { text: "do it".into(), queued: false },
            Event::Plan { steps: vec![step("a", StepStatus::Doing), step("b", StepStatus::Pending)] },
            said("working", true),
            Event::Plan { steps: vec![step("a", StepStatus::Done), step("b", StepStatus::Doing)] },
            Event::User { text: "again".into(), queued: false },
            Event::Plan { steps: vec![step("c", StepStatus::Pending)] },
        ]);
        let plans: Vec<&Item> = log.items.iter().filter(|item| matches!(item, Item::Plan(_))).collect();
        assert_eq!(plans.len(), 2, "{:?}", log.items);
        let Item::Plan(first) = plans[0] else { unreachable!() };
        assert_eq!(first[0].status, StepStatus::Done);
        assert!(log.describe().contains(&"plan 1/2".to_string()), "{:?}", log.describe());
    }

    #[test]
    fn a_question_is_waited_for_until_it_is_answered() {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true });
        log.apply(Event::Started);
        log.apply(Event::Working { doing: Some("Edit it".into()), secs: 0 });
        log.apply(Event::Ask {
            id: 4,
            what: AskKind::Permission,
            title: "Edit src/main.rs".into(),
            details: vec![],
            offers: vec!["Allow once".into(), "Reject".into()],
        });
        assert_eq!(log.asked().map(|ask| ask.id), Some(4));
        assert!(log.waits_for_the_user());
        log.apply(Event::Answered { id: 4, label: Some("Allow once".into()), ok: true });
        assert!(log.asked().is_none());
        assert!(!log.waits_for_the_user(), "it is at work again");
        assert!(log.describe().iter().any(|line| line.ends_with("=> Allow once")), "{:?}", log.describe());
        // An answer to what was never asked is nothing.
        log.apply(Event::Answered { id: 99, label: None, ok: false });
        assert_eq!(log.items.len(), 1);
    }

    #[test]
    fn what_waited_is_taken_up_in_the_order_it_was_said() {
        let mut log = ChatLog::default();
        log.apply(Event::User { text: "first".into(), queued: false });
        log.apply(Event::Started);
        log.apply(Event::User { text: "second".into(), queued: true });
        log.apply(Event::User { text: "third".into(), queued: true });
        assert_eq!(log.describe()[1], "user (queued): second");
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        log.apply(Event::Started);
        let described = log.describe();
        assert!(described.contains(&"user: second".to_string()), "{described:?}");
        assert!(described.contains(&"user (queued): third".to_string()), "{described:?}");
    }

    #[test]
    fn a_question_told_again_is_not_asked_twice() {
        let ask = Event::Ask { id: 1, what: AskKind::Plan, title: "p".into(), details: vec![], offers: vec!["Accept".into()] };
        let log = log(vec![ask.clone(), ask]);
        assert_eq!(log.items.len(), 1);
    }

    #[test]
    fn done_ends_the_work_and_over_ends_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true });
        log.apply(Event::Working { doing: None, secs: 3 });
        assert!(log.working.as_ref().is_some_and(|working| working.for_how_long() >= Duration::from_secs(3)));
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 5 });
        assert!(log.working.is_none());
        assert!(log.waits_for_the_user());
        log.apply(Event::Over);
        assert!(log.over && !log.waits_for_the_user());
    }

    #[test]
    fn what_is_told_again_after_a_reset_is_all_there_is() {
        let mut log = log(vec![Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true }, said("old", true)]);
        let before = log.told;
        log.apply(Event::Reset);
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true });
        log.apply(said("new", true));
        assert_eq!(log.items, vec![Item::Said("new".to_string())]);
        assert_eq!(log.who, "A");
        assert!(log.told > before, "what changed is counted");
    }

    #[test]
    fn events_and_inputs_go_through_the_command_and_back() {
        let events = vec![
            Event::Said { text: "a \"quoted\"\nline with \u{1b} and \u{7} and Привет".into(), fresh: true },
            Event::Ask { id: 2, what: AskKind::Question, title: "t".into(), details: vec![Detail::Added("+".into()), Detail::More(3)], offers: vec!["x".into()] },
            Event::Plan { steps: vec![Step { what: "w".into(), status: StepStatus::Doing }] },
            Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 2 },
            Event::Hello { who: "A".into(), cwd: "/a".into(), ready: false },
            Event::Started,
            Event::Over,
        ];
        for event in events {
            let written = event_command(&event);
            assert!(written.starts_with("\x1b]7700;") && written.ends_with('\x07'));
            // Nothing in it can end the command early, or start another.
            let inside = &written[2..written.len() - 1];
            assert!(!inside.contains('\x1b') && !inside.contains('\x07') && !inside.contains('\n'), "{written:?}");
            let json = inside.strip_prefix("7700;").unwrap();
            assert_eq!(serde_json::from_str::<Event>(json).unwrap(), event);
        }
        for input in [
            Input::Say { text: "hello\nthere".into() },
            Input::Answer { ask: 3, choice: Some(1) },
            Input::Answer { ask: 3, choice: None },
            Input::Cancel,
            Input::Resend,
        ] {
            let written = input_command(&input);
            let json = written.strip_prefix("\x1b]7701;").and_then(|rest| rest.strip_suffix('\x07')).unwrap();
            assert_eq!(serde_json::from_str::<Input>(json).unwrap(), input);
        }
    }

    #[test]
    fn what_a_newer_program_adds_is_not_a_reason_to_fail() {
        // Fields that are not there are what they were before they existed.
        let user: Event = serde_json::from_str(r#"{"t":"user","text":"hi"}"#).unwrap();
        assert_eq!(user, Event::User { text: "hi".into(), queued: false });
        // An agent that says nothing of being ready is ready.
        let hello: Event = serde_json::from_str(r#"{"t":"hello","who":"A","cwd":"/"}"#).unwrap();
        assert_eq!(hello, Event::Hello { who: "A".into(), cwd: "/".into(), ready: true });
        assert!(serde_json::from_str::<Event>(r#"{"t":"something_new"}"#).is_err());
    }
}
