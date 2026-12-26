//! The adapter can keep saying ready after a refused turn. Recovery belongs
//! to one conversation, and never provides credentials or a turn to replay.
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in crate::chat_ui) struct Recovery {
    pub(super) owner: Option<PathBuf>,
    pending: bool,
    replies: usize,
    live_turn: bool,
    attempt: Option<u32>,
    challenge: Option<u64>,
}

impl Recovery {
    pub(super) fn pending(&self, owner: Option<&Path>) -> bool {
        self.pending && self.owner.as_deref() == owner && owner.is_some()
    }

    pub(super) fn observe(&mut self, owner: PathBuf, challenge: Option<u64>, replies: usize, run: u32, loaded: bool) {
        if self.owner.as_ref() != Some(&owner) {
            let pending = crate::os_fs::read_plain(&owner, 1).as_deref() == Some("1");
            *self = Self { owner: Some(owner), pending, replies, ..Self::default() };
        }
        if challenge.is_some() {
            if !self.pending || challenge != self.challenge || self.attempt.is_some_and(|prior| run > prior) {
                self.require();
            }
        } else if self.pending && loaded && ((self.live_turn && replies > self.replies) || self.attempt.is_some_and(|prior| run > prior)) {
            self.pending = false;
            self.live_turn = false;
            self.attempt = None;
            if let Some(file) = &self.owner {
                let _ = std::fs::remove_file(file);
            }
        }
        self.challenge = challenge;
        if !self.live_turn {
            self.replies = replies;
        }
    }

    pub(in crate::chat_ui) fn checking(&self) -> bool {
        self.attempt.is_some()
    }

    pub(super) fn turn_started(&mut self, replies: usize) {
        if self.pending && !self.live_turn {
            self.replies = replies;
            self.live_turn = true;
        }
    }

    pub(super) fn require(&mut self) {
        self.live_turn = false;
        self.attempt = None;
        if !self.pending && let Some(file) = &self.owner {
            self.pending = true;
            let _ = crate::atomic_file::write_quick(file, b"1", crate::atomic_file::PRIVATE);
        }
    }

    pub(super) fn begin(&mut self, owner: &Path, run: u32, idle: bool, same_profile: impl FnOnce() -> bool) -> bool {
        if !self.pending(Some(owner)) || self.attempt.is_some() || !idle || !same_profile() {
            return false;
        }
        self.attempt = Some(run);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_frame_of_the_same_card_cannot_repeat_an_attempt() {
        let scratch = crate::testkit::scrollsave::use_test_draft_dir("login-hold");
        let at = scratch.path().join("waiting");
        let mut state = Recovery::default();
        state.observe(at.clone(), Some(5), 3, 1, false);
        assert!(state.begin(&at, 1, true, || true));
        state.observe(at.clone(), Some(5), 3, 1, false);
        assert!(state.checking());
        assert!(!state.begin(&at, 1, true, || true));
        state.observe(at.clone(), Some(6), 3, 2, false);
        assert!(!state.checking());
        assert!(state.pending(Some(&at)));
        state.observe(at.clone(), None, 3, 2, true);
        assert!(state.pending(Some(&at)));
        state.observe(at.clone(), None, 4, 2, true);
        assert!(state.pending(Some(&at)));
        state.turn_started(4);
        state.observe(at.clone(), None, 5, 2, true);
        assert!(!state.pending(Some(&at)));
    }

    #[test]
    fn failed_reauth_reopen_and_stale_ready_are_not_a_success() {
        let scratch = crate::testkit::scrollsave::use_test_draft_dir("login-reopen");
        let one = scratch.path().join("first");
        let other = scratch.path().join("second");
        let mut state = Recovery::default();
        state.observe(one.clone(), Some(8), 4, 3, false);
        for _ in 0..2 {
            state = Recovery::default();
            state.observe(one.clone(), None, 4, 3, true);
            assert!(state.pending(Some(&one)));
            assert!(!state.begin(&other, 3, true, || true));
            assert!(!state.begin(&one, 3, true, || false));
            assert!(!state.begin(&one, 3, false, || true));
            assert!(state.begin(&one, 3, true, || true));
            assert!(!state.begin(&one, 3, true, || true));
            state.observe(one.clone(), None, 4, 3, true);
            assert!(state.pending(Some(&one)));
            state.observe(one.clone(), Some(8), 4, 3, false);
        }
        state.observe(other.clone(), None, 4, 3, true);
        assert!(!state.pending(Some(&other)));
        state.observe(one.clone(), None, 4, 3, true);
        assert!(state.begin(&one, 3, true, || true));
        state.observe(one.clone(), None, 4, 4, false);
        state.observe(one.clone(), None, 4, 4, true);
        assert!(!state.pending(Some(&one)));
        assert!(!state.begin(&one, 3, true, || true));
        assert!(!one.exists());
    }
}
