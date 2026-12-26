use crate::send_policy::{Shown, Who};

#[derive(Default)]
pub(super) struct LastLook {
    checked: Option<(Who, Shown, u64)>,
}

impl LastLook {
    // A resumed log can reuse the old event count. Only the actual evidence
    // consumed by reconcile and the owner of those rows identify a repeat.
    pub(super) fn unchanged(&self, now: &Who, shown: Shown, rev: u64) -> bool {
        self.checked.as_ref().is_some_and(|(who, rows, book)| who == now && *rows == shown && *book == rev)
    }

    pub(super) fn remember(&mut self, now: Who, shown: Shown, rev: u64) {
        self.checked = Some((now, shown, rev));
    }
}

pub(super) fn retry_ready(connected: bool, declared: bool, account_moved: impl FnOnce() -> bool) -> bool {
    connected && declared && !account_moved()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::send_policy::{Pending, Standing, settled};

    #[test]
    fn replay_checks_the_owner_and_the_first_completed_turn_even_at_the_same_revision() {
        let mut last = LastLook::default();
        let a = Who { agent: "a".into(), session: Some("shared".into()), ..Who::default() };
        let b = Who { agent: "b".into(), ..a.clone() };
        let one = Shown { users: 1, ended: 0 };
        last.remember(b, one, 3);
        assert!(!last.unchanged(&a, one, 3));
        let mut pending = [
            Pending { standing: Standing::Unknown, rows_before: 0 },
            Pending { standing: Standing::Accepted, rows_before: 0 },
        ];
        assert_eq!(settled(&pending, one), [Standing::Unknown, Standing::Accepted]);
        last.remember(a.clone(), one, 3);
        assert!(last.unchanged(&a, one, 3));
        pending[0].standing = Standing::Accepted;
        assert!(!last.unchanged(&a, one, 4));
        assert_eq!(settled(&pending, one), [Standing::Taken, Standing::Accepted]);
        let both = Shown { users: 2, ended: 0 };
        assert!(!last.unchanged(&a, both, 4));
        last.remember(a.clone(), both, 4);
        let done = Shown { ended: 1, ..both };
        assert!(!last.unchanged(&a, done, 4));
        assert_eq!(settled(&pending, done), [Standing::Finished, Standing::Taken]);
    }

    #[test]
    fn a_reconnected_link_waits_for_identity_and_rechecks_the_account_on_press() {
        let mut sent = Vec::new();
        for (connected, declared, moved) in [(false, true, false), (true, false, false), (true, true, true), (true, true, false)] {
            if retry_ready(connected, declared, || moved) {
                sent.push((connected, declared, moved));
            }
        }
        assert_eq!(sent, [(true, true, false)]);
    }
}
