//! The provider that a model is listed under in the menu of the model: what the agent said, and nothing that a name suggests.
//!
//! A provider is told in one of two ways, and both are the agent's own. A list that has groups says it with them (`SessionConfigSelectGroup`, `chat::Choose::group`). An agent whose card says
//! that it names its models `provider/model` (what its own `--help` prints: OpenCode, pi and omp, `vendors::model_list`) says it in the id, before the first slash. A display name says
//! none: `Claude Sonnet 4 (Bedrock)` is as likely a title as a provider, and so a model is never put under a provider for what its name looks like.
//!
//! The rows of one provider then stand together under one label, whatever order the agent listed them in: the label is for the rows under it, and a provider whose rows were listed apart
//! was told twice, with a row of another provider's between.

use super::ModelRow;
use crate::vendors::model_list::{ModelList, Parse};

/// Whether the card of the agent that calls itself `who` says that its models' ids are `provider/model`.
fn ids_name_a_provider(who: &str) -> bool {
    crate::vendors::by_name(who)
        .is_some_and(|vendor| matches!(vendor.spec().model_list, ModelList::Command { parse: Parse::Slugs | Parse::PiTable | Parse::OmpJson, .. }))
}

/// The provider that an id of the form `provider/model` names: what stands before its first slash, where that is one word and a model follows it. An id that is JSON text names none here.
fn provider_of(value: &str) -> Option<&str> {
    let text = value.trim();
    let (provider, model) = text.split_once('/')?;
    let word = !provider.is_empty() && !provider.contains(char::is_whitespace) && !text.starts_with(['[', '{']);
    (word && !model.trim().is_empty()).then_some(provider)
}

/// `rows` with the provider of each as its group where the agent told none: for an agent whose ids are `provider/model`. One provider alone is named too, once, over its rows: whose models they
/// are is a thing to see in a short list and in what a search leaves. A list that has groups of the agent's own keeps them. The rows of a group then stand together (`together`).
pub(crate) fn grouped(mut rows: Vec<ModelRow>, who: &str) -> Vec<ModelRow> {
    if rows.iter().all(|row| row.group.is_empty()) && ids_name_a_provider(who) {
        for row in &mut rows {
            if let Some(provider) = provider_of(&row.value).map(str::to_string) {
                row.group = provider;
            }
        }
    }
    together(rows)
}

/// Whether the rows stand as `together` would put them: the rows that have no group first, and each group in one run.
fn is_together(rows: &[ModelRow]) -> bool {
    let mut closed: Vec<&str> = Vec::new();
    let mut under = "";
    for row in rows {
        let group = row.group.as_str();
        if group == under {
            continue;
        }
        // A row with no group after a group would read as one of its rows, and a group that comes again has been told already.
        if group.is_empty() || closed.contains(&group) {
            return false;
        }
        if !under.is_empty() {
            closed.push(under);
        }
        under = group;
    }
    true
}

/// The rows with the ones of a group together: the rows that have no group first (a default or an automatic row is no provider's), then each group once, in the order it was first listed, and
/// the rows of each in the order the agent listed them. A list that stands so already is given back as it is.
fn together(rows: Vec<ModelRow>) -> Vec<ModelRow> {
    if is_together(&rows) {
        return rows;
    }
    let mut loose = Vec::new();
    let mut by_group: Vec<(String, Vec<ModelRow>)> = Vec::new();
    for row in rows {
        if row.group.is_empty() {
            loose.push(row);
            continue;
        }
        match by_group.iter_mut().find(|(group, _)| *group == row.group) {
            Some((_, list)) => list.push(row),
            None => by_group.push((row.group.clone(), vec![row])),
        }
    }
    loose.extend(by_group.into_iter().flat_map(|(_, list)| list));
    loose
}
