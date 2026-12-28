//! A status command runs outside the Thread. Its answer belongs to the
//! original program and cannot attest to a managed account's environment.
use std::path::Path;

#[path = "login/installation.rs"]
pub(crate) mod installation;

#[derive(Default)]
pub(crate) enum StatusRead {
    #[default]
    Idle,
    Running,
    Invalidated,
}

impl StatusRead {
    /// Coalesce focus and command-end notifications into one fresh read.
    pub(crate) fn request(&mut self, force: bool) -> bool {
        if matches!(self, Self::Idle) {
            return true;
        }
        if force {
            *self = Self::Invalidated;
        }
        false
    }

    pub(crate) fn complete(&mut self) -> bool {
        matches!(std::mem::take(self), Self::Running)
    }
}

pub(crate) fn current_status(
    asked: &Path,
    present: Option<&Path>,
    managed: bool,
    answer: Option<bool>,
) -> Option<bool> {
    if managed || present != Some(asked) {
        return None;
    }
    answer
}

/// ACP load can omit the id. An explicit id must identify the requested
/// conversation. A fork's first response creates an id of its own.
pub(crate) fn accepts_session(expected: Option<&str>, returned: Option<Option<&str>>) -> bool {
    // A missing reply id is allowed only for a valid original destination.
    // Adapter ids are opaque (including paths), never normalise one into another.
    let valid = |id: &str| !id.trim().is_empty() && !id.chars().any(char::is_control);
    if expected.is_some_and(|id| !valid(id)) {
        return false;
    }
    match returned {
        None => true,
        Some(Some(id)) if valid(id) => expected.is_none_or(|wanted| wanted == id),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_during_login_discards_the_old_batch_and_allows_retry() {
        let mut read = StatusRead::default();
        assert!(read.request(true));
        read = StatusRead::Running;
        assert!(!read.request(false));
        assert!(!read.request(true));
        assert!(!read.request(true));
        assert!(!read.complete());
        assert!(read.request(true));
        read = StatusRead::Running;
        assert!(read.complete());
        assert!(!read.complete());
    }

    #[test]
    fn a_default_login_cannot_speak_for_a_replacement_or_profile() {
        let program = Path::new("local/agent");
        for answer in [Some(true), Some(false), None] {
            assert_eq!(current_status(program, Some(program), false, answer), answer);
            assert_eq!(current_status(program, Some(program), true, answer), None);
            assert_eq!(current_status(program, Some(Path::new("other/agent")), false, answer), None);
            assert_eq!(current_status(program, None, false, answer), None);
        }
    }

    #[test]
    fn an_omitted_load_id_is_distinct_from_an_invalid_or_unrelated_one() {
        for expected in [None, Some("project/one")] {
            assert!(accepts_session(expected, None));
            assert!(accepts_session(expected, Some(Some("project/one"))));
            assert!(!accepts_session(expected, Some(None)));
            assert!(!accepts_session(expected, Some(Some(" "))));
        }
        assert!(!accepts_session(Some("project/one"), Some(Some("one"))));
    }
}

#[cfg(test)]
#[path = "login/expired_tests.rs"]
mod expired_tests;
