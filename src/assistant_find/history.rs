//! History joins the current topic index to decisions that survived page filtering.
//! Never search the index by itself: it can still name retired or moved decisions.
use crate::assistant_memory::record::{Decision, State};
use crate::assistants::id::{AssistantId, ProjectId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Memory {
    rows: BTreeMap<String, (u64, Option<String>)>,
}

impl Memory {
    pub(crate) fn scoped(
        owner: &AssistantId,
        project: &ProjectId,
        active: &[Decision],
        mut labels: BTreeMap<String, String>,
    ) -> Self {
        let rows = active.iter()
            .filter(|row| row.owner == *owner && row.project == *project && row.state != State::Retired)
            .map(|row| {
                let key = row.id.as_str();
                (key.to_owned(), (row.revision, labels.remove(key)))
            })
            .collect();
        Self { rows }
    }

    /// The event carries the durable decision id even beyond the Memory tab's preview.
    pub(crate) fn result(&self, event: &str) -> Option<(&str, u64, &str)> {
        self.decision(event.strip_prefix("rule-")?)
    }

    /// The pinned and Memory rows refer to the same revision as History.
    pub(crate) fn decision(&self, id: &str) -> Option<(&str, u64, &str)> {
        let (key, (revision, topic)) = self.rows.get_key_value(id)?;
        Some((key, *revision, topic.as_deref().unwrap_or_default()))
    }
}

/// Resolve against the freshly opened card, never its old row number or a cached excerpt.
pub(crate) fn current<'a>(
    owner: &AssistantId,
    project: &ProjectId,
    key: &str,
    revision: u64,
    shown: impl IntoIterator<Item = &'a Decision>,
) -> Option<&'a str> {
    let mut found = shown.into_iter().filter(|row| row.id.as_str() == key);
    let row = found.next()?;
    (found.next().is_none() && row.owner == *owner && row.project == *project
        && row.revision == revision && row.state != State::Retired).then_some(row.text.trim())
}

/// Match the same public report lines that the result preview may quote.
/// Redact the complete block first so a continuation of a masked value
/// cannot be found by testing a single word of it.
pub(crate) fn searchable_report(raw: &str) -> String {
    let clean = crate::report::redact(raw);
    clean.lines().filter(|line| !crate::elicit::says_secret(line)).collect::<Vec<_>>().join("\n")
}
