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
