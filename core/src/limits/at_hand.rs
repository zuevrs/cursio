//! The limits at hand: who can tell the plan, how each one comes to tell it, and what the window does about it by itself. One rule for every place that says a plan (the foot of the tab list,
//! the line under the field, the card they open), kept here as plain data so that every case is a test and no window is needed.
//!
//! WHO CAN TELL. Six agents have a plan that Cursio can read (`TELLERS`). Claude Code tells only by what it writes while it works (its status line), so nothing can be asked of it. Codex, Antigravity, Grok
//! and omp are asked by the window by itself (`due`); Cursor Agent is asked only by a press. Each of these choices has its reason in `cadence`'s table below, and a real run of an ask that shows no cost and
//! no side effect is what moves an agent from the press to the window.
//!
//! WHAT A PLACE SAYS (`kind`): the numbers where the agent told them; `Reading` while a question is out; `NotRead`, `PressToRead`, `SignIn` and `CouldNot` where it has told nothing; and nothing at all for an agent
//! that has no plan to tell (a Codex on an API key, an omp that says it has no limits) or whose program is not here. Never a zero: where an agent cannot tell, nothing is drawn.
//!
//! WHERE EACH STATE IS SAID (`listed`, `Here::thread_says`): the foot of the tab list draws a line only for numbers that an agent told (`LISTED`). How an agent stands where it has told nothing is said where a person
//! works with that agent: under the field of its Thread, on its card in Settings, and on the card that a press on a line of numbers opens. So no line comes to the list and goes again as a question is answered, and a
//! press on the list never takes a person to another tab. The line under the field says only a state that holds (`Kind::holds`: `Sign in`, `Press to read`, `Could not read`, `Nothing used yet`): `Reading…` and `Not read yet`
//! are the moment before the first answer, which may be that there is no plan, and the Thread says nothing for them. For an agent that is on, exactly one of the list and its Thread says each other state.
//!
//! WHEN THE WINDOW ASKS BY ITSELF (`due`, `Timers`): when the window opens, when the person comes back to it, and then about every nine minutes while it is in front; never one agent more than once in five
//! minutes, never two questions at once, never for an agent that is switched off, signed out or not here, and NEVER in a test, a script or a picture (`may_ask_by_itself`): a scripted run asks a stand-in
//! program only where the script presses a sign.

use super::{Ask, Said};
use crate::sessions::Product;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How an agent's limits come to be known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    /// Only by what the agent writes while it works (Claude Code's status line and the frames of its adapter): there is nothing to ask, and a sign would only make a person wait for what he has.
    OnItsOwn,
    /// The window asks the agent's own program by itself (`due`), and a press asks again at once.
    ByItself,
    /// Asked only by a press. The start of the agent's program is dear or leaves something behind that nobody has seen the end of (`cadence`).
    ByPress,
}

/// One agent whose plan can be read, and how.
#[derive(Clone, Copy, Debug)]
pub struct Teller {
    pub product: Product,
    pub tells: Tells,
}

/// The agents whose plans can be read, in the order that a foot lists them when they press alike. The reason for each choice of `Tells`:
/// - Claude Code: its status line tells; a program of its own to ask has none.
/// - Codex: `codex app-server` is a read of the account (`account/rateLimits/read`), no model is asked, a cold start takes seconds, and its own files tell as well; cheap, so by itself.
/// - Antigravity: `agy -p /usage` is a slash command that the program answers itself (its own log says `Print mode: running slash command /usage`); no model is asked, and an answer takes about a second
///   when it is run by hand; read only, so by itself.
/// - Cursor Agent: `cursor-agent usage` is the unified Grok program, and the first call of that program starts its background service (24 s in a real run, and it is left running), and no real answer of
///   it was ever read (`cursor_ask`); so by a press, until a real run shows what it costs.
/// - Grok: `grok usage --json` the same, but only where its service already runs (`usage_ask::installed`), so nothing is started for it; by itself.
/// - omp: `omp usage --json --redact` is read only (7 s the first time, a tenth of a second after); by itself.
pub const TELLERS: [Teller; 6] = [
    Teller { product: Product::Claude, tells: Tells::OnItsOwn },
    Teller { product: Product::Codex, tells: Tells::ByItself },
    Teller { product: Product::Antigravity, tells: Tells::ByItself },
    Teller { product: Product::Cursor, tells: Tells::ByPress },
    Teller { product: Product::Grok, tells: Tells::ByItself },
    Teller { product: Product::Omp, tells: Tells::ByItself },
];

/// The teller that a name is of, as every name of an agent is looked up (`Product::named`).
pub fn teller(name: &str) -> Option<&'static Teller> {
    let product = Product::named(name)?;
    TELLERS.iter().find(|teller| teller.product == product)
}

/// What the last question put to an agent came to. It stays until the next one ends: the words of a failure (`Ask::Failed`) go after half a minute, and a place that draws a state must not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It told numbers.
    Told,
    /// It answered, and it has no plan to tell (an account with no limits, an answer with no quota in it).
    NoPlan,
    /// It answered with quotas and none is counting yet: nothing is used.
    NothingCounted,
    /// It asks for a sign-in.
    SignIn,
    /// It did not answer, or answered what could not be read (its words, short).
    Could(String),
    /// Its program is not where programs are looked for.
    NotHere,
}

#[cfg(not(any(test, test_support)))]
static OUTCOMES: std::sync::Mutex<[Option<Outcome>; TELLERS.len()]> = std::sync::Mutex::new([const { None }; TELLERS.len()]);

#[cfg(any(test, test_support))]
thread_local! {
    static OUTCOMES: std::cell::RefCell<[Option<Outcome>; TELLERS.len()]> = const { std::cell::RefCell::new([const { None }; TELLERS.len()]) };
}

fn place(name: &str) -> Option<usize> {
    let product = Product::named(name)?;
    TELLERS.iter().position(|teller| teller.product == product)
}

#[cfg(not(any(test, test_support)))]
fn with_outcomes<R>(what: impl FnOnce(&mut [Option<Outcome>; TELLERS.len()]) -> R) -> R {
    what(&mut OUTCOMES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

#[cfg(any(test, test_support))]
fn with_outcomes<R>(what: impl FnOnce(&mut [Option<Outcome>; TELLERS.len()]) -> R) -> R {
    OUTCOMES.with(|outcomes| what(&mut outcomes.borrow_mut()))
}

/// What the stand-ins of a test leave behind is taken away with the guard that held them (`Answering` of each ask module): a test must not meet what an earlier one asked on the same thread.
#[cfg(any(test, test_support))]
pub(super) fn forget_all() {
    with_outcomes(|outcomes| *outcomes = [const { None }; TELLERS.len()]);
}

/// Keeps what the last question put to the agent of this name came to (each ask module says it where it settles).
pub(super) fn note(name: &str, outcome: Outcome) {
    if let Some(at) = place(name) {
        with_outcomes(|outcomes| outcomes[at] = Some(outcome));
    }
}

/// Lets go of what the last question put to the agent of this name came to, and of when it was last asked, for the login that was left (`limits::forget_asked`) or the copy of its program that was left
/// behind (`source::left_behind`): a sign-in that was asked for, or a plan that had no limits, is that login's and not the one now in use, and a refusal is that copy's and not the one that is selected; the
/// login now in use, and the copy now selected, have not been asked, so the window asks them at its next tick.
pub(super) fn forget(name: &str) {
    if let Some(at) = place(name) {
        with_outcomes(|outcomes| outcomes[at] = None);
    }
    forget_asked_at(name);
}

/// What the last question put to the agent of this name came to, where one ended.
pub fn outcome_of(name: &str) -> Option<Outcome> {
    place(name).and_then(|at| with_outcomes(|outcomes| outcomes[at].clone()))
}

/// What a place needs to know to say how an agent stands.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub tells: Tells,
    /// What the agent told, with the windows that are over already left out (`limits::said_for`).
    pub said: Option<&'a Said>,
    /// Where asking stands now.
    pub ask: &'a Ask,
    /// What the last question came to.
    pub outcome: Option<&'a Outcome>,
    /// The window knows that the agent asks for a sign-in.
    pub signed_out: bool,
    /// The program that answers for the agent is on this computer (`here`): an agent whose program is not here has no line, unless it told.
    pub here: bool,
}

/// How an agent stands, as a place says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It told numbers: the place draws them, and quietly old ones with their age.
    Told,
    /// A question is out and nothing is known yet.
    Reading,
    /// It is asked by the window by itself and has told nothing yet.
    NotRead,
    /// It is asked by a press only, and has told nothing yet.
    PressToRead,
    /// It asks for a sign-in: the places that work with the agent say so, and its card has the door to it.
    SignIn,
    /// It was asked and did not answer, and there are no earlier numbers to keep.
    CouldNot,
    /// It answered and nothing is used or counted yet.
    NothingCounted,
}

impl Kind {
    /// Whether the state holds until a person does something about it or the next answer replaces it: the numbers, a press that is waited for, a sign-in that is asked, a question that failed, nothing counted.
    /// `Reading` and `NotRead` are the moment before the first answer, and that answer may be that the agent has no plan to tell: a line under the field that said them would come with the Thread and go
    /// again, the coming and going that the list was mended of. The places that work with an agent say a state that holds and no other (`Here::says`, `standing`).
    pub fn holds(self) -> bool {
        !matches!(self, Kind::Reading | Kind::NotRead)
    }
}

#[cfg(any(test, test_support))]
impl Kind {
    /// Every state, for the tests that go over all of them. A state added to `Kind` is added here too.
    pub const ALL: [Kind; 7] = [Kind::Told, Kind::Reading, Kind::NotRead, Kind::PressToRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted];
}

/// The states that the foot of the tab list draws a line for: numbers that an agent told, and nothing else. Every other state has no line there: it would come when a question goes out and go when the
/// answer is no plan, and a press on it would take a person to another tab. It is said by the place of the agent instead (`Here::thread_says`). The one place that decides it.
pub const LISTED: [Kind; 1] = [Kind::Told];

/// Whether the foot of the tab list draws a line for an agent that stands as `kind` (`LISTED`).
pub fn listed(kind: Kind) -> bool {
    LISTED.contains(&kind)
}

/// The rule: how an agent stands, or none where it has no plan to say (the place draws nothing then, and never a zero). Numbers come first, because an agent that told once is told, whatever the last
/// question came to.
pub fn kind(facts: &Facts) -> Option<Kind> {
    if facts.said.is_some() {
        return Some(Kind::Told);
    }
    if !facts.here {
        return None;
    }
    if *facts.ask == Ask::Asking {
        return Some(Kind::Reading);
    }
    match facts.outcome {
        Some(Outcome::NoPlan) => return None,
        Some(Outcome::SignIn) => return Some(Kind::SignIn),
        Some(Outcome::NothingCounted) => return Some(Kind::NothingCounted),
        Some(Outcome::Could(_)) => return Some(Kind::CouldNot),
        // A program that was not here at the last question says nothing once it is (`facts.here`): one that is installed later is not hidden by the question that found it missing.
        Some(Outcome::Told | Outcome::NotHere) | None => {}
    }
    if facts.signed_out {
        return Some(Kind::SignIn);
    }
    match facts.tells {
        Tells::OnItsOwn => None,
        Tells::ByItself => Some(Kind::NotRead),
        Tells::ByPress => Some(Kind::PressToRead),
    }
}

/// How an agent stands for a place that says only what holds (`Kind::holds`), the line under the field of a Thread: the rule of `kind` as it is with no question out, so that a question that goes out
/// (a press on the sign, the window's own asking) changes nothing that was said, and none of the states before the first answer. Where a question is out and nothing else is known the line says nothing.
pub fn standing(facts: &Facts) -> Option<Kind> {
    let idle = Ask::Idle;
    kind(&Facts { ask: &idle, ..*facts }).filter(|kind| kind.holds())
}

/// What the window tells a Thread of the plan of its agent (`chat_ui::newroom::LimitsSource`): the places that say a plan agree on it by this and nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Here {
    /// The tab list draws a line for the agent in this frame (it told numbers: `listed`), so the line under the field stands down: the plan is said in one place. True only where a line is drawn.
    pub in_list: bool,
    /// The window knows that the agent asks for a sign-in.
    pub signed_out: bool,
    /// The agent is one of the window's list (switched on, here): a line under the field says how it stands only then, and says the numbers that an agent told whether it is on or not.
    pub on: bool,
}

impl Here {
    /// Whether a place that stands for the agent of a Thread may say `kind` of it: numbers always, and a state that holds (`Kind::holds`: `Sign in`, `Press to read`) only for an agent that is on. A state
    /// before the first answer (`Reading…`, `Not read yet`) is said nowhere, for the answer may be that there is no plan, and nothing is said then.
    pub fn says(&self, kind: Kind) -> bool {
        kind == Kind::Told || (self.on && kind.holds())
    }

    /// Whether the line under the field of the Thread says `kind` of its agent: where the list does not say it (`in_list`) and the agent may be said so (`says`). The list draws numbers and nothing else
    /// (`listed`), so for an agent that is on this line is the one place of every state that the list leaves out, and never a second one of what the list says.
    pub fn thread_says(&self, kind: Kind) -> bool {
        !self.in_list && self.says(kind)
    }
}

/// Whether the program that answers for the agent of this name is on this computer: Claude Code needs none and Codex's is known by its first answer (`Outcome::NotHere`); for the others it is read from
/// where the window last heard its programs to be (`limits::can_ask_here`), and for Grok that includes its background service running, which the window never starts for the sake of a limit. The places that
/// say a plan ask at every frame, and what they ask is in memory (a look at one file besides, for Grok's service), so nothing is kept here: a program that is installed while the window is open has its line
/// a moment later, once the window has asked its folders again.
pub fn here(name: &str) -> bool {
    match teller(name).map(|teller| teller.product) {
        None => false,
        Some(Product::Claude | Product::Codex) => true,
        Some(product) => super::can_ask_here(product.name()),
    }
}

/// How the agent of this name stands now, from what is known of it this moment: what it told (`limits::said_for`), where asking it stands, what the last question came to, and whether the window knows it asks
/// for a sign-in. None for an agent that has no plan to read, or whose program is not here. What a place draws is this and nothing else, so that every place says the same of an agent.
pub fn kind_of(name: &str, signed_out: bool) -> Option<Kind> {
    let teller = teller(name)?;
    let (said, outcome) = (super::said_for(name), outcome_of(name));
    // Claude Code is never asked, and the question that is out for another agent is not its question.
    let ask = if teller.tells == Tells::OnItsOwn { Ask::Idle } else { super::ask_state_for(name) };
    kind(&Facts { tells: teller.tells, said: said.as_ref(), ask: &ask, outcome: outcome.as_ref(), signed_out, here: here(name) })
}

/// `kind_of` for the places that say only what holds (`standing`): the state of the agent of this name as the line under the field of its Thread says it.
pub fn standing_of(name: &str, signed_out: bool) -> Option<Kind> {
    let teller = teller(name)?;
    let (said, outcome) = (super::said_for(name), outcome_of(name));
    standing(&Facts { tells: teller.tells, said: said.as_ref(), ask: &Ask::Idle, outcome: outcome.as_ref(), signed_out, here: here(name) })
}

// ---- when the window asks by itself ---------------------------------------------------------------

/// The least time between two questions put to one agent, whoever put them (the window by itself or a press).
pub const FLOOR: Duration = Duration::from_secs(300);
/// How long the window waits, while it is in front, before it asks an agent again: a little under the ten minutes after which what an agent told is called old (`limits::STALE`), so that what is on
/// the screen is never old for a person who is looking.
pub const EVERY: Duration = Duration::from_secs(540);

/// Whether the window asks an agent now: it is in front, the agent is one that is asked by itself, it was never asked in this run (the window has just opened) or its last question started `EVERY` ago,
/// or, where the person has come back to the window since (`returned`), when the floor has passed. Never sooner than `FLOOR` after the last question.
pub fn due(now: Instant, last: Option<Instant>, in_front: bool, returned: Option<Instant>, tells: Tells) -> bool {
    if !in_front || tells != Tells::ByItself {
        return false;
    }
    let Some(last) = last else { return true };
    let since = now.saturating_duration_since(last);
    since >= FLOOR && (since >= EVERY || returned.is_some_and(|back| last < back))
}

/// How long the cheap question (`Timers::could_pick`) leaves an agent out after the list of the agents that are switched on did not have it, the first time. An agent that is not on is never asked, so it is
/// due for as long as the window is in front, and without this the list would be made at every tick for it. The wait doubles at each look that finds it out again, up to `UNLISTED_FOR`.
pub const UNLISTED_FIRST: Duration = Duration::from_secs(2);
/// The longest wait of an agent that is out of the list: how long a program that is installed, or an agent that is switched on, may wait to be asked for the first time.
pub const UNLISTED_FOR: Duration = Duration::from_secs(30);

/// When each agent was last asked, when the person last came back to the window, and which agents the list of those that are on did not have when it was last made.
#[derive(Clone, Default)]
pub struct Timers {
    last: HashMap<&'static str, Instant>,
    was_in_front: bool,
    returned: Option<Instant>,
    /// The agents that were not in the list: when it was made, and how long they stay out of the cheap question after it.
    unlisted: HashMap<&'static str, (Instant, Duration)>,
}

impl Timers {
    /// Notes that the person has come back to the window, which is the window being in front where it was not at the last look.
    fn look_at_front(&mut self, now: Instant, in_front: bool) {
        if in_front && !self.was_in_front {
            self.returned = Some(now);
        }
        self.was_in_front = in_front;
    }

    /// Whether `pick` could name an agent now, of any of `tellers` (every agent that has a plan to read, with how it is asked, switched on or not): the question that comes first, so that the list of the agents
    /// that are switched on, which is made from what the window knows of the programs on this computer, is made only where it can matter. A window that is not in front, or whose agents were all asked lately,
    /// has nothing to pick, and a tick of it costs a clock and a comparison. Where it says no, `pick` would have said none for the agents that were in the last list, whichever of `tellers` are switched on; an agent
    /// that was not in it is looked for again after its wait (`listed`).
    pub fn could_pick(&mut self, now: Instant, in_front: bool, tellers: impl IntoIterator<Item = (&'static str, Tells)>) -> bool {
        self.look_at_front(now, in_front);
        tellers.into_iter().any(|(name, tells)| {
            let out = self.unlisted.get(name).is_some_and(|(at, wait)| now.saturating_duration_since(*at) < *wait);
            !out && due(now, self.last.get(name).copied(), in_front, self.returned, tells)
        })
    }

    /// What the list of the agents that are on said at `now`: `candidates` are those of `tellers` that are in it. An agent that is not is left out of the cheap question for a wait that doubles each time the list
    /// is made and does not have it (`UNLISTED_FIRST`, then up to `UNLISTED_FOR`), and one that is, is in it again at once.
    pub fn listed(&mut self, now: Instant, tellers: impl IntoIterator<Item = &'static str>, candidates: &[(&'static str, Tells)]) {
        for name in tellers {
            if candidates.iter().any(|(on, _)| *on == name) {
                self.unlisted.remove(name);
            } else {
                let wait = self.unlisted.get(name).map_or(UNLISTED_FIRST, |(_, wait)| (*wait * 2).min(UNLISTED_FOR));
                self.unlisted.insert(name, (now, wait));
            }
        }
    }

    /// The agent to ask now, of those that `candidates` names (the agents that are switched on, here and signed in, with how each is asked), the first in their order that is due; none while a question
    /// is out (`busy`): one agent at a time.
    pub fn pick(&mut self, now: Instant, in_front: bool, candidates: &[(&'static str, Tells)], busy: bool) -> Option<&'static str> {
        self.look_at_front(now, in_front);
        if busy {
            return None;
        }
        candidates.iter().find(|(name, tells)| due(now, self.last.get(name).copied(), in_front, self.returned, *tells)).map(|(name, _)| *name)
    }

    /// A question was started for `name` at `now`, by the window or by a press: the floor and the cadence count from it.
    pub fn started(&mut self, name: &'static str, now: Instant) {
        self.last.insert(name, now);
    }

    /// The agent was not asked, as far as the login now in use goes (`forget`): the floor and the cadence count from nothing.
    fn unasked(&mut self, name: &'static str) {
        self.last.remove(name);
    }
}

/// Whether the window may ask by itself at all: never in a test and never in the scripted app (a picture, a script, a golden), where an agent is a stand-in that a script presses.
pub fn may_ask_by_itself() -> bool {
    !crate::flavour::scripted()
}

#[cfg(not(any(test, test_support)))]
static TIMERS: std::sync::Mutex<Option<Timers>> = std::sync::Mutex::new(None);

/// Whether the window could ask an agent by itself at this tick, whichever agents are switched on (`Timers::could_pick`): put before the list of those is made, once a tick of the window, so that a
/// window that is not in front, or in a script, or whose agents were asked lately, or that has not got the agents that are asked by themselves (`Timers::listed`), does not look at the programs on this
/// computer for nothing.
#[cfg(not(any(test, test_support)))]
pub fn could_ask_by_itself() -> bool {
    if !may_ask_by_itself() {
        return false;
    }
    let mut timers = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    timers.get_or_insert_with(Timers::default).could_pick(Instant::now(), super::in_front(), TELLERS.iter().map(|teller| (teller.product.name(), teller.tells)))
}

/// The window's own asking, once a tick: of the agents in `on` (switched on, here and signed in), asks the first that is due, unless a question is out already. The name of the agent asked.
#[cfg(not(any(test, test_support)))]
pub fn by_itself(on: &[&str]) -> Option<&'static str> {
    if !may_ask_by_itself() {
        return None;
    }
    let candidates: Vec<(&'static str, Tells)> = TELLERS.iter().filter(|teller| on.contains(&teller.product.name())).map(|teller| (teller.product.name(), teller.tells)).collect();
    let busy = TELLERS.iter().any(|teller| super::ask_state_for(teller.product.name()) == Ask::Asking);
    let mut timers = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let timers = timers.get_or_insert_with(Timers::default);
    let now = Instant::now();
    // What the list had, said before anything else: a window whose list has none of the agents that are asked by themselves would otherwise find each of them due at every tick.
    timers.listed(now, TELLERS.iter().map(|teller| teller.product.name()), &candidates);
    if candidates.is_empty() {
        return None;
    }
    let name = timers.pick(now, super::in_front(), &candidates, busy)?;
    // Whether or not the question could be started (the program went away, a question of another kind is out), the agent is looked at again after the cadence and not at every tick.
    timers.started(name, now);
    super::ask_by_itself_now(name).then_some(name)
}

/// The time that `name` was last asked is of the login that was left (`forget`).
#[cfg(not(any(test, test_support)))]
fn forget_asked_at(name: &str) {
    if let Some(teller) = teller(name) {
        if let Some(timers) = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
            timers.unasked(teller.product.name());
        }
    }
}

/// A press asked `name`: the window's own asking waits for it too.
#[cfg(not(any(test, test_support)))]
pub(super) fn pressed(name: &str) {
    if let Some(teller) = teller(name) {
        let mut timers = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        timers.get_or_insert_with(Timers::default).started(teller.product.name(), Instant::now());
    }
}

/// In a test nothing is asked by itself, and nothing is kept of a press.
#[cfg(any(test, test_support))]
pub fn by_itself(_: &[&str]) -> Option<&'static str> {
    None
}

#[cfg(any(test, test_support))]
pub fn could_ask_by_itself() -> bool {
    false
}

#[cfg(any(test, test_support))]
pub(super) fn pressed(_: &str) {}

#[cfg(any(test, test_support))]
fn forget_asked_at(_: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64, start: Instant) -> Instant {
        start + Duration::from_secs(secs)
    }

    fn facts<'a>(tells: Tells, said: Option<&'a Said>, ask: &'a Ask, outcome: Option<&'a Outcome>, signed_out: bool) -> Facts<'a> {
        Facts { tells, said, ask, outcome, signed_out, here: true }
    }

    fn said() -> Said {
        Said { pools: Vec::new(), five: None, week: None, month: None, resets: None, old: None }
    }

    #[test]
    fn who_can_tell_and_how_is_one_table() {
        let how = |name: &str| teller(name).map(|teller| teller.tells);
        assert_eq!(how("Claude Code"), Some(Tells::OnItsOwn));
        assert_eq!(how("Codex"), Some(Tells::ByItself));
        assert_eq!(how("Antigravity"), Some(Tells::ByItself));
        assert_eq!(how("Cursor Agent"), Some(Tells::ByPress), "its program was never run for a limit: it keeps the press");
        assert_eq!(how("omp"), Some(Tells::ByItself));
        assert_eq!(how("OpenCode"), None, "an agent with no plan to read has no teller, so no line");
        assert!(teller("Grok").is_some() && teller("Gemini CLI").is_none());
    }

    #[test]
    fn an_agent_that_told_is_told_whatever_the_last_question_came_to() {
        let told = said();
        let failed = Outcome::Could("Antigravity did not answer".into());
        for outcome in [None, Some(&failed), Some(&Outcome::SignIn), Some(&Outcome::NoPlan)] {
            assert_eq!(kind(&facts(Tells::ByItself, Some(&told), &Ask::Idle, outcome, true)), Some(Kind::Told));
        }
    }

    #[test]
    fn an_agent_that_told_nothing_stands_in_the_state_it_is_in() {
        let (idle, asking) = (Ask::Idle, Ask::Asking);
        let none = |tells, ask: &Ask, outcome: Option<&Outcome>, out| kind(&facts(tells, None, ask, outcome, out));
        assert_eq!(none(Tells::ByItself, &asking, None, false), Some(Kind::Reading), "a question is out");
        assert_eq!(none(Tells::ByItself, &idle, None, false), Some(Kind::NotRead));
        assert_eq!(none(Tells::ByPress, &idle, None, false), Some(Kind::PressToRead), "the press-only agent says so");
        assert_eq!(none(Tells::OnItsOwn, &idle, None, false), None, "Claude Code that told nothing yet: nothing can be said, and nothing is drawn");
        assert_eq!(none(Tells::OnItsOwn, &idle, None, true), Some(Kind::SignIn), "but a Claude Code that asks for a sign-in gets the door");
        assert_eq!(none(Tells::ByItself, &idle, Some(&Outcome::SignIn), false), Some(Kind::SignIn), "an answer that asks for a sign-in is the door, though the window has not heard of it");
        assert_eq!(none(Tells::ByItself, &idle, Some(&Outcome::NothingCounted), false), Some(Kind::NothingCounted));
        assert_eq!(none(Tells::ByPress, &idle, Some(&Outcome::Could("x".into())), false), Some(Kind::CouldNot));
    }

    #[test]
    fn an_agent_with_no_plan_gets_no_line_and_a_program_that_was_missing_once_is_looked_for_again() {
        let no_plan = Outcome::NoPlan;
        assert_eq!(kind(&facts(Tells::ByItself, None, &Ask::Idle, Some(&no_plan), false)), None);
        assert_eq!(kind(&facts(Tells::ByPress, None, &Ask::Idle, Some(&no_plan), true)), None, "not even a door for what has no plan");
        // MENDED to the new fact: an answer that the program was not here says nothing once it is (`here`), so that a program installed later is not hidden by the question that found it missing.
        let missing = Outcome::NotHere;
        assert_eq!(kind(&facts(Tells::ByItself, None, &Ask::Idle, Some(&missing), false)), Some(Kind::NotRead));
        assert_eq!(kind(&facts(Tells::ByPress, None, &Ask::Idle, Some(&missing), false)), Some(Kind::PressToRead));
    }

    #[test]
    fn an_agent_whose_program_is_not_here_has_no_line_unless_it_told() {
        let (idle, told) = (Ask::Idle, said());
        let not_here = |said: Option<&Said>, signed_out| kind(&Facts { here: false, ..facts(Tells::ByItself, said, &idle, None, signed_out) });
        assert_eq!(not_here(None, false), None);
        assert_eq!(not_here(None, true), None, "nor a door to a sign-in that nothing here could use");
        assert_eq!(not_here(Some(&told), false), Some(Kind::Told), "numbers that it told stay: they were true when they were told");
    }

    // MENDED to the new fact: a Thread says a state that holds and not the two before the first answer (`Reading…`, `Not read yet`), which may end as no plan and then nothing is said.
    #[test]
    fn a_thread_says_numbers_of_any_agent_and_a_state_that_holds_only_of_one_that_is_on() {
        let off = Here { in_list: false, signed_out: false, on: false };
        let on = Here { on: true, ..off };
        assert!(off.says(Kind::Told) && on.says(Kind::Told), "what an agent told is said whether it is on or not");
        for kind in [Kind::PressToRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted] {
            assert!(!off.says(kind) && on.says(kind), "{kind:?}");
        }
        for kind in [Kind::Reading, Kind::NotRead] {
            assert!(!off.says(kind) && !on.says(kind), "{kind:?}: before the first answer nothing is said, whether the agent is on or not");
        }
    }

    #[test]
    fn the_tab_list_draws_numbers_and_no_other_state() {
        for kind in Kind::ALL {
            assert_eq!(listed(kind), kind == Kind::Told, "{kind:?}");
        }
    }

    // MENDED to the new fact: `Reading…` and `Not read yet` are said nowhere (they may end as no plan); every other state is said under the field where the list does not say it.
    #[test]
    fn a_thread_says_a_state_only_where_the_list_does_not_and_never_a_second_time() {
        let here = |in_list, on| Here { in_list, signed_out: false, on };
        for kind in Kind::ALL {
            assert_eq!(here(false, true).thread_says(kind), kind.holds(), "{kind:?}: an agent that is on is said under the field where the list does not say it, if the state holds");
            assert!(!here(true, true).thread_says(kind), "{kind:?}: where the list says it, the Thread does not");
            assert!(!here(true, false).thread_says(kind), "{kind:?}: not even for an agent that is off");
            assert_eq!(here(false, false).thread_says(kind), kind == Kind::Told, "{kind:?}: an agent that is off has its numbers said and no state");
        }
    }

    #[test]
    fn only_the_two_states_before_the_first_answer_do_not_hold() {
        let not_held: Vec<Kind> = Kind::ALL.into_iter().filter(|kind| !kind.holds()).collect();
        assert_eq!(not_held, [Kind::Reading, Kind::NotRead]);
    }

    /// What the line under the field of a Thread says of an agent, by `standing`, for each way an agent can stand before and after its answers: it says what holds, and a question that goes out takes nothing away.
    #[test]
    fn the_line_under_the_field_says_a_state_that_holds_and_a_question_going_out_changes_nothing_it_said() {
        let (idle, asking, told) = (Ask::Idle, Ask::Asking, said());
        let (could, nothing) = (Outcome::Could("Codex did not answer".into()), Outcome::NothingCounted);
        let stands = |tells, said: Option<&Said>, ask: &Ask, outcome: Option<&Outcome>, out| standing(&facts(tells, said, ask, outcome, out));
        // Before the first answer: nothing, whether a question is out or not.
        for ask in [&idle, &asking] {
            assert_eq!(stands(Tells::ByItself, None, ask, None, false), None, "an agent asked by itself, before the first answer, may end as no plan: nothing is said");
            assert_eq!(stands(Tells::OnItsOwn, None, ask, None, false), None);
        }
        // What holds is said, and the same while a question is out.
        for ask in [&idle, &asking] {
            assert_eq!(stands(Tells::ByPress, None, ask, None, false), Some(Kind::PressToRead), "a press is waited for");
            assert_eq!(stands(Tells::ByItself, None, ask, None, true), Some(Kind::SignIn), "a sign-in that is asked");
            assert_eq!(stands(Tells::ByItself, None, ask, Some(&Outcome::SignIn), false), Some(Kind::SignIn), "an answer that asks for one");
            assert_eq!(stands(Tells::ByItself, None, ask, Some(&could), false), Some(Kind::CouldNot));
            assert_eq!(stands(Tells::ByItself, None, ask, Some(&nothing), false), Some(Kind::NothingCounted));
            assert_eq!(stands(Tells::ByItself, Some(&told), ask, None, false), Some(Kind::Told), "numbers are numbers");
            assert_eq!(stands(Tells::ByItself, None, ask, Some(&Outcome::NoPlan), false), None, "no plan: nothing, as it was");
        }
    }

    #[test]
    fn the_program_of_claude_code_and_codex_is_taken_as_here_and_the_others_are_looked_for() {
        assert!(here("Claude Code") && here("Codex"));
        assert!(!here("OpenCode"), "an agent with no plan to read is nowhere");
        assert!(!here("Antigravity") && !here("Cursor Agent") && !here("omp"), "in a test no program is here until the test says so");
    }

    #[test]
    fn what_the_last_question_came_to_is_kept_by_the_agents_name() {
        assert_eq!(outcome_of("Antigravity"), None);
        note("Antigravity", Outcome::SignIn);
        note("Codex", Outcome::Told);
        assert_eq!(outcome_of("Antigravity"), Some(Outcome::SignIn));
        assert_eq!(outcome_of("Codex"), Some(Outcome::Told));
        note("Antigravity", Outcome::NoPlan);
        assert_eq!(outcome_of("Antigravity"), Some(Outcome::NoPlan), "the next question's end replaces it");
        assert_eq!(outcome_of("Gemini CLI"), None);
    }

    #[test]
    fn a_window_that_has_just_opened_asks_and_never_asks_in_the_background() {
        let now = Instant::now();
        assert!(due(now, None, true, None, Tells::ByItself), "never asked in this run: the window has just opened");
        assert!(!due(now, None, false, None, Tells::ByItself), "not while Cursio is not the app in front");
        assert!(!due(now, None, true, None, Tells::ByPress), "an agent that keeps the press is never asked by itself");
        assert!(!due(now, None, true, None, Tells::OnItsOwn), "nor one that has nothing to ask");
    }

    #[test]
    fn about_every_nine_minutes_while_in_front_and_never_twice_in_five() {
        let start = Instant::now();
        let asked = Some(start);
        assert!(!due(at(60, start), asked, true, None, Tells::ByItself));
        assert!(!due(at(539, start), asked, true, None, Tells::ByItself), "not before the cadence");
        assert!(due(at(540, start), asked, true, None, Tells::ByItself), "at the cadence");
        assert!(!due(at(3000, start), asked, false, None, Tells::ByItself), "however long ago, not in the background");
    }

    #[test]
    fn coming_back_asks_again_but_never_before_the_floor() {
        let start = Instant::now();
        let asked = Some(start);
        let back = |secs| Some(at(secs, start));
        assert!(!due(at(120, start), asked, true, back(100), Tells::ByItself), "back after two minutes of the last question: the floor holds");
        assert!(due(at(300, start), asked, true, back(290), Tells::ByItself), "back at the floor: asked");
        // Mended to the right fact: the return at ten seconds came AFTER the question at the start, so it was a reason; a return before the last question is one made at ten seconds
        // of a question that was put at fifty.
        assert!(!due(at(400, start), Some(at(50, start)), true, back(10), Tells::ByItself), "a return before the last question is not a reason for another");
    }

    #[test]
    fn one_agent_at_a_time_in_the_order_given_and_each_waits_its_own_time() {
        let start = Instant::now();
        let mut timers = Timers::default();
        let names = [("Codex", Tells::ByItself), ("Antigravity", Tells::ByItself), ("Cursor Agent", Tells::ByPress)];
        assert_eq!(timers.pick(start, true, &names, true), None, "a question is out: no second");
        assert_eq!(timers.pick(start, true, &names, false), Some("Codex"));
        timers.started("Codex", start);
        assert_eq!(timers.pick(at(3, start), true, &names, false), Some("Antigravity"), "the next one in line, not Codex again");
        timers.started("Antigravity", at(3, start));
        assert_eq!(timers.pick(at(6, start), true, &names, false), None, "Cursor Agent keeps the press");
        assert_eq!(timers.pick(at(545, start), true, &names, false), Some("Codex"), "Codex is due again after the cadence");
    }

    #[test]
    fn the_person_coming_back_is_the_window_in_front_where_it_was_not() {
        let start = Instant::now();
        let mut timers = Timers::default();
        let names = [("Codex", Tells::ByItself)];
        assert_eq!(timers.pick(start, true, &names, false), Some("Codex"));
        timers.started("Codex", start);
        assert_eq!(timers.pick(at(100, start), false, &names, false), None, "away");
        assert_eq!(timers.pick(at(200, start), true, &names, false), None, "back inside the floor");
        assert_eq!(timers.pick(at(310, start), true, &names, false), Some("Codex"), "the floor has passed and the person had come back");
    }

    /// What can happen to one agent that is on and that the window asks by itself: a question goes out, it answers (or does not), the person switches it off or on, its numbers are void, and the window hears that it asks for a
    /// sign-in or that it does not. The list's own walk (`workspace/list_limits.rs`) goes over the same steps for the numbers.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Asked,
        NoPlan,
        SignIn,
        CouldNot,
        NothingCounted,
        Told,
        SwitchedOff,
        SwitchedOn,
        NumbersVoid,
        HearsSignedOut,
        HearsSignedIn,
    }

    const STEPS: [Step; 11] = [
        Step::Asked,
        Step::NoPlan,
        Step::SignIn,
        Step::CouldNot,
        Step::NothingCounted,
        Step::Told,
        Step::SwitchedOff,
        Step::SwitchedOn,
        Step::NumbersVoid,
        Step::HearsSignedOut,
        Step::HearsSignedIn,
    ];

    /// What the window knows of one agent, changed by each step as the window's own memory is.
    #[derive(Clone)]
    struct Agent {
        on: bool,
        told: bool,
        ask: Ask,
        outcome: Option<Outcome>,
        signed_out: bool,
    }

    impl Agent {
        fn after(&self, step: Step) -> Agent {
            let mut next = self.clone();
            let answered = |next: &mut Agent, outcome: Outcome| {
                next.ask = Ask::Idle;
                next.outcome = Some(outcome);
            };
            match step {
                Step::Asked => next.ask = Ask::Asking,
                Step::NoPlan => answered(&mut next, Outcome::NoPlan),
                Step::SignIn => answered(&mut next, Outcome::SignIn),
                Step::CouldNot => answered(&mut next, Outcome::Could("Codex did not answer".into())),
                Step::NothingCounted => answered(&mut next, Outcome::NothingCounted),
                Step::Told => {
                    answered(&mut next, Outcome::Told);
                    next.told = true;
                }
                Step::SwitchedOff => next.on = false,
                Step::SwitchedOn => next.on = true,
                Step::NumbersVoid => {
                    next.told = false;
                    next.outcome = None;
                    next.ask = Ask::Idle;
                }
                Step::HearsSignedOut => next.signed_out = true,
                Step::HearsSignedIn => next.signed_out = false,
            }
            next
        }

        /// What the line under the field of its Thread says of it: the state by `standing`, where the list has no line of numbers for it (the list has one where it is on and told) and the Thread may say it.
        fn said_under_the_field(&self) -> Option<Kind> {
            let told = said();
            let facts = Facts { tells: Tells::ByItself, said: self.told.then_some(&told), ask: &self.ask, outcome: self.outcome.as_ref(), signed_out: self.signed_out, here: true };
            let here = Here { in_list: self.told && self.on, signed_out: self.signed_out, on: self.on };
            standing(&facts).filter(|kind| here.thread_says(*kind))
        }
    }

    /// Every order of up to `depth` steps from `before`: after each, what the line under the field says holds (never `Reading…` or `Not read yet`), a question that goes out takes nothing away and brings nothing, and
    /// before any answer there is nothing to say. How many orders were looked at is counted into `looked`.
    fn walk(before: &Agent, depth: usize, path: &mut Vec<Step>, looked: &mut usize) {
        if depth == 0 {
            return;
        }
        let was = before.said_under_the_field();
        for step in STEPS {
            let after = before.after(step);
            path.push(step);
            let now = after.said_under_the_field();
            assert!(now.is_none_or(Kind::holds), "a state that does not hold is said: {path:?}");
            if step == Step::Asked {
                assert_eq!(now, was, "a question going out changed what the line says: {path:?}");
            }
            let answered = path.iter().any(|step| matches!(step, Step::NoPlan | Step::SignIn | Step::CouldNot | Step::NothingCounted | Step::Told | Step::HearsSignedOut));
            assert!(answered || now.is_none(), "something is said before any answer: {path:?}");
            *looked += 1;
            walk(&after, depth - 1, path, looked);
            path.pop();
        }
    }

    /// Nothing comes under the field of a Thread and goes again as the answers come in: whatever the order, the line is never there for the moment before the first answer, and a press on the sign that asks again
    /// never takes the line away while the question is out (`Sign in` stood, then `Reading…`, then `Sign in`).
    #[test]
    fn nothing_comes_under_the_field_and_goes_again_whatever_order_the_answers_come_in() {
        let fresh = Agent { on: true, told: false, ask: Ask::Idle, outcome: None, signed_out: false };
        assert_eq!(fresh.said_under_the_field(), None, "an agent that was never asked says nothing under the field");
        assert_eq!(fresh.after(Step::Asked).said_under_the_field(), None, "and nothing while the first question is out");
        let mut looked = 0;
        walk(&fresh, 4, &mut Vec::new(), &mut looked);
        assert_eq!(looked, (1..=4).map(|depth| STEPS.len().pow(depth)).sum::<usize>(), "every order of up to four steps was looked at");
    }

    #[test]
    fn a_test_and_a_scripted_run_never_ask_by_themselves() {
        assert!(!may_ask_by_itself());
        assert_eq!(by_itself(&["Codex", "Antigravity"]), None);
        assert!(!could_ask_by_itself(), "and the list of the agents that are on is not even made");
    }

    /// Every agent that has a plan to read, as the window's tick puts them to `could_pick`.
    fn tellers() -> Vec<(&'static str, Tells)> {
        TELLERS.iter().map(|teller| (teller.product.name(), teller.tells)).collect()
    }

    #[test]
    fn the_cheap_question_says_yes_only_where_an_agent_is_due() {
        let start = Instant::now();
        let mut timers = Timers::default();
        assert!(!Timers::default().could_pick(start, false, tellers()), "not while Cursio is not the app in front");
        assert!(timers.could_pick(start, true, tellers()), "the window has just opened: no agent was asked in this run");
        for (name, tells) in tellers() {
            if tells == Tells::ByItself {
                timers.started(name, start);
            }
        }
        for secs in [1, 2, 60, 299, 300, 539] {
            assert!(!timers.could_pick(at(secs, start), true, tellers()), "{secs} s after every question: nothing is due");
        }
        assert!(timers.could_pick(at(540, start), true, tellers()), "at the cadence");
        assert!(!timers.could_pick(at(5000, start), false, tellers()), "however long ago, not in the background");
    }

    #[test]
    fn the_cheap_question_sees_the_person_come_back() {
        let start = Instant::now();
        let mut timers = Timers::default();
        for (name, tells) in tellers() {
            if tells == Tells::ByItself {
                timers.started(name, start);
            }
        }
        assert!(!timers.could_pick(start, true, tellers()));
        assert!(!timers.could_pick(at(100, start), false, tellers()), "away");
        assert!(!timers.could_pick(at(200, start), true, tellers()), "back inside the floor");
        assert!(!timers.could_pick(at(250, start), false, tellers()), "away again");
        assert!(timers.could_pick(at(310, start), true, tellers()), "the floor has passed and the person had come back: only the cheap question has seen the return");
    }

    #[test]
    fn asking_the_cheap_question_first_changes_no_decision() {
        // The window's tick as it is now (the cheap question, then `pick` where it says yes) against `pick` at every tick: the same agent at the same second, over two hours of a window that goes to
        // the back and to the front, with a question out now and then.
        let all = tellers();
        let on: Vec<(&'static str, Tells)> = all.iter().copied().filter(|(name, tells)| *tells == Tells::ByItself && *name != "Antigravity").collect();
        let start = Instant::now();
        let (mut every_tick, mut cheap_first) = (Timers::default(), Timers::default());
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32
        };
        let (mut in_front, mut out_until, mut asked, mut picks, mut ticks_picked) = (true, 0u64, 0, 0, 0);
        for secs in 0..7200u64 {
            let now = at(secs, start);
            if next() % 300 == 0 {
                in_front = !in_front;
            }
            if secs >= out_until && next() % 500 == 0 {
                out_until = secs + 1 + u64::from(next() % 20);
            }
            let busy = secs < out_until;
            let wanted = every_tick.pick(now, in_front, &on, busy);
            let got = if cheap_first.could_pick(now, in_front, all.iter().copied()) {
                ticks_picked += 1;
                // The list is made on a tick that says yes, and says which agents it had.
                cheap_first.listed(now, all.iter().map(|(name, _)| *name), &on);
                cheap_first.pick(now, in_front, &on, busy)
            } else {
                None
            };
            assert_eq!(got, wanted, "second {secs}");
            if let Some(name) = wanted {
                picks += 1;
                every_tick.started(name, now);
                cheap_first.started(name, now);
            }
            if next() % 900 == 0 {
                // A press asks an agent too.
                asked += 1;
                every_tick.started("Codex", now);
                cheap_first.started("Codex", now);
            }
        }
        assert!(picks > 10 && asked > 0, "the run is long enough to ask often ({picks} questions, {asked} presses)");
        // Antigravity is never on here: it is due for as long as the window is in front, but once the list has not had it the question leaves it out for a wait that grows to `UNLISTED_FOR`, so the
        // list is made on a few ticks of the window at the front and not on each (this was every tick of a window at the front, before an agent that is not on was left out).
        assert!(ticks_picked < 700, "the cheap question must say no at most ticks ({ticks_picked} ticks of 7200)");
    }

    #[test]
    fn an_agent_that_is_not_on_is_looked_for_again_after_a_wait_that_grows() {
        let all = tellers();
        let start = Instant::now();
        let mut timers = Timers::default();
        let mut yes = Vec::new();
        for secs in 0..=120u64 {
            let now = at(secs, start);
            if timers.could_pick(now, true, all.iter().copied()) {
                yes.push(secs);
                timers.listed(now, all.iter().map(|(name, _)| *name), &[]);
            }
        }
        assert_eq!(yes, vec![0, 2, 6, 14, 30, 60, 90, 120], "the list is made when the window has just opened, then after 2, 4, 8, 16 and then 30 seconds at the most");
    }

    #[test]
    fn an_agent_that_is_switched_on_later_is_asked_within_the_longest_wait() {
        let all = tellers();
        let start = Instant::now();
        let mut timers = Timers::default();
        let late = [("Antigravity", Tells::ByItself)];
        let mut asked = None;
        for secs in 0..=120u64 {
            let now = at(secs, start);
            if timers.could_pick(now, true, all.iter().copied()) {
                // Nobody is on until the fortieth second, when Antigravity is switched on.
                let on: &[(&'static str, Tells)] = if secs >= 40 { &late } else { &[] };
                timers.listed(now, all.iter().map(|(name, _)| *name), on);
                if let Some(name) = timers.pick(now, true, on, false) {
                    asked = Some((name, secs));
                    break;
                }
            }
        }
        let (name, secs) = asked.expect("an agent that is switched on is asked");
        assert_eq!(name, "Antigravity");
        assert!(secs >= 40 && secs <= 40 + UNLISTED_FOR.as_secs(), "asked at {secs} s: no later than the longest wait after it was switched on");
    }

    #[test]
    fn a_window_whose_agents_were_all_asked_asks_no_more_than_the_clock() {
        let all = tellers();
        let start = Instant::now();
        let mut timers = Timers::default();
        assert!(timers.could_pick(start, true, all.iter().copied()), "the window has just opened");
        for (name, tells) in &all {
            if *tells == Tells::ByItself {
                timers.started(name, start);
            }
        }
        let yes = (1..540u64).filter(|secs| timers.could_pick(at(*secs, start), true, all.iter().copied())).count();
        assert_eq!(yes, 0, "nine minutes of ticks in front, and no tick needs the list of the agents that are on");
    }
}
