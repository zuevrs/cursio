//! A retry returns to the offer. Only a separate press may choose a recipient.
use crate::codex_bridge::subscription::{Mic, Stage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Offer { history: bool, window: bool },
    Cancel,
    Talk { muted: bool },
    Retry,
    Close,
}

pub(super) fn action(stage: Stage, mic: Mic, history: bool, window: bool) -> Action {
    match stage {
        Stage::Offer => Action::Offer { history: history && !window, window },
        Stage::Connecting | Stage::Reconnecting => Action::Cancel,
        Stage::Listening => Action::Talk { muted: mic.requested },
        Stage::Failed | Stage::VoiceUnavailable | Stage::AccountChanged | Stage::DeviceUnavailable | Stage::WindowLost => Action::Retry,
        Stage::Ended => Action::Close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_needs_another_choice_even_if_the_previous_window_is_still_visible() {
        for failure in [Stage::Failed, Stage::AccountChanged, Stage::VoiceUnavailable, Stage::DeviceUnavailable, Stage::WindowLost] {
            assert_eq!(action(failure, Mic::default(), true, true), Action::Retry);
            assert_eq!(action(Stage::Offer, Mic::default(), true, true), Action::Offer { history: false, window: true });
            assert_eq!(action(Stage::Offer, Mic::default(), false, false), Action::Offer { history: false, window: false });
        }
    }

    #[test]
    fn a_late_acknowledgement_does_not_reverse_the_next_press() {
        for requested in [true, false, true] {
            let mic = Mic { requested, applied: !requested, ..Mic::default() };
            assert_eq!(action(Stage::Listening, mic, false, false), Action::Talk { muted: requested });
            assert_eq!(action(Stage::Ended, mic, false, false), Action::Close);
        }
    }
}
