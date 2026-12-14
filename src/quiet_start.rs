//! The quiet at the open of a Thread (`build240`, his A709 and A710: «может тогда не показывать что они грузятся при открытии? только попапы когда проблема?»,
//! and his answer after the study of how ten apps do it, which show nothing when a Thread opens).
//!
//! An agent that is on its way up is not a thing to tell a person about: every new tab said `Starting X…` for a few seconds and took it back, and each of those
//! lines was noise that a person had to read to know that nothing was wrong. The field is there at once and takes words; the line of the start comes only when
//! the start is no ordinary one (`live_line::START_AFTER`, six seconds from its beginning since fix478, his A998d, where it was two and the starts of his own window take
//! 3.6 to 4.7 s, and the room and the pill that need that line come with it); and a
//! start that goes on for too long is not a popup but a card in the Thread that stays (`chat_states::words::DID_NOT_START`).
//!
//! What is here is the other half of the quiet: the page of the wait for a saved session that Cursio cannot read here (Cursor Agent and OpenCode keep their
//! sessions where only they can read them, so there are no rows to show while the agent comes up) says nothing for its first `LOADING_AFTER`, 400 ms, so that
//! a session that comes at once shows nothing at all, and the page that comes after it is one whole block (a spinner, with its one line and its door hung under it when their time comes). It is arithmetic of a duration, so that no part of the window reads a clock of its own:
//! whoever draws is told how old the start is (`Terminal::start_age`).
//!
//! The quiet is on in the app. A run that a script drives and does not step has the card from the first frame, as the line of the start always had
//! (`live_line::start_steady`): such a run draws only where a step looks, and 400 ms of the real clock is nothing it can wait on. In the unit
//! tests of the window it is OFF unless a test turns it on (`on_for_test`): the many tests that are about what the card says draw a pane at once.

use std::time::{Duration, Instant};

/// How long the wait for a session is quiet: for this long after the pane was asked for its start the room says nothing of it. It is the first rung of the ladder of every wait
/// (`wait_ladder::WORD_AT`, 400 ms: the page is one block that comes once and whole, and a session that comes within it shows no page at all).
pub const LOADING_AFTER: Duration = crate::wait_ladder::WORD_AT;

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

/// How long a saved Thread that has just loaded takes to come in: the table's 150 ms (`design::motion::NORMAL`, with its `ARRIVE` curve that the window applies).
pub const LIST_COMES_IN: Duration = crate::design::motion::NORMAL;

/// The arrival of a saved Thread's list (`b2019`, F05 of the study of the Thread's feel): once the wait for the session is over, the WHOLE list goes from clear to
/// whole over `LIST_COMES_IN`, and not a row at a time, instead of every row standing in one frame. The quiet above is the half of it that says nothing for the first
/// 400 ms; this is the other half, the moment the rows come. It happens only for a list that was hidden before (the page of the wait, the card of a failure)
/// and is hidden no more: a Thread that is opened with its rows in sight, a turn that is alive in it and a row that is added never begin one. It keeps no clock of its
/// own, it is told the time of each frame.
#[derive(Debug, Default)]
pub struct ListFade {
    /// The last frame that was drawn hid the list: the next that does not is the arrival.
    hidden: bool,
    /// When the arrival began, while it goes on.
    began: Option<Instant>,
}

impl ListFade {
    /// How far the arrival is in the frame at `now`: 0.0 in the frame that begins it, 1.0 when it is over or there is none (the window turns this into an opacity with
    /// the table's curve). `hides` is whether this frame hides the list, and `moves` whether motion is wanted in it (`widgets::moves`: not for reduced motion, a
    /// still picture or a scripted run, which have the list whole at once).
    pub fn progress(&mut self, hides: bool, moves: bool, now: Instant) -> f32 {
        if hides {
            self.hidden = true;
            self.began = None;
            return 1.0;
        }
        if !moves {
            self.hidden = false;
            self.began = None;
            return 1.0;
        }
        if std::mem::take(&mut self.hidden) {
            self.began = Some(now);
        }
        let Some(began) = self.began else { return 1.0 };
        let done = now.saturating_duration_since(began).as_secs_f32() / LIST_COMES_IN.as_secs_f32();
        if done >= 1.0 {
            self.began = None;
            return 1.0;
        }
        done
    }

    /// Whether an arrival is going on: the window asks for a frame while it is.
    pub fn is_going(&self) -> bool {
        self.began.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_wait_for_a_session_is_quiet_for_400_ms_and_not_after() {
        assert_eq!(LOADING_AFTER, Duration::from_millis(400), "the first rung of the ladder (mended to the new fact: it was a quarter of a second)");
        assert!(loading_young_for(true, true, Duration::ZERO) && loading_young_for(true, true, LOADING_AFTER - MS), "the first 400 ms say nothing");
        assert!(!loading_young_for(true, true, LOADING_AFTER) && !loading_young_for(true, true, LOADING_AFTER * 40), "from 400 ms on the page is there");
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

    /// A list that was hidden in one frame and is in sight in the `frames` after it, one every `step`: how far the arrival is in each, the first being the
    /// frame that the card went in.
    fn arrival(moves: bool, step: Duration, frames: usize) -> Vec<f32> {
        let (mut fade, base) = (ListFade::default(), Instant::now());
        assert_eq!(fade.progress(true, moves, base), 1.0, "a frame that hides the list has nothing to fade");
        (0..frames).map(|n| fade.progress(false, moves, base + step * n as u32)).collect()
    }

    #[test]
    fn a_list_that_comes_back_from_the_wait_comes_in_over_150_ms_whole() {
        assert_eq!(LIST_COMES_IN, Duration::from_millis(150), "the table's normal time");
        let seen = arrival(true, 50 * MS, 5);
        assert_eq!(seen[0], 0.0, "the frame that the card went in is clear");
        assert!((seen[1] - 1.0 / 3.0).abs() < 1e-3 && (seen[2] - 2.0 / 3.0).abs() < 1e-3, "and it goes up by the clock, not by the count of frames: {seen:?}");
        assert_eq!((seen[3], seen[4]), (1.0, 1.0), "at 150 ms it is whole and stays");
    }

    #[test]
    fn a_list_that_was_never_hidden_never_fades() {
        let (mut fade, base) = (ListFade::default(), Instant::now());
        for n in 0..8u32 {
            assert_eq!(fade.progress(false, true, base + 20 * MS * n), 1.0, "a Thread opened with its rows in sight, or a turn that is alive in one, draws them whole");
            assert!(!fade.is_going());
        }
    }

    #[test]
    fn with_no_motion_the_list_is_whole_at_once_and_the_arrival_is_not_kept_for_later() {
        assert_eq!(arrival(false, 50 * MS, 4), vec![1.0; 4], "a scripted run, a still picture and reduced motion have no fade");
        let (mut fade, base) = (ListFade::default(), Instant::now());
        fade.progress(true, true, base);
        assert_eq!(fade.progress(false, false, base + 10 * MS), 1.0);
        assert_eq!(fade.progress(false, true, base + 20 * MS), 1.0, "motion that comes back later does not find an arrival that was never drawn");
        assert!(!fade.is_going());
    }

    #[test]
    fn the_arrival_happens_once_for_a_load_and_a_new_wait_begins_another() {
        let (mut fade, base) = (ListFade::default(), Instant::now());
        fade.progress(true, true, base);
        assert_eq!(fade.progress(false, true, base + 10 * MS), 0.0);
        assert!(fade.is_going());
        assert_eq!(fade.progress(false, true, base + 400 * MS), 1.0, "past 150 ms it is done");
        assert!(!fade.is_going(), "and no frame is asked for after it");
        assert_eq!(fade.progress(false, true, base + 420 * MS), 1.0, "a later frame of the same list does not begin it again");
        fade.progress(true, true, base + 500 * MS);
        assert_eq!(fade.progress(false, true, base + 520 * MS), 0.0, "a wait that comes again brings its own");
        fade.progress(true, true, base + 530 * MS);
        assert!(!fade.is_going(), "a wait that begins in the middle of an arrival ends it");
    }
}
