//! A popup belongs to both the conversation and the assistant binding that opened it.
pub(super) fn current<C: Eq, B: Eq>(owner: &(C, B), call: &C, binding: &B) -> bool {
    &owner.0 == call && &owner.1 == binding
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_clicks_cannot_reach_another_assistant_or_a_restarted_call() {
        let owner = (7, ("first", 1));
        assert!(current(&owner, &7, &("first", 1)));
        assert!(!current(&owner, &7, &("second", 1)));
        assert!(!current(&owner, &7, &("first", 2)));
        assert!(!current(&owner, &8, &("first", 1)));
    }
}
