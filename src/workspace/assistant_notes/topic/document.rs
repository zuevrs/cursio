use super::super::*;
use super::Index;

impl Workspace {
    pub(super) fn current_topic<'a>(&self, card: &'a Card, name: &str) -> Option<Vec<(usize, &'a Decision)>> {
        let project = card.project()?;
        let snapshot = self.assistants.store.inspect();
        if snapshot.revision() != card.base.revision() || anchor_of(&snapshot, &card.id, Some(project)).is_err()
            || Index::load(&card.id).ok()? != card.topics.index || !matches!(card.book.found(), Found::Read | Found::Nothing)
        {
            return None;
        }
        let latest = self.assistants.notes.memory.inspect();
        if !matches!(latest.found(), Found::Read | Found::Nothing) || latest.revision() != card.book.revision()
            || !latest.of(&card.id, project).eq(card.book.of(&card.id, project))
        {
            return None;
        }
        card.topics.index.document(name, &card.id, project, card.shown(), |one| (&one.owner, &one.project, &one.id))
    }
}

// Use literal blocks so a stored link, image or heading remains plain text.
// Source navigation stays inside the authorized Thread controls.
pub(super) fn topic_markdown(name: &str, rows: &[(usize, &Decision)]) -> Option<String> {
    let safe = |text: &str| crate::report::redact(text) == text && !crate::typeahead::looks_secret(text) && !crate::elicit::says_secret(text);
    if rows.is_empty() || !safe(name) || rows.iter().any(|(_, one)| !one.is_accepted() || !one.text.lines().all(safe) || !safe(&one.text)) {
        return None;
    }
    let mut result = format!("# {}\n", name.replace('\\', "\\\\").replace('[', "\\[").replace('<', "\\<"));
    for (_, one) in rows {
        result.push_str(&format!("\n## {} UTC\n\n", crate::manager_notes::stamp(one.changed.max(one.made), 0)));
        for line in one.text.split('\n') {
            result.push_str("    ");
            result.push_str(line);
            result.push('\n');
        }
    }
    Some(result)
}
