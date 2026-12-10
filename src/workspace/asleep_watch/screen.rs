//! When an agent on its own screen in a terminal pane may be let go of, and how it comes back (`g_asleep_terminal`).
//!
//! A Thread lets its agent go through its engine (`asleep.rs`). An agent on its own screen has no engine of the window's: it is a program in a shell, so what lets it go is what a person
//! does, typed at its prompt: the line that the agent's own documentation names for ending a session (`VendorSpec::exit_line`: `/exit`, `/quit`). What brings it back is what a restart of
//! the window types (`carry_on::decide`: the agent's resume line with the flags that were kept). Nothing is ever sent as a signal to a process of the agent: it ends itself, or it stays.
//!
//! The rule is cautious in one direction only. The line is typed only for an agent that FINISHED its turn (Done), has been quiet for the person's wait, tells a session of its own through its
//! hooks, has no helper at work and no ask open, was not typed to since it finished, and whose card names a line and a way back. It COUNTS only if the shell's prompt is back afterwards
//! (the server clears an agent's word when the shell is in front again); an agent that is still there after the wait was not let go of, and is not asked again until it says something new.
//! What `Stay` costs is the memory of one program; what a wrong exit costs is a job in the middle of a turn.
//!
//! This file is the rule and the stages; the window's look at its panes, and what it does at each stage, is `screen_driver.rs`.

use crate::wire::{AgentState, Request};
use std::time::Duration;

/// How long the shell has to come back after the line was typed. An agent saves its session and ends in a second or two, a slow one runs its end-of-session hooks first; one that is still there
/// after this did not take the line (it was at a question the status did not show, or the line is not one it knows), and is not asked again until it says something new (`Why::Tried`).
pub(super) const EXIT_WAIT: Duration = Duration::from_secs(45);

/// How long the tab must be in front, with the window in front of the person, before the agent that sleeps in it is brought back without a key: a tab that goes by on the way to another is not a wish
/// to talk to its agent. A key of the person's is at once.
pub(super) const IN_FRONT_FOR: Duration = Duration::from_secs(2);

/// How long the window waits for the agent's prompt after the line that brings it back was typed, before it hands the keys that were held to the shell anyway (the agent did not come up: the keys
/// are the person's, and the shell has them).
pub(super) const UP_WITHIN: Duration = Duration::from_secs(30);

/// How long the agent's screen must have stood once it showed (its word is there, or it drew), before the keys that were held go in: a prompt that is drawn is not yet one that reads.
pub(super) const UP_SETTLE: Duration = Duration::from_millis(1200);

/// What one pane is told to the rule. Every time is a number of the caller's own clock, never read here.
#[derive(Clone, Debug)]
pub(super) struct Facts {
    /// The setting (`Let idle tabs sleep`): how long an agent must have been quiet; `None` is Off.
    pub after: Option<Duration>,
    /// What the caller's clock says now.
    pub now: Duration,
    /// The last time anything happened in the pane that was not the agent's quiet: a word of its hooks, the person at the pane.
    pub quiet_since: Duration,
    /// The pane shows a program's own screen: no Thread, no view of the omp protocol.
    pub screen: bool,
    /// The pane is on this computer: the window types into its own server's shell and nothing is asked of another machine.
    pub local: bool,
    /// The pane runs the login shell that the agent was typed into: with a program in its place the end of the agent would be the end of the pane.
    pub shell_pane: bool,
    /// The agent's card names a line that ends it (`VendorSpec::exit_line`).
    pub exit_line: bool,
    /// The agent said it is done (its last word is Done).
    pub done: bool,
    /// The agent's hooks told a session of its own: the way back is by it.
    pub session: bool,
    /// A helper of the agent is at work.
    pub helpers: bool,
    /// The agent asks the person something, or waits for a permission.
    pub asking: bool,
    /// The person typed in the pane since the agent last said it was done.
    pub typed: bool,
    /// The window is in front and this pane has the keyboard: the person is here.
    pub in_front: bool,
    /// The agent was asked to go and did not, or nothing was found to bring it back by, and it has said nothing new since.
    pub tried: bool,
    /// A program that the agent started (not an agent) still runs under the pane's shell.
    pub runs_something: bool,
    /// The window holds what brings the agent back: its resume line and a session that is on the agent's disk (`carry_on::decide` says Screen).
    pub way_back: bool,
}

/// What the rule says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Sleep,
    Stay(Why),
}

/// Why an agent on its screen stays awake. Each is one test (`every_reason_to_stay_has_a_test`), and `ALL` is the list that test walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The setting is Off.
    Off,
    /// The pane shows a Thread or the view of the omp protocol: not a screen of a program's own.
    NotAScreen,
    /// The pane is on another computer.
    Elsewhere,
    /// A program stands in the place of the pane's shell.
    NoShell,
    /// The card of the agent names no line that ends it (the agent's documentation has none, or none was found).
    NoExitLine,
    /// The agent is at work, waits, failed or has said nothing: it is not Done.
    NotDone,
    /// No hook told a session of the agent's own.
    NoSession,
    /// A helper of the agent is at work.
    Helpers,
    /// The agent asks the person something.
    Asking,
    /// The person typed in the pane since the agent last finished.
    Typed,
    /// The window is in front and this pane has the keyboard.
    InFront,
    /// Not quiet for long enough yet.
    NotQuietYet,
    /// It was asked to go and did not, or nothing was found to bring it back by, and it has said nothing new since.
    Tried,
    /// A program the agent started still runs.
    RunsSomething,
    /// What would bring the agent back is not in hand: no resume line, no session on disk, or the program is not installed.
    NoWayBack,
}

impl Why {
    /// Every reason, for the test that each has its own.
    #[cfg(test)]
    pub(super) const ALL: [Why; 15] = [
        Why::Off,
        Why::NotAScreen,
        Why::Elsewhere,
        Why::NoShell,
        Why::NoExitLine,
        Why::NotDone,
        Why::NoSession,
        Why::Helpers,
        Why::Asking,
        Why::Typed,
        Why::InFront,
        Why::NotQuietYet,
        Why::Tried,
        Why::RunsSomething,
        Why::NoWayBack,
    ];
}

/// Whether the agent on the screen of one pane may be let go of now, and if not, the first reason. The order is the order of what is cheapest to know and what a person would name first: the setting,
/// whether the pane is one that can sleep at all, whether the agent is finished, whether it may be asked, whether the person is here, how long it has been quiet, and last what costs a look at
/// the machine.
pub(super) fn decide(facts: &Facts) -> Verdict {
    let stay = Verdict::Stay;
    let Some(wait) = facts.after else {
        return stay(Why::Off);
    };
    if !facts.screen {
        return stay(Why::NotAScreen);
    }
    if !facts.local {
        return stay(Why::Elsewhere);
    }
    if !facts.shell_pane {
        return stay(Why::NoShell);
    }
    if !facts.exit_line {
        return stay(Why::NoExitLine);
    }
    if !facts.done {
        return stay(Why::NotDone);
    }
    if !facts.session {
        return stay(Why::NoSession);
    }
    if facts.helpers {
        return stay(Why::Helpers);
    }
    if facts.asking {
        return stay(Why::Asking);
    }
    if facts.typed {
        return stay(Why::Typed);
    }
    if facts.in_front {
        return stay(Why::InFront);
    }
    if facts.now.saturating_sub(facts.quiet_since) < wait {
        return stay(Why::NotQuietYet);
    }
    if facts.tried {
        return stay(Why::Tried);
    }
    if facts.runs_something {
        return stay(Why::RunsSomething);
    }
    if !facts.way_back {
        return stay(Why::NoWayBack);
    }
    Verdict::Sleep
}

/// Whether the person typed in the pane since the agent last said it finished: the last key is no older than the word. A pane that was typed in whose word has no age (it came from a layout, not
/// from a hook that was heard) counts as typed, since it is not known which was first.
pub(super) fn typed_since_done(typed_ago: Option<Duration>, done_ago: Option<Duration>) -> bool {
    match (typed_ago, done_ago) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(typed), Some(done)) => typed <= done,
    }
}

/// The request that types the agent's own line for ending a session at its prompt, as a person types it: `from` is nobody's, so the server's guard that keeps a hand from a pane that waits for the
/// person, or that a person typed in lately, stands for it as for a person's own hand (`Server::gate_input`); nothing is held for later and nothing is forced.
pub(super) fn exit_request(pane: u32, line: &str) -> Request {
    Request::Say { pane, text: line.to_string(), enter: true, from: None, when_idle: false, force: false }
}

/// How far along one pane is. Only `Awake` can be let go of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// The agent is up, or the pane has none, as it always was.
    Awake,
    /// The agent's own line was typed (at the window's `typed_at`) and the shell is not back yet.
    Exiting { typed_at: Duration },
    /// The agent is gone and the shell is at its prompt. What is typed in the pane is kept (`Terminal::hold_typing_for_wake`); the tab having been in front since `in_front_since` brings the agent back.
    Asleep { in_front_since: Option<Duration> },
    /// The line that brings the agent back was typed (at `typed_at`; the pane had said `told` words before it): the keys that were held go in once the agent's screen is up (`seen_at`).
    Waking { typed_at: Duration, seen_at: Option<Duration>, told: u64 },
}

impl Stage {
    /// Whether the window holds the record that brings the agent back for this stage (`Workspace::pending_carry_on`).
    pub(super) fn keeps_a_record(self) -> bool {
        !matches!(self, Stage::Awake)
    }

    /// Whether the pane holds a person's typing for the agent that comes back (`Terminal::hold_typing_for_wake`): while it sleeps, and until its prompt is up.
    pub(super) fn holds_the_keys(self) -> bool {
        matches!(self, Stage::Asleep { .. } | Stage::Waking { .. })
    }

    /// Whether the agent was told to come back and its screen is waited for: the one stage that asks whether the program has drawn (`while_waking`).
    pub(super) fn is_waking(self) -> bool {
        matches!(self, Stage::Waking { .. })
    }
}

/// What the window keeps of one pane while it looks at the agent on its screen.
#[derive(Clone, Debug)]
pub(super) struct Screen {
    pub stage: Stage,
    /// The last time anything happened in the pane that restarts the quiet (a word of the agent's, the person at the pane, the agent that did not go).
    pub quiet_since: Duration,
    /// How many words of the agent's the pane had told at the last look: a new one is something that happened.
    pub told: u64,
    /// The `told` at which the agent was asked to go and did not, or at which nothing was found to bring it back by (the disk is the dearest look): not looked at again until the agent says
    /// something new.
    pub tried: Option<u64>,
}

impl Screen {
    pub(super) fn new(now: Duration, told: u64) -> Screen {
        Screen { stage: Stage::Awake, quiet_since: now, told, tried: None }
    }
}

/// What the window sees of one pane at a look, as numbers and yes or no: the pane's terminal read once.
#[derive(Clone, Debug, Default)]
pub(super) struct Seen {
    /// How many words of the agent's the pane has told since it was made.
    pub told: u64,
    /// The pane's program ended, or its connection is lost.
    pub exited: bool,
    /// The pane shows a program's own screen (no Thread, no omp view).
    pub screen: bool,
    /// The pane runs the login shell, not a program in its place.
    pub shell_pane: bool,
    /// The state the agent said it is in, none when it says nothing.
    pub state: Option<AgentState>,
    /// The agent's hooks told a session id that is one.
    pub session: bool,
    /// A helper of the agent is at work.
    pub helpers: bool,
    /// The agent asks the person something.
    pub asking: bool,
    /// The person typed since the agent last said it was done.
    pub typed: bool,
    /// The program in front is a shell and the agent says nothing: the shell is back.
    pub shell_back: bool,
    /// The program in front is not a shell: an agent (or something else) is up.
    pub program_up: bool,
    /// The pane has drawn since its program began.
    pub drew: bool,
    /// A person typed since typing was held for a wake: the first key.
    pub keys_waiting: bool,
    /// Typing is held in the pane for a wake (`Terminal::hold_typing_for_wake`), with keys kept or none yet.
    pub holding: bool,
}

/// Typing is held in a pane that no stage of this window holds it for: the pane came here from a window where its agent slept, or what kept the agent's record was dropped. Nobody brings an
/// agent back there, so the keys are the shell's.
pub(super) fn stale_hold(stage: Stage, seen: &Seen) -> bool {
    seen.holding && !stage.holds_the_keys()
}

/// What a look at a pane whose agent was asked to go finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Left {
    /// The shell is back: the agent is gone.
    Slept,
    /// The agent is there still, at work again or past the wait: it did not take the line.
    Stayed,
    /// Not yet.
    Waiting,
    /// The pane ended.
    Gone,
}

/// What a look at a pane whose agent was asked to go (at `typed_at`) finds. The shell's prompt being back is the only thing that counts as gone, and the only thing that ends the wait early: an
/// agent that says it is at work after the line may be on its way out (its hooks run), so only the end of `EXIT_WAIT` says that it stayed.
pub(super) fn after_exit(typed_at: Duration, now: Duration, seen: &Seen) -> Left {
    if seen.exited {
        return Left::Gone;
    }
    if seen.shell_back {
        return Left::Slept;
    }
    if now.saturating_sub(typed_at) >= EXIT_WAIT {
        return Left::Stayed;
    }
    Left::Waiting
}

/// What a look at a pane whose agent sleeps finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Come {
    /// Nothing to do.
    Stay,
    /// The person is at the pane: bring the agent back.
    Wake,
    /// Something else is running in the shell, or the agent is back by someone's hand: the record is not ours to use any more.
    Taken,
    /// The pane ended.
    Gone,
}

/// What a look at a pane whose agent sleeps finds: `in_front_for` is how long the tab has been in front with the window in front of the person, none when it is not.
pub(super) fn while_asleep(in_front_for: Option<Duration>, seen: &Seen) -> Come {
    if seen.exited {
        return Come::Gone;
    }
    if seen.program_up || seen.state.is_some() {
        return Come::Taken;
    }
    if seen.keys_waiting || in_front_for.is_some_and(|stood| stood >= IN_FRONT_FOR) {
        return Come::Wake;
    }
    Come::Stay
}

/// What a look at a pane whose agent was told to come back finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Up {
    Waiting,
    /// The agent's screen is up, or the wait for it is over: the keys that were held go in.
    Release,
}

/// What a look at a pane whose agent was told to come back (at `typed_at`, with `told` words said before) finds: the agent's screen is up when a program is in front and it has said a word
/// of its own or drawn, and has stood for `UP_SETTLE` since the first look that saw it (`seen_at`). Whatever else, the keys are the shell's after `UP_WITHIN`.
pub(super) fn while_waking(typed_at: Duration, seen_at: Option<Duration>, told: u64, now: Duration, seen: &Seen) -> Up {
    if seen.exited || now.saturating_sub(typed_at) >= UP_WITHIN {
        return Up::Release;
    }
    let Some(first) = seen_at else {
        return Up::Waiting;
    };
    let spoke = seen.state.is_some() && seen.told != told;
    if (spoke || seen.drew) && now.saturating_sub(first) >= UP_SETTLE {
        return Up::Release;
    }
    Up::Waiting
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// An agent that every reason lets go of: Done, quiet for an hour, its way back in hand, the person away.
    fn sleepy() -> Facts {
        Facts {
            after: Some(secs(1800)),
            now: secs(7200),
            quiet_since: secs(3000),
            screen: true,
            local: true,
            shell_pane: true,
            exit_line: true,
            done: true,
            session: true,
            helpers: false,
            asking: false,
            typed: false,
            in_front: false,
            tried: false,
            runs_something: false,
            way_back: true,
        }
    }

    /// `sleepy`, with the one fact that makes `why` the reason to stay.
    fn because(why: Why) -> Facts {
        let mut facts = sleepy();
        match why {
            Why::Off => facts.after = None,
            Why::NotAScreen => facts.screen = false,
            Why::Elsewhere => facts.local = false,
            Why::NoShell => facts.shell_pane = false,
            Why::NoExitLine => facts.exit_line = false,
            Why::NotDone => facts.done = false,
            Why::NoSession => facts.session = false,
            Why::Helpers => facts.helpers = true,
            Why::Asking => facts.asking = true,
            Why::Typed => facts.typed = true,
            Why::InFront => facts.in_front = true,
            Why::NotQuietYet => facts.quiet_since = secs(7200 - 1799),
            Why::Tried => facts.tried = true,
            Why::RunsSomething => facts.runs_something = true,
            Why::NoWayBack => facts.way_back = false,
        }
        facts
    }

    #[test]
    fn a_finished_quiet_agent_with_a_way_back_is_let_go_of() {
        assert_eq!(decide(&sleepy()), Verdict::Sleep);
    }

    #[test]
    fn every_reason_to_stay_has_a_test() {
        for why in Why::ALL {
            assert_eq!(decide(&because(why)), Verdict::Stay(why), "{why:?} alone keeps the agent awake");
        }
    }

    #[test]
    fn one_wait_less_than_the_setting_is_not_quiet_and_the_whole_wait_is() {
        let mut facts = sleepy();
        facts.quiet_since = facts.now - secs(1799);
        assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet));
        facts.quiet_since = facts.now - secs(1800);
        assert_eq!(decide(&facts), Verdict::Sleep, "the whole wait is enough");
    }

    #[test]
    fn the_first_reason_in_the_order_is_the_one_that_is_told() {
        let mut facts = sleepy();
        facts.done = false;
        facts.typed = true;
        facts.in_front = true;
        assert_eq!(decide(&facts), Verdict::Stay(Why::NotDone), "what is cheapest to know comes first");
        facts.after = None;
        assert_eq!(decide(&facts), Verdict::Stay(Why::Off), "Off before everything");
    }

    #[test]
    fn typing_after_the_done_is_typing_since_it_and_typing_before_it_is_not() {
        let ago = |n: u64| Some(secs(n));
        assert!(!typed_since_done(None, ago(10)), "nobody typed");
        assert!(!typed_since_done(None, None));
        assert!(!typed_since_done(ago(60), ago(10)), "the last key is older than the Done");
        assert!(typed_since_done(ago(5), ago(10)), "the last key is newer");
        assert!(typed_since_done(ago(10), ago(10)), "at the same moment it is not known which was first, so it counts");
        assert!(typed_since_done(ago(5), None), "a word with no age is not older than a key");
    }

    #[test]
    fn the_exit_line_is_typed_as_a_person_does_with_nothing_forced_and_nothing_held() {
        assert_eq!(
            exit_request(7, "/exit"),
            Request::Say { pane: 7, text: "/exit".into(), enter: true, from: None, when_idle: false, force: false }
        );
    }

    fn seen_shell() -> Seen {
        Seen { screen: true, shell_pane: true, shell_back: true, ..Seen::default() }
    }

    fn seen_agent(state: AgentState, told: u64) -> Seen {
        Seen { screen: true, shell_pane: true, state: Some(state), program_up: true, told, ..Seen::default() }
    }

    #[test]
    fn the_shell_back_is_the_only_thing_that_counts_as_gone() {
        assert_eq!(after_exit(secs(10), secs(11), &seen_shell()), Left::Slept);
        assert_eq!(after_exit(secs(10), secs(11), &seen_agent(AgentState::Done, 3)), Left::Waiting, "a Done agent that is still there is not gone yet");
        assert_eq!(after_exit(secs(10), secs(10) + EXIT_WAIT, &seen_agent(AgentState::Done, 3)), Left::Stayed, "past the wait it did not take the line");
        assert_eq!(after_exit(secs(10), secs(11), &seen_agent(AgentState::Working, 4)), Left::Waiting, "an agent that is at work may be on its way out: the wait goes on");
        assert_eq!(after_exit(secs(10), secs(10) + EXIT_WAIT, &seen_agent(AgentState::Working, 4)), Left::Stayed, "at work still when the wait is over");
        let ended = Seen { exited: true, ..seen_shell() };
        assert_eq!(after_exit(secs(10), secs(11), &ended), Left::Gone);
    }

    #[test]
    fn a_pane_that_sleeps_wakes_at_a_key_or_after_the_tab_stood_in_front() {
        assert_eq!(while_asleep(None, &seen_shell()), Come::Stay);
        assert_eq!(while_asleep(Some(IN_FRONT_FOR - Duration::from_millis(1)), &seen_shell()), Come::Stay, "a tab that goes by is not a wish");
        assert_eq!(while_asleep(Some(IN_FRONT_FOR), &seen_shell()), Come::Wake);
        let keyed = Seen { keys_waiting: true, ..seen_shell() };
        assert_eq!(while_asleep(None, &keyed), Come::Wake, "the first key is at once");
    }

    #[test]
    fn a_pane_whose_shell_got_a_program_or_an_agent_is_not_ours_to_wake() {
        assert_eq!(while_asleep(Some(secs(60)), &seen_agent(AgentState::Working, 5)), Come::Taken);
        let running = Seen { program_up: true, shell_back: false, ..Seen::default() };
        assert_eq!(while_asleep(Some(secs(60)), &running), Come::Taken, "a program in front is the person's own");
        let ended = Seen { exited: true, ..seen_shell() };
        assert_eq!(while_asleep(None, &ended), Come::Gone);
    }

    #[test]
    fn the_keys_that_were_held_go_in_when_the_agents_screen_has_stood_or_the_wait_is_over() {
        let first = secs(100);
        let said = seen_agent(AgentState::Done, 9);
        assert_eq!(while_waking(secs(99), None, 8, secs(100), &said), Up::Waiting, "not seen yet: wait");
        assert_eq!(while_waking(secs(99), Some(first), 8, first + Duration::from_millis(500), &said), Up::Waiting, "a screen that just showed is not a prompt that reads");
        assert_eq!(while_waking(secs(99), Some(first), 8, first + UP_SETTLE, &said), Up::Release, "its word is new and it has stood");
        let old_word = seen_agent(AgentState::Done, 8);
        assert_eq!(while_waking(secs(99), Some(first), 8, first + UP_SETTLE, &old_word), Up::Waiting, "a word that was there before the line is no sign");
        let drawn = Seen { drew: true, ..old_word };
        assert_eq!(while_waking(secs(99), Some(first), 8, first + UP_SETTLE, &drawn), Up::Release, "a screen that drew has stood");
        assert_eq!(while_waking(secs(99), None, 8, secs(99) + UP_WITHIN, &Seen::default()), Up::Release, "the wait is over: the keys are the shell's");
        let ended = Seen { exited: true, ..Seen::default() };
        assert_eq!(while_waking(secs(99), None, 8, secs(100), &ended), Up::Release);
    }

    #[test]
    fn only_a_pane_that_is_awake_keeps_no_record() {
        assert!(!Stage::Awake.keeps_a_record());
        assert!(Stage::Exiting { typed_at: secs(1) }.keeps_a_record());
        assert!(Stage::Asleep { in_front_since: None }.keeps_a_record());
        assert!(Stage::Waking { typed_at: secs(1), seen_at: None, told: 0 }.keeps_a_record());
    }

    #[test]
    fn typing_is_held_for_a_pane_that_sleeps_or_wakes_and_is_stale_in_any_other_stage() {
        let held = Seen { holding: true, ..Seen::default() };
        for stage in [Stage::Awake, Stage::Exiting { typed_at: secs(1) }] {
            assert!(stale_hold(stage, &held), "{stage:?}: no stage here holds the keys");
            assert!(!stale_hold(stage, &Seen::default()), "{stage:?}: nothing held, nothing stale");
        }
        for stage in [Stage::Asleep { in_front_since: None }, Stage::Waking { typed_at: secs(1), seen_at: None, told: 0 }] {
            assert!(!stale_hold(stage, &held), "{stage:?}: the keys are held for the agent that comes back");
        }
    }
}
