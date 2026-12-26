//! Evidence within one turn, in transcript order. A progress update before a
//! question cannot double as the answer after it.
#[derive(Default)]
pub(super) struct Evidence {
    answer: Option<usize>,
    blocked: bool,
}

impl Evidence {
    pub(super) fn request(&mut self, allowed: bool) {
        self.answer = None;
        self.blocked |= !allowed;
    }

    pub(super) fn message(&mut self, index: usize, text: &str) {
        if text.chars().any(|c| !c.is_control() && !c.is_whitespace()) {
            self.answer = Some(index);
        }
    }

    pub(super) fn final_answer(&self) -> Option<usize> {
        self.answer.filter(|_| !self.blocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
