//! A task can take the owner's saved profile only through its reviewed packet.
use super::*;
use crate::assistant_grants::packet::{MOST_PASSAGE, MOST_PASSAGES, PERSONALITY_SOURCE};
use crate::assistants::record::Assistant;

fn instructions(one: &Assistant) -> Option<String> {
    if one.role.trim().is_empty() && one.conversation_rules.trim().is_empty() {
        return None;
    }
    // Same bounded formatter as a Thread. No decisions, logs or parent messages.
    let text = crate::acp::standing_note_for(&one.name, &one.role, &one.conversation_rules, "");
    (text.len() <= MOST_PASSAGE && crate::report::redact(&text) == text).then_some(text)
}

pub(super) fn matches_profile(one: &Assistant, item: &Piece) -> bool {
    item.label == PERSONALITY_SOURCE && instructions(one).as_deref() == Some(item.text.as_str())
}

impl Workspace {
    pub(super) fn personality_piece(&self, grant: &Grant) -> Option<Piece> {
        let preview = grant.shown.as_ref()?;
        if grant.state != GrantState::Offered || preview.passages().len() >= MOST_PASSAGES
            || preview.passages().iter().any(|part| part.source == PERSONALITY_SOURCE)
        {
            return None;
        }
        let people = self.delegate.stores.people.read();
        let one = crate::assistant_grants::rule::held(&people, &grant.owner, &grant.project, &grant.standing).ok()?;
        let text = instructions(one)?;
        if preview.brief().contains(&text) || preview.brief().len() + text.len() + 128 > crate::assistant_tasks::propose::MOST_PACKET {
            return None;
        }
        let digest = crate::sha256::hex(text.as_bytes());
        Some(Piece {
            id: format!("persona-{}-{digest}", grant.operation),
            kind: DelegateKind::Passage,
            label: PERSONALITY_SOURCE.to_owned(),
            text,
            out: true,
        })
    }
}
