//! When an adapter is started ahead, kept and let go of (`build226`): the whole rule, as one pure function of what the window sees.
//!
//! An agent whose `initialize` takes long (Claude Code's adapter 0.5 s, OpenCode 2.5 s: `VendorAcpQuirks::warm_initialize`) is a wait that the switch to
//! its Thread pays in full AFTER the press. While a pane shows that agent's own screen and has been quiet for a moment, the person may be about to
//! switch, so ONE adapter of the agent is started and asked `initialize` and nothing else (never a session, a load, a prompt, a read of a session file),
//! and held; the next Thread of that agent TAKES it (`acp::warm`), and its start skips the spawn and the handshake.
//!
//! A person who opens a Thread of an agent is likely to open another of the same agent next, and that one would find none: the holder of a screen is let go of
//! when a Thread of its agent runs (it has an adapter of its own), and a Thread that took the holder left nothing behind. So the agent whose Thread was opened
//! LAST in this window (`World::last`) has one adapter held for its next Thread as well, in the folder of the last one, while a Thread of it runs. It is the same
//! slot as a screen's (at most one for each agent and two in all), it is let go of at the times of any other (`UNUSED_AFTER`, `AWAY_FOR`) and when the agent
//! or the folder is not the last one's any more, and none is started once the last Thread is older than `UNUSED_AFTER`: a person who has not opened another in
//! that time is not about to.
//!
//! An agent whose card says `warm_on_screen` (OpenCode and Cursor Agent) is not waited for to be quiet: a person who types on its
//! screen, reads the answer and goes back to the Thread comes back before any quiet that the screen has (fix471, his A986b: 3.65 s of `initialize` paid after the press
//! on a screen that was never quiet for two seconds). The adapter is started at the first look at its screen and held for `SCREEN_HOLD`; it goes with the pane as every
//! other does (`Why::NoScreen`), and its times are the only thing that changes.
//!
//! The first Thread of a window has no Thread before it to follow and, in a window of shells, no quiet screen of an agent either, so a New Thread pressed there paid the whole
//! start after the press (b2408). Until a Thread is opened in the window, the agent that a press of New Thread would take (`World::first`: the one the person used last, in the
//! folder it would start in) is asked for in the same way: one adapter, from the moment the window is first in front, under the same limits, let go of by the same times. A
//! screen that has asked for the agent first (a quiet one, or any screen of an agent that is held from the moment its screen is up) is the one the adapter is held for, and the
//! first Thread adds none beside it, as the Thread opened last adds none.
//!
//! `plan` reads no clock, no window and no process: the caller says what the panes and the held adapters are and the time as a number of its own clock
//! (`widgets::clock_elapsed()` in the window, so a test moves it with `advance_clock` and never waits). That is what lets every reason to let go have its
//! own test, as in `asleep.rs`. Where the facts come from, and what is done with the answer, is `warm_watch.rs`.
//!
//! The rule is CAUTIOUS in one direction: an idle adapter costs what the agent's own process costs (often hundreds of megabytes, `asleep.rs`), so the
//! default is not to hold one. At most one for each agent and two in all, none for an agent that answers at once, none for a screen's sake for an agent that a
//! Thread of this window already runs (the Thread opened last is the one exception), and none that is not wanted any more a minute after the window left the front.
//!
//! What may be held follows the machine (`Machine`, read from the system by `warm_watch.rs`): with room, a computer with 32 GiB of memory may hold a third adapter and one with 64 GiB
//! a fourth (still one for each agent), since an idle process costs it less than the wait of a switch; once the system says that it is short of memory the two in all are what is
//! left, and once it says that it is about to end programs every adapter is let go of, the one wanted least lately first, and none is started (`Why::Pressure`).

use crate::memory::pressure::Pressure;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a screen must have been quiet before an adapter is started for it: a person in the middle of typing is not about to switch.
pub(super) const QUIET_FOR: Duration = Duration::from_secs(2);
/// The least that an agent's `initialize` must take for the wait to be worth a process held in advance. Under it (omp answers about 0.1 s after its start)
/// the saving is less than the cost, and the agent stays cold.
pub(super) const SLOW_FROM: Duration = Duration::from_millis(400);
/// How long an adapter that answered is held with nobody taking it.
pub(super) const UNUSED_AFTER: Duration = Duration::from_secs(180);
/// How long the adapter of an agent that is held from the moment its screen is up (`warm_on_screen`) is held with nobody taking it: a person at the agent's own screen is
/// in the middle of work that lasts, and comes back to the Thread when its answer is there. The window's own look at its screens ends it sooner when the pane is closed or
/// the program on it ends (`Why::NoScreen`), and when the window has been away from the front for `AWAY_FOR` (`Why::Away`; the next look in front starts one again).
/// Ten minutes and not thirty: the agents that are held this way are the big ones (OpenCode, Cursor Agent: hundreds of megabytes each while it stands), and a person who is
/// at the agent's screen for longer than that without going back to the Thread has lost nothing but the head start, which the next switch pays again (`initialize`, 2.5 to 3.7 s).
pub(super) const SCREEN_HOLD: Duration = Duration::from_secs(10 * 60);
/// How long the window may be away from the front before what is held is let go of: a person who looks at another program for a moment comes back to it.
pub(super) const AWAY_FOR: Duration = Duration::from_secs(60);
/// How long an adapter has to answer `initialize` before it is given up on.
pub(super) const START_WITHIN: Duration = Duration::from_secs(30);
/// How long an agent is left cold after its adapter failed to be held or ended in the first second of a Thread that took it.
pub(super) const COOL_FOR: Duration = Duration::from_secs(300);
/// At most this many adapters are held for one agent, and this many in all where the machine has little memory or the system says it is short of it (`most_all` says how many with room).
pub(super) const MOST_PER_AGENT: usize = 1;
pub(super) const MOST_ALL: usize = 2;
/// The most that are held in all, on a machine that has the memory for it and that the system says has room: one more than `MOST_ALL` from `ROOMY_AT` of memory, and one more again from `ROOMIER_AT`.
pub(super) const MOST_WITH_ROOM: usize = 4;
/// The memory from which a third adapter may be held, in bytes (32 GiB).
pub(super) const ROOMY_AT: u64 = 32 << 30;
/// The memory from which a fourth adapter may be held, in bytes (64 GiB).
pub(super) const ROOMIER_AT: u64 = 64 << 30;
/// How seldom the window asks the system how short of memory it is: the look is made every second, and what the system says changes slowly (it is one call of the system, and it is made
/// once in this long).
pub(super) const READ_EVERY: Duration = Duration::from_secs(10);

/// The machine that the window runs on, as far as the rule cares: how short of memory the system says it is (`memory::pressure`: with room where the system says nothing of it) and how much
/// memory the machine has in all, in bytes (0 where it cannot be read, which is the least that is held for).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Machine {
    pub pressure: Pressure,
    pub memory: u64,
}

/// How many adapters may be held in all with the machine as it is: with room, `MOST_ALL` and one more from 32 GiB of memory and another from 64 GiB (so at most `MOST_WITH_ROOM`); at the
/// system's first word of trouble `MOST_ALL`, whatever the memory; and none at its last, where everything that can be built again is let go of. Never more than `MOST_PER_AGENT` for one agent: that
/// limit is the rule's own, and the machine does not change it.
pub(super) fn most_all(machine: Machine) -> usize {
    match machine.pressure {
        Pressure::Normal => (MOST_ALL + usize::from(machine.memory >= ROOMY_AT) + usize::from(machine.memory >= ROOMIER_AT)).min(MOST_WITH_ROOM),
        #[cfg(any(target_os = "macos", windows, test))]
        Pressure::Warn => MOST_ALL,
        #[cfg(any(target_os = "macos", windows, test))]
        Pressure::Critical => 0,
    }
}

/// Whether the system is asked now how short of memory it is: the first time, and then once `READ_EVERY` has gone by since the last (`read_at`, by the caller's clock). The look is every second.
pub(super) fn reading_is_due(read_at: Option<Duration>, now: Duration) -> bool {
    read_at.is_none_or(|at| now.saturating_sub(at) >= READ_EVERY)
}

/// What a pane that shows an agent is doing, as far as the rule cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shows {
    /// The agent's own screen, quiet for this long.
    Screen { quiet: Duration },
    /// A Thread of the agent runs here (its adapter is its own).
    Thread,
}

/// One pane of this window that shows an agent: a pane of another computer is not given, for the adapter would be held on this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pane {
    pub product: Product,
    /// The folder the agent works in (a Thread there would be started in it: an adapter is held for one folder).
    pub folder: PathBuf,
    pub shows: Shows,
    /// The pane has the keyboard of the window that is in front.
    pub focused: bool,
}

/// The Thread that was opened last in this window: the agent and the folder it was started in, and when. A person who opens one is likely to open another of the
/// same agent in the same folder, which is what an adapter held ahead is for; `UNUSED_AFTER` after it was opened is as long as that is waited for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Last {
    pub product: Product,
    pub folder: PathBuf,
    /// When it was opened, by the caller's clock.
    pub at: Duration,
}

/// The first Thread of this window, while none was opened in it: the agent that a press of New Thread would take now, the folder it would start in, and when the window was
/// first in front. Nothing is Last yet and no screen is quiet in a window that has just opened, which is where a New Thread started cold; this is the one fact the panes cannot
/// give. It asks for an adapter as `Last` does, from `QUIET_FOR` after `at` to `UNUSED_AFTER` after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct First {
    pub product: Product,
    pub folder: PathBuf,
    /// When the window was first in front, by the caller's clock.
    pub at: Duration,
}

/// How far along an adapter that is held is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// Started; has not answered `initialize` yet.
    Starting,
    /// Answered, and can be taken, since this moment of the caller's clock.
    Ready { since: Duration },
}

/// An adapter that is held, as the window keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Held {
    pub product: Product,
    pub folder: PathBuf,
    /// When it was started, by the caller's clock.
    pub began: Duration,
    pub state: State,
    /// What it was started against (`warm_watch::stamp_of`): the program, the sign-in and the tools. A different one now means it is not what a
    /// Thread would start, and it is let go of.
    pub stamp: u64,
    /// The process is still there.
    pub alive: bool,
    /// It was started for the next Thread of the agent whose Thread was opened last (`World::last`), or for the first Thread of the window (`World::first`), not for a
    /// screen: what its reason to go is called.
    pub for_last: bool,
}

/// Whether the window is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Front {
    Here,
    /// Not in front since this moment of the caller's clock.
    Away { since: Duration },
}

/// Everything the rule is told.
pub(super) struct World<'a> {
    pub now: Duration,
    /// The setting `warm_adapters` is on, and this is not a scripted run that did not ask for it.
    pub on: bool,
    pub front: Front,
    pub panes: &'a [Pane],
    pub held: &'a [Held],
    /// How long the agent's `initialize` takes, where its card says (`warm_initialize`).
    pub card: &'a dyn Fn(Product) -> Option<Duration>,
    /// Whether the agent is held from the moment its screen is up, and for `SCREEN_HOLD` (`warm_on_screen`).
    pub on_screen: &'a dyn Fn(Product) -> bool,
    /// What an adapter started now for this agent and folder would be started against (`warm_watch::stamp_of`).
    pub stamp_now: &'a dyn Fn(Product, &Path) -> u64,
    /// The agents that were left cold on purpose, and until when.
    pub cool_until: &'a [(Product, Duration)],
    /// The Thread that was opened last, where its folder is known.
    pub last: Option<&'a Last>,
    /// The first Thread of the window, while none was opened in it and a press of New Thread would be of an agent in a folder that is known.
    pub first: Option<&'a First>,
    /// How short of memory the system says the machine is, and how much memory it has: what may be held in all (`most_all`).
    pub machine: Machine,
}

/// Why an adapter is let go of. Each is one test (`every_reason_to_let_go_has_a_test`), and `ALL` is the list that test walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The setting is off (or a script did not ask for it).
    Off,
    /// Nobody took it for `UNUSED_AFTER`.
    Unused,
    /// No pane shows the agent's own screen in its folder any more.
    NoScreen,
    /// A Thread of the agent runs in this window: it has its own adapter, and a second one is not held for a screen. (One held for the next Thread of the agent
    /// used last is another matter: `NotLast`.)
    ThreadRuns,
    /// The window was away from the front for more than `AWAY_FOR`.
    Away,
    /// The program, the sign-in or the tools are not what it was started against.
    Changed,
    /// The process ended while it was held.
    Gone,
    /// It did not answer `initialize` in `START_WITHIN`.
    Slow,
    /// It was held for the next Thread of the agent whose Thread was opened last, and that is another agent's now (or the same agent's in another folder, or the
    /// Thread is too old to be followed by another), and no screen of its own agent has a use for it. The same for one held for the first Thread of the window
    /// (`World::first`) when a press of New Thread would be of another agent or in another folder now, or a Thread was opened, or `UNUSED_AFTER` has gone by.
    NotLast,
    /// The machine holds more than it may now (`most_all`): the system says it is short of memory, and what is held is over what the first word of trouble leaves (`MOST_ALL`), or over nothing at
    /// its last. The ones wanted least lately go first.
    Pressure,
}

impl Why {
    /// Every reason, for the test that each has its own.
    #[cfg(test)]
    pub(super) const ALL: [Why; 10] =
        [Why::Off, Why::Unused, Why::NoScreen, Why::ThreadRuns, Why::Away, Why::Changed, Why::Gone, Why::Slow, Why::NotLast, Why::Pressure];

    /// Whether the agent is left cold for a while after this: an adapter that could not be held, or ended while it was, is not started again at once.
    pub(super) fn cools(self) -> bool {
        matches!(self, Why::Gone | Why::Slow)
    }
}

/// What the window is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Start an adapter of this agent for this folder, and ask it `initialize`. `for_last`: it is for the next Thread of the agent whose Thread was opened last,
    /// and the line to start it from is that Thread's, or for the first Thread of the window and the line is the one a press of New Thread types; otherwise it is for a
    /// quiet screen, and the line is the one that screen remembers.
    Start { product: Product, folder: PathBuf, for_last: bool },
    /// Let the adapter of this agent go.
    Drop { product: Product, why: Why },
}

/// Whether the Thread opened last was of this agent in this folder, and not longer ago than an adapter is held for: the next Thread is looked for in that time.
fn is_last(world: &World, product: Product, folder: &Path) -> bool {
    world.last.is_some_and(|last| last.product == product && last.folder == folder && world.now.saturating_sub(last.at) <= UNUSED_AFTER)
}

/// How long `held`, which answered, is held with nobody taking it: `SCREEN_HOLD` where it was started for the screen of an agent that is held from the moment its screen is
/// up, `UNUSED_AFTER` for every other. One held for the next Thread of the agent used last, or for the first Thread of the window, is always the shorter: it is waited for only
/// as long as that Thread is the last (or the first).
fn unused_after(world: &World, held: &Held) -> Duration {
    if !held.for_last && (world.on_screen)(held.product) { SCREEN_HOLD } else { UNUSED_AFTER }
}

/// Whether a press of New Thread would be of this agent in this folder, while the window has opened no Thread, and not longer ago than an adapter is held for since the
/// window was first in front: the first Thread is looked for in that time.
fn is_first(world: &World, product: Product, folder: &Path) -> bool {
    world.first.is_some_and(|first| first.product == product && first.folder == folder && world.now.saturating_sub(first.at) <= UNUSED_AFTER)
}

/// The reason to let go of `held`, if there is one: the first in the order of what is cheapest to know.
fn reason_to_drop(world: &World, held: &Held) -> Option<Why> {
    if !world.on {
        return Some(Why::Off);
    }
    if !held.alive {
        return Some(Why::Gone);
    }
    // What an adapter was held for says what lets it go: one held for a screen is not wanted where a Thread of the agent runs or no screen of it is left, and one held
    // for the next Thread of the agent used last is wanted for as long as that agent and folder are the last ones (a Thread of it that runs is what it is held beside), and
    // one that a press of New Thread would take, for as long as that is the first Thread of the window.
    if !is_last(world, held.product, &held.folder) && !is_first(world, held.product, &held.folder) {
        let thread_runs = world.panes.iter().any(|pane| pane.product == held.product && pane.shows == Shows::Thread);
        let screen = world.panes.iter().any(|pane| pane.product == held.product && pane.folder == held.folder && matches!(pane.shows, Shows::Screen { .. }));
        if thread_runs || !screen {
            return Some(match (held.for_last, thread_runs) {
                (true, _) => Why::NotLast,
                (false, true) => Why::ThreadRuns,
                (false, false) => Why::NoScreen,
            });
        }
    }
    if let Front::Away { since } = world.front
        && world.now.saturating_sub(since) > AWAY_FOR
    {
        return Some(Why::Away);
    }
    if (world.stamp_now)(held.product, &held.folder) != held.stamp {
        return Some(Why::Changed);
    }
    match held.state {
        State::Starting if world.now.saturating_sub(held.began) >= START_WITHIN => Some(Why::Slow),
        State::Ready { since } if world.now.saturating_sub(since) >= unused_after(world, held) => Some(Why::Unused),
        _ => None,
    }
}

/// When `held` was last wanted, by the caller's clock: the latest of when it was started, when the Thread opened last was opened (or the window was first in front, for the first Thread) where it
/// is held for that agent in that folder, and what the panes of its agent in its folder say: a screen that was written to `quiet` ago was wanted then, and a Thread of the agent that runs wants it now.
/// It is what puts the adapters in the order that they are let go of when the machine may hold fewer than it does (`Why::Pressure`): the one wanted least lately goes first.
fn wanted_at(world: &World, held: &Held) -> Duration {
    let mut at = held.began;
    if let Some(last) = world.last.filter(|last| last.product == held.product && last.folder == held.folder) {
        at = at.max(last.at);
    }
    if let Some(first) = world.first.filter(|first| first.product == held.product && first.folder == held.folder) {
        at = at.max(first.at);
    }
    for pane in world.panes.iter().filter(|pane| pane.product == held.product && pane.folder == held.folder) {
        at = at.max(match pane.shows {
            Shows::Screen { quiet } => world.now.saturating_sub(quiet),
            Shows::Thread => world.now,
        });
    }
    at
}

/// The pane to hold an adapter for, among the screens of one agent that are quiet for the time the agent asks (`on_screen`: from the first look, and for `SCREEN_HOLD`;
/// otherwise `QUIET_FOR`, and for `UNUSED_AFTER`): the one the person has the keyboard in, else the one that has been quiet the longest.
fn pane_to_hold_for<'a>(panes: &[&'a Pane], on_screen: bool) -> Option<&'a Pane> {
    let quiet = |pane: &Pane| match pane.shows {
        Shows::Screen { quiet } => Some(quiet),
        Shows::Thread => None,
    };
    let (from, until) = if on_screen { (Duration::ZERO, SCREEN_HOLD) } else { (QUIET_FOR, UNUSED_AFTER) };
    // A screen that has been quiet for as long as an adapter is held is not one the person is about to switch: its adapter was let go of for that, and the
    // next is waited for until the screen has had something printed to it again.
    panes.iter().copied().filter(|pane| quiet(pane).is_some_and(|quiet| (from..=until).contains(&quiet))).max_by_key(|pane| (pane.focused, quiet(pane)))
}

/// What to do now: the adapters to let go of first, then the ones to start. Nothing is started while the window is not in front, for one that is cold on purpose,
/// for one whose card gives no time (or one under `SLOW_FROM`), or past the limits. A quiet screen (any screen, for an agent that is held from the moment its screen is
/// up) asks for an adapter only where no Thread of its agent runs; the Thread opened last asks for one for the next Thread of its agent, though that Thread runs, when no
/// screen has asked for the agent already; and so does the agent of the first Thread of the window while there is no Thread opened (`World::first`).
pub(super) fn plan(world: &World) -> Vec<Action> {
    let mut actions = Vec::new();
    let mut kept: Vec<&Held> = Vec::new();
    for held in world.held {
        match reason_to_drop(world, held) {
            Some(why) => actions.push(Action::Drop { product: held.product, why }),
            None => kept.push(held),
        }
    }
    // What the machine may hold (`most_all`): where more are held than that, the ones wanted least lately are let go of first, and where it is none (the system is about to end programs)
    // every one is, at once, and none is started.
    let most = most_all(world.machine);
    if kept.len() > most {
        kept.sort_by_key(|held| wanted_at(world, held));
        let over = kept.len() - most;
        actions.extend(kept.drain(..over).map(|held| Action::Drop { product: held.product, why: Why::Pressure }));
    }
    if !world.on || world.front != Front::Here || most == 0 {
        return actions;
    }
    let cold = |product: Product| world.cool_until.iter().any(|(cooled, until)| *cooled == product && world.now < *until);
    // An adapter that is let go of in this turn for not having worked is not started again in it.
    let failed = |actions: &[Action], product: Product| actions.iter().any(|action| matches!(action, Action::Drop { product: dropped, why } if *dropped == product && why.cools()));
    // The agents that are asked for, the slowest to answer first: the longer the wait, the more a held adapter saves. Each is the time, the agent, the folder, and
    // whether it is for the Thread opened last and not for a quiet screen.
    let mut wanted: Vec<(Duration, Product, PathBuf, bool)> = Vec::new();
    for pane in world.panes {
        if wanted.iter().any(|(_, product, _, _)| *product == pane.product) {
            continue;
        }
        let Some(time) = (world.card)(pane.product).filter(|time| *time >= SLOW_FROM) else {
            continue;
        };
        if cold(pane.product) || failed(&actions, pane.product) {
            continue;
        }
        if world.panes.iter().any(|other| other.product == pane.product && other.shows == Shows::Thread) {
            continue;
        }
        let screens: Vec<&Pane> = world.panes.iter().filter(|other| other.product == pane.product).collect();
        if let Some(chosen) = pane_to_hold_for(&screens, (world.on_screen)(pane.product)) {
            wanted.push((time, pane.product, chosen.folder.clone(), false));
        }
    }
    // The agent whose Thread was opened last, for the Thread after it; and, before any Thread was opened in this window, the agent that a press of New Thread would take
    // (`first`), for that Thread (b2408): ONE trigger with the same conditions. Not in the first moments of that Thread or of the window (`QUIET_FOR`: a Thread's own
    // adapter is starting then and the one held ahead is for the Thread after it, and a window that has just come up is busy), and only while another Thread may follow
    // (`UNUSED_AFTER`), which is also what keeps an adapter that was let go of as unused from being started again for the same Thread. A screen that has asked for the
    // agent already is the one the adapter is held for.
    let after = [world.last.map(|last| (last.product, &last.folder, last.at)), world.first.map(|first| (first.product, &first.folder, first.at))];
    for (product, folder, at) in after.into_iter().flatten() {
        if wanted.iter().any(|(_, asked, _, _)| *asked == product) || !(QUIET_FOR..=UNUSED_AFTER).contains(&world.now.saturating_sub(at)) {
            continue;
        }
        let Some(time) = (world.card)(product).filter(|time| *time >= SLOW_FROM) else {
            continue;
        };
        if cold(product) || failed(&actions, product) {
            continue;
        }
        wanted.push((time, product, folder.clone(), true));
    }
    wanted.sort_by_key(|(time, _, _, _)| std::cmp::Reverse(*time));
    for (_, product, folder, for_last) in wanted {
        let held_for_it = kept.iter().filter(|held| held.product == product).count();
        // Every one that is not let go of counts, and so does each one that this turn starts.
        let started = actions.iter().filter(|action| matches!(action, Action::Start { .. })).count();
        if held_for_it >= MOST_PER_AGENT || kept.len() + started >= most {
            continue;
        }
        actions.push(Action::Start { product, folder, for_last });
    }
    actions
}
