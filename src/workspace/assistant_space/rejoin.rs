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

/// Candidates arrive newest first, already scoped to one assistant and Project.
/// Keep a stopped startup reachable for repair only if it is the sole recovery path.
pub(crate) fn pending<T>(candidates: impl Iterator<Item = T>, saved: bool, stopped: impl Fn(&T) -> bool) -> Option<T> {
    let mut fallback = None;
    for candidate in candidates {
        if !stopped(&candidate) {
            return Some(candidate);
        }
        if !saved && fallback.is_none() {
            fallback = Some(candidate);
        }
    }
    fallback
}

#[cfg(test)]
mod selection {
    use super::pending;

    #[test]
    fn a_stopped_worker_never_displaces_a_conversation_or_a_live_start() {
        for _ in 0..4 {
            assert_eq!(pending([9, 7].into_iter(), true, |_| true), None);
            assert_eq!(pending([9, 7].into_iter(), false, |_| true), Some(9));
            assert_eq!(pending([9, 7, 5].into_iter(), true, |id| *id == 9), Some(7));
            assert_eq!(pending([9, 7].into_iter(), false, |id| *id == 9), Some(7));
        }
    }

    #[test]
    fn switching_owners_and_projects_never_borrows_a_neighbours_worker() {
        let panes = [(1, 1, true), (2, 1, false), (1, 2, false)];
        for (owner, project, expected) in [(1, 1, None), (2, 1, Some(1)), (1, 2, Some(2)), (2, 2, None)] {
            let candidates = panes.iter().enumerate().filter(|(_, (a, p, _))| (*a, *p) == (owner, project));
            assert_eq!(pending(candidates, true, |(_, pane)| pane.2).map(|(index, _)| index), expected);
        }
    }
}

/// A resume with a target can only return to its original binding. Starting
/// over without a target can instead create a sibling with a new session.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Return {
    Wait,
    Existing,
    Fresh,
}

pub(super) fn valid_session(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && !id.chars().any(char::is_control)
}

pub(crate) fn destination(expected: Option<&str>, reported: &str, original: bool, occupied: bool) -> Return {
    if occupied || !valid_session(reported) || expected.is_some_and(|id| id != reported) {
        Return::Wait
    } else if original {
        Return::Existing
    } else if expected.is_none() {
        Return::Fresh
    } else {
        Return::Wait
    }
}

#[cfg(test)]
mod replacement {
    use super::{destination, Return::*};

    #[test]
    fn malformed_provider_reply_does_not_consume_a_retry() {
        for id in ["one\ntwo", "a\0b", "x\u{85}y"] {
            assert_eq!(destination(None, id, false, false), Wait);
            assert_eq!(destination(Some(id), id, true, false), Wait);
        }
        assert_eq!(destination(Some("valid"), "valid", true, false), Existing);
    }

    #[test]
    fn only_a_verified_original_or_an_unclaimed_fresh_start_can_return() {
        for target in [None, Some("winter")] {
            assert_eq!(destination(target, "winter", true, true), Wait);
            assert_eq!(destination(target, "winter", true, false), Existing);
            assert_eq!(destination(target, "foreign", false, true), Wait);
            assert_eq!(destination(target, " ", false, false), Wait);
        }
        assert_eq!(destination(Some("winter"), "autumn", true, false), Wait);
        assert_eq!(destination(Some("winter"), "winter", false, false), Wait);
        assert_eq!(destination(None, "spring", false, false), Fresh);
    }
}
