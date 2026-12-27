//! Only a recorded local session can be a task destination. A shared session
//! must never resolve by the order of the task book or the pane list.
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Scope<'a> {
    pub owner: &'a str,
    pub project: &'a str,
    pub host: &'a str,
    pub account: &'a str,
}

impl Scope<'_> {
    pub fn admits(self, task: Self) -> bool {
        self == task && self.host.is_empty() && self.account.is_empty() && !self.owner.is_empty() && !self.project.is_empty()
    }
}

/// A missing binding leaves a historical receipt readable. A surviving
/// claim on either identifier must agree on both and on the local provider.
#[derive(Clone, Copy)]
pub(super) struct Origin<'a> {
    pub scope: Scope<'a>,
    pub agent: &'a str,
    pub binding: Option<&'a str>,
    pub thread: Option<&'a str>,
}

impl Origin<'_> {
    pub fn compatible(self, claim: Self) -> bool {
        let named = self.binding.is_some() && self.binding == claim.binding;
        let shared = self.thread.is_some_and(|thread| !thread.is_empty()) && self.thread == claim.thread;
        if !named && !shared {
            return true;
        }
        named && shared && self.scope.admits(claim.scope) && !self.agent.is_empty() && self.agent == claim.agent
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Session<'a> {
    pub agent: &'a str,
    pub thread: &'a str,
    pub folder: &'a Path,
}

impl Session<'_> {
    pub fn matches(self, live: Self, past: Option<(bool, &Path)>) -> bool {
        !self.thread.trim().is_empty() && self.thread.trim() == self.thread
            && !self.agent.is_empty() && self.folder.is_absolute() && self == live
            && past.is_none_or(|(archived, folder)| !archived && folder == self.folder)
    }
}

/// A second operation claiming the same helper makes both links ambiguous.
pub(super) fn sole_claim<'a, T: Eq + 'a>(expected: &T, mut claims: impl Iterator<Item = &'a T>) -> bool {
    claims.next() == Some(expected) && claims.next().is_none()
}

/// A live pane that failed validation is not a closed Thread.
/// Only a user-selected, still linked local session can be resumed.
pub(super) fn may_reconnect(recorded: &str, holder: Result<Option<impl Copy>, ()>, unique: bool) -> bool {
    !recorded.is_empty() && recorded.trim() == recorded && !recorded.chars().any(char::is_control)
        && matches!(holder, Ok(None)) && unique
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reusing_a_secondary_session_cannot_transfer_its_receipt() {
        let scope = Scope { owner: "orbit", project: "field", host: "", account: "" };
        let source = Origin { scope, agent: "local", binding: Some("secondary"), thread: Some("archive-log") };
        let main = Origin { binding: Some("primary"), thread: Some("home"), ..source };
        assert!(source.compatible(main));
        for conflict in [
            Origin { binding: main.binding, ..source },
            Origin { thread: main.thread, ..source },
            Origin { agent: "elsewhere", ..source },
            Origin { scope: Scope { owner: "neighbor", ..scope }, ..source },
            Origin { scope: Scope { project: "sibling", ..scope }, ..source },
            Origin { scope: Scope { account: "changed", ..scope }, ..source },
            Origin { scope: Scope { host: "remote", ..scope }, ..source },
        ] {
            assert!(!source.compatible(conflict));
            assert!(source.compatible(source));
        }
    }

    #[test]
    fn only_a_missing_local_pane_can_reconnect_after_a_stale_claim_clears() {
        for _ in 0..2 {
            for id in ["", " ", " x", "x\n", "a\0b"] {
                assert!(!may_reconnect(id, Ok(None::<u8>), true));
            }
            assert!(!may_reconnect("session", Err::<Option<u8>, _>(()), true));
            assert!(!may_reconnect("session", Ok(Some(8)), true));
            assert!(!may_reconnect("session", Ok(None::<u8>), false));
            assert!(may_reconnect("session", Ok(None::<u8>), true));
        }
    }

    #[test]
    fn archived_reused_and_moved_sessions_fail_closed_then_retry() {
        let root = std::env::temp_dir();
        let other = root.join("elsewhere");
        let target = Session { agent: "alpha", thread: "local-812", folder: &root };
        for _ in 0..2 {
            assert!(!target.matches(target, Some((true, &root))));
            assert!(!target.matches(target, Some((false, &other))));
            assert!(!target.matches(Session { agent: "beta", ..target }, None));
            assert!(!target.matches(Session { folder: &other, ..target }, None));
            assert!(!target.matches(Session { thread: "local-813", ..target }, None));
            assert!(target.matches(target, Some((false, &root))));
        }
    }

    #[test]
    fn siblings_do_not_inherit_grants_or_ambiguous_children() {
        let page = Scope { owner: "north", project: "tools", host: "", account: "" };
        assert!(!page.admits(Scope { owner: "west", ..page }));
        assert!(!page.admits(Scope { project: "web", ..page }));
        assert!(!page.admits(Scope { host: "other", ..page }));
        assert!(!page.admits(Scope { account: "new", ..page }));
        assert!(page.admits(page));
        assert!(!sole_claim(&12, [12, 73].iter()));
        assert!(!sole_claim(&12, [73, 12].iter()));
        assert!(!sole_claim(&12, [73].iter()));
        assert!(!sole_claim(&12, std::iter::empty()));
        assert!(sole_claim(&12, [12].iter()));
    }
}
