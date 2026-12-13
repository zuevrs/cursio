//! What the lists that say what runs share (the list itself is `tray_view.rs`, in the tray of the chip `Running 3`): how long a program has been there, the second it is, the words
//! of a Stop that was pressed (`stop_words`, the table of `words_running`) and `ChatView::running_stop`, which the card of a pane in the window presses too.
//!
//! What a row says of a Stop is the program's word (`running::StopState`), not the window's guess: the first press asks the program to end and the row says so; if it is still
//! there after the wait the word is `Still running` and the button is `Stop anyway`, which is the press that ends it with no asking; a signal that could not be sent says why. The
//! window never says which signal: it says only which program (`Input::StopRun`).

use super::*;
use crate::running::StopState;
use crate::words_running::PROCESSES;

/// How long a program has been there, in the one way the window says a length (`elapsed::span`): `42s`, `5m`, `2h`. A picture to keep has zero.
pub(crate) fn how_long(now: u64, since: u64) -> String {
    crate::elapsed::span(now.saturating_sub(since))
}

/// The second it is, since 1970, for counting how long a program has been there; zero where a picture is kept, so that it reads the same in every draw.
pub(crate) fn now_secs() -> u64 {
    // `widgets::deterministic_clock` exists only where pictures are taken: the app as it ships (`gui` alone) has no such clock to ask, and r190's tip did not compile there.
    #[cfg(feature = "offscreen")]
    if widgets::deterministic_clock() {
        return 0;
    }
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    // In an offscreen build or a test the clock that a script or a test moves (`widgets::advance_clock`) moves the seconds of a program that has been there too, as it
    // moves the time of a message (`when::wall`): a test cannot wait a minute to see the seconds go on (b2694).
    #[cfg(any(feature = "offscreen", test))]
    {
        wall + widgets::clock_ms() / 1000
    }
    #[cfg(not(any(feature = "offscreen", test)))]
    {
        wall
    }
}

impl ChatView {
    /// A press on Stop of a program of the list: the program is told which one, and decides what it means (`running::Watch::stop`).
    pub(crate) fn running_stop(&mut self, pid: i32, cx: &mut Context<Self>) {
        self.tell(&chat::Input::StopRun { pid }, cx);
    }
}

/// What a row says of a Stop that was pressed: the words, the colour of them, and the button that is left, if one is (its label and ink). The words
/// are the table's (`words_running::PROCESSES`), the same for every card of processes.
pub(super) fn stop_words(stop: &StopState, theme: Theme) -> (Option<String>, gpui_kit::Hsla, Option<(&'static str, gpui_kit::Hsla)>) {
    let danger = legible(theme.danger, theme);
    match stop {
        StopState::Running => (None, dim(theme), Some((tr!(PROCESSES.stop), danger))),
        StopState::Asked => (Some(tr!(PROCESSES.asked).to_string()), dim(theme), None),
        StopState::Stuck => (Some(tr!(PROCESSES.still_running).to_string()), legible(theme.warn, theme), Some((tr!(PROCESSES.stop_anyway), danger))),
        StopState::Failed { why } => (Some(PROCESSES.did_not_stop(why)), danger, Some((tr!(PROCESSES.try_again), danger))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_is_the_one_ladder_of_the_window_and_never_below_nothing() {
        assert_eq!(how_long(1_000_042, 1_000_000), "42s");
        assert_eq!(how_long(1_000_600, 1_000_000), "10m");
        assert_eq!(how_long(1_007_200, 1_000_000), "2h");
        assert_eq!(how_long(999, 1_000), "0s", "a program that began after this clock says is just there");
    }

    #[test]
    fn what_a_stop_has_come_to_is_said_in_words_and_leaves_the_button_that_is_the_next_press() {
        let theme = Theme::new(Appearance::Dark);
        let words = |stop: StopState| {
            let (said, _, button) = stop_words(&stop, theme);
            (said, button.map(|(label, _)| label))
        };
        assert_eq!(words(StopState::Running), (None, Some("Stop")));
        assert_eq!(words(StopState::Asked), (Some("Stopping\u{2026}".to_string()), None));
        assert_eq!(words(StopState::Stuck), (Some("Still running".to_string()), Some("Stop anyway")));
        assert_eq!(words(StopState::Failed { why: "not allowed".into() }), (Some("It did not stop: not allowed".to_string()), Some("Try again")));
    }
}
