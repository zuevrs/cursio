//! The start matrix for the way omp is really run: through its own protocol (`omp --mode rpc`, the bridge between omp and the engine), where the engine is not
//! the one that talks to the program. The cells whose words do not depend on that are the same for every agent (`start_matrix_cells.rs`); these are the ones
//! that go through the bridge, played by the stand-in of omp and never by the program itself.

use super::omp_standin::*;
use super::*;

const MISSING: &str = "019a0000-0000-7000-8000-000000000001";

fn overs(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Over)).count()
}

#[test]
fn omp_that_ends_at_its_start_with_its_usage_is_told_with_the_first_it_printed_and_its_code_once() {
    let folder = work_folder("matrix-omp-usage");
    for (code, printed) in [(2, "error: unknown option '--mode'"), (1, "error: unknown argument 'rpc'")] {
        let mut wired = Wired::start_with(omp_rpc_options(&folder, None), Vec::new(), |omp| omp.ended = Some((code, printed.to_string())));
        let told = wired.heard();
        assert_eq!(failure_notes(&told), [format!("the agent ended (exit code {code}); the first it printed was: {printed}")], "{told:?}");
        assert_eq!(overs(&told), 1, "the end is told once: {told:?}");
        assert!(wired.talk.exit.is_some(), "a Thread that was not asked for a session leaves with its program");
        assert_eq!(wired.talk.restarts, 0, "nothing is started behind the first: the program that runs the agent begins the next way, if there is one, and not the engine");
        assert!(every_note(&told).iter().all(|note| !note.contains("os error")), "{told:?}");
        assert!(!wired.talk.plain().trim().is_empty(), "the screen is not left blank");
    }
}

#[test]
fn omp_that_ends_after_the_thread_is_up_is_told_to_have_ended_and_the_thread_keeps_what_was_said() {
    let folder = work_folder("matrix-omp-ends-up");
    let mut wired = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    let before = wired.heard();
    assert!(failure_notes(&before).is_empty(), "a Thread that is up: {before:?}");
    assert!(before.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{before:?}");
    wired.talk.ev(Ev::Gone(Some(1)));
    let told = wired.heard();
    assert_eq!(failure_notes(&told), ["the agent ended (exit code 1)"], "{told:?}");
    assert_eq!(overs(&told), 1, "{told:?}");
    assert_eq!(wired.talk.restarts, 0);
}

#[test]
fn a_session_that_omp_does_not_have_is_one_failure_in_plain_words_and_no_second_start() {
    let folder = work_folder("matrix-omp-missing");
    let mut wired = Wired::start(omp_rpc_options(&folder, Some(MISSING)), Vec::new());
    let told = wired.heard();
    assert_eq!(failure_notes(&told), [format!("no session: omp does not have the session {MISSING}")], "{told:?}");
    assert_eq!(overs(&told), 1, "{told:?}");
    assert_eq!(wired.talk.restarts, 0, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: false, session: Some(session), .. } if session == MISSING)), "the Thread names the session it was asked for: {told:?}");
}

#[test]
fn omp_that_says_nothing_to_the_bridge_is_given_up_on_after_the_time_of_a_start_and_the_end_is_told_once() {
    let folder = work_folder("matrix-omp-silent");
    let mut talk = Talk::new(omp_rpc_options(&folder, None));
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(31));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let notes = failure_notes(&told);
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(notes[0].starts_with("the agent did not answer when Cursio started it"), "{notes:?}");
    assert_eq!(overs(&told), 1, "{told:?}");
    assert_eq!(talk.exit, Some(1));
    assert_eq!(talk.restarts, 0);
}
