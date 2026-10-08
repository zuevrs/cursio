//! The rail: a slim glass pill at the edge of the screen, with a circle for
//! every agent, and a card for the one that was picked. This is what it
//! shows and where it goes, without a window in sight; the windows are in
//! `rail_ui` and `panel`.
//!
//! Cursio began as that pill (a small thing that tells you an agent needs you),
//! and it is back as part of the terminal: the agents are the panes that run
//! one, wherever they are, and the card answers them without a trip to the
//! window.

use crate::menu::Menu;
use crate::summon::Frame;
use crate::wire::{AgentState, Subagent};

/// How an agent is, as the rail shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Working,
    /// It asks the user for something.
    Waiting,
    Done,
    Error,
    /// It runs, and has said nothing.
    Idle,
}

impl Look {
    pub fn of(state: AgentState) -> Look {
        match state {
            AgentState::Working => Look::Working,
            AgentState::Waiting => Look::Waiting,
            AgentState::Done => Look::Done,
            AgentState::Error => Look::Error,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Look::Working => "Working",
            Look::Waiting => "Needs you",
            Look::Done => "Done",
            Look::Error => "Failed",
            Look::Idle => "Idle",
        }
    }

    /// Lower is more pressing: what asks, then what failed, then what
    /// finished, and then what carries on.
    pub fn urgency(self) -> u8 {
        match self {
            Look::Waiting => 0,
            Look::Error => 1,
            Look::Done => 2,
            Look::Working => 3,
            Look::Idle => 4,
        }
    }
}

/// Which agent: the machine it is on (`None` for this Mac) and its pane.
pub type Key = (Option<String>, u32);

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub key: Key,
    /// What it is: Claude Code, Codex.
    pub name: String,
    /// The seat it has in a rig of the config (`builder`, of `review`): what
    /// it is there for, which tells it from the others of its kind.
    pub seat: Option<String>,
    /// Where it works: the name the user gave the tab, or the folder; for a
    /// seat, the rig.
    pub place: Option<String>,
    pub look: Look,
    /// What it said with its state: what it asks, what it did, what failed.
    pub message: Option<String>,
    /// What it was asked to do.
    pub task: Option<String>,
    /// The steps it took last.
    pub activity: Option<String>,
    /// How long it has been this way.
    pub for_secs: u64,
    /// The look was made out from the screen going quiet; the agent did not
    /// say it.
    pub guessed: bool,
    /// The helpers it started (subagents), those at work and those that are
    /// done with this turn.
    pub subagents: Vec<Subagent>,
}

impl Agent {
    /// How many helpers it has at work.
    pub fn helpers_at_work(&self) -> usize {
        self.subagents.iter().filter(|sub| !sub.done).count()
    }

    pub fn machine(&self) -> Option<&str> {
        self.key.0.as_deref()
    }

    /// What it is called in the rail: its seat, else what it is.
    pub fn title(&self) -> &str {
        self.seat.as_deref().unwrap_or(&self.name)
    }

    pub fn monogram(&self) -> String {
        monogram(self.title())
    }
}

/// Two letters to tell an agent by in a small circle: the initials of two
/// words, else the first two letters.
pub fn monogram(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words.as_slice() {
        [] => "?".to_string(),
        [one] => {
            let mut letters = one.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            let second = letters.next().into_iter().flat_map(char::to_lowercase);
            first.chain(second).collect()
        }
        [first, second, ..] => first
            .chars()
            .next()
            .into_iter()
            .chain(second.chars().next())
            .flat_map(char::to_uppercase)
            .collect(),
    }
}

/// A short while, as a small label says it: `12s`, `3m`, `1h 05m`.
pub fn brief(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h {:02}m", secs / 3600, secs % 3600 / 60),
    }
}

/// The agents in the order the rail shows them: what wants the user first,
/// the rest as they were (one machine after another, the panes in the order
/// they were opened).
pub fn arrange(agents: &mut [Agent]) {
    agents.sort_by_key(|agent| agent.look.urgency());
}

/// What the agents say all together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub waiting: usize,
    pub failed: usize,
    pub done: usize,
    pub working: usize,
    pub idle: usize,
}

impl Tally {
    pub fn of(agents: &[Agent]) -> Tally {
        let mut tally = Tally::default();
        for agent in agents {
            match agent.look {
                Look::Waiting => tally.waiting += 1,
                Look::Error => tally.failed += 1,
                Look::Done => tally.done += 1,
                Look::Working => tally.working += 1,
                Look::Idle => tally.idle += 1,
            }
        }
        tally
    }

    /// How many want the user.
    pub fn urgent(&self) -> usize {
        self.waiting + self.failed
    }
}

// ---- when it shows --------------------------------------------------------

pub use crate::config::RailShow as Show;

/// The user sent the rail away: it stays away until more agents want them
/// than did then, or until it is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dismissal(Option<usize>);

impl Dismissal {
    pub fn at(urgent: usize) -> Dismissal {
        Dismissal(Some(urgent))
    }

    pub fn none() -> Dismissal {
        Dismissal(None)
    }

    pub fn is_set(&self) -> bool {
        self.0.is_some()
    }

    /// Whether it still holds, with `urgent` agents wanting the user now.
    pub fn holds(&mut self, urgent: usize) -> bool {
        match self.0 {
            None => false,
            Some(then) if urgent > then => {
                self.0 = None;
                false
            }
            Some(then) => {
                // What was asked for has been done: a lower count is the new
                // bar to rise above.
                self.0 = Some(then.min(urgent));
                true
            }
        }
    }
}

/// Whether the rail is on the screen.
pub fn wanted(show: Show, agents: usize, window_in_front: bool, dismissed: bool) -> bool {
    if agents == 0 || dismissed {
        return false;
    }
    match show {
        Show::Never => false,
        Show::Always => true,
        Show::Auto => !window_in_front,
    }
}

// ---- what the card shows --------------------------------------------------

/// What the card says of the agent that was picked.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub agent: Agent,
    /// What it asks, when it asks the user to choose.
    pub menu: Option<Menu>,
    /// The last lines of its screen.
    pub tail: Vec<String>,
    /// An answer that was picked a moment ago and has not gone yet: it can
    /// still be taken back.
    pub pending: Option<Pending>,
}

/// An answer picked on the card, held back for a moment so that the user
/// can take it back, as in One: a key that was meant for another choice, or
/// for another agent, costs nothing for as long as it is held.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// Who it goes to, and what that one is called.
    pub key: Key,
    pub title: String,
    /// Which choice of the menu (counting from 0), and what it says.
    pub option: usize,
    pub label: String,
    /// How many seconds it is held for.
    pub hold: f32,
    /// Which answer it is: what moves while it is held starts again with a
    /// new one.
    pub serial: u64,
}

/// The agent a step of `by` from `from` comes to, in the order the rail shows
/// them. It stops at the ends: the list is not a ring. With no agent to step
/// from, the first one (or the last, when stepping back) is the one.
pub fn step(agents: &[Agent], from: Option<&Key>, by: i32) -> Option<Key> {
    if agents.is_empty() {
        return None;
    }
    let last = agents.len() as i64 - 1;
    let at = from.and_then(|key| agents.iter().position(|agent| &agent.key == key));
    let to = match at {
        Some(at) => (at as i64 + i64::from(by)).clamp(0, last),
        None if by < 0 => last,
        None => 0,
    };
    Some(agents[to as usize].key.clone())
}

/// The agent that wants the user next, other than `not`: what asks comes
/// before what failed, as in the rail.
pub fn next_urgent(agents: &[Agent], not: &Key) -> Option<Key> {
    agents
        .iter()
        .find(|agent| &agent.key != not && matches!(agent.look, Look::Waiting | Look::Error))
        .map(|agent| agent.key.clone())
}

/// The choice of a menu that a key picks: the number keys pick by place, `y`
/// and `n` answer a yes or no. Nothing for a key that is no choice of this
/// menu.
pub fn choice_of(menu: &Menu, key: &str) -> Option<usize> {
    let at = match key {
        "y" if menu.kind == crate::menu::Kind::YesNo => 0,
        "n" if menu.kind == crate::menu::Kind::YesNo => 1,
        digit if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
            usize::from(digit.as_bytes()[0] - b'0').checked_sub(1)?
        }
        _ => return None,
    };
    (at < menu.options.len()).then_some(at)
}

/// How many lines of the screen the card shows.
pub const TAIL: usize = 6;

/// The last lines of a screen that say something: not the empty ones, nor
/// the rules and boxes that are drawn around things.
pub fn tail_of(screen: &str, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = screen
        .lines()
        .map(|line| {
            line.trim()
                .trim_matches(|ch| "│┃║".contains(ch))
                .trim()
                .to_string()
        })
        .filter(|line| {
            !line.is_empty()
                && !line
                    .chars()
                    .all(|ch| "─━═╭╮╰╯┌┐└┘├┤╌-_ │┃║".contains(ch))
        })
        .collect();
    let drop = out.len().saturating_sub(lines);
    out.drain(..drop);
    out
}

// ---- where it goes --------------------------------------------------------

pub use crate::config::RailSide as Side;

/// Distance between the rail and the edge of the screen.
pub const EDGE: f64 = 12.0;
/// Distance between the rail and its card.
pub const APART: f64 = 8.0;
/// The transparent margin round each window, for a shadow to fall in.
pub const PAD: f64 = 10.0;

/// The width of the pill, and of the round button above it.
pub const PILL_WIDTH: f64 = 48.0;
pub const BUTTON: f64 = 44.0;
/// The space between the button and the pill.
pub const GAP: f64 = 8.0;
/// A circle for an agent, and the space between circles.
pub const DOT: f64 = 36.0;
pub const DOT_GAP: f64 = 8.0;
/// Round the circles, inside the pill.
pub const PILL_PAD: f64 = 8.0;
/// The part of the pill with the two small buttons under the agents.
pub const TOOLS: f64 = 62.0;
/// The most circles in the pill.
pub const SEATS: usize = 7;

/// How many circles show, and whether a chip says there are more.
pub fn seats(agents: usize) -> (usize, usize) {
    if agents <= SEATS {
        (agents, 0)
    } else {
        // The chip takes the room of a circle's worth.
        (SEATS - 1, agents - (SEATS - 1))
    }
}

/// How tall the pill is: the agents, and the tools under them.
pub fn pill_height(agents: usize) -> f64 {
    let (shown, more) = seats(agents);
    let mut height = PILL_PAD * 2.0 + TOOLS;
    if shown > 0 {
        height += shown as f64 * DOT + (shown - 1) as f64 * DOT_GAP + DOT_GAP;
    }
    if more > 0 {
        // The chip that says how many more is the size of a circle.
        height += DOT_GAP + DOT;
    }
    height
}

/// How tall the rail's window is: the button, the pill, and the margins.
pub fn rail_size(agents: usize) -> (f64, f64) {
    (
        PILL_WIDTH + PAD * 2.0,
        PAD * 2.0 + BUTTON + GAP + pill_height(agents),
    )
}

/// The card's width, and the margins its window has.
pub const CARD_WIDTH: f64 = 396.0;

/// What the card is made of, in points. `CardView` draws with these, and the
/// window is as tall as they add up to: the window cannot ask its content
/// how tall it is, so the content is counted.
pub const INSET: f64 = 16.0;
/// Between the header, the body, the reply and the buttons.
pub const SECTION: f64 = 12.0;
/// Between the things in the body.
pub const BLOCK: f64 = 10.0;
pub const HEADER: f64 = 38.0;
pub const REPLY: f64 = 38.0;
pub const FOOTER: f64 = 28.0;
/// A line of the text the card is written in.
pub const LINE: f64 = 18.0;
/// What a bubble adds to its lines: its padding and its border.
pub const BUBBLE: f64 = 18.0;
pub const LABEL: f64 = 16.0;
pub const ACTIVITY: f64 = 18.0;
pub const OPTION: f64 = 36.0;
pub const OPTION_GAP: f64 = 6.0;
pub const TAIL_LINE: f64 = 14.0;
/// A line of the helpers an agent has, and how many of them the card lists.
pub const HELPER: f64 = 20.0;
pub const HELPERS_SHOWN: usize = 4;
/// The padding of the box that shows the screen.
pub const TAIL_PAD: f64 = 16.0;

/// How many lines a text takes in the card, up to `most`.
pub fn lines_of(text: &str, most: usize) -> usize {
    // What one line of the card holds, about.
    const WIDE: usize = 46;
    let lines: usize = text
        .lines()
        .map(|line| line.chars().count().div_ceil(WIDE).max(1))
        .sum();
    lines.clamp(1, most)
}

/// How tall a bubble with this text is, and how many lines it shows.
pub fn bubble_height(text: &str, most: usize) -> f64 {
    BUBBLE + LINE * lines_of(text, most) as f64
}

/// The helpers of an agent that the card lists: those at work first, and in
/// the order they began, so that a line does not move when another ends; and
/// how many there are that it does not list.
pub fn helpers_listed(agent: &Agent) -> (Vec<&Subagent>, usize) {
    let mut order: Vec<usize> = (0..agent.subagents.len()).collect();
    order.sort_by_key(|&ix| (agent.subagents[ix].done, ix));
    order.truncate(HELPERS_SHOWN);
    order.sort_unstable();
    let shown: Vec<&Subagent> = order.into_iter().map(|ix| &agent.subagents[ix]).collect();
    let left = agent.subagents.len() - shown.len();
    (shown, left)
}

/// How tall what the card says of the helpers is: a title, and a line for
/// each helper it lists and for the ones it does not.
pub fn helpers_height(agent: &Agent) -> f64 {
    if agent.subagents.is_empty() {
        return 0.0;
    }
    let (shown, left) = helpers_listed(agent);
    LABEL + 4.0 + HELPER * (shown.len() + usize::from(left > 0)) as f64
}

/// How tall the card is, from what it has to say.
pub fn card_height(card: &Card) -> f64 {
    let agent = &card.agent;
    let mut blocks: Vec<f64> = Vec::new();
    if let Some(task) = &agent.task {
        blocks.push(LABEL + 4.0 + bubble_height(task, 3));
    }
    if agent.look != Look::Working
        && let Some(said) = &agent.message {
            blocks.push(bubble_height(said, 3));
        }
    if agent.activity.is_some() {
        blocks.push(ACTIVITY);
    }
    if !agent.subagents.is_empty() {
        blocks.push(helpers_height(agent));
    }
    match &card.menu {
        Some(menu) => {
            if let Some(question) = &menu.question {
                blocks.push(LINE * lines_of(question, 2) as f64);
            }
            let options = menu.options.len() as f64;
            blocks.push(options * OPTION + (options - 1.0).max(0.0) * OPTION_GAP);
        }
        None if !card.tail.is_empty() => blocks.push(TAIL_PAD + TAIL_LINE * card.tail.len() as f64),
        None => {}
    }
    // A few points over what was counted: the layout rounds, and what is cut
    // off at the bottom of the body would show.
    let slack = if blocks.is_empty() { 0.0 } else { 4.0 };
    let body = blocks.iter().sum::<f64>() + BLOCK * blocks.len().saturating_sub(1) as f64 + slack;
    let height = PAD * 2.0 + INSET * 2.0 + HEADER + SECTION + body + SECTION + REPLY + SECTION + FOOTER;
    height.clamp(200.0, 640.0)
}

fn fit(size: (f64, f64), area: Frame) -> (f64, f64) {
    (
        size.0.min(area.w - EDGE * 2.0).max(1.0),
        size.1.min(area.h - EDGE * 2.0).max(1.0),
    )
}

/// The rail hugs the chosen edge and sits at the vertical middle of `area`,
/// the part of a screen that is not under the menu bar nor the Dock (and so
/// never under the notch). `size` is the rail's window, margins and all: the
/// pill is `PAD` inside it, so its edge is `EDGE` from the screen's.
pub fn rail_frame(area: Frame, size: (f64, f64), side: Side) -> Frame {
    let (w, h) = fit(size, area);
    let x = match side {
        Side::Left => area.x + EDGE - PAD,
        Side::Right => area.x + area.w - EDGE + PAD - w,
    };
    Frame { x, y: area.y + (area.h - h) / 2.0, w, h }
}

/// The card opens on the inner side of the rail, level with the agent that
/// was picked (`level` is the height of its circle, in the system's
/// coordinates), and is kept inside `area`.
pub fn card_frame(area: Frame, rail: Frame, size: (f64, f64), side: Side, level: f64) -> Frame {
    let (w, h) = fit(size, area);
    // The windows have margins, which are not part of what is to be apart.
    let x = match side {
        Side::Left => rail.x + rail.w - PAD + APART - PAD,
        Side::Right => rail.x + PAD - APART + PAD - w,
    };
    let lowest = area.y + EDGE - PAD;
    let highest = (area.y + area.h - EDGE + PAD - h).max(lowest);
    Frame { x, y: (level - h / 2.0).clamp(lowest, highest), w, h }
}

// ---- the strip -----------------------------------------------------------

/// How wide the strip is that the rail shrinks to when nothing wants the
/// user: it lies against the edge of the screen, and shows the colour of
/// what the agents are doing.
pub const NOTCH: f64 = 6.0;
/// How tall it is. It is easy to hit for its place at the very edge, where
/// the pointer stops of itself, so it need not be wide.
pub const NOTCH_HEIGHT: f64 = 64.0;

/// Whether the rail is the strip: only the ones that are working, or
/// resting, are there; the user did not ask for the rail, has no card open,
/// and the pointer is not on it. With `Always` the rail is never less than
/// the pill: the strip is what `Auto` does with an idle edge.
pub fn tucked(show: Show, tally: &Tally, card_open: bool, forced: bool, hovered: bool) -> bool {
    show == Show::Auto
        && tally.urgent() == 0
        && tally.done == 0
        && !card_open
        && !forced
        && !hovered
}

/// The strip's window: a margin on the side that faces the screen, where its
/// shadow falls, and none on the side at the edge, so that it does not reach
/// into a neighbouring display.
pub fn notch_size() -> (f64, f64) {
    (PAD + NOTCH, PAD * 2.0 + NOTCH_HEIGHT)
}

/// Where the strip's window goes: against the edge of `area`, at its
/// vertical middle, as the pill is.
pub fn notch_frame(area: Frame, side: Side) -> Frame {
    let (w, h) = notch_size();
    let x = match side {
        Side::Left => area.x,
        Side::Right => area.x + area.w - w,
    };
    Frame { x, y: area.y + (area.h - h) / 2.0, w, h }
}

/// Where the strip's glass is, in its window: the side at the edge has no
/// margin.
pub fn notch_glass(side: Side) -> (f64, f64) {
    match side {
        Side::Left => (0.0, PAD),
        Side::Right => (PAD, PAD),
    }
}

/// How far from the glass the pointer is still taken to be on it. The strip
/// is thin, and a hand does not aim at points.
const NEAR: f64 = 8.0;

/// Whether the pointer, at `at` (in the system's coordinates), is on the rail
/// whose window is `frame`: on the strip at the edge, or on the pill. Past
/// the edge of the screen there is nothing to be on: the strip is not
/// reached from the display next to it.
pub fn on_the_rail(frame: Frame, strip: bool, side: Side, at: (f64, f64)) -> bool {
    let (mut left, mut right) = (frame.x + PAD - NEAR, frame.x + frame.w - PAD + NEAR);
    if strip {
        // Its glass lies against the edge, and has no margin there.
        match side {
            Side::Left => left = frame.x,
            Side::Right => right = frame.x + frame.w,
        }
    }
    let (bottom, top) = (frame.y + PAD - NEAR, frame.y + frame.h - PAD + NEAR);
    at.0 >= left && at.0 <= right && at.1 >= bottom && at.1 <= top
}

/// How often the pointer is looked for, in milliseconds.
pub const LOOK_EVERY: u64 = 90;
/// How many looks in a row the pointer has to be on the rail for it to be
/// taken to have come: a hand that crosses the edge on its way somewhere
/// else does not open it.
const DWELL: u32 = 2;
/// How many looks in a row it has to be off the rail for it to be taken to
/// have gone: the rail changes size under the pointer when it opens, and a
/// hand slips.
const GRACE: u32 = 7;

/// Whether the pointer is taken to be on the rail, from one look to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    on: bool,
    near: u32,
    away: u32,
}

impl Pointer {
    /// What a look says (`inside`: the pointer is on the rail), and whether
    /// the pointer is taken to be on it now.
    pub fn seen(&mut self, inside: bool) -> bool {
        if inside {
            self.away = 0;
            if !self.on {
                self.near += 1;
                self.on = self.near >= DWELL;
            }
        } else {
            self.near = 0;
            if self.on {
                self.away += 1;
                if self.away >= GRACE {
                    self.on = false;
                    self.away = 0;
                }
            }
        }
        self.on
    }

    /// It is told: a test says where the pointer is.
    pub fn set(&mut self, on: bool) {
        *self = Pointer { on, near: 0, away: 0 };
    }
}

/// Where the circle of the agent at `at` (counting from the top) is, in the
/// system's coordinates, given the rail's frame and the number of agents.
pub fn dot_level(rail: Frame, at: usize) -> f64 {
    // From the top of the window: the margin, the button, the gap, the
    // padding of the pill, and the circles above.
    let from_top = PAD + BUTTON + GAP + PILL_PAD + at as f64 * (DOT + DOT_GAP) + DOT / 2.0;
    rail.y + rail.h - from_top
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(pane: u32, look: Look) -> Agent {
        Agent {
            key: (None, pane),
            name: "Claude Code".to_string(),
            seat: None,
            place: Some("cursio".to_string()),
            look,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            subagents: Vec::new(),
        }
    }

    fn helper(name: &str, done: bool) -> Subagent {
        Subagent { id: name.to_string(), name: name.to_string(), task: None, activity: None, done }
    }

    #[test]
    fn the_card_lists_the_helpers_at_work_first_and_says_how_many_it_leaves_out() {
        let mut busy = agent(1, Look::Working);
        assert_eq!(helpers_listed(&busy), (vec![], 0));
        assert_eq!(busy.helpers_at_work(), 0);
        assert_eq!(helpers_height(&busy), 0.0);

        // Few of them: all, as they began.
        busy.subagents = vec![helper("a", true), helper("b", false), helper("c", false)];
        let (shown, left) = helpers_listed(&busy);
        assert_eq!((shown.iter().map(|sub| sub.name.as_str()).collect::<Vec<_>>(), left), (vec!["a", "b", "c"], 0));
        assert_eq!(busy.helpers_at_work(), 2);

        // Many: those at work come first, and the order is the same.
        busy.subagents = (0..7).map(|n| helper(&n.to_string(), n < 3)).collect();
        let (shown, left) = helpers_listed(&busy);
        assert_eq!(shown.iter().map(|sub| sub.name.as_str()).collect::<Vec<_>>(), vec!["3", "4", "5", "6"]);
        assert_eq!(left, 3);
        assert_eq!(busy.helpers_at_work(), 4);
        // The line that says how many are left out is a line.
        assert_eq!(helpers_height(&busy), LABEL + 4.0 + HELPER * 5.0);
        busy.subagents.truncate(2);
        assert_eq!(helpers_height(&busy), LABEL + 4.0 + HELPER * 2.0);
    }

    #[test]
    fn a_card_with_helpers_is_taller_by_what_it_says_of_them() {
        let mut asked = agent(1, Look::Working);
        asked.task = Some("fix the build".to_string());
        let bare = Card { agent: asked, menu: None, tail: Vec::new(), pending: None };
        let mut with = bare.clone();
        with.agent.subagents = vec![helper("Explore", false), helper("Plan", true)];
        let more = card_height(&with) - card_height(&bare);
        assert!((more - (helpers_height(&with.agent) + BLOCK)).abs() < 0.01, "{more}");
    }

    #[test]
    fn a_seat_is_what_an_agent_is_called_and_what_it_is_stays_in_view() {
        let mut builder = agent(1, Look::Working);
        assert_eq!(builder.title(), "Claude Code");
        assert_eq!(builder.monogram(), "CC");
        builder.seat = Some("builder".to_string());
        assert_eq!(builder.title(), "builder");
        assert_eq!(builder.monogram(), "Bu");
        assert_eq!(builder.name, "Claude Code");
        // Two of a kind are told apart by their seats.
        let mut reviewer = agent(2, Look::Working);
        reviewer.seat = Some("reviewer".to_string());
        assert_ne!(builder.monogram(), reviewer.monogram());
    }

    /// A 14" laptop: the menu bar (and the notch) above, the Dock below.
    fn laptop() -> Frame {
        Frame { x: 0.0, y: 70.0, w: 1512.0, h: 880.0 }
    }

    fn inside(outer: Frame, inner: Frame) -> bool {
        inner.x >= outer.x
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y >= outer.y
            && inner.y + inner.h <= outer.y + outer.h
    }

    #[test]
    fn what_wants_the_user_comes_first_and_the_rest_keeps_its_order() {
        let mut agents = vec![
            agent(1, Look::Working),
            agent(2, Look::Done),
            agent(3, Look::Waiting),
            agent(4, Look::Idle),
            agent(5, Look::Error),
            agent(6, Look::Working),
            agent(7, Look::Waiting),
        ];
        arrange(&mut agents);
        let order: Vec<u32> = agents.iter().map(|agent| agent.key.1).collect();
        assert_eq!(order, [3, 7, 5, 2, 1, 6, 4]);
    }

    #[test]
    fn the_agents_are_counted_by_how_they_are() {
        let agents = vec![
            agent(1, Look::Waiting),
            agent(2, Look::Error),
            agent(3, Look::Error),
            agent(4, Look::Done),
            agent(5, Look::Working),
            agent(6, Look::Idle),
        ];
        let tally = Tally::of(&agents);
        assert_eq!(
            tally,
            Tally { waiting: 1, failed: 2, done: 1, working: 1, idle: 1 }
        );
        assert_eq!(tally.urgent(), 3);
    }

    #[test]
    fn the_rail_shrinks_to_a_strip_only_when_nothing_wants_a_look() {
        let quiet = Tally::of(&[agent(1, Look::Working), agent(2, Look::Idle)]);
        assert!(tucked(Show::Auto, &quiet, false, false, false));
        // The pointer on it, a card open, or the inbox key: it is the pill.
        assert!(!tucked(Show::Auto, &quiet, false, false, true));
        assert!(!tucked(Show::Auto, &quiet, true, false, false));
        assert!(!tucked(Show::Auto, &quiet, false, true, false));
        // `Always` is always the pill.
        assert!(!tucked(Show::Always, &quiet, false, false, false));
        // A question, a failure, or what is done and not looked at: the pill.
        for look in [Look::Waiting, Look::Error, Look::Done] {
            let tally = Tally::of(&[agent(1, Look::Working), agent(2, look)]);
            assert!(!tucked(Show::Auto, &tally, false, false, false), "{look:?}");
        }
    }

    #[test]
    fn the_strip_lies_against_the_edge_in_the_middle_and_never_past_it() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            let frame = notch_frame(area, side);
            assert!(inside(area, frame), "{side:?}");
            assert_eq!(frame.y + frame.h / 2.0, area.y + area.h / 2.0);
            // The glass is what touches the edge: there is no margin there.
            let (gx, gy) = notch_glass(side);
            let (left, right) = (frame.x + gx, frame.x + gx + NOTCH);
            match side {
                Side::Left => assert_eq!(left, area.x),
                Side::Right => assert_eq!(right, area.x + area.w),
            }
            assert_eq!(gy, PAD);
            assert!(left >= frame.x && right <= frame.x + frame.w);
        }
        // And it is much smaller than the pill, whatever the agents.
        let (w, h) = notch_size();
        assert!(w < rail_size(1).0 / 2.0 && h < rail_size(1).1 / 2.0);
    }

    #[test]
    fn the_pointer_is_on_the_strip_at_the_edge_and_not_beyond_it() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            let strip = notch_frame(area, side);
            let middle = strip.y + strip.h / 2.0;
            let (edge, inward) = match side {
                Side::Left => (area.x, 1.0),
                Side::Right => (area.x + area.w, -1.0),
            };
            // At the very edge, and a hand's width in from it.
            assert!(on_the_rail(strip, true, side, (edge + inward * 0.5, middle)), "{side:?}");
            assert!(on_the_rail(strip, true, side, (edge + inward * (NOTCH + 6.0), middle)), "{side:?}");
            // Far from it, or above or below it.
            assert!(!on_the_rail(strip, true, side, (edge + inward * 200.0, middle)), "{side:?}");
            assert!(!on_the_rail(strip, true, side, (edge + inward * 2.0, middle + strip.h)), "{side:?}");
            assert!(!on_the_rail(strip, true, side, (edge + inward * 2.0, middle - strip.h)), "{side:?}");
            // Past the edge there is another display, not the rail.
            assert!(!on_the_rail(strip, true, side, (edge - inward * 3.0, middle)), "{side:?}");
        }
    }

    #[test]
    fn the_pointer_is_on_the_pill_where_its_glass_is() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            let pill = rail_frame(area, rail_size(2), side);
            let (cx, cy) = (pill.x + pill.w / 2.0, pill.y + pill.h / 2.0);
            assert!(on_the_rail(pill, false, side, (cx, cy)), "{side:?}");
            // The margin round the glass is not the pill, but near it is.
            assert!(on_the_rail(pill, false, side, (pill.x + PAD - 3.0, cy)), "{side:?}");
            assert!(!on_the_rail(pill, false, side, (pill.x + PAD - 30.0, cy)), "{side:?}");
            assert!(!on_the_rail(pill, false, side, (cx, pill.y + pill.h + 20.0)), "{side:?}");
        }
    }

    #[test]
    fn the_pointer_has_to_stay_a_moment_to_open_the_rail_and_to_leave_a_moment_to_close_it() {
        // Across the edge on its way somewhere else: it does not open it.
        let mut pointer = Pointer::default();
        assert!(!pointer.seen(true));
        assert!(!pointer.seen(false));
        assert!(!pointer.seen(true));
        // Staying does.
        assert!(pointer.seen(true));
        // Off it for a moment, and back: it is still on it.
        for _ in 0..GRACE - 1 {
            assert!(pointer.seen(false));
        }
        assert!(pointer.seen(true));
        // Off it for good: gone after the grace, not before.
        for _ in 0..GRACE - 1 {
            assert!(pointer.seen(false));
        }
        assert!(!pointer.seen(false));
        assert!(!pointer.seen(false));
        // Told by a test: at once, both ways.
        pointer.set(true);
        assert!(pointer.seen(true));
        pointer.set(false);
        assert!(!pointer.seen(false));
    }

    #[test]
    fn a_while_is_said_briefly() {
        assert_eq!(brief(0), "0s");
        assert_eq!(brief(59), "59s");
        assert_eq!(brief(60), "1m");
        assert_eq!(brief(3599), "59m");
        assert_eq!(brief(3600), "1h 00m");
        assert_eq!(brief(3 * 3600 + 7 * 60 + 9), "3h 07m");
    }

    #[test]
    fn an_agent_has_a_monogram() {
        assert_eq!(monogram("Claude Code"), "CC");
        assert_eq!(monogram("Gemini CLI"), "GC");
        assert_eq!(monogram("Codex"), "Co");
        assert_eq!(monogram("aider"), "Ai");
        assert_eq!(monogram("x"), "X");
        assert_eq!(monogram("  "), "?");
        assert_eq!(monogram("Помощник"), "По");
    }

    #[test]
    fn the_rail_is_there_when_there_is_something_to_show_and_nobody_looks() {
        // Automatic: only while Cursio's window is not in front.
        assert!(wanted(Show::Auto, 2, false, false));
        assert!(!wanted(Show::Auto, 2, true, false));
        assert!(!wanted(Show::Auto, 0, false, false));
        // Always: in front too, but not without agents.
        assert!(wanted(Show::Always, 1, true, false));
        assert!(!wanted(Show::Always, 0, true, false));
        assert!(!wanted(Show::Never, 3, false, false));
        // Sent away.
        assert!(!wanted(Show::Always, 3, false, true));
    }

    #[test]
    fn a_rail_that_was_sent_away_returns_when_more_want_the_user() {
        let mut gone = Dismissal::at(1);
        assert!(gone.holds(1));
        assert!(gone.holds(0));
        // The bar is now zero: one asking again is news.
        assert!(!gone.holds(1));
        // And once it is back it stays back.
        assert!(!gone.holds(0));
        let mut never = Dismissal::none();
        assert!(!never.holds(5));
        let mut rises = Dismissal::at(0);
        assert!(rises.holds(0));
        assert!(!rises.holds(1));
    }

    #[test]
    fn the_rail_changes_sides() {
        assert_eq!(Side::Right.flipped(), Side::Left);
        assert_eq!(Side::Left.flipped(), Side::Right);
    }

    #[test]
    fn the_screen_is_cut_down_to_what_says_something() {
        let screen = "\
╭────────────╮
│ Reading... │
│            │
╰────────────╯

   first
   second



   third
";
        assert_eq!(tail_of(screen, 6), ["Reading...", "first", "second", "third"]);
        assert_eq!(tail_of(screen, 2), ["second", "third"]);
        assert!(tail_of("\n\n   \n", 3).is_empty());
    }

    #[test]
    fn the_pill_grows_with_its_agents_up_to_a_few() {
        let heights: Vec<f64> = (0..=SEATS + 3).map(pill_height).collect();
        // Every agent adds a circle, until the chip takes the place of the last.
        for pair in heights[..=SEATS].windows(2) {
            assert!(pair[1] > pair[0], "{heights:?}");
        }
        assert_eq!(pill_height(SEATS), pill_height(SEATS + 1));
        assert_eq!(seats(3), (3, 0));
        assert_eq!(seats(SEATS), (SEATS, 0));
        assert_eq!(seats(SEATS + 4), (SEATS - 1, 5));
        // Past the seats it stops growing.
        assert_eq!(pill_height(SEATS + 1), pill_height(SEATS + 40));
    }

    #[test]
    fn the_rail_hugs_the_edge_and_is_centred_in_what_is_free() {
        let area = laptop();
        let size = rail_size(3);
        let right = rail_frame(area, size, Side::Right);
        // The pill, inside the margin of the window, is the margin away.
        assert_eq!(area.x + area.w - (right.x + right.w - PAD), EDGE);
        assert_eq!(right.y + right.h / 2.0, area.y + area.h / 2.0);
        assert!(right.x + right.w - area.x - area.w <= PAD);
        let left = rail_frame(area, size, Side::Left);
        assert_eq!(left.x + PAD - area.x, EDGE);
        assert_eq!((left.w, left.h), (right.w, right.h));
    }

    #[test]
    fn nothing_is_put_above_the_free_part_of_the_screen() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(30), Side::Right);
        assert!(rail.y >= area.y && rail.y + rail.h <= area.y + area.h);
        // A card taller than the room is made to fit.
        let card = card_frame(area, rail, (CARD_WIDTH, 5000.0), Side::Right, rail.y + 10.0);
        assert!(card.y >= area.y && card.y + card.h <= area.y + area.h);
        assert!(inside(Frame { x: area.x - PAD, y: area.y - PAD, w: area.w + 2.0 * PAD, h: area.h + 2.0 * PAD }, card));
    }

    #[test]
    fn the_card_opens_towards_the_middle_of_the_screen_level_with_its_agent() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(4), Side::Right);
        let level = dot_level(rail, 1);
        let card = card_frame(area, rail, (CARD_WIDTH, 400.0), Side::Right, level);
        // The pill and the card are `APART`, margins aside.
        assert_eq!((rail.x + PAD) - (card.x + card.w - PAD), APART);
        assert!((card.y + card.h / 2.0 - level).abs() < 1.0);

        let rail = rail_frame(area, rail_size(4), Side::Left);
        let card = card_frame(area, rail, (CARD_WIDTH, 400.0), Side::Left, dot_level(rail, 0));
        assert_eq!((card.x + PAD) - (rail.x + rail.w - PAD), APART);
    }

    #[test]
    fn a_card_is_kept_inside_when_its_agent_is_near_the_edge() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(7), Side::Right);
        let high = card_frame(area, rail, (CARD_WIDTH, 500.0), Side::Right, area.y + area.h - 5.0);
        assert!(high.y + high.h <= area.y + area.h + PAD - EDGE + 0.5);
        let low = card_frame(area, rail, (CARD_WIDTH, 500.0), Side::Right, area.y + 5.0);
        assert!(low.y >= area.y + EDGE - PAD - 0.5);
    }

    #[test]
    fn a_second_screen_to_the_left_keeps_its_place() {
        let area = Frame { x: -1920.0, y: 0.0, w: 1920.0, h: 1055.0 };
        let rail = rail_frame(area, rail_size(2), Side::Right);
        assert!(rail.x >= area.x && rail.x + rail.w <= area.x + area.w + PAD);
        let card = card_frame(area, rail, (CARD_WIDTH, 420.0), Side::Right, dot_level(rail, 0));
        assert!(card.x >= area.x);
    }

    #[test]
    fn circles_are_where_the_layout_puts_them() {
        let rail = Frame { x: 0.0, y: 100.0, w: PILL_WIDTH + 2.0 * PAD, h: rail_size(3).1 };
        // The first is a button, a gap and some padding below the top margin.
        let first = dot_level(rail, 0);
        assert_eq!(rail.y + rail.h - first, PAD + BUTTON + GAP + PILL_PAD + DOT / 2.0);
        assert_eq!(first - dot_level(rail, 1), DOT + DOT_GAP);
    }

    #[test]
    fn what_the_card_has_to_say_makes_it_taller() {
        let plain = Card { agent: agent(1, Look::Idle), menu: None, tail: Vec::new(), pending: None };
        let mut busy = plain.clone();
        busy.agent.task = Some("fix the build".into());
        busy.agent.activity = Some("Ran cargo test".into());
        busy.tail = vec!["one".into(), "two".into(), "three".into()];
        assert!(card_height(&busy) > card_height(&plain));

        let mut asking = busy.clone();
        asking.agent.look = Look::Waiting;
        asking.agent.message = Some("needs a permission".into());
        asking.tail.clear();
        asking.menu = Some(Menu {
            kind: crate::menu::Kind::List,
            question: Some("Do you want to proceed?".into()),
            options: vec!["Yes".into(), "Yes, always".into(), "No".into()],
            cursor: Some(0),
        });
        assert!(card_height(&asking) > card_height(&plain));
        // Never absurd.
        let mut many = asking.clone();
        many.menu.as_mut().unwrap().options = vec!["x".to_string(); 40];
        assert_eq!(card_height(&many), 640.0);
        assert!(card_height(&plain) >= 200.0);
    }

    #[test]
    fn a_step_goes_to_the_next_agent_and_stops_at_the_ends() {
        let agents = vec![agent(1, Look::Waiting), agent(2, Look::Done), agent(3, Look::Working)];
        let key = |pane: u32| (None, pane);
        assert_eq!(step(&agents, Some(&key(1)), 1), Some(key(2)));
        assert_eq!(step(&agents, Some(&key(2)), 1), Some(key(3)));
        // The list is not a ring.
        assert_eq!(step(&agents, Some(&key(3)), 1), Some(key(3)));
        assert_eq!(step(&agents, Some(&key(1)), -1), Some(key(1)));
        assert_eq!(step(&agents, Some(&key(3)), -2), Some(key(1)));
        // From nowhere: the top, or the bottom when going up.
        assert_eq!(step(&agents, None, 1), Some(key(1)));
        assert_eq!(step(&agents, None, -1), Some(key(3)));
        assert_eq!(step(&agents, Some(&key(9)), 1), Some(key(1)));
        assert_eq!(step(&[], Some(&key(1)), 1), None);
    }

    #[test]
    fn the_next_agent_to_answer_is_one_that_wants_the_user_and_not_the_one_just_answered() {
        let agents = vec![
            agent(1, Look::Waiting),
            agent(2, Look::Waiting),
            agent(3, Look::Error),
            agent(4, Look::Done),
        ];
        assert_eq!(next_urgent(&agents, &(None, 1)), Some((None, 2)));
        assert_eq!(next_urgent(&agents, &(None, 2)), Some((None, 1)));
        let quiet = vec![agent(1, Look::Waiting), agent(2, Look::Done), agent(3, Look::Working)];
        assert_eq!(next_urgent(&quiet, &(None, 1)), None);
        assert_eq!(next_urgent(&[], &(None, 1)), None);
    }

    #[test]
    fn the_number_keys_pick_the_choices_and_y_and_n_answer_a_yes_or_no() {
        let list = Menu {
            kind: crate::menu::Kind::List,
            question: None,
            options: vec!["Yes".into(), "Yes, always".into(), "No".into()],
            cursor: Some(0),
        };
        assert_eq!(choice_of(&list, "1"), Some(0));
        assert_eq!(choice_of(&list, "3"), Some(2));
        // There is no fourth, and no zeroth.
        assert_eq!(choice_of(&list, "4"), None);
        assert_eq!(choice_of(&list, "0"), None);
        // `y` and `n` are for a question that wants them.
        assert_eq!(choice_of(&list, "y"), None);
        assert_eq!(choice_of(&list, "enter"), None);
        let yes_no = Menu {
            kind: crate::menu::Kind::YesNo,
            question: Some("Continue? [y/N]".into()),
            options: vec!["Yes".into(), "No".into()],
            cursor: None,
        };
        assert_eq!(choice_of(&yes_no, "y"), Some(0));
        assert_eq!(choice_of(&yes_no, "n"), Some(1));
        assert_eq!(choice_of(&yes_no, "2"), Some(1));
        assert_eq!(choice_of(&yes_no, "3"), None);
        assert_eq!(choice_of(&yes_no, "x"), None);
    }

    #[test]
    fn a_text_takes_as_many_lines_as_it_runs_to() {
        assert_eq!(lines_of("", 3), 1);
        assert_eq!(lines_of("fix the build", 3), 1);
        assert_eq!(lines_of(&"x".repeat(46), 3), 1);
        assert_eq!(lines_of(&"x".repeat(47), 3), 2);
        assert_eq!(lines_of(&"x".repeat(500), 3), 3);
        // A break is a line of its own.
        assert_eq!(lines_of("one\ntwo\nthree\nfour", 5), 4);
        assert_eq!(lines_of("one\ntwo\nthree\nfour", 3), 3);
    }

    #[test]
    fn a_longer_message_makes_the_card_taller() {
        let mut short = Card { agent: agent(1, Look::Done), menu: None, tail: Vec::new(), pending: None };
        short.agent.message = Some("All green.".into());
        let mut long = short.clone();
        long.agent.message = Some("x".repeat(120));
        assert!(card_height(&long) > card_height(&short));
        // A message is shown in three lines at most.
        let mut two = short.clone();
        two.agent.message = Some("x".repeat(60));
        assert_eq!(card_height(&two), card_height(&short) + LINE);
        let mut longer = short.clone();
        longer.agent.message = Some("x".repeat(1200));
        assert_eq!(card_height(&longer), card_height(&long));
    }
}
