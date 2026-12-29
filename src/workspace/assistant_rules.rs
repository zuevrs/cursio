//! Keep disk reads and the revocation transaction outside ChatView.
#![cfg(feature = "gui")]

use crate::assistant_grants::handoffs::Handoffs;
use crate::assistant_grants::rule_offer::{OfferRejection, StandingRuleSummary};
use crate::assistant_tasks::file::Found;
use crate::assistants::id::{AssistantId, ProjectId};

pub(super) fn standing_rules(door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId)
    -> Result<Vec<StandingRuleSummary>, OfferRejection>
{
    let book = door.grants.read();
    if !matches!(book.found(), Found::Read | Found::Nothing) || !book.unread().is_empty() {
        return Err(OfferRejection::Storage);
    }
    Ok(StandingRuleSummary::list(&book, owner, project, door.grants.now()))
}

/// Pass the original row and the current pane identity. Refresh after either outcome.
/// Replaying a failed press against a newer revision would bypass the comparison.
pub(super) fn revoke(door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId, row: &StandingRuleSummary)
    -> Result<(), OfferRejection>
{
    row.revoke(door, owner, project)
}

use crate::assistant_grants::book::Bounds;
use crate::assistant_grants::id::{GrantId, RuleId};
use crate::assistant_grants::rule_offer::{Execution, RuleOffer};

pub(super) fn prepare(door: &Handoffs<'_>, source: &GrantId, bounds: Bounds, execution: Execution)
    -> Result<RuleOffer, OfferRejection>
{
    RuleOffer::prepare(door, source, bounds, execution)
}

pub(super) fn press(door: &Handoffs<'_>, offer: RuleOffer, source: &GrantId, owner: &AssistantId,
    project: &ProjectId, bounds: Bounds, execution: Execution) -> Result<RuleId, OfferRejection>
{
    let book = door.grants.read();
    let grant = book.grant(source).ok_or(OfferRejection::Changed)?;
    if grant.owner != *owner || grant.project != *project || prepare(door, source, bounds, execution)? != offer {
        return Err(OfferRejection::Changed);
    }
    offer.press(door, owner, project, &grant.task, bounds, execution)
}

// AssistantSpace events can be logged. Never format a ledger record into the event.
impl std::fmt::Debug for StandingRuleSummary {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_tuple(stringify!(StandingRuleSummary)).field(self.id()).finish()
    }
}
