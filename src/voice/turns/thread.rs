//! The verdict a conversation asks of the Thread before it hands words over, as far as the Thread's state can say it.
//!
//! The window's own path (the one a typed message takes) has the last word: it checks again with what it knows and may refuse for reasons that
//! are not here. This is the check that does not wait for it, so that words that cannot go are kept for the person at once and are never put to the
//! composer. Live calls may steer a running turn after checking all other send restrictions.

use super::state::{AtWork, Delivery, Facts, Refusal};

/// Validate an interrupting utterance without treating the running turn itself as a refusal.
pub(crate) fn live_delivery(facts: &Facts, text: &str) -> Result<Delivery, Refusal> {
    if !facts.working {
        return verdict(facts, text).map(|_| Delivery::Turn);
    }
    verdict(&Facts { working: false, ..facts.clone() }, text)?;
    Ok(Delivery::Steer)
}

impl super::driver::Submission {
    /// Consume this control in the host without sending a prompt or awaiting a reply.
    pub fn is_stop_agent(&self) -> bool {
        self.delivery == Delivery::Steer && super::machine::stop_word(&self.text)
    }

    /// Check the bound Thread again before dispatch. Without native steering, interrupt
    /// and send the same message as a new turn once the agent is idle.
    pub fn should_interrupt_agent(&self, facts: &Facts) -> bool {
        self.delivery == Delivery::Steer && facts.working && (self.is_stop_agent() || !facts.at_work.steers)
    }
}

/// Whether words may be handed to a Thread that is as `facts` say.
pub fn verdict(facts: &Facts, text: &str) -> Result<(), Refusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::Empty);
    }
    if !facts.takes_text {
        return Err(Refusal::NoText);
    }
    if !facts.link_up {
        return Err(Refusal::LinkDown);
    }
    if facts.over || !facts.ready {
        return Err(Refusal::NotReady);
    }
    if facts.ask_waits {
        return Err(Refusal::AskWaits);
    }
    if facts.working {
        return Err(Refusal::Busy);
    }
    if facts.queued > 0 {
        return Err(Refusal::QueueWaits);
    }
    if facts.budget_stops {
        return Err(Refusal::Budget);
    }
    if facts.first_choice {
        return Err(Refusal::FirstChoice);
    }
    if is_command_like(text) {
        return Err(Refusal::Command);
    }
    Ok(())
}

/// Whether the microphone may be opened for words that are about to be said. What is said is kept where it cannot go, so a turn at work and messages that wait
/// are no reason to stay deaf; every other reason is one for any delivery, and the person is told at once and not after they have spoken.
pub fn listen_verdict(facts: &Facts) -> Result<(), Refusal> {
    // A window already lent to this Thread can hold the first phrase while the agent gets its tools.
    // Only the microphone gets this exception. Sending still needs the original lease and a ready client.
    let ready = facts.ready || (facts.awaits_tool && facts.lent_under.is_some());
    verdict(&Facts { ready, working: false, queued: 0, ..facts.clone() }, "words")
}

/// Where words that the plain way refuses for the one reason that a turn is at work may go instead: nowhere unless that is the whole of the reason (nothing waits ahead of them,
/// no question waits, the Thread's own checks pass), and then only where the session of the Thread said it takes them.
pub fn offered(facts: &Facts, text: &str) -> AtWork {
    if verdict(facts, text) != Err(Refusal::Busy) {
        return AtWork::default();
    }
    if verdict(&Facts { working: false, ..facts.clone() }, text).is_err() {
        return AtWork::default();
    }
    facts.at_work
}

/// The verdict for words that are handed over by `delivery`, and the way that they really go: a Thread that is free takes them as a turn of their own whatever was
/// asked, and one that is at work refuses a way that it was not said to offer, with the reason that the plain way would give.
pub fn verdict_by(facts: &Facts, text: &str, delivery: Delivery) -> Result<Delivery, Refusal> {
    match verdict(facts, text) {
        Ok(()) => Ok(Delivery::Turn),
        Err(Refusal::Busy) => {
            let at_work = offered(facts, text);
            match delivery {
                Delivery::Queue if at_work.queues => Ok(Delivery::Queue),
                Delivery::Steer if at_work.steers => Ok(Delivery::Steer),
                _ => Err(Refusal::Busy),
            }
        }
        Err(other) => Err(other),
    }
}

/// Words that the Thread's field would take for a command (a slash command, a shell line) and not for something said. A recognizer does not write
/// them, so this only keeps a conversation from ever running one. A path is something said, and a person pastes one at the head of a message: the
/// first word of `/Users/me/a.rs` has more in it than the name of a command has.
pub fn is_command_like(text: &str) -> bool {
    let text = text.trim_start();
    match text.chars().next() {
        Some('!') => true,
        Some('/') => text[1..].split_whitespace().next().unwrap_or("").chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':')),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_follow_ups_steer_without_bypassing_other_thread_checks() {
        let busy = Facts { working: true, ..Facts::open() };
        assert_eq!(live_delivery(&busy, "check the logs"), Ok(Delivery::Steer));
        assert_eq!(live_delivery(&busy, "/clear"), Err(Refusal::Command));
        assert_eq!(live_delivery(&Facts { ask_waits: true, ..busy.clone() }, "yes"), Err(Refusal::AskWaits));
        assert_eq!(live_delivery(&Facts { budget_stops: true, ..busy }, "continue"), Err(Refusal::Budget));
    }

    #[test]
    fn an_open_thread_takes_plain_words() {
        assert_eq!(verdict(&Facts::open(), "run the tests"), Ok(()));
    }

    #[test]
    fn each_state_that_the_normal_path_refuses_is_refused_with_its_own_reason() {
        let open = Facts::open;
        assert_eq!(verdict(&open(), "   "), Err(Refusal::Empty));
        assert_eq!(verdict(&Facts { takes_text: false, ..open() }, "hi"), Err(Refusal::NoText));
        assert_eq!(verdict(&Facts { link_up: false, ..open() }, "hi"), Err(Refusal::LinkDown));
        assert_eq!(verdict(&Facts { ready: false, ..open() }, "hi"), Err(Refusal::NotReady));
        assert_eq!(verdict(&Facts { over: true, ..open() }, "hi"), Err(Refusal::NotReady));
        assert_eq!(verdict(&Facts { ask_waits: true, ..open() }, "yes"), Err(Refusal::AskWaits));
        assert_eq!(verdict(&Facts { working: true, ..open() }, "hi"), Err(Refusal::Busy));
        assert_eq!(verdict(&Facts { queued: 1, ..open() }, "hi"), Err(Refusal::QueueWaits));
        assert_eq!(verdict(&Facts { budget_stops: true, ..open() }, "hi"), Err(Refusal::Budget));
        assert_eq!(verdict(&Facts { first_choice: true, ..open() }, "hi"), Err(Refusal::FirstChoice));
    }

    #[test]
    fn words_that_would_run_a_command_are_refused() {
        assert_eq!(verdict(&Facts::open(), "/compact"), Err(Refusal::Command));
        assert_eq!(verdict(&Facts::open(), "  !rm -rf build"), Err(Refusal::Command));
        assert_eq!(verdict(&Facts::open(), "what does a/b mean"), Ok(()));
    }

    #[test]
    fn a_path_at_the_head_of_the_words_is_something_said_and_a_command_name_is_not() {
        assert_eq!(verdict(&Facts::open(), "/Users/me/a.rs is wrong"), Ok(()));
        assert_eq!(verdict(&Facts::open(), "  /tmp/build.log"), Ok(()));
        assert_eq!(verdict(&Facts::open(), "/compact now"), Err(Refusal::Command));
        assert_eq!(verdict(&Facts::open(), "/plugin:run it"), Err(Refusal::Command));
        assert_eq!(verdict(&Facts::open(), "/"), Err(Refusal::Command));
        assert_eq!(verdict(&Facts::open(), "!/Users/me/a.sh"), Err(Refusal::Command));
    }

    #[test]
    fn a_question_of_the_agent_is_never_answered_by_a_message() {
        // An approval or a question on the screen is answered there; "yes" said into the microphone is no answer to it.
        let waiting = Facts { ask_waits: true, working: true, ..Facts::open() };
        assert_eq!(verdict(&waiting, "yes, allow it"), Err(Refusal::AskWaits));
    }

    /// Three stand-in agents at work: one whose session takes a message into the turn, one that only lets it wait behind the turn, one that does neither (or has not said).
    fn agents_at_work() -> [(&'static str, Facts); 3] {
        let at_work = |at_work| Facts { working: true, at_work, ..Facts::open() };
        [
            ("steers", at_work(AtWork { queues: true, steers: true })),
            ("queues", at_work(AtWork { queues: true, steers: false })),
            ("neither", at_work(AtWork::default())),
        ]
    }

    #[test]
    fn a_turn_at_work_refuses_the_plain_way_for_every_agent_and_offers_only_what_its_session_said() {
        for (who, facts) in agents_at_work() {
            assert_eq!(verdict(&facts, "check the logs"), Err(Refusal::Busy), "{who}: the plain way never joins a turn");
            assert_eq!(verdict_by(&facts, "check the logs", Delivery::Turn), Err(Refusal::Busy), "{who}");
            assert_eq!(offered(&facts, "check the logs"), facts.at_work, "{who}");
        }
        let [(_, steers), (_, queues), (_, neither)] = agents_at_work();
        assert_eq!(verdict_by(&steers, "check the logs", Delivery::Steer), Ok(Delivery::Steer));
        assert_eq!(verdict_by(&steers, "check the logs", Delivery::Queue), Ok(Delivery::Queue));
        assert_eq!(verdict_by(&queues, "check the logs", Delivery::Queue), Ok(Delivery::Queue));
        assert_eq!(verdict_by(&queues, "check the logs", Delivery::Steer), Err(Refusal::Busy), "a session that did not say it steers is not steered");
        assert_eq!(verdict_by(&neither, "check the logs", Delivery::Queue), Err(Refusal::Busy));
        assert_eq!(verdict_by(&neither, "check the logs", Delivery::Steer), Err(Refusal::Busy));
    }

    #[test]
    fn nothing_is_offered_beside_a_turn_when_a_second_reason_stands_in_the_way() {
        for (who, at_work) in agents_at_work() {
            let with = |change: fn(&mut Facts)| {
                let mut facts = at_work.clone();
                change(&mut facts);
                facts
            };
            // Messages that wait come first, a spoken message does not take a place in the line.
            let waiting = with(|facts| facts.queued = 1);
            assert_eq!(verdict(&waiting, "hi"), Err(Refusal::Busy), "{who}");
            assert_eq!(offered(&waiting, "hi"), AtWork::default(), "{who}");
            assert_eq!(verdict_by(&waiting, "hi", Delivery::Queue), Err(Refusal::Busy), "{who}");
            assert_eq!(offered(&with(|facts| facts.budget_stops = true), "hi"), AtWork::default(), "{who}");
            assert_eq!(offered(&with(|facts| facts.first_choice = true), "hi"), AtWork::default(), "{who}");
            assert_eq!(offered(&at_work, "/compact"), AtWork::default(), "{who}: what would run a command is no message");
            // A question on the screen, a line that is down or a Thread that is not ready are the reasons that come before the turn: they are told as they are.
            let before: [(fn(&mut Facts), Refusal); 3] = [
                (|facts| facts.ask_waits = true, Refusal::AskWaits),
                (|facts| facts.link_up = false, Refusal::LinkDown),
                (|facts| facts.ready = false, Refusal::NotReady),
            ];
            for (change, reason) in before {
                let facts = with(change);
                assert_eq!(offered(&facts, "hi"), AtWork::default(), "{who}: {reason:?}");
                assert_eq!(verdict_by(&facts, "hi", Delivery::Steer), Err(reason.clone()), "{who}: {reason:?}");
                assert_eq!(verdict_by(&facts, "hi", Delivery::Queue), Err(reason), "{who}");
            }
            assert_eq!(offered(&at_work, "  "), AtWork::default(), "{who}: nothing said is nothing to hand over");
        }
    }

    #[test]
    fn a_thread_that_is_free_takes_the_words_as_a_turn_whatever_place_was_asked() {
        for delivery in [Delivery::Turn, Delivery::Queue, Delivery::Steer] {
            assert_eq!(verdict_by(&Facts::open(), "run the tests", delivery), Ok(Delivery::Turn), "{delivery:?}: nothing is at work to wait behind or to join");
        }
        // Still refused for what is wrong with the words themselves.
        assert_eq!(verdict_by(&Facts::open(), "/clear", Delivery::Queue), Err(Refusal::Command));
        assert_eq!(verdict_by(&Facts { queued: 2, ..Facts::open() }, "hi", Delivery::Steer), Err(Refusal::QueueWaits));
    }

    #[test]
    fn a_named_lease_allows_listening_while_the_tool_list_is_pending_but_never_delivery() {
        let pending = Facts { ready: false, awaits_tool: true, lent_under: Some("first".into()), ..Facts::open() };
        assert_eq!(listen_verdict(&pending), Ok(()));
        assert_eq!(verdict(&pending, "show me"), Err(Refusal::NotReady));
        assert_eq!(listen_verdict(&Facts { lent_under: None, ..pending.clone() }), Err(Refusal::NotReady));
        assert_eq!(listen_verdict(&Facts { awaits_tool: false, ..pending.clone() }), Err(Refusal::NotReady));
        assert_eq!(listen_verdict(&Facts { over: true, ..pending.clone() }), Err(Refusal::NotReady));
        assert_eq!(listen_verdict(&Facts { ask_waits: true, ..pending.clone() }), Err(Refusal::AskWaits));
        assert_eq!(listen_verdict(&Facts { budget_stops: true, ..pending.clone() }), Err(Refusal::Budget));
        assert_eq!(listen_verdict(&Facts { link_up: false, ..pending }), Err(Refusal::LinkDown));
    }

    #[test]
    fn the_microphone_is_opened_for_words_that_may_be_kept_and_not_for_words_that_never_could_go() {
        for (who, facts) in agents_at_work() {
            assert_eq!(listen_verdict(&facts), Ok(()), "{who}: a turn at work is no reason to stay deaf");
            assert_eq!(listen_verdict(&Facts { queued: 2, ..facts.clone() }), Ok(()), "{who}: nor are messages that wait");
            assert_eq!(listen_verdict(&Facts { ask_waits: true, ..facts.clone() }), Err(Refusal::AskWaits), "{who}");
            assert_eq!(listen_verdict(&Facts { link_up: false, ..facts.clone() }), Err(Refusal::LinkDown), "{who}");
            assert_eq!(listen_verdict(&Facts { budget_stops: true, ..facts.clone() }), Err(Refusal::Budget), "{who}");
            assert_eq!(listen_verdict(&Facts { first_choice: true, ..facts }), Err(Refusal::FirstChoice), "{who}");
        }
        assert_eq!(listen_verdict(&Facts::open()), Ok(()));
    }
}
