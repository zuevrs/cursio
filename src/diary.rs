//! The window's diary (b2577): the last few things that happened to it, kept in memory so that Help > Copy Recent Events can put them on the clipboard in a few lines. A person whose
//! typing stopped reaching the field pastes them where the fault is told, and what was going on is there: where the keyboard was, how many keys reached the window and how many edits
//! reached a line or a Terminal, when an agent began or ended its work, when the window came forward or went back.
//!
//! The diary keeps numbers and closed words only: a pane's number, the key of an agent from the list of those Cursio knows (`Product::key`), a state, a count. It never holds what was
//! typed or said, and no name, folder or title: the types have no place for them, and what an agent says of itself is turned into a key (or into nothing) before it gets here
//! (`Workspace::note_diary_agent`). One diary for each thread: a window is one thread, and a test is its own.

use crate::wire::AgentState;
use gpui_kit::{App, Global, Subscription};
use std::cell::RefCell;
use std::collections::VecDeque;

/// How many events the diary keeps: the newest.
pub const KEPT: usize = 30;

/// Keys that follow one another within this many seconds are one entry (a run of typing): a line for each key would push everything else out of the thirty.
const RUN_GAP: i64 = 5;

/// What a pane is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Terminal,
    Thread,
    Browser,
    /// The page that a new tab shows until something is chosen on it.
    Page,
}

/// Where the keyboard is, as far as the panes are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// In the pane: its line, or its screen.
    InPane,
    /// In the list of tabs.
    Tabs,
    /// In the panel beside the panes (Files, Changes).
    Panel,
    /// In no pane and in neither of those: a sheet, the palette, a menu or a field of a card has it, or nobody does.
    Elsewhere,
}

/// The pane that the window in front names as the one with the keyboard, and where the keyboard really is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    /// The tab, counted from one.
    pub tab: usize,
    pub pane: u32,
    pub kind: Kind,
    /// The agent that is in the pane, as the key of one that Cursio knows.
    pub agent: Option<&'static str>,
    pub keyboard: Keyboard,
    /// The window is of another Computer.
    pub far: bool,
}

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The window came to the front (true) or went to the back.
    Front(bool),
    /// The keyboard went to a pane, or into or out of one.
    Seat(Seat),
    /// A run of keys: how many reached the window, and how many edits reached a line of a Thread or a Terminal.
    Keys { keys: u32, edits: u32 },
    /// An agent in a pane told how it is.
    Agent { pane: u32, agent: Option<&'static str>, state: AgentState },
    /// The program of a pane ended.
    Ended { pane: u32, agent: Option<&'static str>, code: i32 },
}

/// One thing that happened, and when (seconds since 1970, UTC; for a run of keys, when the last of them came).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub at: i64,
    pub event: Event,
}

/// The newest `KEPT` things that happened.
#[derive(Default)]
pub struct Diary {
    entries: VecDeque<Entry>,
    front: Option<bool>,
    seat: Option<Seat>,
}

impl Diary {
    fn push(&mut self, at: i64, event: Event) {
        if let Event::Keys { keys, edits } = event
            && let Some(Entry { at: last, event: Event::Keys { keys: had, edits: made } }) = self.entries.back_mut()
            && at - *last <= RUN_GAP
        {
            *last = at;
            *had = had.saturating_add(keys);
            *made = made.saturating_add(edits);
            return;
        }
        if self.entries.len() == KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { at, event });
    }

    /// The window is in front or at the back: noted when that is a change.
    pub fn front(&mut self, at: i64, front: bool) {
        if self.front != Some(front) {
            self.front = Some(front);
            self.push(at, Event::Front(front));
        }
    }

    /// Whether `place` is where the keyboard was last noted to be: the agent is told only as it was when the keyboard came, so it is not looked at.
    pub fn is_seat(&self, place: &Seat) -> bool {
        self.seat.is_some_and(|seat| Seat { agent: place.agent, ..seat } == *place)
    }

    /// The keyboard is where `seat` says: noted when that is a change.
    pub fn seat(&mut self, at: i64, seat: Seat) {
        if !self.is_seat(&seat) {
            self.seat = Some(seat);
            self.push(at, Event::Seat(seat));
        }
    }

    pub fn keys(&mut self, at: i64, keys: u32, edits: u32) {
        self.push(at, Event::Keys { keys, edits });
    }

    pub fn agent(&mut self, at: i64, pane: u32, agent: Option<&'static str>, state: AgentState) {
        self.push(at, Event::Agent { pane, agent, state });
    }

    pub fn ended(&mut self, at: i64, pane: u32, agent: Option<&'static str>, code: i32) {
        self.push(at, Event::Ended { pane, agent, code });
    }

    /// What was noted, oldest first.
    pub fn entries(&self) -> Vec<Entry> {
        self.entries.iter().copied().collect()
    }
}

thread_local! {
    static DIARY: RefCell<Diary> = RefCell::new(Diary::default());
}

fn now() -> i64 {
    crate::window_log::unix_now()
}

/// Whether the window is in front now, as the window says: noted when it changed.
pub fn front(front: bool) {
    DIARY.with(|diary| diary.borrow_mut().front(now(), front));
}

/// Whether the keyboard is still where it was noted to be. The frame asks this before it works out which agent is in the pane.
pub fn is_seat(place: &Seat) -> bool {
    DIARY.with(|diary| diary.borrow().is_seat(place))
}

/// Where the keyboard is: noted when it moved.
pub fn seat(seat: Seat) {
    DIARY.with(|diary| diary.borrow_mut().seat(now(), seat));
}

/// A key reached a window of the app.
pub fn key_reached() {
    DIARY.with(|diary| diary.borrow_mut().keys(now(), 1, 0));
}

/// An edit reached the line of a Thread, or a Terminal.
pub fn edit_reached() {
    DIARY.with(|diary| diary.borrow_mut().keys(now(), 0, 1));
}

pub fn agent(pane: u32, agent: Option<&'static str>, state: AgentState) {
    DIARY.with(|diary| diary.borrow_mut().agent(now(), pane, agent, state));
}

pub fn ended(pane: u32, agent: Option<&'static str>, code: i32) {
    DIARY.with(|diary| diary.borrow_mut().ended(now(), pane, agent, code));
}

/// What is noted, oldest first.
pub fn entries() -> Vec<Entry> {
    DIARY.with(|diary| diary.borrow().entries())
}

/// An empty diary: a test starts from nothing, whichever thread it is run on.
#[cfg(test)]
pub fn clear() {
    DIARY.with(|diary| *diary.borrow_mut() = Diary::default());
}

/// The subscription that counts the keys; kept for as long as the app runs.
struct Counting { _subscription: Subscription }

impl Global for Counting {}

/// Starts counting the keys that reach any window of the app, once. GPUI tells an interceptor of each key before the window acts on it, and this one only counts: it never stops a key.
pub fn install(cx: &mut App) {
    if cx.has_global::<Counting>() {
        return;
    }
    let counting = cx.intercept_keystrokes(|_, _, _| key_reached());
    cx.set_global(Counting { _subscription: counting });
}

/// What the window knows of itself when the text is asked for.
pub struct Now<'a> {
    /// The one line of `version_info::copy_line`.
    pub version: &'a str,
    /// The build of Windows, where this is Windows.
    pub windows_build: Option<u32>,
    pub at: i64,
    pub front: bool,
    pub tabs: usize,
    pub panes: usize,
    pub seat: Option<Seat>,
}

fn plural(count: usize, one: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") }
}

fn kind_words(kind: Kind, agent: Option<&str>) -> String {
    match (kind, agent) {
        (Kind::Terminal, None) => "a Terminal".to_string(),
        (Kind::Terminal, Some(agent)) => format!("a Terminal with {agent}"),
        (Kind::Thread, None) => "a Thread".to_string(),
        (Kind::Thread, Some(agent)) => format!("a Thread with {agent}"),
        (Kind::Browser, _) => "the Browser".to_string(),
        (Kind::Page, _) => "the page of a new tab".to_string(),
    }
}

fn keyboard_words(keyboard: Keyboard) -> &'static str {
    match keyboard {
        Keyboard::InPane => "in the pane",
        Keyboard::Tabs => "in the list of tabs",
        Keyboard::Panel => "in the panel beside the panes",
        Keyboard::Elsewhere => "in no pane (a sheet, a menu, the palette or a card may have it)",
    }
}

fn seat_words(seat: &Seat) -> String {
    let far = if seat.far { ", on another Computer" } else { "" };
    format!("tab {}, pane {}, {}{far}, {}", seat.tab, seat.pane, kind_words(seat.kind, seat.agent), keyboard_words(seat.keyboard))
}

fn who(agent: Option<&str>) -> &str {
    agent.unwrap_or("an agent")
}

fn event_words(event: &Event) -> String {
    match event {
        Event::Front(true) => "the window came to the front".to_string(),
        Event::Front(false) => "the window went to the back".to_string(),
        Event::Seat(seat) => format!("the keyboard went to {}", seat_words(seat)),
        Event::Keys { keys, edits } => {
            format!("{} reached the window, {} reached a line or a Terminal", plural(*keys as usize, "key"), plural(*edits as usize, "edit"))
        }
        Event::Agent { pane, agent, state } => format!("{} in pane {pane}: {}", who(*agent), state.word()),
        Event::Ended { pane, agent, code } => match agent {
            Some(agent) => format!("{agent} in pane {pane} ended with code {code}"),
            None => format!("the program in pane {pane} ended with code {code}"),
        },
    }
}

/// The time of a day, in UTC, as the lines of `window.log` have it.
fn clock(unix: i64) -> String {
    let secs = unix.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// The text that goes on the clipboard: the version line, the facts of the moment, and the diary. English on purpose: it is read by whoever looks into the fault, whatever the language of
/// the window is.
pub fn report(now: &Now, entries: &[Entry]) -> String {
    let mut out = String::new();
    out.push_str(now.version);
    out.push('\n');
    if let Some(build) = now.windows_build.filter(|build| *build > 0) {
        out.push_str(&format!("Windows build {build}\n"));
    }
    out.push_str(&format!("Copied {}\n", crate::window_log::stamp(now.at)));
    out.push_str(&format!(
        "Window: {}, {}, {}\n",
        if now.front { "in front" } else { "at the back" },
        plural(now.tabs, "tab"),
        plural(now.panes, "pane")
    ));
    match &now.seat {
        Some(seat) => out.push_str(&format!("Keyboard: {}\n", seat_words(seat))),
        None => out.push_str("Keyboard: no pane (the window has no tab)\n"),
    }
    if entries.is_empty() {
        out.push_str("No events yet.\n");
    } else {
        out.push_str(&format!("Last {}, oldest first (UTC):\n", plural(entries.len(), "event")));
        for entry in entries {
            out.push_str(&format!("{}  {}\n", clock(entry.at), event_words(&entry.event)));
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests;
