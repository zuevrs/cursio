//! The words of an agent that is reaching for its server again, and the way a window says them.
//!
//! Devin tells a turn that lost its road to its server with a notice for each try, and the engine passes that on as the words of `Working` (`Event::Working { doing }`, as it passes on a compaction):
//! one plain sentence that says the agent is reconnecting and, where the agent said both numbers, which try of how many. The sentence goes over the wire in English and in this one form, so that a
//! window of another language reads it back and says it in its own words (`Reconnecting::said`), whichever program made it: a server in English included.

/// That the agent reconnects, and how far its tries have come where it said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reconnecting {
    /// Which try this is and of how many, where the agent said both and the first is one of the second.
    pub attempt: Option<(u32, u32)>,
}

impl Reconnecting {
    /// The tries that the agent said: a number that is missing, zero or more than the count of tries is no count, and the words say no number then.
    pub fn of_tries(attempt: Option<u32>, most: Option<u32>) -> Reconnecting {
        let attempt = match (attempt, most) {
            (Some(number), Some(of)) if (1..=of).contains(&number) => Some((number, of)),
            _ => None,
        };
        Reconnecting { attempt }
    }

    /// The words that the engine tells with `Working`, in English: `Reconnecting…`, or `Reconnecting, attempt 2 of 5…` where the count is known.
    pub fn told(self) -> String {
        match self.attempt {
            Some((number, of)) => format!("Reconnecting, attempt {number} of {of}…"),
            None => "Reconnecting…".to_string(),
        }
    }

    /// What `told` made, read back from the words of `Working`; none for any other words.
    pub fn read(doing: &str) -> Option<Reconnecting> {
        let inner = doing.strip_suffix('…')?.strip_prefix("Reconnecting")?;
        if inner.is_empty() {
            return Some(Reconnecting { attempt: None });
        }
        let (number, of) = inner.strip_prefix(", attempt ")?.split_once(" of ")?;
        let digits = |word: &str| word.bytes().all(|byte| byte.is_ascii_digit()).then(|| word.parse::<u32>().ok()).flatten();
        // A count that `told` would not have made is no word of this form.
        let read = Reconnecting::of_tries(digits(number), digits(of));
        read.attempt.is_some().then_some(read)
    }

    /// The words of the live line and of the pill, in the language of this program.
    pub fn said(self) -> String {
        match self.attempt {
            Some((number, of)) => tr_f!("Reconnecting, attempt {number} of {of}…", number = number, of = of),
            None => tr!("Reconnecting…").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_say_which_try_of_how_many_where_the_agent_said_both() {
        assert_eq!(Reconnecting::of_tries(Some(2), Some(5)).told(), "Reconnecting, attempt 2 of 5…");
        assert_eq!(Reconnecting::of_tries(Some(5), Some(5)).told(), "Reconnecting, attempt 5 of 5…");
    }

    #[test]
    fn a_count_that_is_missing_or_makes_no_sense_leaves_the_number_out() {
        for (attempt, most) in [(Some(2), None), (None, Some(5)), (Some(2), Some(0)), (Some(0), Some(5)), (Some(6), Some(5)), (None, None), (Some(0), Some(0))] {
            assert_eq!(Reconnecting::of_tries(attempt, most).told(), "Reconnecting…", "{attempt:?} of {most:?}");
        }
    }

    #[test]
    fn what_is_told_is_read_back_and_other_words_are_not_taken_for_it() {
        for (attempt, most) in [(Some(1), Some(5)), (Some(2), Some(5)), (Some(5), Some(5)), (None, None), (Some(3), None)] {
            let made = Reconnecting::of_tries(attempt, most);
            assert_eq!(Reconnecting::read(&made.told()), Some(made), "{attempt:?} of {most:?}");
        }
        for other in [
            "",
            "Reconnecting",
            "Reconnecting… soon",
            "Compacting context…",
            "Reconnecting, attempt 6 of 5…",
            "Reconnecting, attempt 0 of 5…",
            "Reconnecting, attempt x of 5…",
            "Reconnecting, attempt +2 of 5…",
            "Reconnecting, attempt 2 of…",
            "Reconnecting, attempt 99999999999 of 5…",
            "Reconnecting to Devin…",
        ] {
            assert_eq!(Reconnecting::read(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_window_says_the_words_in_the_language_of_the_program() {
        assert_eq!(Reconnecting::of_tries(Some(2), Some(5)).said(), "Reconnecting, attempt 2 of 5…");
        assert_eq!(Reconnecting::of_tries(None, None).said(), "Reconnecting…");
    }
}
