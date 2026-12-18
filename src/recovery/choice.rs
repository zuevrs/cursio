//! What the offer and the start that was held back say to each other (`recovery`): the offer is a window of a process of its own, which says what the person chose by the way it ends, and is told
//! what to offer by one line of text in its environment. Nothing of either is kept on a disk.

use serde::{Deserialize, Serialize};

/// What the person chose in the offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chosen {
    /// Nothing: the offer was ended with Quit, or was killed. Cursio is not started.
    Nothing,
    /// Start as usual: the window of the offer was closed, or could not be shown.
    Start,
    /// Start once without plugins and without the saved tabs.
    Safe,
    /// Go back to the earlier build that was verified.
    Back,
}

impl Chosen {
    /// What the offer's process ends with, for this choice. Zero is what a window that was ended by the system says, so it is "nothing".
    pub(crate) const fn code(self) -> i32 {
        match self {
            Chosen::Nothing => 0,
            Chosen::Start => 20,
            Chosen::Safe => 21,
            Chosen::Back => 22,
        }
    }

    /// What an end of the offer's process says. A process that a signal ended (the person killed it) chose nothing; one that ended with a number that nobody gave (it crashed, it could not
    /// open a window) leaves the person with the start they would have had without an offer.
    pub(crate) fn of_exit(code: Option<i32>) -> Chosen {
        match code {
            None | Some(0) => Chosen::Nothing,
            Some(21) => Chosen::Safe,
            Some(22) => Chosen::Back,
            Some(_) => Chosen::Start,
        }
    }
}

/// The name of the variable that tells a process that it is the offer's window, and what to offer.
pub(crate) const VAR: &str = "CURSIO_RECOVERY_OFFER";

/// What the offer is about.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Facts {
    /// How many starts of this build in a row did not get to a working window.
    pub(crate) failed: u32,
    /// The version of the earlier build that was verified and may be gone back to: none offers no way back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) back: Option<String>,
    /// What the last choice came to, when it did not work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) note: Option<String>,
}

impl Facts {
    /// The line that the environment of the offer's process holds.
    pub(crate) fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// What a line says; none for a line that is not what `text` makes.
    pub(crate) fn of_text(text: &str) -> Option<Facts> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_is_told_by_its_own_number_and_read_back() {
        for chosen in [Chosen::Nothing, Chosen::Start, Chosen::Safe, Chosen::Back] {
            assert_eq!(Chosen::of_exit(Some(chosen.code())), chosen);
        }
    }

    #[test]
    fn a_process_that_was_killed_chose_nothing_and_one_that_crashed_leaves_the_usual_start() {
        assert_eq!(Chosen::of_exit(None), Chosen::Nothing, "a signal ended it: the person ended it");
        assert_eq!(Chosen::of_exit(Some(101)), Chosen::Start, "a panic");
        assert_eq!(Chosen::of_exit(Some(1)), Chosen::Start);
        assert_eq!(Chosen::of_exit(Some(-1)), Chosen::Start);
    }

    #[test]
    fn the_facts_make_one_line_and_a_line_that_is_not_theirs_says_nothing() {
        let facts = Facts { failed: 2, back: Some("0.1.0-alpha.12".into()), note: Some("a \"quoted\" word\nand a second line".into()) };
        let text = facts.text();
        assert!(!text.contains('\n'), "one line: {text}");
        assert_eq!(Facts::of_text(&text), Some(facts));
        assert_eq!(Facts::of_text(""), None);
        assert_eq!(Facts::of_text("not json"), None);
        assert_eq!(Facts::of_text(r#"{"failed":3}"#), Some(Facts { failed: 3, back: None, note: None }));
    }
}
