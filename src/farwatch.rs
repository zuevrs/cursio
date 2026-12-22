//! Computers whose agents are on the rail whether or not the computer is open in a window.
//!
//! A computer with `watch = true` in the config is asked now and then, over the same ssh the window uses for
//! everything else (`remote::exec`: no password is ever asked for, nothing is kept open), what panes it runs and how
//! the agents in them are (`cursio ps --json` there, which is what `Request::List` says). What it answers is turned
//! into the agents of the rail; what it does not (it cannot be reached) is one dimmed entry that says so. This is the
//! model, with no window in it: what the answer means, how often to ask, which asks are news to be told once, and in
//! what order the rail shows what the panes here, the computers there and the entries of those that are away say.

use crate::notify::Kind;
use crate::rail::{self, Agent, Gone, Look};
use crate::remote::Needs;
use crate::wire::{AgentState, Subagent};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How often a computer is asked while one of its agents works or waits: it may be about to ask for something.
pub const BUSY: Duration = Duration::from_secs(5);
/// How often it is asked when nothing there works or waits.
pub const CALM: Duration = Duration::from_secs(30);
/// The longest pause after asks that failed (the same ladder as a window that looks for a computer: 1, 2, 4 ... 30 s).
pub const LONGEST: Duration = Duration::from_secs(30);
/// How long the window may have been out of sight, with the rail off as well, before nothing is asked at all: whoever
/// is not looking at anything is not helped by an ssh every half minute. It starts again as soon as anything is shown.
pub const AWAY: Duration = Duration::from_secs(3600);
/// How many asks in a row have to fail before the rail says the computer cannot be reached: one is a bad moment.
pub const UNREACHABLE_AFTER: u32 = 2;
/// The most letters of the one line that says why a computer was not heard from. It is the number that `shell::watching` cuts every line it makes of what
/// a computer said to (`MOST_LINE` there, for the card, the queue and a notice), so that a line made there, with the exit of a command that failed at its
/// end, comes through `Watch::answered` whole: a second, smaller number here cut that exit off.
pub const MOST_WHY: usize = 140;

/// The pause that failed asks make: none before the first, then 1 s, 2 s, 4 s and on up to `LONGEST`.
fn pause_after(errors: u32) -> Duration {
    if errors == 0 {
        return Duration::ZERO;
    }
    Duration::from_secs(1u64 << (errors - 1).min(5)).min(LONGEST)
}

/// When to ask again, from now: soon while something there works or waits, seldom otherwise, slower still for as
/// long as it does not answer, and never while the person has been away for long (`away`: how long, when the window is
/// out of sight and the rail is off). A pause that failures make is never shorter than the calm one would be.
pub fn next_poll(busy: bool, away: Option<Duration>, errors: u32) -> Option<Duration> {
    if away.is_some_and(|away| away >= AWAY) {
        return None;
    }
    let base = if busy { BUSY } else { CALM };
    Some(base.max(pause_after(errors)))
}

// ---- what a computer says ----------------------------------------------------------------------------------------

/// One pane, as `cursio ps --json` says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub pane: u32,
    pub name: Option<String>,
    pub program: String,
    pub folder: Option<String>,
    pub exited: bool,
    /// How the agent in it said it is; none for a pane whose program says nothing.
    pub state: Option<AgentState>,
    pub message: Option<String>,
    pub task: Option<String>,
    pub activity: Option<String>,
    /// What the agent calls itself.
    pub agent: Option<String>,
    pub subagents: Vec<Subagent>,
    /// How many times the agent had said anything to the server there when it was asked (`PaneStatus::serial`), which a press that is held to its question is checked by
    /// (`cursio answer --said`): none for an agent that has said nothing, and for a Cursio there from before the count was told. It is the count as that server tells it, with its own number above
    /// it (`control::said_token`), so that the count of a server that was started again, or of the computer that the same name reaches now, is another number: it is kept and given back
    /// as it was, and compared for being the same, and no more is read in it.
    pub said: Option<u64>,
    /// Whether Cursio there carries out input that has an intent once for it (`cursio send --intent`, `cursio answer --intent`), as its poll says it (`once`, from `control::tell_once`): false for a
    /// Cursio from before, which tells nothing of it. A reply or a press is sent with an intent only where this says so, and only what was sent with one is ever sent again of itself.
    pub once: bool,
}

/// The most places in what a computer said that are tried for the beginning of its answer: a login that opens more bracketed lines than this before it answers
/// has none to be found.
const MOST_STARTS: usize = 32;

/// What `cursio ps --json` printed, as rows. A login may print before the answer (a banner, a line of a shell's rc):
/// the answer is the first list that can be read where a line opens one, and what comes after it is let be. A line of the banner that opens a bracket
/// (`[INFO] ...`) is not a list that can be read, and is passed over; where none is, the words are those of the first that was tried.
pub fn parse(said: &str) -> Result<Vec<Row>, String> {
    let mut first = None;
    for text in list_starts(said).take(MOST_STARTS) {
        match rows_at(text) {
            Ok(rows) => return Ok(rows),
            Err(why) => {
                first.get_or_insert(why);
            }
        }
    }
    Err(first.unwrap_or_else(|| tr!("it did not say what panes it has").to_string()))
}

/// What is said from each place that a list may begin at: the start of it when it opens a list, then each line that does.
fn list_starts(said: &str) -> impl Iterator<Item = &str> {
    let bare = said.trim_start();
    bare.starts_with('[').then_some(bare).into_iter().chain(said.match_indices("\n[").map(move |(at, _)| &said[at + 1..]))
}

/// The rows of the list that `from` begins with.
fn rows_at(from: &str) -> Result<Vec<Row>, String> {
    let value = serde_json::Deserializer::from_str(from)
        .into_iter::<Value>()
        .next()
        .ok_or_else(|| tr!("it did not say what panes it has").to_string())?
        .map_err(|error| tr_f!("what it said of its panes cannot be read ({error})", error = error))?;
    let Value::Array(panes) = value else {
        return Err(tr!("what it said of its panes is not a list").to_string());
    };
    let text = |pane: &Value, key: &str| pane.get(key).and_then(Value::as_str).map(str::to_string).filter(|text| !text.is_empty());
    let mut rows = panes
        .iter()
        .map(|pane| {
            let number = pane.get("pane").and_then(Value::as_u64).and_then(|number| u32::try_from(number).ok());
            let Some(number) = number else {
                return Err(tr!("a pane it listed has no number").to_string());
            };
            Ok(Row {
                pane: number,
                name: text(pane, "name"),
                program: text(pane, "program").unwrap_or_default(),
                folder: text(pane, "folder"),
                exited: pane.get("exited").is_some_and(|code| !code.is_null()),
                state: pane.get("state").and_then(Value::as_str).and_then(AgentState::parse),
                message: text(pane, "message"),
                task: text(pane, "task"),
                activity: text(pane, "activity"),
                agent: text(pane, "agent"),
                subagents: pane
                    .get("subagents")
                    .and_then(Value::as_array)
                    .map(|subs| {
                        subs.iter()
                            .map(|sub| Subagent {
                                id: text(sub, "name").unwrap_or_default(),
                                name: text(sub, "name").unwrap_or_default(),
                                task: text(sub, "task"),
                                activity: text(sub, "activity"),
                                done: sub.get("done").and_then(Value::as_bool).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                said: pane.get("said").and_then(Value::as_u64),
                once: pane.get("once").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect::<Result<Vec<Row>, String>>()?;
    // A pane is one row, the first that is listed for it: two of one number would be two agents on the rail with one key, and the ask of the one would be told again with every answer.
    let mut listed = std::collections::HashSet::new();
    rows.retain(|row| listed.insert(row.pane));
    Ok(rows)
}

impl Row {
    /// Whether it is an agent: one that said how it is, or a program that is known to be one (and has said nothing).
    pub fn is_agent(&self) -> bool {
        !self.exited && (self.state.is_some() || crate::welcome::Agent::of_program(&self.program).is_some())
    }

    /// What it is called: what it says, else what the program is.
    fn title(&self) -> String {
        match (&self.agent, crate::welcome::Agent::of_program(&self.program)) {
            (Some(said), _) => said.clone(),
            (None, Some(known)) => known.title().to_string(),
            (None, None) if !self.program.is_empty() => self.program.clone(),
            (None, None) => tr!("Agent").to_string(),
        }
    }

    /// Where it works, as the rail says it: the name of its tab, else the last of its folder, as the computer that has the pane writes the folder (`last_name`).
    fn place(&self) -> Option<String> {
        self.name.clone().or_else(|| self.folder.as_deref().map(last_name))
    }
}

/// The last name of a folder of another computer, as that computer writes it (the first letters of a path say what kind it is: `far_path::Style::of`). A Windows computer cuts a folder at `\` and at
/// `/` (`C:\Users\me\api` is `api`, the root of a disk is itself, `D:\`, and a share `\\box\share\team` is `team`); any other computer cuts at `/` alone, where a `\` is a letter of a name
/// (`/home/me/we\ird`). A folder that says nothing of its computer is cut at `/`, as it always was, and one that is all separators is the root.
fn last_name(folder: &str) -> String {
    use crate::far_path::Style;
    let windows = Style::of(folder) == Some(Style::Windows);
    let mut names = folder.split(|ch: char| ch == '/' || (windows && ch == '\\')).filter(|name| !name.is_empty());
    match names.next_back() {
        None => (if windows { "\\" } else { "/" }).to_string(),
        Some(drive) if windows && drive.ends_with(':') && names.next().is_none() => format!("{drive}\\"),
        Some(name) => name.to_string(),
    }
}

/// The mark of a count that this window made its own (`linked`): above every number that a server tells, whose own number stands in the bits from the 32nd to the 62nd (`control::said_token`).
const LINKED: u64 = 1 << 63;

/// The most links that `linked` tells apart: the bits that it has room for between the count and the mark.
const LINKS: u32 = 0x7F_FFFF;

/// The count `said` that a computer told, for the `link`th time that it was reached again (`Watch::link`). A count with the number of its server above it is left as it is: it tells two servers apart already.
/// A bare count (a Cursio there from before it told its server) is made another number for each link, and `told` gives back what the computer said. The window keeps the number as it is made, compares it for being
/// the same, and sends no more than what `told` gives back.
pub fn linked(said: u64, link: u32) -> u64 {
    if said >> 32 != 0 { said } else { LINKED | (u64::from(link & LINKS) << 32) | said }
}

/// The count that a computer is to be given (`cursio send --said`) for a count of `Row::said`: what it said, whatever `linked` made of it.
pub fn told(said: u64) -> u64 {
    if said & LINKED != 0 { said & 0xFFFF_FFFF } else { said }
}

/// The agents of the rail that a computer's panes make. `for_secs` says how long each has been as it is.
pub fn agents_of(machine: &str, rows: &[Row], for_secs: &dyn Fn(&Row) -> u64) -> Vec<Agent> {
    rows.iter()
        .filter(|row| row.is_agent())
        .map(|row| Agent {
            key: (Some(machine.to_string()), row.pane),
            name: row.title(),
            seat: None,
            place: row.place(),
            look: row.state.map_or(Look::Idle, Look::of),
            message: row.message.clone(),
            task: row.task.clone(),
            activity: row.activity.clone(),
            for_secs: for_secs(row),
            guessed: false,
            silence: None,
            subagents: row.subagents.clone(),
            mark: crate::mark::Mark::default(),
            outside: None,
            how: None,
            plan: None,
            gone: None,
        })
        .collect()
}

/// The entry that stands for a computer that cannot be reached.
pub fn gone_agent(machine: &str, gone: Gone) -> Agent {
    Agent {
        key: (Some(machine.to_string()), rail::UNREACHABLE),
        name: machine.to_string(),
        seat: None,
        place: Some(gone.seen_words()),
        look: Look::Idle,
        message: Some(gone.words()),
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: Some(gone),
    }
}

/// The order of the rail: what the panes of this Mac, the computers that are open and the ones that are watched say,
/// the most pressing first and the rest as it was; then what runs outside Cursio, likewise; and last the entries of the
/// computers that cannot be reached, in the order they were given, for they are the least that can be done about.
pub fn in_order(mut panes: Vec<Agent>, mut outside: Vec<Agent>, away: Vec<Agent>) -> Vec<Agent> {
    rail::arrange(&mut panes);
    rail::arrange(&mut outside);
    panes.extend(outside);
    panes.extend(away);
    panes
}

// ---- one watched computer ------------------------------------------------------------------------------------------

/// Something a computer asks of the user that the user is to be told of, once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub pane: u32,
    pub kind: Kind,
    /// What the agent is called, and where it works.
    pub agent: String,
    pub place: Option<String>,
    /// What it asks, or what failed.
    pub message: Option<String>,
}

/// What the window knows of one computer that it keeps an eye on.
#[derive(Debug)]
pub struct Watch {
    pub name: String,
    pub rows: Vec<Row>,
    /// When it last answered.
    pub heard: Option<Instant>,
    /// How many asks failed since it last answered, and the first line of why the last one did, cut to `MOST_WHY` letters where a whole cluster ends.
    pub errors: u32,
    pub why: Option<String>,
    /// What no waiting mends: it is not asked again until the user has seen to it, or says to try.
    pub stuck: Option<Needs>,
    /// When it is next to be asked (never, for one that is stuck or is not to be asked).
    pub due: Option<Instant>,
    /// An ask is on its way: no second one goes out meanwhile.
    pub asking: bool,
    /// What was told of each pane, so that each ask is told once.
    told: HashMap<u32, (AgentState, Option<String>)>,
    /// How each pane was when first seen so, and when.
    since: HashMap<u32, (AgentState, Instant)>,
    /// What the user marked as seen: the pane, in the state it was in then.
    cleared: HashMap<u32, AgentState>,
    /// How many times it was reached again after an ask of it had failed (`linked`). It is what tells the counts that a Cursio there from before the number of its server (`control::said_token`) tells
    /// bare: after a failed ask the very same name may reach a server that was started again, or another computer, with the same panes at the same counts.
    link: u32,
}

impl Watch {
    pub fn new(name: &str, now: Instant) -> Watch {
        Watch {
            name: name.to_string(),
            rows: Vec::new(),
            heard: None,
            errors: 0,
            why: None,
            stuck: None,
            due: Some(now),
            asking: false,
            told: HashMap::new(),
            since: HashMap::new(),
            cleared: HashMap::new(),
            link: 0,
        }
    }

    /// Whether Cursio there carries out input once for an intent, as its last poll said it of the agent in `pane` (`Row::once`): false where it said it does not, said nothing, or has no such agent. The row
    /// that is read is the one of this computer and this pane, and no other.
    pub fn once_of(&self, pane: u32) -> bool {
        self.rows.iter().find(|row| row.pane == pane).is_some_and(|row| row.once)
    }

    /// Something there works or waits.
    pub fn busy(&self) -> bool {
        self.rows.iter().any(|row| row.is_agent() && matches!(row.state, Some(AgentState::Working | AgentState::Waiting)))
    }

    /// Whether the rail says it cannot be reached: it has failed to answer twice in a row, or no waiting would mend it.
    pub fn unreachable(&self) -> bool {
        self.stuck.is_some() || self.errors >= UNREACHABLE_AFTER
    }

    /// What it said, as it has been told: how an ask came out, at `now`. The asks that are news come back: each agent that
    /// began to ask for something (or failed) since the last answer, once, however often it is asked after.
    pub fn answered(&mut self, result: Result<Vec<Row>, String>, now: Instant) -> Vec<Ask> {
        self.asking = false;
        let mut rows = match result {
            Ok(rows) => rows,
            Err(said) => {
                self.errors = self.errors.saturating_add(1);
                self.stuck = crate::remote::needs_of(&said);
                self.why = said.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| crate::graphemes::head(line, MOST_WHY).to_string());
                return Vec::new();
            }
        };
        // The computer is reached again after an ask of it failed: what answers is the server that was there, or another that the name reaches now, and a bare count says which it is no more than the pane's
        // number does. The counts that it tells from here on are made another number for this link, so that what was written for the count before (a card's words, a reply that was sent and kept, the offers that
        // were read) is told from the one that the same pane has now, and is looked at again before it is sent (`linked`). A computer that was never lost keeps the counts as it told them.
        if self.heard.is_some() && self.errors > 0 {
            self.link = self.link.saturating_add(1);
        }
        if self.link > 0 {
            for row in &mut rows {
                row.said = row.said.map(|said| linked(said, self.link));
            }
        }
        self.errors = 0;
        self.why = None;
        self.stuck = None;
        self.heard = Some(now);
        let agents: Vec<&Row> = rows.iter().filter(|row| row.is_agent()).collect();
        let live: Vec<u32> = agents.iter().map(|row| row.pane).collect();
        self.told.retain(|pane, _| live.contains(pane));
        self.since.retain(|pane, _| live.contains(pane));
        self.cleared.retain(|pane, _| live.contains(pane));
        let mut asks = Vec::new();
        for row in agents {
            let state = row.state;
            match state {
                Some(state) => {
                    if self.since.get(&row.pane).is_none_or(|(was, _)| *was != state) {
                        self.since.insert(row.pane, (state, now));
                    }
                    // The user saw it as it was; when it changes, it is news again.
                    if self.cleared.get(&row.pane).is_some_and(|seen| *seen != state) {
                        self.cleared.remove(&row.pane);
                    }
                }
                None => {
                    self.since.remove(&row.pane);
                    self.cleared.remove(&row.pane);
                }
            }
            let kind = match state {
                Some(AgentState::Waiting) => Kind::Waiting,
                Some(AgentState::Error) => Kind::Failed,
                _ => {
                    self.told.remove(&row.pane);
                    continue;
                }
            };
            // One ask is the same ask for as long as it is the same words: another question is another ask.
            let this = (state.unwrap_or(AgentState::Waiting), row.message.clone());
            if self.told.get(&row.pane) != Some(&this) {
                self.told.insert(row.pane, this);
                asks.push(Ask { pane: row.pane, kind, agent: row.title(), place: row.place(), message: row.message.clone() });
            }
        }
        self.rows = rows;
        asks
    }

    /// The user has seen this pane as it is: it is not shown (as done or failed) until it changes.
    pub fn clear(&mut self, pane: u32) {
        if let Some(state) = self.rows.iter().find(|row| row.pane == pane).and_then(|row| row.state) {
            self.cleared.insert(pane, state);
        }
    }

    /// How many seconds the agent in a pane has been as it is, as far as this window has seen.
    fn stay(&self, row: &Row, now: Instant) -> u64 {
        match (row.state, self.since.get(&row.pane)) {
            (Some(state), Some((was, at))) if *was == state => now.saturating_duration_since(*at).as_secs(),
            _ => 0,
        }
    }

    /// The agents of the rail that it says, when it is reachable.
    pub fn agents(&self, now: Instant) -> Vec<Agent> {
        if self.unreachable() {
            return Vec::new();
        }
        let mut agents = agents_of(&self.name, &self.rows, &|row| self.stay(row, now));
        agents.retain(|agent| {
            let seen = self.cleared.get(&agent.key.1).copied();
            let state = self.rows.iter().find(|row| row.pane == agent.key.1).and_then(|row| row.state);
            !(seen.is_some() && seen == state && matches!(agent.look, Look::Done | Look::Error))
        });
        agents
    }

    /// The entry that says it cannot be reached, when it cannot.
    pub fn gone(&self, now: Instant) -> Option<Agent> {
        self.unreachable().then(|| {
            let agents: Vec<&Row> = self.rows.iter().filter(|row| row.is_agent()).collect();
            gone_agent(
                &self.name,
                Gone {
                    last_seen_secs: self.heard.map(|heard| now.saturating_duration_since(heard).as_secs()),
                    agents: agents.len(),
                    waiting: agents.iter().filter(|row| row.state == Some(AgentState::Waiting)).count(),
                    why: self.stuck.map(|needs| needs.short().to_string()).or_else(|| self.why.clone()),
                    stuck: self.stuck.is_some(),
                },
            )
        })
    }

    /// How many of its agents wait for the user, when it is reachable.
    pub fn waiting(&self) -> usize {
        if self.unreachable() {
            return 0;
        }
        self.rows.iter().filter(|row| row.is_agent() && row.state == Some(AgentState::Waiting)).count()
    }

    /// What an answer can change on the screen, to tell whether one did: the panes, how many asks failed in a row, and why.
    pub fn news(&self) -> (Vec<Row>, u32, Option<String>) {
        (self.rows.clone(), self.errors, self.why.clone())
    }

    /// When it is to be asked next, `away` being how long the person has not looked at anything.
    pub fn schedule(&mut self, now: Instant, away: Option<Duration>) {
        self.due = if self.stuck.is_some() { None } else { next_poll(self.busy(), away, self.errors).map(|pause| now + pause) };
    }
}

// ---- the words of a notification -----------------------------------------------------------------------------------

/// What the system is told of an ask: where it is from in the title (the place it works at on that computer, as the computer says it, for the window has no project or
/// tab of its own to name), and who asks and what in the body, as a pane that is open says it.
pub fn note_of(machine: &str, ask: &Ask) -> crate::notify::Note {
    use crate::notify::address;
    let state = if ask.kind == Kind::Failed { AgentState::Error } else { AgentState::Waiting };
    let what = crate::activity::say(state, ask.message.as_deref());
    crate::notify::Note {
        machine: Some(machine.to_string()),
        pane: ask.pane,
        kind: ask.kind,
        title: address::lead(address::Lead { project: None, place: Some(machine), tab: ask.place.as_deref() }),
        body: address::said(Some(ask.agent.as_str()), None, &what),
        anchor: None,
    }
}

/// What `cursio answer` says over there of a question, as a menu of the card: its words, and its choices as they are
/// numbered. The keys are not worked out here: `cursio answer PANE N` there reads the screen again and presses them.
pub fn menu_of(said: &str) -> Option<crate::menu::Menu> {
    let mut lines = said.lines().filter(|line| !line.trim().is_empty());
    let question = lines.next()?.trim().to_string();
    let mut options = Vec::new();
    let mut cursor = None;
    for line in lines {
        let trimmed = line.trim_start();
        let (here, rest) = match trimmed.strip_prefix('>') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, trimmed),
        };
        let (number, label) = rest.split_once(". ")?;
        if number.parse::<usize>().ok() != Some(options.len() + 1) {
            return None;
        }
        if here {
            cursor = Some(options.len());
        }
        options.push(label.trim().to_string());
    }
    (!options.is_empty()).then(|| crate::menu::Menu {
        kind: crate::menu::Kind::List,
        question: (question != "(a choice)").then_some(question),
        options,
        cursor,
        more: false,
    })
}

#[cfg(test)]
mod banner_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod twice_tests;
#[cfg(test)]
mod windows_place_tests;
#[cfg(test)]
mod tests {
    use super::*;

    const DEVBOX: &str = "devbox";

    fn row(pane: u32, state: Option<AgentState>) -> Row {
        Row {
            pane,
            name: None,
            program: "claude".to_string(),
            folder: Some("/home/me/api".to_string()),
            exited: false,
            state,
            message: None,
            task: None,
            activity: None,
            agent: None,
            subagents: Vec::new(),
            said: None,
            once: false,
        }
    }

    #[test]
    fn a_poll_says_whether_a_computer_carries_input_out_once_for_an_intent_and_a_cursio_from_before_says_nothing_of_it() {
        let rows = parse(r#"[{"pane": 1, "said": 5, "once": true}, {"pane": 2, "said": 5}, {"pane": 3, "said": 5, "once": "yes"}, {"pane": 4, "once": false}]"#).unwrap();
        assert_eq!(rows.iter().map(|row| row.once).collect::<Vec<_>>(), [true, false, false, false], "only a word that is true says it");
        let mut watch = Watch::new(DEVBOX, Instant::now());
        let _ = watch.answered(Ok(rows), Instant::now());
        assert_eq!([watch.once_of(1), watch.once_of(2), watch.once_of(9)], [true, false, false], "what is read is the row of that pane, and none is false");
    }

    #[test]
    fn a_bare_count_is_another_number_once_the_computer_was_lost_and_reached_again_and_a_token_is_left_as_it_is() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        let token = (5_u64 << 32) | 3;
        let told_now = |bare: u64| vec![Row { said: Some(bare), ..row(1, Some(AgentState::Working)) }, Row { said: Some(token), ..row(2, Some(AgentState::Working)) }];
        let counts = |watch: &Watch| watch.rows.iter().map(|row| row.said).collect::<Vec<_>>();
        let _ = watch.answered(Ok(told_now(3)), at(0, start));
        let _ = watch.answered(Ok(told_now(3)), at(5, start));
        assert_eq!(counts(&watch), [Some(3), Some(token)], "a computer that was never lost keeps the counts as it told them");
        // It cannot be reached, and then it can: a server that was started again, or another computer under the same name, has the same panes at the same bare counts.
        let _ = watch.answered(Err("Connection refused".to_string()), at(10, start));
        let _ = watch.answered(Ok(told_now(3)), at(20, start));
        let [Some(bare), Some(kept)] = counts(&watch)[..] else { panic!("two counts") };
        assert_ne!(bare, 3, "what was written for the bare count before is not for the one that the pane has now");
        assert_eq!(kept, token, "a count with its server's number above it tells the servers apart already");
        assert_eq!(told(bare), 3, "and Cursio there is given what it said");
        assert_eq!(told(token), token);
        let _ = watch.answered(Err("Connection refused".to_string()), at(30, start));
        let _ = watch.answered(Ok(told_now(3)), at(40, start));
        let again = counts(&watch)[0].expect("a count");
        assert!(again != bare && told(again) == 3, "every link is another number");
        // Heard again with no failure between, it stays the same number.
        let _ = watch.answered(Ok(told_now(3)), at(50, start));
        assert_eq!(counts(&watch)[0], Some(again));
    }

    fn asking(pane: u32, what: &str) -> Row {
        Row { message: Some(what.to_string()), ..row(pane, Some(AgentState::Waiting)) }
    }

    fn at(secs: u64, start: Instant) -> Instant {
        start + Duration::from_secs(secs)
    }

    fn secs(seconds: u64) -> Option<Duration> {
        Some(Duration::from_secs(seconds))
    }

    #[test]
    fn it_is_asked_often_while_something_there_works_and_seldom_when_nothing_does() {
        assert_eq!(next_poll(true, None, 0), secs(5));
        assert_eq!(next_poll(false, None, 0), secs(30));
        // A window that is looked at, or has the rail, is never "away".
        assert_eq!(next_poll(true, Some(Duration::from_secs(10)), 0), secs(5));
        assert_eq!(next_poll(false, Some(AWAY - Duration::from_secs(1)), 0), secs(30));
    }

    #[test]
    fn failures_slow_it_to_thirty_seconds_and_never_make_it_quicker_than_calm() {
        let busy: Vec<_> = (0..9).map(|errors| next_poll(true, None, errors).unwrap().as_secs()).collect();
        // The first few failures are within the calm pause already; then 8, 16, 30 and no more.
        assert_eq!(busy, [5, 5, 5, 5, 8, 16, 30, 30, 30]);
        let calm: Vec<_> = (0..9).map(|errors| next_poll(false, None, errors).unwrap().as_secs()).collect();
        assert!(calm.iter().all(|pause| *pause == 30), "{calm:?}");
        assert_eq!(pause_after(0), Duration::ZERO);
        assert_eq!(pause_after(1), Duration::from_secs(1));
        assert_eq!(pause_after(40), LONGEST);
    }

    #[test]
    fn nothing_is_asked_once_the_person_has_been_away_for_an_hour_with_nothing_shown() {
        assert_eq!(next_poll(true, Some(AWAY), 0), None);
        assert_eq!(next_poll(false, Some(AWAY * 3), 5), None);
        assert!(next_poll(true, Some(AWAY - Duration::from_millis(1)), 0).is_some());
    }

    #[test]
    fn what_ps_says_is_read_with_a_login_before_it() {
        let said = "Welcome to devbox\nLast login: never\n[\n  {\"pane\": 1, \"name\": \"api\", \"program\": \"claude\", \"folder\": \"/home/me/api\", \"exited\": null,\n   \"state\": \"waiting\", \"message\": \"Run rm -rf build?\", \"task\": \"clean\", \"activity\": null, \"agent\": \"Claude Code\",\n   \"session\": null, \"subagents\": [{\"name\": \"Explore\", \"task\": null, \"activity\": \"ls\", \"done\": false}]},\n  {\"pane\": 2, \"name\": null, \"program\": \"zsh\", \"folder\": null, \"exited\": null, \"state\": null, \"message\": null,\n   \"task\": null, \"activity\": null, \"agent\": null, \"session\": null, \"subagents\": []},\n  {\"pane\": 3, \"name\": null, \"program\": \"codex\", \"folder\": \"/tmp\", \"exited\": 0, \"state\": \"done\"}\n]\nBye\n";
        let rows = parse(said).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].pane, rows[0].state, rows[0].name.as_deref()), (1, Some(AgentState::Waiting), Some("api")));
        assert_eq!(rows[0].message.as_deref(), Some("Run rm -rf build?"));
        assert_eq!(rows[0].subagents.len(), 1);
        assert_eq!(rows[0].subagents[0].activity.as_deref(), Some("ls"));
        assert!(!rows[1].is_agent(), "a shell that says nothing is no agent");
        assert!(rows[2].exited && !rows[2].is_agent(), "one that has ended is not on the rail");
        assert_eq!(parse("[]").unwrap(), Vec::new());
        assert_eq!(parse("  \n[]\n").unwrap(), Vec::new());
        assert!(parse("").is_err());
        assert!(parse("no panes\n").is_err());
        assert!(parse("[{\"program\": \"zsh\"}]").unwrap_err().contains("no number"));
        assert!(parse("{\"pane\": 1}").is_err());
        assert!(parse("[1,").is_err());
    }

    #[test]
    fn how_often_an_agent_has_spoken_is_read_when_ps_says_it_and_is_none_when_it_does_not() {
        let said = "[{\"pane\": 1, \"program\": \"claude\", \"state\": \"waiting\", \"said\": 41},\n {\"pane\": 2, \"program\": \"claude\", \"said\": null},\n {\"pane\": 3, \"program\": \"claude\", \"state\": \"waiting\"}]";
        let rows = parse(said).unwrap();
        assert_eq!(rows.iter().map(|row| row.said).collect::<Vec<_>>(), [Some(41), None, None]);
    }

    #[test]
    fn how_often_an_agent_has_spoken_is_read_whole_with_the_number_of_its_server_above_it() {
        // The count as a server tells it (`control::said_token`) is far past what a double holds exactly: one digit read wrong would be a count of another server.
        let said = "[{\"pane\": 1, \"program\": \"claude\", \"state\": \"waiting\", \"said\": 3470333579265015809}]";
        assert_eq!(parse(said).unwrap()[0].said, Some(3_470_333_579_265_015_809));
    }

    #[test]
    fn a_pane_that_says_nothing_is_an_agent_only_when_its_program_is_one() {
        assert!(row(1, None).is_agent());
        let shell = Row { program: "zsh".to_string(), ..row(2, None) };
        assert!(!shell.is_agent());
        // A shell that said how it is, through an agent that runs in it, is one.
        assert!(Row { program: "zsh".to_string(), ..row(3, Some(AgentState::Working)) }.is_agent());
        let agents = agents_of(DEVBOX, &[row(1, None), shell, asking(3, "Run it?")], &|_| 7);
        assert_eq!(agents.iter().map(|agent| (agent.key.1, agent.look)).collect::<Vec<_>>(), [(1, Look::Idle), (3, Look::Waiting)]);
        assert_eq!(agents[0].key.0.as_deref(), Some(DEVBOX));
        assert_eq!((agents[0].name.as_str(), agents[0].place.as_deref(), agents[0].for_secs), ("Claude Code", Some("api"), 7));
        assert_eq!(agents[1].message.as_deref(), Some("Run it?"));
        // What the agent calls itself, and what its tab is called, win.
        let named = Row { agent: Some("Builder".to_string()), name: Some("ci".to_string()), ..row(4, Some(AgentState::Done)) };
        let agents = agents_of(DEVBOX, &[named], &|_| 0);
        assert_eq!((agents[0].name.as_str(), agents[0].place.as_deref()), ("Builder", Some("ci")));
    }

    #[test]
    fn each_ask_is_told_once_however_often_it_is_asked_after() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        // It begins to ask: told.
        let first = watch.answered(Ok(vec![asking(1, "Run it?")]), at(0, start));
        assert_eq!(first.len(), 1);
        assert_eq!((first[0].pane, first[0].kind, first[0].agent.as_str()), (1, Kind::Waiting, "Claude Code"));
        // And is still asking at the next look, and the one after: not told again.
        assert!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(5, start)).is_empty());
        assert!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(10, start)).is_empty());
        // It was answered and went on: nothing to tell, and the next time it asks the same words, it is told.
        assert!(watch.answered(Ok(vec![row(1, Some(AgentState::Working))]), at(15, start)).is_empty());
        assert_eq!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(20, start)).len(), 1);
        // Another question, with no look at it between, is another ask.
        assert_eq!(watch.answered(Ok(vec![asking(1, "Delete the folder?")]), at(25, start)).len(), 1);
        // A failure is told once, as is a second pane's question.
        let failed = Row { message: Some("tests failed".to_string()), ..row(2, Some(AgentState::Error)) };
        let both = watch.answered(Ok(vec![asking(1, "Delete the folder?"), failed.clone()]), at(30, start));
        assert_eq!(both.iter().map(|ask| (ask.pane, ask.kind)).collect::<Vec<_>>(), [(2, Kind::Failed)]);
        assert!(watch.answered(Ok(vec![asking(1, "Delete the folder?"), failed]), at(35, start)).is_empty());
        // Working, finishing and idling are not asks.
        let quiet = [row(1, Some(AgentState::Working)), row(2, Some(AgentState::Done)), row(3, None)];
        assert!(watch.answered(Ok(quiet.to_vec()), at(40, start)).is_empty());
    }

    #[test]
    fn an_agent_that_waits_when_the_connection_drops_is_not_told_again_when_it_is_back() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        assert_eq!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(0, start)).len(), 1);
        assert_eq!(watch.waiting(), 1);
        // One failure is a bad moment: its agents are still on the rail.
        watch.answered(Err("ssh: connect to host devbox port 22: Connection refused".to_string()), at(5, start));
        assert!(!watch.unreachable());
        assert_eq!(watch.agents(at(6, start)).len(), 1);
        assert!(watch.gone(at(6, start)).is_none());
        // The second: the computer is away. Its agents are not claimed any more; one entry says what it had.
        let asks = watch.answered(Err("ssh: connect to host devbox port 22: Connection refused".to_string()), at(10, start));
        assert!(asks.is_empty());
        assert!(watch.unreachable());
        assert!(watch.agents(at(12, start)).is_empty());
        assert_eq!(watch.waiting(), 0, "what may have been answered is not counted as waiting");
        let entry = watch.gone(at(70, start)).unwrap();
        assert_eq!(entry.key, (Some(DEVBOX.to_string()), rail::UNREACHABLE));
        let gone = entry.gone.clone().unwrap();
        assert_eq!((gone.last_seen_secs, gone.agents, gone.waiting, gone.stuck), (Some(70), 1, 1, false));
        assert_eq!(gone.why.as_deref(), Some("ssh: connect to host devbox port 22: Connection refused"));
        assert_eq!(entry.place.as_deref(), Some("last seen 1m ago"));
        // It is back and moved on while away: what it says now is what is on the rail, and nothing is told.
        let back = watch.answered(Ok(vec![row(1, Some(AgentState::Done))]), at(80, start));
        assert!(back.is_empty());
        assert!(!watch.unreachable() && watch.errors == 0 && watch.why.is_none());
        assert_eq!(watch.agents(at(81, start)).iter().map(|agent| agent.look).collect::<Vec<_>>(), [Look::Done]);
        // And back and still asking the same thing: told before, not told again.
        assert_eq!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(85, start)).len(), 1);
        watch.answered(Err("timed out".to_string()), at(90, start));
        watch.answered(Err("timed out".to_string()), at(95, start));
        assert!(watch.answered(Ok(vec![asking(1, "Run it?")]), at(100, start)).is_empty());
    }

    #[test]
    fn a_computer_that_was_never_reached_says_so_and_one_that_needs_a_login_is_not_asked_again() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        assert!(watch.gone(start).is_none(), "before the first answer there is nothing to say");
        watch.answered(Err("me@devbox: Permission denied (publickey).".to_string()), at(1, start));
        // A login that is refused is not a bad moment: no waiting mends it.
        assert!(watch.unreachable());
        assert_eq!(watch.stuck, Some(Needs::Login));
        watch.schedule(at(1, start), None);
        assert_eq!(watch.due, None, "it is not asked again until the user says to");
        let entry = watch.gone(at(2, start)).unwrap();
        let gone = entry.gone.unwrap();
        assert_eq!((gone.last_seen_secs, gone.stuck, gone.why.as_deref()), (None, true, Some("needs a login")));
        assert_eq!(entry.place.as_deref(), Some("not reached yet"));
        // A plain refusal is asked again, slowly.
        let mut other = Watch::new("mini", start);
        other.answered(Err("Connection refused".to_string()), at(1, start));
        other.answered(Err("Connection refused".to_string()), at(2, start));
        other.schedule(at(2, start), None);
        assert_eq!(other.due, Some(at(32, start)), "calm, and the failures are no faster");
    }

    #[test]
    fn the_next_ask_follows_how_the_agents_are() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        watch.answered(Ok(vec![row(1, Some(AgentState::Working))]), at(0, start));
        watch.schedule(at(0, start), None);
        assert_eq!(watch.due, Some(at(5, start)));
        watch.answered(Ok(vec![row(1, Some(AgentState::Done))]), at(5, start));
        watch.schedule(at(5, start), None);
        assert_eq!(watch.due, Some(at(35, start)));
        watch.answered(Ok(vec![asking(1, "x")]), at(35, start));
        watch.schedule(at(35, start), Some(AWAY));
        assert_eq!(watch.due, None, "the person has been away for an hour with nothing shown");
        assert!(!Watch::new("n", start).busy());
    }

    #[test]
    fn what_was_seen_is_hidden_until_it_changes() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        watch.answered(Ok(vec![row(1, Some(AgentState::Done)), row(2, Some(AgentState::Working))]), at(0, start));
        assert_eq!(watch.agents(at(1, start)).len(), 2);
        watch.clear(1);
        watch.clear(2);
        // What is done is out of the rail; what works is not something that is "seen".
        assert_eq!(watch.agents(at(2, start)).iter().map(|agent| agent.key.1).collect::<Vec<_>>(), [2]);
        watch.answered(Ok(vec![row(1, Some(AgentState::Done)), row(2, Some(AgentState::Working))]), at(5, start));
        assert_eq!(watch.agents(at(6, start)).len(), 1, "still seen, still hidden");
        watch.answered(Ok(vec![row(1, Some(AgentState::Working)), row(2, Some(AgentState::Working))]), at(10, start));
        assert_eq!(watch.agents(at(11, start)).len(), 2, "it went on, and so it is back");
    }

    #[test]
    fn how_long_an_agent_has_been_as_it_is_counts_from_when_it_was_first_seen_so() {
        let start = Instant::now();
        let mut watch = Watch::new(DEVBOX, start);
        watch.answered(Ok(vec![asking(1, "a")]), at(0, start));
        watch.answered(Ok(vec![asking(1, "a")]), at(40, start));
        assert_eq!(watch.agents(at(95, start))[0].for_secs, 95);
        watch.answered(Ok(vec![row(1, Some(AgentState::Working))]), at(100, start));
        assert_eq!(watch.agents(at(130, start))[0].for_secs, 30);
        // One that says nothing has no time to count.
        watch.answered(Ok(vec![row(1, None)]), at(140, start));
        assert_eq!(watch.agents(at(150, start))[0].for_secs, 0);
    }

    fn agent_of(machine: Option<&str>, pane: u32, look: Look) -> Agent {
        Agent {
            key: (machine.map(str::to_string), pane),
            name: "Claude Code".to_string(),
            seat: None,
            place: Some("api".to_string()),
            look,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            silence: None,
            subagents: Vec::new(),
            mark: crate::mark::Mark::default(),
            outside: None,
            how: None,
            plan: None,
            gone: None,
        }
    }

    #[test]
    fn this_mac_the_computers_and_the_ones_that_are_away_go_in_the_order_of_what_is_asked_of_the_user() {
        let start = Instant::now();
        // Two computers have a pane 1 each, and this Mac has one: three agents of the same name.
        let here = vec![agent_of(None, 1, Look::Working), agent_of(Some("mini"), 1, Look::Done)];
        let mut watch = Watch::new(DEVBOX, start);
        watch.answered(Ok(vec![asking(1, "Run it?"), row(2, Some(AgentState::Error))]), at(0, start));
        let mut panes = here;
        panes.extend(watch.agents(at(1, start)));
        let outside = vec![
            Agent { outside: Some(rail::Outside { host: "ssh".into(), cwd: None, resume: None, quiet_secs: None }), ..agent_of(Some("mini"), 0x8000_0000, Look::Working) },
            Agent { outside: Some(rail::Outside { host: "ssh".into(), cwd: None, resume: None, quiet_secs: None }), ..agent_of(Some("mini"), 0x8000_0001, Look::Waiting) },
        ];
        let mut lost = Watch::new("far", start);
        lost.answered(Err("Connection refused".to_string()), at(0, start));
        lost.answered(Err("Connection refused".to_string()), at(1, start));
        let ordered = in_order(panes, outside, lost.gone(at(60, start)).into_iter().collect());
        let keys: Vec<(Option<&str>, u32)> = ordered.iter().map(|agent| (agent.machine(), agent.key.1)).collect();
        assert_eq!(
            keys,
            [
                // What asks, then what failed, then what finished, then what works: wherever it is.
                (Some(DEVBOX), 1),
                (Some(DEVBOX), 2),
                (Some("mini"), 1),
                (None, 1),
                // What runs outside Cursio comes after the panes, the most pressing first.
                (Some("mini"), 0x8000_0001),
                (Some("mini"), 0x8000_0000),
                // And the computer that cannot be reached is last.
                (Some("far"), rail::UNREACHABLE),
            ]
        );
        // The same pane number on two computers is two agents with two chips.
        let chips = rail::host_chips(&ordered);
        assert_eq!((chips[0].as_deref(), chips[2].as_deref()), (Some("DE"), Some("MI")));
        assert_eq!(chips[1], chips[0], "two panes of one computer have one chip");
        assert_eq!(chips[3], None, "this Mac has none");
        assert_eq!(chips[6], None, "nor has the entry of a computer that is away");
    }

    #[test]
    fn a_notification_names_the_computer_and_says_what_is_asked_and_where() {
        let ask = Ask {
            pane: 4,
            kind: Kind::Waiting,
            agent: "Claude Code".to_string(),
            place: Some("api".to_string()),
            message: Some("Run rm -rf build?".to_string()),
        };
        let note = note_of(DEVBOX, &ask);
        // Mended to the new fact: the first line is the computer and the place it works at (a computer that is not open has no project or tab of its own to name), and the body is
        // who asks, then what.
        assert_eq!(note.title, "devbox \u{b7} api");
        assert_eq!(note.body, "Claude Code \u{b7} Needs you: Run rm -rf build?");
        assert_eq!((note.machine.as_deref(), note.pane, note.kind), (Some(DEVBOX), 4, Kind::Waiting));
        // Clicking it goes to that pane of that computer, as for a pane of an open one.
        assert_eq!(crate::notify::untag(&note.tag()), Some((Some(DEVBOX.to_string()), 4)));
        let bare = note_of(DEVBOX, &Ask { kind: Kind::Failed, message: None, place: None, ..ask });
        assert_eq!((bare.body.as_str(), bare.kind), ("Claude Code \u{b7} Failed", Kind::Failed));
    }

    #[test]
    fn a_question_that_cursio_there_read_off_the_screen_is_a_menu() {
        let said = "Do you want to proceed?\n  > 1. Yes\n    2. Yes, and don't ask again\n    3. No\n";
        let menu = menu_of(said).unwrap();
        assert_eq!(menu.question.as_deref(), Some("Do you want to proceed?"));
        assert_eq!(menu.options, ["Yes", "Yes, and don't ask again", "No"]);
        assert_eq!((menu.cursor, menu.kind, menu.more), (Some(0), crate::menu::Kind::List, false));
        // A choice that has no words of its own, and one with no cursor.
        let plain = menu_of("(a choice)\n    1. A\n    2. B\n").unwrap();
        assert_eq!((plain.question, plain.cursor), (None, None));
        // What is not a list of numbered choices is not a menu; so is nothing.
        assert!(menu_of("nothing is being asked").is_none());
        assert!(menu_of("").is_none());
        assert!(menu_of("Q?\n    1. A\n    3. C\n").is_none());
    }
}
