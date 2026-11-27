//! What a Thread, or a screen, that begins anew says of WHY (his A1137e, «я хочу по всем агентам рабочее»).
//!
//! One plain sentence for each reason that makes it begin anew, in the voice that the one line always had: `chat_states::anew_because` for the Thread that a screen was switched to,
//! `Workspace::begins_anew_because` for the screen that a Thread was switched to. The reasons are the closed list of the file of starts (`switch_timeline::Why`), so a reason that is
//! added has to be given a sentence or named plain on purpose here, or the first test fails. No word of a sentence is pinned: what is read is that each reason has one, that the reasons a
//! person can be told apart by are told apart, and that each names the agent. The road of each reason through the window is read in `switch_matrix_tests` and `switch_every_card_tests`.

use super::*;
use crate::chat_states::{anew_because, anew_line};
use crate::switch_timeline::Why;

/// The reasons for which a Thread that begins anew says nothing of a reason, on purpose: the earlier messages were found (and gone back to), or nothing was sent into the screen, so the
/// Thread is a plain new one that shows the start every new Thread shows (A619).
const PLAIN_THREAD: [Why; 2] = [Why::Found, Why::NothingAsked];

/// The reasons for which a screen that begins anew says nothing of a reason: the earlier messages were found. A Thread that was asked nothing says that, and nothing more.
const PLAIN_SCREEN: [Why; 1] = [Why::Found];

#[test]
fn every_reason_that_a_thread_or_a_screen_begins_anew_has_a_sentence_or_is_plain_on_purpose() {
    for why in Why::ALL {
        let thread = anew_because("Antigravity", why);
        let screen = Workspace::begins_anew_because("Antigravity", why);
        assert_eq!(thread.is_none(), PLAIN_THREAD.contains(&why), "{why:?}: the Thread's sentence is {thread:?}");
        assert_eq!(screen.is_none(), PLAIN_SCREEN.contains(&why), "{why:?}: the screen's sentence is {screen:?}");
        for words in thread.iter().chain(screen.iter()) {
            assert!(words.contains("Antigravity"), "{why:?}: the sentence does not name the agent: {words}");
            assert!(words.ends_with('.'), "{why:?}: a sentence ends with a full stop: {words}");
            assert!(!words.contains('{'), "{why:?}: a hole of the sentence was left unfilled: {words}");
        }
    }
}

#[test]
fn the_reasons_that_a_person_can_be_told_apart_by_are_told_apart() {
    // The Thread of a screen: the agent did not say in time, it named none, another screen of it stands in the folder, or its files do not hold the messages.
    let thread: Vec<String> =
        [Why::NoAnswerInTime, Why::AgentSaidNone, Why::Rival, Why::FileMissing].into_iter().map(|why| anew_because("omp", why).expect("a sentence")).collect();
    // The screen of a Thread: nothing was asked in it, another screen stands in the folder, or the agent's files do not hold what was asked.
    let screen: Vec<String> =
        [Why::NothingAsked, Why::Rival, Why::FileMissing].into_iter().map(|why| Workspace::begins_anew_because("omp", why).expect("a sentence")).collect();
    for (what, words) in [("the Thread", thread), ("the screen", screen)] {
        for (at, one) in words.iter().enumerate() {
            assert!(!words[..at].contains(one), "{what} says two reasons in one sentence: {one:?}");
        }
    }
}

#[test]
fn a_reason_that_no_sentence_is_for_is_said_as_the_line_was_before_the_reasons_were_told_apart() {
    assert_eq!(anew_because("omp", Why::Other), Some(anew_line("omp")));
    assert_eq!(Workspace::begins_anew_because("omp", Why::Other), Some(Workspace::begins_anew_words("omp", true)));
    // A Thread that was asked nothing says the same of its screen whether the reason is that or the plain one: there is nothing to go back to.
    assert_eq!(Workspace::begins_anew_because("omp", Why::NothingAsked), Some(Workspace::begins_anew_words("omp", false)));
}
