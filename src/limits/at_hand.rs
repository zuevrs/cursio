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
//! WHERE EACH STATE IS SAID (`listed`, `Here::thread_says`): the foot of the tab list draws a line only for numbers that an agent told (`LISTED`). How an agent stands where it has told nothing (`Reading`, `Not read yet`,
//! `Sign in`, ...) is said where a person works with that agent: under the field of its Thread, on its card in Settings, and on the card that a press on a line of numbers opens. So no line comes to the list and goes
//! again as a question is answered, and a press on the list never takes a person to another tab. For an agent that is on, exactly one of the list and its Thread says each state.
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

#[cfg(not(test))]
static OUTCOMES: std::sync::Mutex<[Option<Outcome>; TELLERS.len()]> = std::sync::Mutex::new([const { None }; TELLERS.len()]);

#[cfg(test)]
thread_local! {
    static OUTCOMES: std::cell::RefCell<[Option<Outcome>; TELLERS.len()]> = const { std::cell::RefCell::new([const { None }; TELLERS.len()]) };
}

fn place(name: &str) -> Option<usize> {
    let product = Product::named(name)?;
    TELLERS.iter().position(|teller| teller.product == product)
}

#[cfg(not(test))]
fn with_outcomes<R>(what: impl FnOnce(&mut [Option<Outcome>; TELLERS.len()]) -> R) -> R {
    what(&mut OUTCOMES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

#[cfg(test)]
fn with_outcomes<R>(what: impl FnOnce(&mut [Option<Outcome>; TELLERS.len()]) -> R) -> R {
    OUTCOMES.with(|outcomes| what(&mut outcomes.borrow_mut()))
}

/// What the stand-ins of a test leave behind is taken away with the guard that held them (`Answering` of each ask module): a test must not meet what an earlier one asked on the same thread.
#[cfg(test)]
pub(super) fn forget_all() {
    with_outcomes(|outcomes| *outcomes = [const { None }; TELLERS.len()]);
}

/// Keeps what the last question put to the agent of this name came to (each ask module says it where it settles).
pub(super) fn note(name: &str, outcome: Outcome) {
    if let Some(at) = place(name) {
        with_outcomes(|outcomes| outcomes[at] = Some(outcome));
    }
}

/// What the last question put to the agent of this name came to, where one ended.
pub fn outcome_of(name: &str) -> Option<Outcome> {
    place(name).and_then(|at| with_outcomes(|outcomes| outcomes[at].clone()))
}

/// What a place needs to know to say how an agent stands.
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

#[cfg(test)]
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
    /// Whether a place that stands for the agent of a Thread may say `kind` of it: numbers always, and a state (`Not read yet`, `Sign in`) only for an agent that is on.
    pub fn says(&self, kind: Kind) -> bool {
        kind == Kind::Told || self.on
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

/// When each agent was last asked, and when the person last came back to the window.
#[derive(Default)]
pub struct Timers {
    last: HashMap<&'static str, Instant>,
    was_in_front: bool,
    returned: Option<Instant>,
}

impl Timers {
    /// The agent to ask now, of those that `candidates` names (the agents that are switched on, here and signed in, with how each is asked), the first in their order that is due; none while a question
    /// is out (`busy`): one agent at a time. It notes that the person has come back to the window, which is the window being in front where it was not at the last look.
    pub fn pick(&mut self, now: Instant, in_front: bool, candidates: &[(&'static str, Tells)], busy: bool) -> Option<&'static str> {
        if in_front && !self.was_in_front {
            self.returned = Some(now);
        }
        self.was_in_front = in_front;
        if busy {
            return None;
        }
        candidates.iter().find(|(name, tells)| due(now, self.last.get(name).copied(), in_front, self.returned, *tells)).map(|(name, _)| *name)
    }

    /// A question was started for `name` at `now`, by the window or by a press: the floor and the cadence count from it.
    pub fn started(&mut self, name: &'static str, now: Instant) {
        self.last.insert(name, now);
    }
}

/// Whether the window may ask by itself at all: never in a test and never in the scripted app (a picture, a script, a golden), where an agent is a stand-in that a script presses.
pub fn may_ask_by_itself() -> bool {
    !crate::flavour::scripted()
}

#[cfg(not(test))]
static TIMERS: std::sync::Mutex<Option<Timers>> = std::sync::Mutex::new(None);

/// The window's own asking, once a tick: of the agents in `on` (switched on, here and signed in), asks the first that is due, unless a question is out already. The name of the agent asked.
#[cfg(not(test))]
pub fn by_itself(on: &[&str]) -> Option<&'static str> {
    if !may_ask_by_itself() {
        return None;
    }
    let candidates: Vec<(&'static str, Tells)> = TELLERS.iter().filter(|teller| on.contains(&teller.product.name())).map(|teller| (teller.product.name(), teller.tells)).collect();
    if candidates.is_empty() {
        return None;
    }
    let busy = TELLERS.iter().any(|teller| super::ask_state_for(teller.product.name()) == Ask::Asking);
    let mut timers = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let timers = timers.get_or_insert_with(Timers::default);
    let now = Instant::now();
    let name = timers.pick(now, super::in_front(), &candidates, busy)?;
    // Whether or not the question could be started (the program went away, a question of another kind is out), the agent is looked at again after the cadence and not at every tick.
    timers.started(name, now);
    super::ask_by_itself_now(name).then_some(name)
}

/// A press asked `name`: the window's own asking waits for it too.
#[cfg(not(test))]
pub(super) fn pressed(name: &str) {
    if let Some(teller) = teller(name) {
        let mut timers = TIMERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        timers.get_or_insert_with(Timers::default).started(teller.product.name(), Instant::now());
    }
}

/// In a test nothing is asked by itself, and nothing is kept of a press.
#[cfg(test)]
pub fn by_itself(_: &[&str]) -> Option<&'static str> {
    None
}

#[cfg(test)]
pub(super) fn pressed(_: &str) {}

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
        Said { five: None, week: None, month: None, resets: None, old: None }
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

    #[test]
    fn a_thread_says_numbers_of_any_agent_and_a_state_only_of_one_that_is_on() {
        let off = Here { in_list: false, signed_out: false, on: false };
        let on = Here { on: true, ..off };
        assert!(off.says(Kind::Told) && on.says(Kind::Told), "what an agent told is said whether it is on or not");
        for kind in [Kind::Reading, Kind::NotRead, Kind::PressToRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted] {
            assert!(!off.says(kind) && on.says(kind), "{kind:?}");
        }
    }

    #[test]
    fn the_tab_list_draws_numbers_and_no_other_state() {
        for kind in Kind::ALL {
            assert_eq!(listed(kind), kind == Kind::Told, "{kind:?}");
        }
    }

    #[test]
    fn a_thread_says_a_state_only_where_the_list_does_not_and_never_a_second_time() {
        let here = |in_list, on| Here { in_list, signed_out: false, on };
        for kind in Kind::ALL {
            assert!(here(false, true).thread_says(kind), "{kind:?}: an agent that is on is said under the field where the list does not say it");
            assert!(!here(true, true).thread_says(kind), "{kind:?}: where the list says it, the Thread does not");
            assert!(!here(true, false).thread_says(kind), "{kind:?}: not even for an agent that is off");
            assert_eq!(here(false, false).thread_says(kind), kind == Kind::Told, "{kind:?}: an agent that is off has its numbers said and no state");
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

    #[test]
    fn a_test_and_a_scripted_run_never_ask_by_themselves() {
        assert!(!may_ask_by_itself());
        assert_eq!(by_itself(&["Codex", "Antigravity"]), None);
    }
}
