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

impl Account {
    pub(super) fn reconnect(&self) -> bool {
        matches!(self, Self::Required | Self::Signing)
    }
}

pub(in super::super) fn activation(key: &str, plain: bool, held: bool) -> bool {
    plain && !held && matches!(key, "enter" | "space")
}

pub(super) fn current_calls(first_voice: bool, fork: bool, brief: usize, history: usize) -> bool {
    first_voice && !fork && brief == 0 && history == 0
}

/// The title can stay the same across a switch. Check both the assistant binding and the live session.
pub(super) fn same_page<T: Eq>(expected: &Option<T>, current: &Option<T>, session: Option<&str>, live: Option<&str>) -> bool {
    expected == current && session == live
}

pub(super) fn belongs_to(binding: Option<&str>, here: &str, active: bool) -> bool {
    active && binding.unwrap_or_default() == here
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_the_same_vendor_with_a_different_binding_or_session_cancels_the_click() {
        assert!(same_page(&Some(7), &Some(7), Some("a"), Some("a")));
        assert!(!same_page(&Some(7), &Some(8), Some("a"), Some("a")));
        assert!(!same_page(&Some(7), &Some(7), Some("a"), Some("b")));
        assert!(!same_page(&Some(7), &None, Some("a"), None));
    }

    #[test]
    fn retired_and_unrelated_chats_cannot_supply_a_model_or_inventory() {
        assert!(!belongs_to(Some("one"), "two", true));
        assert!(!belongs_to(None, "two", true));
        assert!(!belongs_to(Some("one"), "one", false));
        assert!(belongs_to(Some("one"), "one", true));
        assert!(belongs_to(None, "", true));
    }


    #[test]
    fn only_a_current_login_prompt_redirects_to_the_thread() {
        assert!(account(false, true, false, 0).reconnect());
        assert!(account(false, false, true, 1).reconnect());
        assert!(!account(true, true, true, 1).reconnect());
        assert!(!account(false, false, false, 0).reconnect());
    }

    #[test]
    fn carried_calls_are_not_a_live_inventory() {
        assert!(current_calls(true, false, 0, 0));
        assert!(!current_calls(false, false, 0, 0));
        assert!(!current_calls(true, true, 0, 0));
        assert!(!current_calls(true, false, 1, 0));
        assert!(!current_calls(true, false, 0, 1));
    }

    #[test]
    fn a_shortcut_or_repeat_cannot_open_another_page() {
        for key in ["enter", "space"] {
            assert!(activation(key, true, false));
            assert!(!activation(key, false, false));
            assert!(!activation(key, true, true));
        }
        assert!(!activation("escape", true, false));
    }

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
