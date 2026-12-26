//! Evidence within one turn, in transcript order. A progress update before a
//! question cannot double as the answer after it.
#[derive(Default)]
pub(super) struct Evidence {
    answer: Option<usize>,
    blocked: bool,
    heard: bool,
}

impl Evidence {
    pub(super) fn request(&mut self, allowed: bool) {
        self.heard = true;
        self.answer = None;
        self.blocked |= !allowed;
    }

    pub(super) fn message(&mut self, index: usize, text: &str) {
        self.heard = true;
        if text.chars().any(|c| !c.is_control() && !c.is_whitespace()) {
            self.answer = Some(index);
        }
    }

    /// Only a distinct follow-up with a clean footer and no messages or
    /// questions can finish silently. A blank message is still a message.
    pub(super) fn silent_completion(&self, separate: bool) -> bool {
        separate && !self.heard
    }

    pub(super) fn final_answer(&self) -> Option<usize> {
        self.answer.filter(|_| !self.blocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_completion_needs_a_boundary_and_no_answer_attempt_or_question() {
        let mut turn = Evidence::default();
        assert!(!turn.silent_completion(false));
        assert!(turn.silent_completion(true));
        turn.message(2, " ");
        assert!(!turn.silent_completion(true));
        for allowed in [true, false] {
            let mut turn = Evidence::default();
            turn.request(allowed);
            assert!(!turn.silent_completion(true));
        }
    }

    #[test]
    fn permission_requires_a_subsequent_answer() {
        for allowed in [true, false] {
            let mut turn = Evidence::default();
            turn.message(1, "progress");
            turn.request(allowed);
            turn.message(3, " \n\0");
            assert_eq!(turn.final_answer(), None);
            turn.message(4, "summary");
            assert_eq!(turn.final_answer(), allowed.then_some(4));
        }
    }

    #[test]
    fn accepting_a_second_request_does_not_undo_a_refusal() {
        let mut turn = Evidence::default();
        turn.request(false);
        turn.request(true);
        turn.message(5, "partial");
        assert_eq!(turn.final_answer(), None);
    }
}
