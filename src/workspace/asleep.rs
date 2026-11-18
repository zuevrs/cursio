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
//! Where the facts come from, and what ends the quiet time, is the window's (`asleep_watch.rs`); the other half of the feature, what the
//! engine does at `Sleep` and at the wake, is `acp/engine/asleep.rs`.

use crate::vendors::wake::{self, Wake};
use std::time::Duration;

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
    /// The setting (`Let idle Threads sleep`): how long a Thread must have been quiet; `None` is Off, which is today's behaviour exactly.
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
    let Some(after) = facts.after else {
        return stay(Why::Off);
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
    if facts.woke_at.is_some_and(|woke| facts.now.saturating_sub(woke) < WOKE_GRACE) {
        return stay(Why::JustWoke);
    }
    if facts.asked_at.is_some_and(|asked| facts.now.saturating_sub(asked) < ASK_AGAIN) {
        return stay(Why::JustAsked);
    }
    if facts.in_front {
        return stay(Why::InFront);
    }
    if facts.draft_touched.is_some_and(|touched| facts.now.saturating_sub(touched) < after) {
        return stay(Why::DraftTouched);
    }
    if facts.now.saturating_sub(facts.quiet_since) < after {
        return stay(Why::NotQuietYet);
    }
    Verdict::Sleep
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
        assert_eq!(by_name(VendorId::Pi), Verdict::Stay(Why::CardSaysNever));
        assert_eq!(by_name(VendorId::Gemini), Verdict::Stay(Why::CardSaysNever));
        assert_eq!(by_name(VendorId::Grok), Verdict::Stay(Why::CardSaysNever));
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
        assert!(!card_of(None, "Gemini CLI").comes_back());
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
}
