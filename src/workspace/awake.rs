//! Keeping the Mac awake while an agent works (`keep_awake = "while_working"`; Settings, General).
//!
//! The hold is let go on a battery below 10 percent and in a critical heat, and comes back by itself when that is over (`keep_awake_at`, `this_computer::power`).
//!
//! Three small things, from the inside out. `Standing` is the whole rule as a state machine: it is told how many agents work, what time
//! it is and whether the person asked for this, and says `Hold`, `Release` or `Keep`. It has no clock of its own, so a test walks it
//! through minutes in no time. `Awake` owns the guard: it asks `Standing` and takes or drops the hold through a `Door`, the one seam to
//! the system's idle sleep, so a test sees every hold and every drop and nothing is ever held on the Mac that runs it. `PlatformDoor` is
//! the real door (GPUI's `prevent_idle_sleep`: on macOS an activity of `NSProcessInfo` that stops the IDLE sleep of the system, not the
//! display's and not the sleep that closing the lid brings); `Trail` is the one that only writes down what it was asked, and it is the
//! one a test, an offscreen build or a scripted run is given (`replaced`).

use super::*;
use gpui_kit::ActivityGuard;
use std::sync::{Arc, Mutex};

/// How long the hold is kept after the last agent has stopped: a turn that ends and the next that begins a few seconds later (a Thread that
/// is asked again, an agent that starts another) must not give the Mac leave to sleep in between.
pub const TAIL: Duration = Duration::from_secs(20);

/// What the hold is called to the system: it is what Activity Monitor and `pmset -g assertions` show beside Cursio.
const REASON: &str = tr_const!("An agent is working in Cursio");

/// How many of its last moves a `Trail` keeps: a scripted run beats for as long as it lasts, and what a test reads is the latest.
const KEPT: usize = 64;

/// What `Standing` says to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Take the hold: an agent works and none is held.
    Hold,
    /// Let the hold go: the tail is over, or the person turned the setting off.
    Release,
    /// Do nothing: what is held stays held and what is free stays free.
    Keep,
}

/// Where the rule stands between two beats of the window.
#[derive(Debug, Default)]
enum Stance {
    /// Nothing is held.
    #[default]
    Free,
    /// The hold is on. `quiet` is when the last agent was first seen to have stopped; none while one works.
    Holding { quiet: Option<Instant> },
    /// The system said no to the last ask. It is not asked again until the work is over or the setting is turned off, so that a system
    /// that never says yes is not asked once for every beat of the window.
    Refused,
}

/// The rule: hold while an agent works and for `TAIL` after the last one stopped, and never when the person did not ask for it.
#[derive(Debug, Default)]
pub struct Standing {
    stance: Stance,
}

impl Standing {
    /// What to do now, told how many agents are at work, the time (the only clock there is) and whether the setting is on. The answer is
    /// taken as done: a `Hold` that the system then refuses is taken back with `refused`.
    pub fn tell(&mut self, working: usize, now: Instant, wanted: bool) -> Verdict {
        let (stance, verdict) = match (std::mem::take(&mut self.stance), working > 0, wanted) {
            // Off lets go at once, however many agents work and whatever is left of the tail.
            (Stance::Holding { .. }, _, false) => (Stance::Free, Verdict::Release),
            (_, _, false) => (Stance::Free, Verdict::Keep),
            (Stance::Free, true, true) => (Stance::Holding { quiet: None }, Verdict::Hold),
            (Stance::Free, false, true) => (Stance::Free, Verdict::Keep),
            (Stance::Refused, true, true) => (Stance::Refused, Verdict::Keep),
            // The work that was refused is over: the next work may ask again.
            (Stance::Refused, false, true) => (Stance::Free, Verdict::Keep),
            // An agent that works again before the tail is over is the same hold, and its tail starts afresh when it stops.
            (Stance::Holding { .. }, true, true) => (Stance::Holding { quiet: None }, Verdict::Keep),
            (Stance::Holding { quiet }, false, true) => {
                let since = quiet.unwrap_or(now);
                if now.saturating_duration_since(since) >= TAIL {
                    (Stance::Free, Verdict::Release)
                } else {
                    (Stance::Holding { quiet: Some(since) }, Verdict::Keep)
                }
            }
        };
        self.stance = stance;
        verdict
    }

    /// The system would not give the hold that `tell` said to take.
    pub fn refused(&mut self) {
        self.stance = Stance::Refused;
    }
}

/// The one door to the system's idle sleep: the one thing that the rule needs of the system, kept out of the rule so that a test sees
/// what was asked and a script never asks.
pub trait Door {
    /// Takes the hold. The guard ends it when it is dropped; none says that the system would not give it.
    fn begin(&self, reason: &str) -> Option<ActivityGuard>;
}

/// The system's own door.
pub struct PlatformDoor<'a>(pub &'a gpui_kit::App);

impl Door for PlatformDoor<'_> {
    fn begin(&self, reason: &str) -> Option<ActivityGuard> {
        // Both platforms that have a window answer at once (`Task::ready`); an answer that is not there yet is taken as a no, and the ask
        // is dropped with it.
        let asked = std::pin::pin!(self.0.prevent_idle_sleep(reason));
        let mut waking = std::task::Context::from_waker(std::task::Waker::noop());
        match std::future::Future::poll(asked, &mut waking) {
            std::task::Poll::Ready(Ok(guard)) => Some(guard),
            _ => None,
        }
    }
}

/// What a `Trail` saw done to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// A hold was asked for and given.
    Took,
    /// The guard of a hold was dropped.
    LetGo,
}

/// A door that gives a guard that does nothing and writes down when it was given and when it was dropped.
#[derive(Clone, Default)]
pub struct Trail(Arc<Mutex<Vec<Move>>>);

impl Trail {
    fn note(&self, step: Move) {
        let mut moves = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if moves.len() == KEPT {
            moves.remove(0);
        }
        moves.push(step);
    }

    /// Everything that was seen, in order, to the last `KEPT` moves.
    #[cfg(test)]
    pub fn moves(&self) -> Vec<Move> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
}

impl Door for Trail {
    fn begin(&self, _reason: &str) -> Option<ActivityGuard> {
        self.note(Move::Took);
        let trail = self.clone();
        Some(ActivityGuard::new(move || trail.note(Move::LetGo)))
    }
}

/// Whether the window is not to touch the system: a test, a build that draws offscreen and a scripted run take a `Trail` and never a real
/// hold (the scripted platform passes `prevent_idle_sleep` on to the real one, and a script that held the Mac awake would be a fault).
fn replaced() -> bool {
    cfg!(test) || cfg!(feature = "offscreen") || std::env::var_os("CURSIO_SCRIPT").is_some()
}

/// The owner of the hold of one window.
pub struct Awake {
    standing: Standing,
    /// The hold, while there is one. Dropping it lets it go, which is also what closing the window does to it.
    guard: Option<ActivityGuard>,
    /// Where a test or a script is told what was asked (`replaced`); none in the app.
    trail: Option<Trail>,
}

impl Default for Awake {
    fn default() -> Self {
        Awake { standing: Standing::default(), guard: None, trail: replaced().then(Trail::default) }
    }
}

impl Awake {
    /// Whether a hold is on now.
    pub fn holds(&self) -> bool {
        self.guard.is_some()
    }

    /// Tells the rule how many agents work, the time and whether the setting is on, and does what it says through `door`.
    pub fn tell(&mut self, working: usize, now: Instant, wanted: bool, door: &dyn Door) {
        match self.standing.tell(working, now, wanted) {
            Verdict::Hold => match door.begin(tr!(REASON)) {
                Some(guard) => self.guard = Some(guard),
                None => self.standing.refused(),
            },
            Verdict::Release => self.guard = None,
            Verdict::Keep => {}
        }
    }

    /// The window's way: the platform's own door, unless this is a test or a script (`replaced`): then the door is a `Trail`.
    pub fn tell_here(&mut self, working: usize, now: Instant, wanted: bool, cx: &gpui_kit::App) {
        match self.trail.clone() {
            Some(trail) => self.tell(working, now, wanted, &trail),
            None => self.tell(working, now, wanted, &PlatformDoor(cx)),
        }
    }

    /// What the `Trail` of this window saw, for a test.
    #[cfg(test)]
    pub fn moves(&self) -> Vec<Move> {
        self.trail.as_ref().map(Trail::moves).unwrap_or_default()
    }
}

impl Workspace {
    /// One beat of the window (`look_for_quiet`): tells the hold how many agents are at work now. With the setting off and nothing held
    /// there is nothing to look at, so the default costs a beat nothing.
    pub(super) fn keep_awake(&mut self, cx: &mut Context<Self>) {
        self.keep_awake_at(Instant::now(), cx);
    }

    /// The same at a given time, for a test that walks past the tail.
    fn keep_awake_at(&mut self, now: Instant, cx: &mut Context<Self>) {
        let wanted = self.config.keep_awake.while_working();
        if !wanted && !self.awake.holds() {
            return;
        }
        // What works is the one fact the rail's count and the dot of a tab are made of: the `Look::Working` of `agents`. A muted agent
        // works too (the rail counts it as quiet for the person's sake, and the Mac's sleep is not for the person's sake).
        let working = self.agents(cx).iter().filter(|agent| agent.look == rail::Look::Working).count();
        // The setting is the person's, and a Mac that is nearly out of charge or critically hot is the Mac's: the hold is let go while that lasts, and taken again by itself when it is over
        // (`this_computer::power`, the line under the row of the setting says why).
        let wanted = wanted && crate::this_computer::power::letting_go().is_none();
        self.awake.tell_here(working, now, wanted, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moment `seconds` after the one every test starts from.
    fn at(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    /// A door that says no, and counts how many times it was asked.
    #[derive(Default)]
    struct No(std::cell::Cell<usize>);

    impl Door for No {
        fn begin(&self, _reason: &str) -> Option<ActivityGuard> {
            self.0.set(self.0.get() + 1);
            None
        }
    }

    #[test]
    fn a_count_that_goes_0_2_1_0_holds_at_the_first_agent_and_lets_go_a_tail_after_the_last() {
        let start = Instant::now();
        let mut standing = Standing::default();
        assert_eq!(standing.tell(0, at(start, 0.0), true), Verdict::Keep, "nothing works: nothing is held");
        assert_eq!(standing.tell(2, at(start, 1.0), true), Verdict::Hold, "the first work takes the hold");
        assert_eq!(standing.tell(2, at(start, 2.0), true), Verdict::Keep, "two agents are still one hold");
        assert_eq!(standing.tell(1, at(start, 3.0), true), Verdict::Keep, "one stopped, one works");
        assert_eq!(standing.tell(0, at(start, 4.0), true), Verdict::Keep, "the last one stopped: the tail begins");
        assert_eq!(standing.tell(0, at(start, 4.0 + TAIL.as_secs_f64() - 0.1), true), Verdict::Keep, "a hair before the end of the tail");
        assert_eq!(standing.tell(0, at(start, 4.0 + TAIL.as_secs_f64()), true), Verdict::Release, "the tail is over");
        assert_eq!(standing.tell(0, at(start, 60.0), true), Verdict::Keep, "nothing is left to let go");
        assert_eq!(standing.tell(0, at(start, 61.0), true), Verdict::Keep);
        assert_eq!(standing.tell(1, at(start, 62.0), true), Verdict::Hold, "the next work holds again");
    }

    #[test]
    fn the_tail_is_twenty_seconds() {
        assert_eq!(TAIL, Duration::from_secs(20));
    }

    #[test]
    fn a_flap_shorter_than_the_tail_is_one_hold_and_the_tail_begins_afresh_at_the_last_stop() {
        let start = Instant::now();
        let mut standing = Standing::default();
        assert_eq!(standing.tell(1, at(start, 0.0), true), Verdict::Hold);
        assert_eq!(standing.tell(0, at(start, 10.0), true), Verdict::Keep, "stopped: the tail begins at 10 s");
        assert_eq!(standing.tell(0, at(start, 25.0), true), Verdict::Keep, "15 s of the tail");
        assert_eq!(standing.tell(1, at(start, 26.0), true), Verdict::Keep, "at work again before the tail was over: no second hold, no letting go");
        assert_eq!(standing.tell(0, at(start, 27.0), true), Verdict::Keep, "stopped again at 27 s: a new tail, not the 17 s that were left of the old one");
        assert_eq!(standing.tell(0, at(start, 27.0 + 19.9), true), Verdict::Keep);
        assert_eq!(standing.tell(0, at(start, 27.0 + 20.0), true), Verdict::Release);
    }

    #[test]
    fn a_flap_that_comes_back_at_the_very_end_of_the_tail_is_let_go_and_held_again() {
        let start = Instant::now();
        let mut standing = Standing::default();
        assert_eq!(standing.tell(1, at(start, 0.0), true), Verdict::Hold);
        assert_eq!(standing.tell(0, at(start, 1.0), true), Verdict::Keep);
        assert_eq!(standing.tell(0, at(start, 21.0), true), Verdict::Release);
        assert_eq!(standing.tell(1, at(start, 21.0), true), Verdict::Hold, "after the tail it is a new hold");
    }

    #[test]
    fn the_setting_turned_off_while_holding_lets_go_at_once_whatever_works_and_whatever_is_left_of_the_tail() {
        let start = Instant::now();
        let mut standing = Standing::default();
        assert_eq!(standing.tell(3, at(start, 0.0), true), Verdict::Hold);
        assert_eq!(standing.tell(3, at(start, 1.0), false), Verdict::Release, "off with three at work");
        assert_eq!(standing.tell(3, at(start, 2.0), false), Verdict::Keep, "off: never held");
        assert_eq!(standing.tell(3, at(start, 3.0), true), Verdict::Hold, "on again with agents at work holds again");
        assert_eq!(standing.tell(0, at(start, 4.0), true), Verdict::Keep, "the tail begins");
        assert_eq!(standing.tell(0, at(start, 5.0), false), Verdict::Release, "off in the tail: no waiting for the rest of it");
        assert_eq!(standing.tell(0, at(start, 6.0), false), Verdict::Keep);
        assert_eq!(standing.tell(0, at(start, 7.0), true), Verdict::Keep, "on with nothing at work holds nothing");
    }

    #[test]
    fn off_never_holds() {
        let start = Instant::now();
        let mut standing = Standing::default();
        for second in 0..60 {
            assert_eq!(standing.tell(second % 4, at(start, f64::from(second as u32)), false), Verdict::Keep);
        }
    }

    #[test]
    fn a_refusal_is_not_asked_again_until_the_work_is_over_or_the_setting_is_turned_off() {
        let start = Instant::now();
        let mut standing = Standing::default();
        assert_eq!(standing.tell(1, at(start, 0.0), true), Verdict::Hold);
        standing.refused();
        for second in 1..30 {
            assert_eq!(standing.tell(1, at(start, f64::from(second)), true), Verdict::Keep, "no new ask at {second} s");
        }
        assert_eq!(standing.tell(0, at(start, 30.0), true), Verdict::Keep, "the work that was refused is over");
        assert_eq!(standing.tell(1, at(start, 31.0), true), Verdict::Hold, "the next work asks again");
        standing.refused();
        assert_eq!(standing.tell(1, at(start, 32.0), false), Verdict::Keep, "off: nothing was held to let go");
        assert_eq!(standing.tell(1, at(start, 33.0), true), Verdict::Hold, "off and on again asks again");
    }

    #[test]
    fn a_clock_that_runs_back_cannot_end_a_tail_early_or_panic() {
        let start = Instant::now() + Duration::from_secs(100);
        let mut standing = Standing::default();
        assert_eq!(standing.tell(1, at(start, 0.0), true), Verdict::Hold);
        assert_eq!(standing.tell(0, at(start, 0.0), true), Verdict::Keep);
        assert_eq!(standing.tell(0, start - Duration::from_secs(50), true), Verdict::Keep);
    }

    #[test]
    fn the_owner_holds_once_for_all_the_agents_and_drops_the_guard_after_the_tail() {
        let start = Instant::now();
        let trail = Trail::default();
        let mut awake = Awake::default();
        awake.tell(0, at(start, 0.0), true, &trail);
        assert!(!awake.holds());
        assert!(trail.moves().is_empty(), "nothing works: the door is not asked");
        awake.tell(2, at(start, 1.0), true, &trail);
        awake.tell(1, at(start, 2.0), true, &trail);
        assert!(awake.holds());
        assert_eq!(trail.moves(), [Move::Took], "one hold for two agents and for one");
        awake.tell(0, at(start, 3.0), true, &trail);
        awake.tell(0, at(start, 3.0 + 19.0), true, &trail);
        assert!(awake.holds(), "kept through the tail");
        assert_eq!(trail.moves(), [Move::Took]);
        awake.tell(0, at(start, 3.0 + 20.0), true, &trail);
        assert!(!awake.holds());
        assert_eq!(trail.moves(), [Move::Took, Move::LetGo], "the guard was dropped at the end of the tail");
        awake.tell(1, at(start, 40.0), true, &trail);
        assert_eq!(trail.moves(), [Move::Took, Move::LetGo, Move::Took], "the next work holds again");
    }

    #[test]
    fn a_flap_shorter_than_the_tail_never_drops_the_guard() {
        let start = Instant::now();
        let trail = Trail::default();
        let mut awake = Awake::default();
        awake.tell(1, at(start, 0.0), true, &trail);
        awake.tell(0, at(start, 5.0), true, &trail);
        awake.tell(0, at(start, 15.0), true, &trail);
        awake.tell(1, at(start, 16.0), true, &trail);
        awake.tell(1, at(start, 60.0), true, &trail);
        assert_eq!(trail.moves(), [Move::Took], "no drop and no second hold");
        assert!(awake.holds());
    }

    #[test]
    fn the_setting_turned_off_while_holding_drops_the_guard_at_once() {
        let start = Instant::now();
        let trail = Trail::default();
        let mut awake = Awake::default();
        awake.tell(2, at(start, 0.0), true, &trail);
        assert_eq!(trail.moves(), [Move::Took]);
        awake.tell(2, at(start, 1.0), false, &trail);
        assert!(!awake.holds());
        assert_eq!(trail.moves(), [Move::Took, Move::LetGo], "dropped in the same beat, with two agents at work");
        awake.tell(2, at(start, 2.0), false, &trail);
        assert_eq!(trail.moves(), [Move::Took, Move::LetGo], "off: the door is not asked");
    }

    #[test]
    fn closing_the_window_drops_the_guard_at_work_and_in_the_tail() {
        for tail in [false, true] {
            let start = Instant::now();
            let trail = Trail::default();
            let mut awake = Awake::default();
            awake.tell(1, at(start, 0.0), true, &trail);
            if tail {
                awake.tell(0, at(start, 1.0), true, &trail);
            }
            assert_eq!(trail.moves(), [Move::Took]);
            drop(awake);
            assert_eq!(trail.moves(), [Move::Took, Move::LetGo], "the owner went with the window and the guard with it (tail: {tail})");
        }
        let start = Instant::now();
        let trail = Trail::default();
        let mut awake = Awake::default();
        awake.tell(0, at(start, 0.0), true, &trail);
        drop(awake);
        assert!(trail.moves().is_empty(), "a window that held nothing lets go of nothing");
    }

    #[test]
    fn a_door_that_says_no_is_asked_once_for_the_work_and_leaves_nothing_held() {
        let start = Instant::now();
        let door = No::default();
        let mut awake = Awake::default();
        for second in 0..20 {
            awake.tell(1, at(start, f64::from(second)), true, &door);
        }
        assert_eq!(door.0.get(), 1, "asked once, not at every beat");
        assert!(!awake.holds());
        awake.tell(0, at(start, 20.0), true, &door);
        awake.tell(1, at(start, 21.0), true, &door);
        assert_eq!(door.0.get(), 2, "the next work asks again");
    }

    #[test]
    fn the_trail_keeps_only_its_latest_moves() {
        let trail = Trail::default();
        for _ in 0..KEPT {
            drop(trail.begin("a"));
        }
        let moves = trail.moves();
        assert_eq!(moves.len(), KEPT);
        assert_eq!(moves.last(), Some(&Move::LetGo), "the latest is kept");
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    //! The window's side: the beat of the window counts the agents at work, the setting of the config is read at every beat, and a
    //! window that closes lets the hold go. The door is the window's own `Trail`: nothing is ever held on the Mac that runs the test.

    use super::super::door_tests::{quiet_workspace, tab_of};
    use super::super::popover_kit::window;
    use super::*;
    use crate::config::{Config, KeepAwake};
    use crate::wire::{AgentState, PaneStatus};
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    fn status_of(state: AgentState) -> PaneStatus {
        PaneStatus {
            state,
            message: None,
            serial: 1,
            task: None,
            activity: None,
            agent: Some("Claude Code".to_string()),
            subagents: Vec::new(),
            session: None,
            doing: None,
        }
    }

    fn at(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    /// A window with two agents in two tabs (`claude` in pane 1 and `codex` in pane 2) and nothing at work.
    fn two_agents(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, gpui_kit::Entity<Workspace>) {
        window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[1], "one", window, cx);
            tab_of(&mut ws, &[2], "two", window, cx);
            for (id, program) in [(1, "claude"), (2, "codex")] {
                ws.panes[&id].terminal.update(cx, |term, _| term.process = Some(program.to_string()));
            }
            ws
        })
    }

    fn say(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>, pane: PaneId, state: Option<AgentState>) {
        cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone().update(cx, |term, _| term.status = state.map(status_of)));
    }

    fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &gpui_kit::Entity<Workspace>, keep_awake: KeepAwake) {
        cx.update_window(handle, |_, _, cx| {
            workspace.update(cx, |ws, cx| ws.apply_config(&Config { keep_awake, ..Config::default() }, cx))
        })
        .unwrap();
    }

    fn beat(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &gpui_kit::Entity<Workspace>, start: Instant, seconds: f64) {
        cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.keep_awake_at(at(start, seconds), cx))).unwrap();
    }

    fn moves(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>) -> Vec<Move> {
        workspace.read_with(cx, |ws, _| ws.awake.moves())
    }

    #[gpui_kit::test]
    fn the_window_holds_while_an_agent_works_and_lets_go_a_tail_after_the_last_one_stopped(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        beat(cx, handle, &workspace, start, 0.0);
        assert_eq!(moves(cx, &workspace), [], "nothing works: nothing is held");

        say(cx, &workspace, 1, Some(AgentState::Working));
        say(cx, &workspace, 2, Some(AgentState::Working));
        // What counts as at work is the fact that the rail's count is made of.
        let (mine, rail_says) = workspace.read_with(cx, |ws, cx| {
            let agents = ws.agents(cx);
            (agents.iter().filter(|agent| agent.look == rail::Look::Working).count(), rail::Tally::of(&ws.rail_agents(cx)).working)
        });
        assert_eq!((mine, rail_says), (2, 2), "two agents at work, as the rail counts them");
        beat(cx, handle, &workspace, start, 1.0);
        assert_eq!(moves(cx, &workspace), [Move::Took], "one hold for the two");
        assert!(workspace.read_with(cx, |ws, _| ws.awake.holds()));

        // One of them is done, the other works on.
        say(cx, &workspace, 1, Some(AgentState::Done));
        beat(cx, handle, &workspace, start, 2.0);
        assert_eq!(moves(cx, &workspace), [Move::Took], "one at work is enough to keep the hold");

        // The last one stops: the hold goes a tail after, and not before.
        say(cx, &workspace, 2, Some(AgentState::Done));
        beat(cx, handle, &workspace, start, 10.0);
        beat(cx, handle, &workspace, start, 10.0 + TAIL.as_secs_f64() - 0.5);
        assert_eq!(moves(cx, &workspace), [Move::Took], "the tail has not run out");
        beat(cx, handle, &workspace, start, 10.0 + TAIL.as_secs_f64());
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "the tail ran out");
        assert!(!workspace.read_with(cx, |ws, _| ws.awake.holds()));

        // The next work holds again.
        say(cx, &workspace, 2, Some(AgentState::Working));
        beat(cx, handle, &workspace, start, 40.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo, Move::Took]);
    }

    #[gpui_kit::test]
    fn an_agent_that_waits_for_the_person_or_failed_is_not_at_work_and_a_flap_keeps_the_one_hold(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Waiting));
        say(cx, &workspace, 2, Some(AgentState::Error));
        beat(cx, handle, &workspace, start, 0.0);
        assert_eq!(moves(cx, &workspace), [], "an ask and a failure are not work");

        say(cx, &workspace, 1, Some(AgentState::Working));
        beat(cx, handle, &workspace, start, 1.0);
        say(cx, &workspace, 1, Some(AgentState::Waiting));
        beat(cx, handle, &workspace, start, 5.0);
        say(cx, &workspace, 1, Some(AgentState::Working));
        beat(cx, handle, &workspace, start, 12.0);
        beat(cx, handle, &workspace, start, 60.0);
        assert_eq!(moves(cx, &workspace), [Move::Took], "a turn that stops for an ask and goes on is one hold, not a hold and a drop");
    }

    #[gpui_kit::test]
    fn with_the_setting_off_nothing_is_held_and_turning_it_off_lets_go_at_the_next_beat(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        say(cx, &workspace, 1, Some(AgentState::Working));
        for second in 0..5 {
            beat(cx, handle, &workspace, start, f64::from(second));
        }
        assert_eq!(moves(cx, &workspace), [], "off is the default, and an agent at work holds nothing");

        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        beat(cx, handle, &workspace, start, 6.0);
        assert_eq!(moves(cx, &workspace), [Move::Took]);

        choose(cx, handle, &workspace, KeepAwake::Off);
        beat(cx, handle, &workspace, start, 7.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "off lets go at once, with an agent still at work");
        beat(cx, handle, &workspace, start, 8.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "and stays off");
    }

    #[gpui_kit::test]
    fn an_agent_that_is_muted_on_the_rail_still_holds_the_mac_awake(cx: &mut TestAppContext) {
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Working));
        let key = workspace.read_with(cx, |ws, cx| ws.agents(cx).iter().find(|agent| agent.look == rail::Look::Working).map(|agent| agent.key.clone()));
        let key = key.expect("the agent at work");
        rail::set_muted(&key, true);
        let rail_says = workspace.read_with(cx, |ws, cx| rail::Tally::of(&ws.rail_agents(cx)).working);
        beat(cx, handle, &workspace, start, 0.0);
        rail::set_muted(&key, false);
        assert_eq!(rail_says, 0, "the rail leaves a muted agent out of its count of work");
        assert_eq!(moves(cx, &workspace), [Move::Took], "the work goes on and the Mac is held: muting is for the person's attention");
    }

    #[gpui_kit::test]
    fn closing_the_window_lets_the_hold_go(cx: &mut TestAppContext) {
        let (guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Working));
        beat(cx, handle, &workspace, start, 0.0);
        let trail = workspace.read_with(cx, |ws, _| ws.awake.trail.clone()).expect("a window of a test is given a trail");
        assert_eq!(trail.moves(), [Move::Took]);

        cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
        drop(workspace);
        // An entity whose last handle was dropped is released at the next update of the app, and the window is taken away with it.
        assert_eq!(cx.update(|cx| cx.windows().len()), 0, "the window is gone");
        cx.run_until_parked();
        assert_eq!(trail.moves(), [Move::Took, Move::LetGo], "the window went and the hold with it, with an agent still at work");
        drop(guard);
    }

    #[gpui_kit::test]
    fn a_low_battery_or_a_critical_heat_lets_the_hold_go_and_it_comes_back_by_itself_when_that_is_over(cx: &mut TestAppContext) {
        use crate::this_computer::power::{self, Battery, Reading};
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Working));
        beat(cx, handle, &workspace, start, 0.0);
        assert_eq!(moves(cx, &workspace), [Move::Took], "an agent at work on a desk computer holds");

        // The battery falls below 10 percent with the agent at work: the next beat lets go, and the beats after it do not ask again.
        let low = power::assume(Reading { battery: Battery::OnBattery, charge: Some(9) }, false);
        beat(cx, handle, &workspace, start, 1.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "9 percent on the battery lets go at once, with the agent still at work");
        for second in 2..6 {
            beat(cx, handle, &workspace, start, f64::from(second));
        }
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "and it is not held again while that lasts");

        // At 11 percent on the battery nothing is judged low, and the agent that still works holds again.
        drop(low);
        let eleven = power::assume(Reading { battery: Battery::OnBattery, charge: Some(11) }, false);
        beat(cx, handle, &workspace, start, 6.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo, Move::Took], "the setting is still on, so the hold comes back by itself");

        // A critical heat lets go on power as well, and a charger does nothing about it.
        drop(eleven);
        let hot = power::assume(Reading { battery: Battery::OnPower, charge: Some(100) }, true);
        beat(cx, handle, &workspace, start, 7.0);
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo, Move::Took, Move::LetGo], "critical heat lets go on power");
        drop(hot);
        beat(cx, handle, &workspace, start, 8.0);
        assert_eq!(moves(cx, &workspace).last(), Some(&Move::Took), "cooled, it is held again");

        // With the setting off a low battery is nothing to say or do, and nothing is held.
        choose(cx, handle, &workspace, KeepAwake::Off);
        let _low = power::assume(Reading { battery: Battery::OnBattery, charge: Some(1) }, true);
        beat(cx, handle, &workspace, start, 9.0);
        let before = moves(cx, &workspace).len();
        beat(cx, handle, &workspace, start, 10.0);
        assert_eq!(moves(cx, &workspace).len(), before, "off: the door is not asked");
        assert!(!workspace.read_with(cx, |ws, _| ws.awake.holds()));
    }

    #[gpui_kit::test]
    fn a_desk_computer_and_a_battery_that_is_not_known_are_never_let_go_of_whatever_the_charge_says(cx: &mut TestAppContext) {
        use crate::this_computer::power::{self, Battery, Reading};
        let (_guard, handle, workspace) = two_agents(cx);
        let start = Instant::now();
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Working));
        for (second, reading) in [Reading::DESK, Reading::UNKNOWN, Reading { battery: Battery::OnPower, charge: Some(2) }, Reading { battery: Battery::OnBattery, charge: None }].into_iter().enumerate() {
            let _computer = power::assume(reading, false);
            beat(cx, handle, &workspace, start, second as f64);
        }
        assert_eq!(moves(cx, &workspace), [Move::Took], "no desk, unknown, power or unread charge lets go: one hold, kept through every beat");
    }

    #[gpui_kit::test]
    fn the_own_beat_of_the_window_is_what_tells_the_hold(cx: &mut TestAppContext) {
        // The tests above tell the hold themselves (`keep_awake_at`), because `quiet_workspace` takes the window's own beat away. This one
        // gives the beat back, so that the one line of `look_for_quiet` that calls the hold is under a test as well.
        let (_guard, handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[1], "one", window, cx);
            ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("claude".to_string()));
            ws.start_listening(window, cx);
            ws
        });
        choose(cx, handle, &workspace, KeepAwake::WhileWorking);
        say(cx, &workspace, 1, Some(AgentState::Working));
        assert_eq!(moves(cx, &workspace), [], "nothing is told before the first beat");

        // A beat is a second at most (`start_listening`).
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        assert_eq!(moves(cx, &workspace), [Move::Took], "the first beat took the hold for the agent at work");
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        assert_eq!(moves(cx, &workspace), [Move::Took], "and the next one holds on, it does not take it again");

        choose(cx, handle, &workspace, KeepAwake::Off);
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        assert_eq!(moves(cx, &workspace), [Move::Took, Move::LetGo], "the beat after Off let go, with the agent still at work");
    }
}
