//! A holder in another window cannot be verified against this window's folder.
//! A pending pane skipped by the agent lookup must still block a second resume.
pub(super) fn unique(local: usize, found: bool, elsewhere: bool) -> bool {
    !elsewhere && local == usize::from(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_matched_pane_or_an_unused_session_can_open() {
        assert!(!unique(1, true, true));
        assert!(!unique(0, false, true));
        assert!(unique(0, false, false));
        assert!(unique(1, true, false));
        assert!(!unique(1, false, false));
        assert!(!unique(0, true, false));
        assert!(!unique(2, true, false));
    }
}
