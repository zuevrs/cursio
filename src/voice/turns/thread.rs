//! The verdict a conversation asks of the Thread before it hands words over, as far as the Thread's state can say it.
//!
//! The window's own path (the one a typed message takes) has the last word: it checks again with what it knows and may refuse for reasons that
//! are not here. This is the check that does not wait for it, so that words that cannot go are kept for the person at once and are never put to a
//! queue, to a steer or to the composer. A message of a conversation never queues, never steers a turn that is at work and never answers a question
//! of the agent.

use super::state::{Facts, Refusal};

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

/// Words that the Thread's field would take for a command (a slash command, a shell line) and not for something said. A recognizer does not write
/// them, so this only keeps a conversation from ever running one.
pub fn is_command_like(text: &str) -> bool {
    matches!(text.trim_start().chars().next(), Some('/' | '!'))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_question_of_the_agent_is_never_answered_by_a_message() {
        // An approval or a question on the screen is answered there; "yes" said into the microphone is no answer to it.
        let waiting = Facts { ask_waits: true, working: true, ..Facts::open() };
        assert_eq!(verdict(&waiting, "yes, allow it"), Err(Refusal::AskWaits));
    }
}
