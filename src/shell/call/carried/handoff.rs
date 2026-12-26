//! Only the initial keyboard transfer has a grace period. A later request
//! cannot stand in for the window that already had the keyboard.
#[derive(Clone, Copy)]
pub(super) enum Handoff {
    Pending,
    Confirmed,
}

impl Handoff {
    pub(super) fn observe(self, handed: bool, pending_in_time: bool) -> Option<Self> {
        if handed {
            Some(Self::Confirmed)
        } else if matches!(self, Self::Pending) && pending_in_time {
            Some(Self::Pending)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Handoff;

    #[test]
    fn repeated_actions_keep_focus_but_a_new_pending_request_cannot_replace_it() {
        let mut state = Handoff::Pending.observe(false, true).unwrap();
        for _ in 0..4 {
            state = state.observe(true, false).unwrap();
        }
        assert!(state.observe(false, true).is_none());
        assert!(state.observe(false, false).is_none());
    }

    #[test]
    fn refusal_and_timeout_do_not_confirm_focus() {
        assert!(Handoff::Pending.observe(false, false).is_none());
    }
}
