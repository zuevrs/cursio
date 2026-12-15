//! The press that restarts for an update, where a program of the quick terminal would end with the restart (`leave_step`): the card asks once and moves nothing, the press after the time to read its
//! line goes on, and a restart that is on its way is left as the card says it. What the window does with each step, the whole way through, is in `mac_tests.rs`.

use super::*;

/// A moment on the window's clock: what the card asked at.
const AT: Duration = Duration::from_secs(100);

fn ready() -> Phase {
    Phase::Ready(Language::Same)
}

/// Every step of the question, one press at a time: what the press does and what the card holds of the question after it.
#[test]
fn every_press_that_restarts_asks_keeps_goes_on_or_does_nothing_by_what_runs_and_how_long_ago_the_card_asked() {
    let another = Phase::Ready(Language::Another { theirs: 9 });
    let soon = |ms: u64| AT + Duration::from_millis(ms);
    // (what is said, how far the update has got, when the card asked, the clock now, whether a program runs, what the press does, what the card holds after it)
    type Case<'a> = (&'a str, Option<Phase>, Option<Duration>, Duration, bool, Leave, Option<Duration>);
    let table: Vec<Case<'_>> = vec![
        ("nothing runs: the restart begins", Some(ready()), None, AT, false, Leave::Go, None),
        ("a program runs and nobody asked: the card asks and the update waits", Some(ready()), None, AT, true, Leave::Ask, Some(AT)),
        ("the same where the card is the one that asks about the panes", Some(another.clone()), None, AT, true, Leave::Ask, Some(AT)),
        ("a double press answers nothing: the question stands as it was asked", Some(ready()), Some(AT), soon(100), true, Leave::Keep, Some(AT)),
        ("and one a moment before the line could be read is still no answer", Some(ready()), Some(AT), AT + READ_FOR - Duration::from_millis(1), true, Leave::Keep, Some(AT)),
        ("the press after the time to read the line is the answer: the restart begins and the question is spent", Some(ready()), Some(AT), AT + READ_FOR, true, Leave::Go, None),
        ("whenever the person comes back to the card, the next press is the answer", Some(ready()), Some(AT), AT + Duration::from_secs(3600), true, Leave::Go, None),
        ("the answer holds for the card that asks about the panes too", Some(another), Some(AT), AT + READ_FOR, true, Leave::Go, None),
        ("a program that ended since the card asked is no question", Some(ready()), Some(AT), soon(10), false, Leave::Go, None),
        ("nothing was begun: nothing to restart", None, None, AT, true, Leave::Nothing, None),
        ("a step is under way", Some(Phase::File), None, AT, true, Leave::Nothing, None),
        ("the zip is being opened", Some(Phase::Open), None, AT, true, Leave::Nothing, None),
        ("the new build is being asked who it is", Some(Phase::Check), None, AT, true, Leave::Nothing, None),
        ("the update stopped: a stop is the person's to press again", Some(Phase::Failed("it stopped".to_string())), None, AT, true, Leave::Nothing, None),
        ("the restart is on its way, and a quit that goes through leaves the card as it is", Some(Phase::Leaving), None, AT, true, Leave::Nothing, None),
        ("a press that does nothing leaves what the card holds as it was", Some(Phase::Leaving), Some(AT), AT + READ_FOR, true, Leave::Nothing, Some(AT)),
    ];
    for (said, phase, asked, now, runs, step, held) in table {
        assert_eq!(leave_step(phase.as_ref(), asked, now, runs), (step, held), "{said}");
    }
}

/// The presses of one person, each one taking what the one before left: asked once, a double press kept, the press after the reading goes on, and a later restart is asked about afresh.
#[test]
fn a_person_who_presses_again_is_asked_once_and_the_press_after_the_reading_goes_on_and_a_later_restart_asks_again() {
    let ready = ready();
    let mut asked = None;
    // (milliseconds after the first press, whether a program runs, what the press does)
    let walk = [
        (0, true, Leave::Ask),
        (50, true, Leave::Keep),
        (READ_FOR.as_millis() as u64 - 1, true, Leave::Keep),
        (READ_FOR.as_millis() as u64, true, Leave::Go),
        // The restart did not come to be (the update stopped and was pressed again): this is a new question, whatever was answered before.
        (5000, true, Leave::Ask),
        // The program ended while the line stood: the press goes on at once.
        (5100, false, Leave::Go),
    ];
    for (after, runs, expected) in walk {
        let (step, held) = leave_step(Some(&ready), asked, AT + Duration::from_millis(after), runs);
        assert_eq!(step, expected, "{after} ms after the first press, a program running: {runs}");
        asked = held;
    }
    assert_eq!(asked, None, "a press that goes on leaves no question behind");
}
