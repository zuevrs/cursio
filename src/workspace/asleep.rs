//! When a Thread may let its agent go (`g_asleep`, `build54_idle_thread_asleep`).
//!
//! A Thread that has been quiet for hours still holds its agent's process (a Node or Rust program, often hundreds of megabytes) and its
//! connection. This is the whole rule that says when it need not: one pure function of the facts of one Thread, `decide`, which answers
//! `Sleep` or `Stay` with the reason. It reads no clock, no window and no process: the caller says what it is told by the engine and by
//! the pane, and the time as a number of its own clock (`widgets::clock_elapsed()` in the window, so a test or a script moves it with
//! `advance_clock` and `tick` and never waits for the wall). That is what lets every reason to stay have its own test.
//!
//! The rule is CAUTIOUS in one direction only. An agent that was let go of and cannot come back with what was said in its session is a
//! Thread that lost its memory in the middle of a job, so a Thread sleeps only when it is certain to come back: the card of the agent says
//! it goes back by `session/load` or `session/resume` (`vendors::wake`, a fact that a recorded handshake or a shipped path stands behind),
//! AND the engine said that this very agent did claim it when it started, AND the window knows the session's id and a turn has finished
//! in it (a session that never heard a message may not exist on the agent's disk yet). Anything that is not known is a reason to stay.
//! What `Stay` costs is a few hundred megabytes; what a wrong `Sleep` costs is a Thread's context.
//!
//! Three things shorten or skip the wait, and none of them lifts a reason to stay. More agents awake, idle and out of front than the window keeps
//! (`crowd`) go after the shortest wait, the longest quiet first; a helper that finished, whose report is told and whose tab was seen, goes after the
//! same; and the person's own `Sleep` has no wait and does not mind that the tab is in front. Everything that is about the Thread itself (a turn, a
//! question, a queued message, a command that runs, a draft that was touched, an agent that may not come back) holds in all three, and the
//! person is told which holds (`Why::not_now`). Off turns off the first two and the time; the person's own `Sleep` still works.
//!
//! Where the facts come from, and what ends the quiet time, is the window's (`asleep_watch.rs`); the other half of the feature, what the
//! engine does at `Sleep` and at the wake, is `acp/engine/asleep.rs`.

use crate::memory::pressure::SHORTEST_QUIET;
use crate::vendors::wake::{self, Wake};
use std::time::Duration;

/// The shortest wait: where a Thread has a second reason to go (many are idle, or it is a helper that finished), a wait that is longer than this is this, and one that is shorter is kept.
/// It is the quiet that the system's last word of trouble asks (`memory::pressure`), so that there is one shortest wait.
pub(super) const SHORTEST_WAIT: Duration = SHORTEST_QUIET;

/// No Thread sleeps in the first minute after it was woken, whatever the setting says: a wake that costs more than it saves is a
/// Thread that flaps (`Why::JustWoke`).
pub(super) const WOKE_GRACE: Duration = Duration::from_secs(60);

/// How long the window waits before it asks again when the engine did not let the agent go (it was busy for a moment that the window could
/// not see, or the agent could not come back after all): one request a minute at the most, never one a tick (`Why::JustAsked`).
pub(super) const ASK_AGAIN: Duration = Duration::from_secs(60);

/// How far along the Thread is, as the window knows it from what the engine told. Only `Up` can sleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// The agent is up and waits to be talked to (or is at work: that is `Facts::working`).
    Up,
    /// The agent is starting or loading a session; there is no Thread to let go of yet, and one that is being woken is this too.
    Starting,
    /// The agent's sign-in goes on at the screen of the pane.
    SigningIn,
    /// The agent ended (or failed to start): the Thread is read-only and has no agent to let go of.
    Over,
}

/// What one Thread is told to the rule. Every time is a number of the caller's own clock, never read here.
#[derive(Clone, Debug)]
pub(super) struct Facts {
    /// The setting (`Let idle tabs sleep`): how long a Thread must have been quiet; `None` is Off, which is today's behaviour exactly.
    pub after: Option<Duration>,
    /// What the caller's clock says now.
    pub now: Duration,
    /// The last time the Thread did, or was given, anything: a turn that began or ended, a tool, a message, an ask, a change in its queue.
    pub quiet_since: Duration,
    /// The last time the person touched the pane's draft (a key, a pasted file, a word cut), none when it was never touched.
    pub draft_touched: Option<Duration>,
    /// When the agent was last brought back from sleep, none when it never slept.
    pub woke_at: Option<Duration>,
    /// When the window last asked the engine to let the agent go, none when it never has since the Thread began or last woke.
    pub asked_at: Option<Duration>,
    /// What the agent's card says of how it comes back (`vendors::wake`); `NOT_KNOWN` where no card was found.
    pub card: Wake,
    /// Whether the engine said, when the agent started, that it can go back to a session (`loadSession` or `sessionCapabilities.resume`).
    pub engine_can: bool,
    pub stage: Stage,
    /// A turn is running.
    pub working: bool,
    /// The agent asks the person something (a permission, a plan, a question) and waits.
    pub asking: bool,
    /// How many messages wait in the queue (said while a turn ran).
    pub queued: usize,
    /// Something that the agent started still runs: a tool that has not ended, a helper at work, a program in the pane's process list.
    pub runs_something: bool,
    /// The session's id is known: the way back is by it.
    pub session_known: bool,
    /// A turn has finished in this session (it has something to go back to on the agent's own disk).
    pub said_something: bool,
    /// The agent is already let go of.
    pub asleep: bool,
    /// The window is in front and this pane has the keyboard: the person is here.
    pub in_front: bool,
    /// The person asked for this Thread to sleep (the line of the pane's menu, `Sleep` or `Sleep idle tabs` of the palette): there is no wait, and the person being in front is no reason.
    /// Every reason that is about the Thread itself is one still, and Off does not stand in the way of a word of the person's.
    pub person_asked: bool,
    /// The Thread is one of the longest quiet of more agents than the window keeps awake, idle and out of front (`crowd`): it goes after `SHORTEST_WAIT`.
    pub crowded: bool,
    /// The Thread is a helper that finished: it said so, its report is told, and its tab was seen. It goes after `SHORTEST_WAIT`.
    pub finished_helper: bool,
}

/// What the rule says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Sleep,
    Stay(Why),
}

/// Why a Thread stays awake. Each is one test (`every_reason_to_stay_has_a_test`), and `ALL` is the list that test walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The setting is Off.
    Off,
    /// Already asleep.
    Asleep,
    /// The agent is starting or loading, or is being woken.
    Starting,
    /// The agent's sign-in is going on.
    SigningIn,
    /// The agent ended or never started.
    Over,
    /// A turn is running.
    Working,
    /// The agent waits for an answer of the person's.
    Asking,
    /// A message waits in the queue.
    Queued,
    /// A tool, a helper or a program that the agent started still runs.
    RunsSomething,
    /// The window has no session id to go back by.
    NoSession,
    /// No turn has finished: the session may not be on the agent's disk yet.
    NothingSaid,
    /// The agent's card says it does not come back with certainty (or there is no card).
    CardSaysNever,
    /// The agent did not say, at its start, that it can go back to a session.
    EngineCannot,
    /// It was woken less than `WOKE_GRACE` ago.
    JustWoke,
    /// The window asked the engine less than `ASK_AGAIN` ago and the agent is still up.
    JustAsked,
    /// The window is in front and this pane has the keyboard.
    InFront,
    /// The person touched the pane's draft within the quiet time.
    DraftTouched,
    /// Not quiet for long enough yet.
    NotQuietYet,
}

impl Why {
    /// Every reason, for the test that each has its own.
    #[cfg(test)]
    pub(super) const ALL: [Why; 18] = [
        Why::Off,
        Why::Asleep,
        Why::Starting,
        Why::SigningIn,
        Why::Over,
        Why::Working,
        Why::Asking,
        Why::Queued,
        Why::RunsSomething,
        Why::NoSession,
        Why::NothingSaid,
        Why::CardSaysNever,
        Why::EngineCannot,
        Why::JustWoke,
        Why::JustAsked,
        Why::InFront,
        Why::DraftTouched,
        Why::NotQuietYet,
    ];
}

impl Why {
    /// The line that tells the person why their Sleep was not done: the reason that holds, in one line of their own words. The four that wait on time or on the person's being in front, and Off,
    /// cannot hold for a word of theirs (`decide` skips them), and say only `Not now`.
    pub(super) fn not_now(self) -> &'static str {
        match self {
            Why::Off | Why::JustWoke | Why::JustAsked | Why::InFront | Why::NotQuietYet => tr!("Not now"),
            Why::Asleep => tr!("It is asleep already"),
            Why::Starting => tr!("Not now: it is starting"),
            Why::SigningIn => tr!("Not now: it is signing in"),
            Why::Over => tr!("Its agent has ended: there is nothing to put to sleep"),
            Why::Working => tr!("Not now: it is working"),
            Why::Asking => tr!("Not now: it waits for your answer"),
            Why::Queued => tr!("Not now: a message waits in its queue"),
            Why::RunsSomething => tr!("Not now: something it started is still running"),
            Why::NoSession => tr!("It cannot sleep: it has no session to come back to"),
            Why::NothingSaid => tr!("Not now: nothing has been said in it yet"),
            Why::CardSaysNever => tr!("It cannot sleep: its agent may not come back with what was said"),
            Why::EngineCannot => tr!("It cannot sleep: its agent did not say that it comes back"),
            Why::DraftTouched => tr!("Not now: you are writing in it"),
        }
    }
}

impl Cause {
    /// What the chip of a Thread that sleeps says of what put it to sleep, with what wakes it: the second line of its tip, under the one that says what the chip is (`pane_view`).
    pub(super) fn words(self) -> &'static str {
        match self {
            Cause::Quiet => tr!("It had been quiet for as long as Settings says. Your next message wakes it."),
            Cause::Crowd => tr!("Many were idle, and it had been quiet the longest. Your next message wakes it."),
            Cause::Helper => tr!("It is a worker that finished and was read. Your next message wakes it."),
            Cause::Person => tr!("You put it to sleep. Your next message wakes it."),
            Cause::Memory => tr!("The computer was short of memory. Your next message wakes it."),
        }
    }
}

/// What the card of the agent in a Thread says of how it comes back, found as the Thread's own chips find their card: by the pane's
/// command (`cursio acp ... -- AGENT`, as `Terminal::chat_command` keeps it) and by the name the agent gave itself. An agent that no card
/// is found for is `NOT_KNOWN`, which never sleeps.
pub(super) fn card_of(command: Option<&str>, who: &str) -> Wake {
    let program: Vec<String> =
        command.and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    crate::vendors::acp_vendor(&program, who, false).map_or(wake::NOT_KNOWN, |card| card.wake)
}

/// Whether the Thread may let its agent go now, and if not, the first reason. The order is the order of what is cheapest to know and
/// what a person would name first: the setting, whether there is an agent to let go of, whether it is busy, whether it is CERTAIN to come
/// back, whether the person is here, and last how long it has been quiet.
pub(super) fn decide(facts: &Facts) -> Verdict {
    let stay = Verdict::Stay;
    // How long it must have been quiet: no time for the person's own Sleep, the shortest wait where a second reason (many are idle, a helper that finished) shortens the setting, and the
    // setting itself otherwise. Off does nothing by itself, but it does not stand in the way of a word of the person's.
    let wait = match (facts.person_asked, facts.after) {
        (true, _) => Duration::ZERO,
        (false, None) => return stay(Why::Off),
        (false, Some(after)) if facts.crowded || facts.finished_helper => after.min(SHORTEST_WAIT),
        (false, Some(after)) => after,
    };
    if facts.asleep {
        return stay(Why::Asleep);
    }
    match facts.stage {
        Stage::Up => {}
        Stage::Starting => return stay(Why::Starting),
        Stage::SigningIn => return stay(Why::SigningIn),
        Stage::Over => return stay(Why::Over),
    }
    if facts.working {
        return stay(Why::Working);
    }
    if facts.asking {
        return stay(Why::Asking);
    }
    if facts.queued > 0 {
        return stay(Why::Queued);
    }
    if facts.runs_something {
        return stay(Why::RunsSomething);
    }
    if !facts.session_known {
        return stay(Why::NoSession);
    }
    if !facts.said_something {
        return stay(Why::NothingSaid);
    }
    if !facts.card.comes_back() {
        return stay(Why::CardSaysNever);
    }
    if !facts.engine_can {
        return stay(Why::EngineCannot);
    }
    // What the person asks for is theirs to ask for again, at their own pace, and in front of them.
    if !facts.person_asked {
        if facts.woke_at.is_some_and(|woke| facts.now.saturating_sub(woke) < WOKE_GRACE) {
            return stay(Why::JustWoke);
        }
        if facts.asked_at.is_some_and(|asked| facts.now.saturating_sub(asked) < ASK_AGAIN) {
            return stay(Why::JustAsked);
        }
        if facts.in_front {
            return stay(Why::InFront);
        }
    }
    // A draft that was touched is a person who writes in it: for the rule's own look, within the wait; for the person's Sleep, which has no wait, within the shortest.
    let draft_wait = if facts.person_asked { SHORTEST_WAIT } else { wait };
    if facts.draft_touched.is_some_and(|touched| facts.now.saturating_sub(touched) < draft_wait) {
        return stay(Why::DraftTouched);
    }
    if facts.now.saturating_sub(facts.quiet_since) < wait {
        return stay(Why::NotQuietYet);
    }
    Verdict::Sleep
}

/// What put a Thread to sleep: the chip of the Thread says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    /// It had been quiet for as long as the setting says.
    Quiet,
    /// More agents stood awake and idle than the window keeps, and it had been quiet the longest.
    Crowd,
    /// It is a helper that finished and was read.
    Helper,
    /// The person asked.
    Person,
    /// The system said it was short of memory (`memory::pressure`).
    Memory,
}

/// What put the Thread to sleep that `decide` let go of, given `setting`, the wait that the person set (none is Off). The person's word first; then the time alone, if it had been enough; and
/// then what shortened the wait, a finished helper before a crowd, and the system's word where neither did.
pub(super) fn cause(facts: &Facts, setting: Option<Duration>) -> Cause {
    if facts.person_asked {
        return Cause::Person;
    }
    let quiet = facts.now.saturating_sub(facts.quiet_since);
    if setting.is_some_and(|wait| quiet >= wait) {
        Cause::Quiet
    } else if facts.finished_helper {
        Cause::Helper
    } else if facts.crowded {
        Cause::Crowd
    } else {
        Cause::Memory
    }
}

/// Whether the Thread is one of the agents that stand awake, idle and out of front (`crowd`): it is up, nothing of it is at work or waits, and the person is not at it.
pub(super) fn counts_as_idle(facts: &Facts) -> bool {
    !facts.asleep
        && facts.stage == Stage::Up
        && !facts.working
        && !facts.asking
        && facts.queued == 0
        && !facts.runs_something
        && !facts.in_front
}

/// Whether nothing but the time is in the way of the Thread's sleep: the rule would let it go if it had been quiet for long enough and the person were not in front.
pub(super) fn could_go(facts: &Facts) -> bool {
    let without_time = Facts { after: Some(Duration::ZERO), draft_touched: None, in_front: false, person_asked: false, crowded: false, finished_helper: false, ..facts.clone() };
    decide(&without_time) == Verdict::Sleep
}

/// The agents that are more than the window keeps awake (`limit`): of the Threads that stand awake, idle and out of front (`idle`: each with since when it has been quiet and whether nothing but the
/// time is in the way of its sleep), the ones quiet the longest, as many as there are over the limit. One that cannot go (its card says it does not come back) counts for the limit and is not
/// among those that go: it holds its memory all the same, and the next one is let go in its place.
pub(super) fn crowd<Id: Copy + Ord>(idle: &[(Id, Duration, bool)], limit: usize) -> Vec<Id> {
    let over = idle.len().saturating_sub(limit);
    if over == 0 {
        return Vec::new();
    }
    let mut by_quiet: Vec<&(Id, Duration, bool)> = idle.iter().collect();
    by_quiet.sort_by_key(|(id, since, _)| (*since, *id));
    by_quiet.into_iter().filter(|(_, _, could)| *could).take(over).map(|(id, _, _)| *id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::{wake, VendorId};

    const MINUTE: Duration = Duration::from_secs(60);

    /// A Thread that may sleep: quiet for forty minutes under a setting of thirty, up, nothing running, certain to come back, nobody here.
    fn sleepy() -> Facts {
        Facts {
            after: Some(30 * MINUTE),
            now: 100 * MINUTE,
            quiet_since: 60 * MINUTE,
            draft_touched: None,
            woke_at: None,
            asked_at: None,
            card: VendorId::Claude.spec().wake,
            engine_can: true,
            stage: Stage::Up,
            working: false,
            asking: false,
            queued: 0,
            runs_something: false,
            session_known: true,
            said_something: true,
            asleep: false,
            in_front: false,
            person_asked: false,
            crowded: false,
            finished_helper: false,
        }
    }

    /// One change to `sleepy()` for each reason to stay: what that reason is made of, and nothing else.
    fn one_thing_wrong(why: Why) -> Facts {
        let mut facts = sleepy();
        match why {
            Why::Off => facts.after = None,
            Why::Asleep => facts.asleep = true,
            Why::Starting => facts.stage = Stage::Starting,
            Why::SigningIn => facts.stage = Stage::SigningIn,
            Why::Over => facts.stage = Stage::Over,
            Why::Working => facts.working = true,
            Why::Asking => facts.asking = true,
            Why::Queued => facts.queued = 1,
            Why::RunsSomething => facts.runs_something = true,
            Why::NoSession => facts.session_known = false,
            Why::NothingSaid => facts.said_something = false,
            Why::CardSaysNever => facts.card = wake::NOT_KNOWN,
            Why::EngineCannot => facts.engine_can = false,
            Why::JustWoke => facts.woke_at = Some(facts.now - 59 * Duration::from_secs(1)),
            Why::JustAsked => facts.asked_at = Some(facts.now - 59 * Duration::from_secs(1)),
            Why::InFront => facts.in_front = true,
            Why::DraftTouched => facts.draft_touched = Some(facts.now - 10 * MINUTE),
            Why::NotQuietYet => facts.quiet_since = facts.now - 29 * MINUTE,
        }
        facts
    }

    #[test]
    fn a_quiet_thread_that_comes_back_sleeps() {
        assert_eq!(decide(&sleepy()), Verdict::Sleep);
    }

    #[test]
    fn every_reason_to_stay_has_a_test() {
        // One test for each reason: the facts that make it, and the rule says that reason and no other.
        for why in Why::ALL {
            assert_eq!(decide(&one_thing_wrong(why)), Verdict::Stay(why), "{why:?} on its own");
        }
        // And the list is the whole enum: a reason that is added and not listed is a match that does not compile.
        for why in Why::ALL {
            let _: () = match why {
                Why::Off | Why::Asleep | Why::Starting | Why::SigningIn | Why::Over | Why::Working | Why::Asking | Why::Queued => {}
                Why::RunsSomething | Why::NoSession | Why::NothingSaid | Why::CardSaysNever | Why::EngineCannot | Why::JustWoke => {}
                Why::JustAsked | Why::InFront | Why::DraftTouched | Why::NotQuietYet => {}
            };
        }
        for (at, one) in Why::ALL.iter().enumerate() {
            assert!(!Why::ALL[at + 1..].contains(one), "{one:?} is listed twice");
        }
    }

    #[test]
    fn the_first_reason_is_the_one_that_is_told() {
        // A Thread at work whose agent cannot come back and that the person is looking at: the order of the rule says Working.
        let mut facts = sleepy();
        facts.working = true;
        facts.card = wake::NOT_KNOWN;
        facts.in_front = true;
        assert_eq!(decide(&facts), Verdict::Stay(Why::Working));
        // Off beats everything: nothing else is asked.
        facts.after = None;
        assert_eq!(decide(&facts), Verdict::Stay(Why::Off));
    }

    #[test]
    fn the_quiet_time_is_exact() {
        let mut facts = sleepy();
        facts.quiet_since = facts.now - 30 * MINUTE;
        assert_eq!(decide(&facts), Verdict::Sleep, "at the setting itself it sleeps");
        facts.quiet_since = facts.now - (30 * MINUTE - Duration::from_millis(1));
        assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet), "a millisecond short it does not");
        // The setting of ten minutes is ten minutes, and Off never sleeps however long it was.
        facts.after = Some(10 * MINUTE);
        assert_eq!(decide(&facts), Verdict::Sleep);
        facts.after = None;
        facts.quiet_since = Duration::ZERO;
        facts.now = Duration::from_secs(60 * 60 * 24 * 30);
        assert_eq!(decide(&facts), Verdict::Stay(Why::Off));
    }

    #[test]
    fn no_thread_sleeps_in_the_first_minute_after_a_wake() {
        let mut facts = sleepy();
        facts.woke_at = Some(facts.now);
        assert_eq!(decide(&facts), Verdict::Stay(Why::JustWoke), "at the moment of the wake");
        facts.woke_at = Some(facts.now - (WOKE_GRACE - Duration::from_millis(1)));
        assert_eq!(decide(&facts), Verdict::Stay(Why::JustWoke), "a millisecond short of the minute");
        facts.woke_at = Some(facts.now - WOKE_GRACE);
        assert_eq!(decide(&facts), Verdict::Sleep, "after the minute the quiet time is what counts");
        // A short setting does not shorten the bound: ten minutes asked, the first minute is still not allowed.
        facts.after = Some(Duration::from_secs(1));
        facts.woke_at = Some(facts.now - Duration::from_secs(30));
        assert_eq!(decide(&facts), Verdict::Stay(Why::JustWoke));
    }

    #[test]
    fn a_request_that_was_not_taken_is_not_made_again_for_a_minute() {
        let mut facts = sleepy();
        facts.asked_at = Some(facts.now - Duration::from_secs(10));
        assert_eq!(decide(&facts), Verdict::Stay(Why::JustAsked));
        facts.asked_at = Some(facts.now - ASK_AGAIN);
        assert_eq!(decide(&facts), Verdict::Sleep);
    }

    #[test]
    fn a_draft_that_was_touched_is_a_thread_that_is_not_quiet() {
        let mut facts = sleepy();
        facts.draft_touched = Some(facts.now - (30 * MINUTE - Duration::from_millis(1)));
        assert_eq!(decide(&facts), Verdict::Stay(Why::DraftTouched));
        facts.draft_touched = Some(facts.now - 30 * MINUTE);
        assert_eq!(decide(&facts), Verdict::Sleep, "a draft that was left alone for the quiet time is let be");
    }

    #[test]
    fn a_clock_that_was_set_back_never_makes_a_thread_sleep() {
        // Times that are in the future of `now` (a clock that went back): zero quiet time, so it stays.
        let mut facts = sleepy();
        facts.quiet_since = facts.now + 10 * MINUTE;
        assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet));
    }

    #[test]
    fn each_agent_sleeps_only_when_its_card_says_it_comes_back() {
        // A test for each agent: with every other fact right, the card alone decides.
        for id in VendorId::ALL {
            let mut facts = sleepy();
            facts.card = id.spec().wake;
            let wanted = if id.spec().wake.comes_back() { Verdict::Sleep } else { Verdict::Stay(Why::CardSaysNever) };
            assert_eq!(decide(&facts), wanted, "{}", id.spec().display_name);
        }
        let by_name = |id: VendorId| {
            let mut facts = sleepy();
            facts.card = id.spec().wake;
            decide(&facts)
        };
        assert_eq!(by_name(VendorId::Claude), Verdict::Sleep);
        assert_eq!(by_name(VendorId::Codex), Verdict::Sleep);
        assert_eq!(by_name(VendorId::Omp), Verdict::Sleep);
        assert_eq!(by_name(VendorId::Cursor), Verdict::Sleep);
        assert_eq!(by_name(VendorId::OpenCode), Verdict::Sleep);
        assert_eq!(by_name(VendorId::Dsh), Verdict::Sleep);
        // Mended to the new fact (a real go-back of 2026-12-09, `vendors::wake_traces_tests`): Gemini CLI, Grok, Droid and Antigravity came back from `session/load` with what was said in it, so they sleep like the others.
        for id in [VendorId::Gemini, VendorId::Grok, VendorId::Droid, VendorId::Antigravity] {
            assert_eq!(by_name(id), Verdict::Sleep, "{id:?}");
        }
        assert_eq!(by_name(VendorId::Pi), Verdict::Stay(Why::CardSaysNever));
        assert_eq!(by_name(VendorId::Devin), Verdict::Stay(Why::CardSaysNever));
        // Hermes Agent's card says never: nobody has looked at whether `hermes acp` goes back to a session with what was said in it.
        assert_eq!(by_name(VendorId::Hermes), Verdict::Stay(Why::CardSaysNever));
    }

    #[test]
    fn the_window_finds_the_card_of_each_agent_by_the_command_of_its_pane() {
        // The command a Thread of each agent is started with (`cursio acp -- AGENT`) leads to that agent's own card, with or without a name.
        for id in VendorId::ALL {
            let Some(own) = id.spec().default_acp_command else { continue };
            let pane = format!("cursio acp --name x -- {own}");
            let found = card_of(Some(&pane), "");
            assert_eq!(found.comes_back(), id.spec().wake.comes_back(), "{} by its command", id.spec().display_name);
            assert_eq!(std::mem::discriminant(&found), std::mem::discriminant(&id.spec().wake), "{}", id.spec().display_name);
        }
        // By the name it gave itself, where the command says nothing (a wrapper script).
        assert!(card_of(Some("cursio acp -- ./run-it.sh"), "Cursor Agent").comes_back());
        // Mended to the new fact: Gemini CLI was seen to come back from `session/load` with what was said in it, so its card says it comes back.
        assert!(card_of(None, "Gemini CLI").comes_back());
    }

    #[test]
    fn an_agent_that_no_card_is_found_for_never_sleeps() {
        assert_eq!(card_of(Some("cursio acp -- ./my-own-agent --stdio"), "my-own-agent 1.0"), wake::NOT_KNOWN);
        assert_eq!(card_of(None, ""), wake::NOT_KNOWN);
        let mut facts = sleepy();
        facts.card = card_of(Some("cursio acp -- ./my-own-agent"), "");
        assert_eq!(decide(&facts), Verdict::Stay(Why::CardSaysNever));
    }

    #[test]
    fn a_card_that_comes_back_is_not_enough_without_the_engines_word() {
        // The card says Load, and this very agent did not say `loadSession` at its start: it stays.
        let mut facts = sleepy();
        facts.engine_can = false;
        assert_eq!(decide(&facts), Verdict::Stay(Why::EngineCannot));
    }

    /// The person's own Sleep of a Thread that has been quiet for no time at all, in front of them.
    fn asked() -> Facts {
        let mut facts = sleepy();
        facts.person_asked = true;
        facts.quiet_since = facts.now;
        facts.in_front = true;
        facts
    }

    #[test]
    fn the_persons_own_sleep_has_no_wait_and_does_not_mind_that_the_tab_is_in_front() {
        assert_eq!(decide(&asked()), Verdict::Sleep);
        // The same Thread, where the person did not ask, stays for both.
        let mut by_itself = asked();
        by_itself.person_asked = false;
        assert_eq!(decide(&by_itself), Verdict::Stay(Why::InFront));
        by_itself.in_front = false;
        assert_eq!(decide(&by_itself), Verdict::Stay(Why::NotQuietYet));
        // Nor does it wait for the minute after a wake, or after a request that was not taken: those are for the rule's own look, which would ask every second.
        let mut facts = asked();
        facts.woke_at = Some(facts.now);
        facts.asked_at = Some(facts.now);
        assert_eq!(decide(&facts), Verdict::Sleep);
    }

    #[test]
    fn the_persons_own_sleep_keeps_every_reason_that_is_about_the_thread_itself() {
        for why in Why::ALL {
            let mut facts = one_thing_wrong(why);
            facts.person_asked = true;
            let told = decide(&facts);
            match why {
                // These wait on the clock, on a wake or a request that was not the person's, or on the person being in front: their own word does not.
                Why::JustWoke | Why::JustAsked | Why::InFront | Why::NotQuietYet => assert_eq!(told, Verdict::Sleep, "{why:?} is no reason for the person's Sleep"),
                // The setting is not the person's word, and a draft is held for the shortest wait (the next test).
                Why::Off => assert_eq!(told, Verdict::Sleep, "Off does not stand in the way of the person's Sleep"),
                Why::DraftTouched => assert_eq!(told, Verdict::Sleep, "a draft that was touched ten minutes ago is past the shortest wait"),
                _ => assert_eq!(told, Verdict::Stay(why), "{why:?} holds for the person's Sleep as for any"),
            }
        }
    }

    #[test]
    fn a_draft_touched_within_the_shortest_wait_holds_the_persons_sleep_and_one_left_alone_for_it_does_not() {
        let mut facts = asked();
        facts.draft_touched = Some(facts.now - (SHORTEST_WAIT - Duration::from_millis(1)));
        assert_eq!(decide(&facts), Verdict::Stay(Why::DraftTouched));
        facts.draft_touched = Some(facts.now - SHORTEST_WAIT);
        assert_eq!(decide(&facts), Verdict::Sleep);
    }

    #[test]
    fn off_stops_the_rule_and_a_crowd_and_a_finished_helper_with_it_and_not_the_persons_word() {
        let mut facts = sleepy();
        facts.after = None;
        facts.crowded = true;
        facts.finished_helper = true;
        assert_eq!(decide(&facts), Verdict::Stay(Why::Off));
        facts.person_asked = true;
        assert_eq!(decide(&facts), Verdict::Sleep);
    }

    #[test]
    fn a_crowd_or_a_finished_helper_shortens_the_wait_to_the_shortest_and_never_lengthens_it() {
        for helper in [false, true] {
            let what = if helper { "a finished helper" } else { "a crowd" };
            let mut facts = sleepy();
            facts.crowded = !helper;
            facts.finished_helper = helper;
            facts.quiet_since = facts.now - SHORTEST_WAIT;
            assert_eq!(decide(&facts), Verdict::Sleep, "{what}: two minutes are enough");
            facts.quiet_since = facts.now - (SHORTEST_WAIT - Duration::from_millis(1));
            assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet), "{what}: a millisecond short");
            // A setting that is shorter than that is the wait.
            facts.after = Some(Duration::from_secs(30));
            facts.quiet_since = facts.now - Duration::from_secs(30);
            assert_eq!(decide(&facts), Verdict::Sleep, "{what}: the setting is shorter, and it is kept");
            facts.quiet_since = facts.now - Duration::from_secs(29);
            assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet), "{what}: not shorter than the setting");
        }
        // Where neither is so, the setting is the wait.
        let mut facts = sleepy();
        facts.quiet_since = facts.now - 3 * MINUTE;
        assert_eq!(decide(&facts), Verdict::Stay(Why::NotQuietYet));
        facts.crowded = true;
        assert_eq!(decide(&facts), Verdict::Sleep);
    }

    #[test]
    fn a_crowd_and_a_finished_helper_lift_no_reason_to_stay_but_the_time() {
        for why in Why::ALL {
            let mut facts = one_thing_wrong(why);
            facts.crowded = true;
            facts.finished_helper = true;
            // Three minutes of quiet: more than the shortest wait, less than the setting.
            facts.quiet_since = facts.now - 3 * MINUTE;
            let expected = match why {
                // What waits on the wait is the wait that is shortened: a quiet of three minutes, and a draft that was touched ten minutes ago, are past it.
                Why::NotQuietYet | Why::DraftTouched => Verdict::Sleep,
                _ => Verdict::Stay(why),
            };
            assert_eq!(decide(&facts), expected, "{why:?}");
        }
    }

    #[test]
    fn what_put_a_thread_to_sleep_is_the_person_then_the_time_then_the_helper_then_the_crowd_then_the_system() {
        let setting = Some(30 * MINUTE);
        let quiet_for = |minutes: u32| {
            let mut facts = sleepy();
            facts.quiet_since = facts.now - MINUTE * minutes;
            facts
        };
        assert_eq!(cause(&quiet_for(40), setting), Cause::Quiet);
        // Quiet for less than the setting says: what shortened the wait.
        let mut facts = quiet_for(3);
        assert_eq!(cause(&facts, setting), Cause::Memory, "the system asked for a shorter wait");
        facts.crowded = true;
        assert_eq!(cause(&facts, setting), Cause::Crowd);
        facts.finished_helper = true;
        assert_eq!(cause(&facts, setting), Cause::Helper, "a helper that finished is told before a crowd");
        // The time alone, where it was enough, whatever else is so.
        let mut long = quiet_for(31);
        long.crowded = true;
        long.finished_helper = true;
        assert_eq!(cause(&long, setting), Cause::Quiet);
        facts.person_asked = true;
        assert_eq!(cause(&facts, setting), Cause::Person);
        assert_eq!(cause(&facts, None), Cause::Person, "Off does not change whose word it was");
        // Off with no word of the person's: the rule did nothing by itself, and what is left to say is the system's.
        assert_eq!(cause(&quiet_for(3), None), Cause::Memory);
    }

    #[test]
    fn only_a_thread_that_is_up_idle_awake_and_out_of_front_counts_as_idle() {
        assert!(counts_as_idle(&sleepy()));
        let counts = |change: &dyn Fn(&mut Facts)| {
            let mut facts = sleepy();
            change(&mut facts);
            counts_as_idle(&facts)
        };
        assert!(!counts(&|facts| facts.asleep = true));
        assert!(!counts(&|facts| facts.stage = Stage::Starting));
        assert!(!counts(&|facts| facts.stage = Stage::SigningIn));
        assert!(!counts(&|facts| facts.stage = Stage::Over));
        assert!(!counts(&|facts| facts.working = true));
        assert!(!counts(&|facts| facts.asking = true));
        assert!(!counts(&|facts| facts.queued = 1));
        assert!(!counts(&|facts| facts.runs_something = true));
        assert!(!counts(&|facts| facts.in_front = true));
        // An agent that cannot sleep holds its memory as much as one that can: it counts.
        assert!(counts(&|facts| facts.card = wake::NOT_KNOWN));
        assert!(counts(&|facts| facts.draft_touched = Some(facts.now)));
    }

    #[test]
    fn a_thread_could_go_when_nothing_but_the_time_is_in_the_way() {
        let mut facts = sleepy();
        facts.quiet_since = facts.now;
        facts.draft_touched = Some(facts.now);
        facts.in_front = true;
        assert!(could_go(&facts), "no time has passed, the person is here, and the rule would let it go for those alone");
        facts.card = wake::NOT_KNOWN;
        assert!(!could_go(&facts), "its agent may not come back");
        let mut woke = sleepy();
        woke.woke_at = Some(woke.now);
        assert!(!could_go(&woke), "it was woken a moment ago");
        let mut off = sleepy();
        off.after = None;
        assert!(could_go(&off), "what it is asked is whether the Thread can go, not whether the setting lets it");
    }

    #[test]
    fn of_more_agents_idle_than_the_limit_the_ones_quiet_the_longest_go_and_one_that_cannot_go_counts_and_stays() {
        let t = Duration::from_secs;
        // The number is the time since which each has been quiet: the smaller, the longer it has been so.
        let idle: Vec<(u32, Duration, bool)> =
            vec![(1, t(500), true), (2, t(100), true), (3, t(300), true), (4, t(200), true), (5, t(400), true), (6, t(600), true), (7, t(700), true)];
        assert_eq!(crowd(&idle, 7), Vec::<u32>::new(), "as many as the limit are not too many");
        assert_eq!(crowd(&idle, 100), Vec::<u32>::new());
        assert_eq!(crowd(&idle, 6), [2], "one over: the one that has been quiet the longest");
        assert_eq!(crowd(&idle, 5), [2, 4], "two over: the two that have been quiet the longest, the longest first");
        assert_eq!(crowd(&idle, 0), [2, 4, 3, 5, 1, 6, 7], "none kept: all, in the order of their quiet");
        // The one quiet the longest cannot go: it counts, and the next goes in its place.
        let mut stuck = idle.clone();
        stuck[1].2 = false;
        assert_eq!(crowd(&stuck, 6), [4]);
        assert_eq!(crowd(&stuck, 5), [4, 3]);
        // Fewer that can go than are over: all of those go, and no more.
        let mut few = idle.clone();
        for one in few.iter_mut().skip(1) {
            one.2 = false;
        }
        assert_eq!(crowd(&few, 4), [1]);
        // Two that have been quiet since the same time: the lower number first, so that one look is the next look.
        assert_eq!(crowd(&[(9u32, t(5), true), (8, t(5), true), (7, t(9), true)], 2), [8]);
        assert_eq!(crowd::<u32>(&[], 6), Vec::<u32>::new());
    }

    #[test]
    fn each_reason_that_can_hold_for_the_persons_sleep_has_a_line_of_its_own_and_the_others_say_not_now() {
        let mut lines: Vec<&str> = Vec::new();
        for why in Why::ALL {
            let line = why.not_now();
            assert!(!line.is_empty(), "{why:?}");
            if matches!(why, Why::Off | Why::JustWoke | Why::JustAsked | Why::InFront | Why::NotQuietYet) {
                assert_eq!(line, "Not now", "{why:?} cannot hold for a word of the person's");
            } else {
                assert!(!lines.contains(&line), "{why:?}: its line is the line of another reason");
                lines.push(line);
            }
        }
        assert_eq!(Why::Working.not_now(), "Not now: it is working");
        assert_eq!(Why::Asking.not_now(), "Not now: it waits for your answer");
        let causes = [Cause::Quiet, Cause::Crowd, Cause::Helper, Cause::Person, Cause::Memory];
        for (at, cause) in causes.iter().enumerate() {
            assert!(!causes[at + 1..].iter().any(|other| other.words() == cause.words()), "{cause:?}: its words are the words of another");
        }
    }
}
