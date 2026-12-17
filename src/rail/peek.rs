//! The peek: what comes out of the rail's rest for a few seconds when an agent finishes or asks. The rail at rest is a thin strip at the edge;
//! when news comes, the strip grows into a small plate with the agent's tile, its name and how it stands, and goes back by itself. A click
//! on it opens the card, and the pointer on it keeps it.
//!
//! This is the rule of it as data, with no window and no clock of its own: which agent's news peeks, when, for how long, and what the plate
//! says. The window that draws it (`rail_ui`) tells `Plan::step` the time and what the agents are, and draws what it answers.

use std::collections::HashMap;

use super::{Agent, Key, Look};
#[cfg(test)]
use super::PILL_WIDTH;

/// How long a peek stays when nothing keeps it, in milliseconds.
pub const BRIEFLY: u64 = 4_000;
/// The longest that finishes which come one after another keep the plate up, counted from the first: a Manager whose helpers end all
/// afternoon would otherwise hold it open.
pub const MOST: u64 = 10_000;
/// How long a peek that the pointer was on stays after the pointer has left it, in milliseconds.
pub const AFTER_HAND: u64 = 1_200;
/// How many seconds an agent that is first seen may have stood as it does for that to be news (a window that opens finds agents that
/// finished long ago, and says nothing of them).
pub const FRESH: u64 = 10;
/// From how many seconds a turn is told how long it ran, as the bubble beside a tile tells how long an agent has stood so: a minute.
pub const TIME_FROM: u64 = 60;
/// How wide the room for the words is, beside the column that holds the tile.
pub const WORDS: f64 = 98.0;
/// How wide the plate is: the column and the room for the words (150). The window builds the plate from the two, so the sum is what the
/// tests hold its frame to.
#[cfg(test)]
pub const WIDTH: f64 = PILL_WIDTH + WORDS;

/// What the plate is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One agent, or several, finished.
    Done,
    /// An agent asks the person for something.
    Asks,
    /// An agent failed.
    Failed,
}

impl Kind {
    /// Whether an agent that looks as `look` still stands as this kind of peek says.
    fn stands(self, look: Look) -> bool {
        match self {
            Kind::Done => look == Look::Done,
            Kind::Asks => look == Look::Waiting,
            Kind::Failed => look == Look::Error,
        }
    }
}

/// What is on the plate: the face is the tile and the name on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peek {
    pub key: Key,
    pub kind: Kind,
    /// How many agents finished in this burst; one for an ask or a failure.
    pub count: usize,
    /// How many seconds the turn of the face ran, when it was seen at work just before it finished.
    pub took: Option<u64>,
}

/// What the plan is told each time it is asked.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    /// The time, in milliseconds on the host's clock.
    pub at: u64,
    pub agents: &'a [Agent],
    /// The rail is at rest: no pill, no card, nothing pulled out.
    pub rest: bool,
    /// Cursio's window is in front.
    pub front: bool,
    /// The setting allows peeks.
    pub allowed: bool,
    /// The pointer is on the plate.
    pub held: bool,
}

/// What the plan remembers of an agent from one look to the next.
#[derive(Clone, Copy, Debug)]
struct Memory {
    look: Look,
    /// When its turn began, by the host's clock (before the plan began, a negative number): the earliest that it was guessed to be, since
    /// how long an agent has been at work is only as fresh as the last time the window looked.
    began: Option<i64>,
}

/// One agent of a peek, and how long its turn ran.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    key: Key,
    took: Option<u64>,
}

/// What is on the plate.
#[derive(Debug)]
struct Shown {
    kind: Kind,
    /// Who it is about, in the order they came: the last is the face. An ask or a failure has one.
    members: Vec<Member>,
    /// When the first of them came.
    since: u64,
    /// When it goes; none while the pointer keeps it.
    until: Option<u64>,
}

/// What peeks, from what the agents say each time.
#[derive(Debug, Default)]
pub struct Plan {
    seen: HashMap<Key, Memory>,
    shown: Option<Shown>,
    /// Finishes that came while an ask had the plate: they have it when it is done with, if they still stand.
    waiting: Vec<Member>,
}

impl Plan {
    /// Takes what the agents say now and answers what is on the plate: none, or a peek. News that comes while the plate may not show
    /// (the setting, Cursio in front, the pill open) is not kept for later.
    pub fn step(&mut self, moment: Moment<'_>) -> Option<Peek> {
        let Moment { at, agents, rest, front, allowed, held } = moment;
        let told = allowed && rest && !front;
        let mut asks: Vec<(Key, Kind)> = Vec::new();
        let mut finishes: Vec<Member> = Vec::new();
        for (place, agent) in agents.iter().enumerate() {
            // The entry of a computer that cannot be reached and the entries of the lists (the schedules' runs, what happened while away) are no agents.
            if agent.is_gone() || super::is_list(agent.key.1) {
                continue;
            }
            let was = self.seen.get(&agent.key).copied();
            let news = match was {
                Some(was) => was.look != agent.look,
                None => agent.for_secs <= FRESH,
            };
            if told && news && !agent.is_muted() {
                match agent.look {
                    Look::Waiting => asks.push((agent.key.clone(), Kind::Asks)),
                    Look::Error => asks.push((agent.key.clone(), Kind::Failed)),
                    // A pane that another one began ends all the time: its finish is its parent's to tell.
                    Look::Done if super::head_index(agents, place) == place => {
                        let took = was.and_then(|was| was.began).map(|began| (at as i64 - began).max(0) as u64 / 1_000);
                        finishes.push(Member { key: agent.key.clone(), took });
                    }
                    _ => {}
                }
            }
            let guess = at as i64 - i64::try_from(agent.for_secs).unwrap_or(i64::MAX / 2_000).saturating_mul(1_000);
            let began = match agent.look {
                Look::Working => Some(was.and_then(|was| was.began).map_or(guess, |began| began.min(guess))),
                // An ask does not end a turn.
                Look::Waiting => was.and_then(|was| was.began),
                _ => None,
            };
            self.seen.insert(agent.key.clone(), Memory { look: agent.look, began });
        }
        self.seen.retain(|key, _| agents.iter().any(|agent| &agent.key == key));

        if !told {
            self.shown = None;
            self.waiting.clear();
        }
        // What the plate says is dropped when it is no longer so, or the slot was muted.
        let stands = |key: &Key, kind: Kind| {
            agents.iter().find(|agent| &agent.key == key).is_some_and(|agent| !agent.is_muted() && kind.stands(agent.look))
        };
        if let Some(shown) = &mut self.shown {
            let kind = shown.kind;
            shown.members.retain(|member| stands(&member.key, kind));
            if shown.members.is_empty() {
                self.shown = None;
            }
        }
        self.waiting.retain(|member| stands(&member.key, Kind::Done));
        // The hand keeps it, and when the hand has gone it stays a moment more.
        if let Some(shown) = &mut self.shown {
            if held {
                shown.until = None;
            } else if shown.until.is_none() {
                shown.until = Some(at + AFTER_HAND);
            }
            if shown.until.is_some_and(|until| at >= until) {
                self.shown = None;
            }
        }
        if self.shown.is_none() && !self.waiting.is_empty() {
            let members = std::mem::take(&mut self.waiting);
            self.shown = Some(Shown { kind: Kind::Done, members, since: at, until: Some(at + BRIEFLY) });
        }
        // Asks first: what comes in the same look as a finish has the plate before it.
        for (key, kind) in asks {
            if let Some(shown) = self.shown.take().filter(|shown| shown.kind == Kind::Done) {
                // The finishes that were up wait for the plate, before those that already did.
                let mut members = shown.members;
                members.append(&mut self.waiting);
                self.waiting = members;
            }
            self.shown = Some(Shown { kind, members: vec![Member { key, took: None }], since: at, until: Some(at + BRIEFLY) });
        }
        for member in finishes {
            match &mut self.shown {
                Some(shown) if shown.kind == Kind::Done => {
                    shown.members.retain(|old| old.key != member.key);
                    shown.members.push(member);
                    if shown.until.is_some() {
                        shown.until = Some((at + BRIEFLY).min(shown.since + MOST));
                    }
                }
                Some(_) => {
                    self.waiting.retain(|old| old.key != member.key);
                    self.waiting.push(member);
                }
                None => {
                    self.shown = Some(Shown { kind: Kind::Done, members: vec![member], since: at, until: Some(at + BRIEFLY) });
                }
            }
        }
        if held && let Some(shown) = &mut self.shown {
            shown.until = None;
        }
        self.peek()
    }

    /// What is on the plate now.
    fn peek(&self) -> Option<Peek> {
        let shown = self.shown.as_ref()?;
        let face = shown.members.last()?;
        Some(Peek { key: face.key.clone(), kind: shown.kind, count: shown.members.len(), took: face.took })
    }

    /// Whether a peek is on the plate.
    pub fn is_showing(&self) -> bool {
        self.shown.is_some()
    }

    /// How many milliseconds from `at` until the plate may change by itself: none while nothing shows and while the pointer keeps it.
    pub fn wake_in(&self, at: u64) -> Option<u64> {
        self.shown.as_ref()?.until.map(|until| until.saturating_sub(at))
    }
}

/// The two lines the plate says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub first: String,
    pub second: String,
}

/// What the plate says of `peek`, whose face is `agent`: the name, and how it stands where, and for how long its turn ran; for a burst,
/// how many finished and who was last; for an ask or a failure, what the card says of it.
pub fn words(peek: &Peek, agent: &Agent) -> Words {
    let name = agent.title().to_string();
    match peek.kind {
        Kind::Done if peek.count > 1 => {
            Words { first: tr_f!("{} finished", peek.count), second: tr_f!("{name} and {} more", peek.count - 1, name = name) }
        }
        Kind::Done => {
            let mut parts = vec![Look::Done.word().to_string()];
            parts.extend(crate::tabs::non_empty(agent.place.as_deref()).map(super::folder_words));
            parts.extend(peek.took.filter(|secs| *secs >= TIME_FROM).map(crate::elapsed::span));
            Words { first: name, second: parts.join(" \u{b7} ") }
        }
        Kind::Asks | Kind::Failed => Words { first: name, second: agent.say(|view| view.sentence()) },
    }
}
