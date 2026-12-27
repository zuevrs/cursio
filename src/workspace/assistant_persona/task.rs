//! A task can take the owner's saved profile only through its reviewed packet.
use super::*;
use crate::assistant_grants::packet::{MOST_PASSAGE, MOST_PASSAGES, PERSONALITY_SOURCE};
use crate::assistants::record::Assistant;

fn instructions(one: &Assistant) -> Option<String> {
    let (role, rules) = crate::assistants::persona_save::reviewed_fields(one)?;
    if role.is_empty() && rules.is_empty() {
        return None;
    }
    // Same bounded formatter as a Thread. No decisions, logs or parent messages.
    let text = crate::acp::standing_note_for(&one.name, role, rules, "");
    (text.len() <= MOST_PASSAGE && crate::report::redact(&text) == text).then_some(text)
}

// A reopened offer has positional ids. An excluded profile must only be
// offered again through the live grant check, never from that cached row.
pub(super) fn profile_passage(item: &Piece) -> bool {
    item.kind == DelegateKind::Passage && item.label == PERSONALITY_SOURCE
}

pub(super) fn matches_profile(one: &Assistant, item: &Piece) -> bool {
    profile_passage(item) && instructions(one).as_deref() == Some(item.text.as_str())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_profile_rows_are_distinct_from_files_and_ordinary_passages() {
        let mut row = Piece {
            id: "p12".into(),
            kind: DelegateKind::Passage,
            label: PERSONALITY_SOURCE.into(),
            text: String::new(),
            out: true,
        };
        assert!(profile_passage(&row));
        row.kind = DelegateKind::File;
        assert!(!profile_passage(&row));
        row.kind = DelegateKind::Passage;
        row.label.push_str(" reference");
        assert!(!profile_passage(&row));
    }
}
