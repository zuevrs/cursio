//! The accounts of an agent as the rotation tries them from the one in use: which it moves to, and which it passes by on the way and why.
//!
//! One place answers it for everything that picks an account or says which will be picked: the Accounts page (`standing`), `Switch account` of a Thread that ran into a limit
//! (`another_ready_profile_in`) and the rotation at a limit (`rotate_on_limit_with_error_in`). What the page says is next is so the account that they move to, in the order the person
//! put the accounts in (`order`) or, where nobody did, in the order of their names.
//!
//! The rule is the one the rotation always had: from the account in use onward, wrapping round, the first account that is ready (`Ok`), and failing that the first that is close to its
//! limit (`Warning`); one that is out stays out until its window resets (`QuotaStatus::effective`). The account in use is never the one it moves to.

use super::*;

/// Why the rotation passes an account by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// It is at its limit, and the rotation does not move to an account that is out. `reset_at` is when it is back, where the limit said so.
    Out { reset_at: Option<i64> },
    /// It is close to its limit while another account is ready: the rotation moves to one that is close only when none is ready.
    Close,
}

/// The accounts other than the one in use, sorted by how the rotation takes them, each kind in the order it tries them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tried {
    /// Ready (`Ok` at `now`): the rotation moves to the first of these.
    pub ready: Vec<usize>,
    /// Close to their limit: the rotation moves to the first of these where none is ready.
    pub close: Vec<usize>,
    /// At their limit at `now`: never moved to.
    pub out: Vec<usize>,
}

impl Tried {
    /// The accounts of `profiles` after the one at `from` (none: from the first), wrapping round and leaving `from` itself out, sorted by how they stand at `now`. Each answer is an index into
    /// `profiles`, which are in the order of `profile_names_in`.
    pub(crate) fn after(profiles: &[ProfileInfo], from: Option<usize>, now: i64) -> Tried {
        let len = profiles.len();
        let mut sorted = Tried::default();
        if len == 0 {
            return sorted;
        }
        let start = from.map_or(0, |at| (at + 1) % len);
        for at in (0..len).map(|step| (start + step) % len).filter(|at| Some(*at) != from) {
            match profiles[at].status.effective(now) {
                QuotaStatus::Ok => sorted.ready.push(at),
                QuotaStatus::Warning => sorted.close.push(at),
                QuotaStatus::Exhausted { .. } => sorted.out.push(at),
            }
        }
        sorted
    }

    /// A stored name can outlive its directory. Keep it visible for repair,
    /// but never hand it to a new process or let it hide a working fallback.
    pub(crate) fn available(&self, base: &Path, product: Product, profiles: &[ProfileInfo]) -> Option<usize> {
        self.ready.iter().chain(&self.close).copied()
            .find(|&at| require_folder(base, product, &profiles[at].profile).is_ok())
    }

    /// The account the rotation moves to: the first that is ready, or failing that the first that is close to its limit; never one that is out.
    pub(crate) fn next(&self) -> Option<usize> {
        self.ready.first().or_else(|| self.close.first()).copied()
    }

    /// Why the rotation passes the account at `at` by, where it does: an account that is out always, and one that is close while another is ready. None for the account that is moved to, for one that is
    /// ready (it is only later), and for the account in use, which is not among them.
    pub(crate) fn skip_of(&self, at: usize, profiles: &[ProfileInfo], now: i64) -> Option<Skip> {
        if self.out.contains(&at) {
            Some(Skip::Out { reset_at: profiles[at].status.effective(now).reset_at() })
        } else if !self.ready.is_empty() && self.close.contains(&at) {
            Some(Skip::Close)
        } else {
            None
        }
    }
}
