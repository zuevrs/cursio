use super::policy;
use crate::assistant_grants::{
    book::Book,
    record::{By, Grant, Rule, RuleState, State, Why},
    refusal::Refused,
};

#[derive(Clone, PartialEq)]
pub(super) enum Target {
    Standing(Rule),
    Once(Grant),
}

/// Count approvals by provenance. Another rule can cover the same task.
pub(super) fn outstanding(book: &Book, r: &Rule, now: u64) -> usize {
    book.grants().iter().filter(|g| g.owner == r.owner && g.project == r.project && g.state == State::Given
        && g.until > now && matches!(&g.by, Some(By::Rule { rule }) if rule == &r.id)).count()
}

pub(super) fn remaining(book: &Book, r: &Rule, now: u64) -> Option<u32> {
    policy::revocable(r.is_active(), matches!(r.state, RuleState::Spent { .. }), r.used, r.uses, now, r.until,
        || outstanding(book, r, now) > 0)
}

impl Target {
    pub(super) fn revoke(&self, book: &mut Book, revision: u64, now: u64) -> Result<(), Refused> {
        match self {
            Self::Standing(r) if remaining(book, r, now).is_some() && policy::current(r, book.rule(&r.id), revision, book.revision(), now, r.until) => {
                // The ledger cascades by rule id. Reject inconsistent links before that write.
                if book.grants().iter().any(|g| g.state == State::Given && matches!(&g.by, Some(By::Rule { rule }) if rule == &r.id)
                    && (g.owner != r.owner || g.project != r.project)) {
                    return Err(Refused::Changed("permission"));
                }
                book.revoke_rule(&r.id, now)
            }
            Self::Once(g) if g.state == State::Given && policy::current(g, book.live_of(&g.operation), revision, book.revision(), now, g.until) => {
                book.revoke(&g.id, Why::Person, now)
            }
            _ => Err(Refused::Changed("permission")),
        }
    }
}
