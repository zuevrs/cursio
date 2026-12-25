#[derive(Debug, PartialEq, Eq)]
pub(super) enum Account {
    Unknown,
    Signing,
    Required,
    Unavailable,
    Responded,
}

/// Readiness alone can also mean the agent is waiting for a login.
pub(super) fn account(ended: bool, signing: bool, asked: bool, replies: usize) -> Account {
    match (ended, signing, asked, replies) {
        (true, ..) => Account::Unavailable,
        (_, true, ..) => Account::Signing,
        (_, _, true, _) => Account::Required,
        (_, _, _, 0) => Account::Unknown,
        _ => Account::Responded,
    }
}

/// A missing identity must never turn a filtered action into an unfiltered one.
pub(super) fn scoped<T: Eq>(expected: Option<T>, current: Option<T>, local: bool, readable: bool) -> Option<T> {
    current.filter(|id| local && readable && expected.as_ref() == Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnect_needs_new_evidence() {
        assert_eq!(account(false, false, false, 0), Account::Unknown);
        assert_eq!(account(false, false, true, 3), Account::Required);
        assert_eq!(account(false, true, true, 3), Account::Signing);
        assert_eq!(account(false, false, false, 4), Account::Responded);
        assert_eq!(account(true, true, false, 4), Account::Unavailable);
    }

    #[test]
    fn switch_or_loss_of_access_cancels_the_press() {
        assert_eq!(scoped(Some(1), Some(2), true, true), None);
        assert_eq!(scoped(Some(1), None, true, true), None);
        assert_eq!(scoped(None::<u8>, None, true, true), None);
        assert_eq!(scoped(Some(2), Some(2), false, true), None);
        assert_eq!(scoped(Some(2), Some(2), true, false), None);
        assert_eq!(scoped(Some(2), Some(2), true, true), Some(2));
    }
}
