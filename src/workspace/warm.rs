//! When an adapter is started ahead, kept and let go of (`build226`): the whole rule, as one pure function of what the window sees.
//!
//! An agent whose `initialize` takes long (Claude Code's adapter 0.5 s, OpenCode 2.5 s: `VendorAcpQuirks::warm_initialize`) is a wait that the switch to
//! its Thread pays in full AFTER the press. While a pane shows that agent's own screen and has been quiet for a moment, the person may be about to
//! switch, so ONE adapter of the agent is started and asked `initialize` and nothing else (never a session, a load, a prompt, a read of a session file),
//! and held; the next Thread of that agent TAKES it (`acp::warm`), and its start skips the spawn and the handshake.
//!
//! `plan` reads no clock, no window and no process: the caller says what the panes and the held adapters are and the time as a number of its own clock
//! (`widgets::clock_elapsed()` in the window, so a test moves it with `advance_clock` and never waits). That is what lets every reason to let go have its
//! own test, as in `asleep.rs`. Where the facts come from, and what is done with the answer, is `warm_watch.rs`.
//!
//! The rule is CAUTIOUS in one direction: an idle adapter costs what the agent's own process costs (often hundreds of megabytes, `asleep.rs`), so the
//! default is not to hold one. At most one for each agent and two in all, none for an agent that answers at once, none for an agent that a Thread of this
//! window already runs, and none that is not wanted any more a minute after the window left the front.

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
/// How long the window may be away from the front before what is held is let go of: a person who looks at another program for a moment comes back to it.
pub(super) const AWAY_FOR: Duration = Duration::from_secs(60);
/// How long an adapter has to answer `initialize` before it is given up on.
pub(super) const START_WITHIN: Duration = Duration::from_secs(30);
/// How long an agent is left cold after its adapter failed to be held or ended in the first second of a Thread that took it.
pub(super) const COOL_FOR: Duration = Duration::from_secs(300);
/// At most this many adapters are held for one agent, and this many in all.
pub(super) const MOST_PER_AGENT: usize = 1;
pub(super) const MOST_ALL: usize = 2;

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
    /// What an adapter started now for this agent and folder would be started against (`warm_watch::stamp_of`).
    pub stamp_now: &'a dyn Fn(Product, &Path) -> u64,
    /// The agents that were left cold on purpose, and until when.
    pub cool_until: &'a [(Product, Duration)],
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
    /// A Thread of the agent runs in this window: it has its own adapter, and a second one is not held.
    ThreadRuns,
    /// The window was away from the front for more than `AWAY_FOR`.
    Away,
    /// The program, the sign-in or the tools are not what it was started against.
    Changed,
    /// The process ended while it was held.
    Gone,
    /// It did not answer `initialize` in `START_WITHIN`.
    Slow,
}

impl Why {
    /// Every reason, for the test that each has its own.
    #[cfg(test)]
    pub(super) const ALL: [Why; 8] = [Why::Off, Why::Unused, Why::NoScreen, Why::ThreadRuns, Why::Away, Why::Changed, Why::Gone, Why::Slow];

    /// Whether the agent is left cold for a while after this: an adapter that could not be held, or ended while it was, is not started again at once.
    pub(super) fn cools(self) -> bool {
        matches!(self, Why::Gone | Why::Slow)
    }
}

/// What the window is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Start an adapter of this agent for this folder, and ask it `initialize`.
    Start { product: Product, folder: PathBuf },
    /// Let the adapter of this agent go.
    Drop { product: Product, why: Why },
}

/// The reason to let go of `held`, if there is one: the first in the order of what is cheapest to know.
fn reason_to_drop(world: &World, held: &Held) -> Option<Why> {
    if !world.on {
        return Some(Why::Off);
    }
    if !held.alive {
        return Some(Why::Gone);
    }
    if world.panes.iter().any(|pane| pane.product == held.product && pane.shows == Shows::Thread) {
        return Some(Why::ThreadRuns);
    }
    if !world.panes.iter().any(|pane| pane.product == held.product && pane.folder == held.folder && matches!(pane.shows, Shows::Screen { .. })) {
        return Some(Why::NoScreen);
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
        State::Ready { since } if world.now.saturating_sub(since) >= UNUSED_AFTER => Some(Why::Unused),
        _ => None,
    }
}

/// The pane to hold an adapter for, among the quiet screens of one agent: the one the person has the keyboard in, else the one that has been quiet the longest.
fn pane_to_hold_for<'a>(panes: &[&'a Pane]) -> Option<&'a Pane> {
    let quiet = |pane: &Pane| match pane.shows {
        Shows::Screen { quiet } => quiet,
        Shows::Thread => Duration::ZERO,
    };
    // A screen that has been quiet for as long as an adapter is held is not one the person is about to switch: its adapter was let go of for that, and the
    // next is waited for until the screen has had something printed to it again.
    panes.iter().copied().filter(|pane| (QUIET_FOR..=UNUSED_AFTER).contains(&quiet(pane))).max_by_key(|pane| (pane.focused, quiet(pane)))
}

/// What to do now: the adapters to let go of first, then the ones to start. Nothing is started while the window is not in front, for an agent that a
/// Thread of this window runs, for one that is cold on purpose, for one whose card gives no time (or one under `SLOW_FROM`), or past the limits.
pub(super) fn plan(world: &World) -> Vec<Action> {
    let mut actions = Vec::new();
    let mut kept: Vec<&Held> = Vec::new();
    for held in world.held {
        match reason_to_drop(world, held) {
            Some(why) => actions.push(Action::Drop { product: held.product, why }),
            None => kept.push(held),
        }
    }
    if !world.on || world.front != Front::Here {
        return actions;
    }
    // The agents that have a quiet screen, the slowest to answer first: the longer the wait, the more a held adapter saves.
    let mut wanted: Vec<(Duration, Product, &Pane)> = Vec::new();
    for pane in world.panes {
        if wanted.iter().any(|(_, product, _)| *product == pane.product) {
            continue;
        }
        let Some(time) = (world.card)(pane.product).filter(|time| *time >= SLOW_FROM) else {
            continue;
        };
        if world.cool_until.iter().any(|(product, until)| *product == pane.product && world.now < *until) {
            continue;
        }
        if world.panes.iter().any(|other| other.product == pane.product && other.shows == Shows::Thread) {
            continue;
        }
        // An adapter that is let go of in this turn for not having worked is not started again in it.
        if actions.iter().any(|action| matches!(action, Action::Drop { product, why } if *product == pane.product && why.cools())) {
            continue;
        }
        let screens: Vec<&Pane> = world.panes.iter().filter(|other| other.product == pane.product).collect();
        if let Some(chosen) = pane_to_hold_for(&screens) {
            wanted.push((time, pane.product, chosen));
        }
    }
    wanted.sort_by_key(|(time, _, _)| std::cmp::Reverse(*time));
    for (_, product, pane) in wanted {
        let held_for_it = kept.iter().filter(|held| held.product == product).count();
        // Every one that is not let go of counts, and so does each one that this turn starts.
        let started = actions.iter().filter(|action| matches!(action, Action::Start { .. })).count();
        if held_for_it >= MOST_PER_AGENT || kept.len() + started >= MOST_ALL {
            continue;
        }
        actions.push(Action::Start { product, folder: pane.folder.clone() });
    }
    actions
}
