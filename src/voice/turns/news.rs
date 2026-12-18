//! What a conversation says aloud of a helper of its Thread's agent that stopped for the person, finished or failed (`Input::Announce`).
//!
//! It is the sentence that the Thread's own row of the report says (`manager::report_after_name`: `builder is done: “Settings page written”`, `reviewer needs you: Run the tests?`), with what
//! the helper said read as a reply is: no code, no log, no table, no link, and only the first of it (`clean::speakable`). The rest of it, and every detail, stays in the Thread, which is where a
//! question is answered: nothing that is said here allows or answers anything. A helper that was stopped is not told back to the person who stopped it, and an agent at work has nothing to
//! tell.

use super::clean::speakable;
use crate::wire::AgentState;

/// The most letters of what the helper said that are read aloud.
const MOST: usize = 140;
/// The most letters of the helper's name that are read aloud, as the note of the Thread cuts it (`manager::wake_note`).
const MOST_NAME: usize = 40;

/// What is said aloud of the helper `name`, who now stands as `state` and said `said` when it stopped; none where there is nothing to tell.
pub fn announcement(name: &str, state: AgentState, said: &str) -> Option<String> {
    if state == AgentState::Working || (state == AgentState::Done && crate::activity::is_stop_words(said)) {
        return None;
    }
    let brief = speakable(said, MOST).text;
    let after = crate::manager::report_after_name(state, Some(brief.as_str()))?;
    let who = crate::graphemes::head(name.trim(), MOST_NAME);
    let words = format!("{who}{after}");
    let words = words.trim();
    (!words.is_empty()).then(|| words.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three things a helper tells are said as the row of the Thread says them, the helper's own words after its name: who it is, what it came to, and what it said.
    #[test]
    fn a_question_an_end_and_a_failure_say_who_and_what_the_helper_said() {
        let asks = announcement("reviewer", AgentState::Waiting, "Run the tests?").expect("a question is told");
        let ends = announcement("builder", AgentState::Done, "Settings page written").expect("an end is told");
        let fails = announcement("fixer", AgentState::Error, "exit 1").expect("a failure is told");
        for (spoken, who, said) in [(&asks, "reviewer", "Run the tests?"), (&ends, "builder", "Settings page written"), (&fails, "fixer", "exit 1")] {
            assert!(spoken.starts_with(who) && spoken.contains(said), "{spoken}");
        }
        let by_state: Vec<String> = [AgentState::Waiting, AgentState::Done, AgentState::Error].into_iter().map(|state| announcement("helper", state, "the same words").expect("told")).collect();
        assert!(by_state[0] != by_state[1] && by_state[1] != by_state[2] && by_state[0] != by_state[2], "what the helper came to is part of what is said: {by_state:?}");
        let bare = announcement("reviewer", AgentState::Waiting, "").expect("a question with no words is still told");
        assert!(bare.starts_with("reviewer") && !bare.ends_with(':') && bare.len() > "reviewer".len(), "{bare}");
        let quiet = announcement("builder", AgentState::Done, "  \n ").expect("an end with no words is still told");
        assert!(quiet.starts_with("builder") && !quiet.ends_with(':'), "{quiet}");
    }

    /// An agent at work has nothing to tell, and a helper that was stopped is not told back to the person who stopped it.
    #[test]
    fn a_helper_at_work_and_a_helper_that_was_stopped_say_nothing() {
        assert_eq!(announcement("builder", AgentState::Working, "anything"), None);
        let stopped = "Stopped by the user";
        assert!(crate::activity::is_stop_words(stopped), "the words that a stop leaves are the ones that the Thread knows");
        assert_eq!(announcement("builder", AgentState::Done, stopped), None);
    }

    /// What is read is the first of what the helper said, with no code and no log in it, and a long answer is cut: everything else is in the Thread.
    #[test]
    fn only_the_first_of_what_was_said_is_read_and_never_code_or_a_log() {
        let said = "All three checks pass.\n```\nerror[E0382]: borrow of moved value\n```\n2026-12-18T10:00:01Z INFO started\nsrc/main.rs:12:5: warning";
        let spoken = announcement("tester", AgentState::Done, said).expect("something to say");
        assert!(spoken.contains("All three checks pass"), "{spoken}");
        for left_out in ["E0382", "INFO started", "src/main.rs", "```"] {
            assert!(!spoken.contains(left_out), "{left_out:?} stays on the screen: {spoken}");
        }
        let long = "word ".repeat(200);
        let spoken = announcement("tester", AgentState::Done, &long).expect("something to say");
        assert!(spoken.chars().count() < 260, "a long answer is cut where a person can hear it out: {} letters", spoken.chars().count());
    }

    /// A name that is long is cut as the note of the Thread cuts it, and a helper with no name is no empty sentence.
    #[test]
    fn the_name_is_cut_as_the_note_cuts_it_and_none_is_no_empty_sentence() {
        let long = "n".repeat(100);
        let spoken = announcement(&long, AgentState::Done, "").expect("something to say");
        assert!(spoken.starts_with(&"n".repeat(MOST_NAME)) && !spoken.starts_with(&"n".repeat(MOST_NAME + 1)), "{spoken}");
        let nameless = announcement("", AgentState::Done, "").expect("something to say");
        assert!(!nameless.is_empty() && !nameless.starts_with(' '), "{nameless:?}");
    }
}
