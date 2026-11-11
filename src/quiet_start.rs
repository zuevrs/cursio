//! The quiet at the open of a Thread (`build240`, his A709 and A710: «может тогда не показывать что они грузятся при открытии? только попапы когда проблема?»,
//! and his answer after the study of how ten apps do it, which show nothing when a Thread opens).
//!
//! An agent that is on its way up is not a thing to tell a person about: every new tab said `Starting X…` for a few seconds and took it back, and each of those
//! lines was noise that a person had to read to know that nothing was wrong. The field is there at once and takes words; the line of the start comes only when
//! the start is no ordinary one (`live_line::START_AFTER`, two seconds from its beginning, and the room and the pill that need that line come with it); and a
//! start that goes on for too long is not a popup but a card in the Thread that stays (`chat_states::words::DID_NOT_START`).
//!
//! What is here is the other half of the quiet: the card of the wait for a saved session that Cursio cannot read here (Cursor Agent and OpenCode keep their
//! sessions where only they can read them, so there are no rows to show while the agent comes up) says nothing for its first `LOADING_AFTER`, a quarter of a
//! second, so that a session that comes at once shows nothing at all. It is arithmetic of a duration, so that no part of the window reads a clock of its own:
//! whoever draws is told how old the start is (`Terminal::start_age`).
//!
//! The quiet is on in the app. A run that a script drives and does not step has the card from the first frame, as the line of the start always had
//! (`live_line::start_steady`): such a run draws only where a step looks, and a quarter of a second of the real clock is nothing it can wait on. In the unit
//! tests of the window it is OFF unless a test turns it on (`on_for_test`): the many tests that are about what the card says draw a pane at once.

use std::time::Duration;

/// How long the wait for a session is quiet: for this long after the pane was asked for its start the room says nothing of it. Orca's spinner waits 250 ms,
/// Zeron's 300 and Synara's 150, and a quarter of a second is below what a person takes for a delay.
pub const LOADING_AFTER: Duration = Duration::from_millis(250);

#[cfg(test)]
thread_local! {
    /// Whether a test has the quiet on, on this thread; off is what every test begins with.
    static FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this run draws only where a script looks and keeps no time of its own (`live_line::start_steady`): a run of pictures that is not stepped by hand
/// and a run that a script drives and does not step. Only a build that can be scripted has such a run.
#[cfg(not(test))]
fn steady_run() -> bool {
    #[cfg(feature = "offscreen")]
    {
        let (deterministic, stepped) = (crate::widgets::deterministic_clock(), crate::widgets::step_mode());
        let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
        (deterministic && !stepped) || (scripted && !(deterministic && stepped))
    }
    #[cfg(not(feature = "offscreen"))]
    {
        false
    }
}

/// Whether the quiet is kept in this run.
pub fn kept() -> bool {
    #[cfg(test)]
    {
        FOR_TEST.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        !steady_run()
    }
}

/// Turns the quiet on for a test, until the guard is dropped (a test does not leave it on for the next that runs on its thread).
#[cfg(test)]
pub fn on_for_test() -> impl Drop {
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            FOR_TEST.with(|set| set.set(false));
        }
    }
    FOR_TEST.with(|set| set.set(true));
    Off
}

/// Whether the wait for a session is quiet for a start of this age, where the quiet is `kept`: the agent is on its way (`starting`) and the pane was asked for
/// it less than `LOADING_AFTER` ago. What is quiet is not said.
pub fn loading_young_for(kept: bool, starting: bool, age: Duration) -> bool {
    kept && starting && age < LOADING_AFTER
}

/// Whether the wait for a session is quiet in this run.
pub fn loading_is_young(starting: bool, age: Duration) -> bool {
    loading_young_for(kept(), starting, age)
}

/// How long it is until a start of this age is past the quiet, where it is young: what a timer waits to ask for the frame that draws what the quiet kept back.
pub fn until_loading(age: Duration) -> Duration {
    if kept() { LOADING_AFTER.saturating_sub(age) } else { Duration::ZERO }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_wait_for_a_session_is_quiet_for_a_quarter_of_a_second_and_not_after() {
        assert!(loading_young_for(true, true, Duration::ZERO) && loading_young_for(true, true, LOADING_AFTER - MS), "the first 250 ms say nothing");
        assert!(!loading_young_for(true, true, LOADING_AFTER) && !loading_young_for(true, true, LOADING_AFTER * 40), "from 250 ms on the card is as it was");
    }

    #[test]
    fn an_agent_that_is_not_on_its_way_up_has_no_quiet_at_any_age() {
        for age in [Duration::ZERO, LOADING_AFTER - MS, LOADING_AFTER] {
            assert!(!loading_young_for(true, false, age), "an agent that is up or over has no start to be quiet about: {age:?}");
        }
    }

    #[test]
    fn with_no_quiet_the_card_comes_at_once() {
        for age in [Duration::ZERO, LOADING_AFTER - MS] {
            assert!(!loading_young_for(false, true, age), "{age:?}");
        }
    }

    #[test]
    fn what_a_timer_waits_for_is_what_is_left_of_the_quiet() {
        let _on = on_for_test();
        assert_eq!(until_loading(Duration::ZERO), LOADING_AFTER);
        assert_eq!(until_loading(LOADING_AFTER - 50 * MS), 50 * MS);
        assert_eq!(until_loading(LOADING_AFTER), Duration::ZERO);
        assert_eq!(until_loading(LOADING_AFTER * 9), Duration::ZERO, "a start that is past it has nothing left to wait for");
    }

    #[test]
    fn a_test_that_turns_the_quiet_on_gives_it_back() {
        assert!(!kept(), "a test begins with no quiet");
        {
            let _on = on_for_test();
            assert!(kept() && loading_is_young(true, Duration::ZERO) && !loading_is_young(true, LOADING_AFTER));
        }
        assert!(!kept(), "and the next test on this thread finds none");
        assert_eq!(until_loading(Duration::ZERO), Duration::ZERO, "no quiet, nothing to wait for");
    }
}
