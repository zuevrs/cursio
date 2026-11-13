//! A list of models that has two rows of ONE name (fix137 i6): omp's own list had it (two models of one provider under one name, told apart only by
//! their ids, `src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl:13`), and a person could not tell which row was which. The id that the agent knows each
//! one by (`provider/id`) tells them apart, so a row whose name repeats says its id at the right, in the quiet colour, and a row whose name is in the
//! list ONCE says nothing more: a list without a repeat is drawn exactly as it was.
//!
//! What a row says is never a raw value (fix370): dsh words a model's value as JSON text, `["acme","fast"]`, the pair that its router knows the model by, and a
//! person reads that as `provider / model`. So a value that is JSON text is read, and the row says the part that tells it apart from the other rows (`fast`);
//! where every row of the list has the same provider the provider tells nothing and is not said at all.

use super::*;
use crate::chat_options::ModelRow;
use serde_json::Value;
use std::collections::HashSet;

/// The longest the id may be before it is cut with an ellipsis, with the room before it: the name keeps the room (it shrinks and cuts before the id
/// does, so a long id must not take the row).
const ID_MAX: f32 = 176.0;

/// How a name is compared: without case and without the spaces around it, so `GPT-5` and `gpt-5 ` read as one name (they look alike to a person).
fn name_key(title: &str) -> String {
    title.trim().to_lowercase()
}

/// What the value of a row is when it is read for a person.
enum Reading {
    /// JSON text of two words, `["provider","model"]`: the pair that dsh's router knows a model by.
    Pair { provider: String, model: String },
    /// Words of their own: a value that is not JSON text (`openai/gpt-5`, `fast`), or an array of some other count of words, which is read as those words.
    Words(String),
    /// JSON text that has no words a person could read (an object, numbers): the row says nothing of it, and its tooltip holds the value.
    Unreadable,
}

/// The words that stand for a provider and a model, either of which may be empty.
fn joined(provider: &str, model: &str) -> String {
    [provider, model].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" / ")
}

/// A value as a person reads it. A value that begins like JSON text (`[` or `{`) is never given back as it stands: an array of words is its words, any other
/// JSON is nothing to read, and only text that does not parse (`[unclosed`) is taken for a plain value.
fn reading(value: &str) -> Reading {
    let text = value.trim();
    if !text.starts_with(['[', '{']) {
        return Reading::Words(text.to_string());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => {
            let words: Option<Vec<String>> = items.iter().map(|item| item.as_str().map(|word| word.trim().to_string())).collect();
            match words.as_deref() {
                Some([provider, model]) => Reading::Pair { provider: provider.clone(), model: model.clone() },
                Some(words) if words.iter().any(|word| !word.is_empty()) => Reading::Words(words.iter().filter(|word| !word.is_empty()).cloned().collect::<Vec<_>>().join(" / ")),
                _ => Reading::Unreadable,
            }
        }
        Ok(_) => Reading::Unreadable,
        Err(_) => Reading::Words(text.to_string()),
    }
}

/// What the rows of a list repeat, read over ALL the rows of the agent and not over the ones that a search leaves, as the marks of the companies are: a search
/// that is down to one of two rows must not take the id away from it, the row would change under the person's hand while words are typed.
#[derive(Debug, Default)]
pub(super) struct Repeats {
    /// The names that more than one model of the agent has.
    names: HashSet<String>,
    /// Whether every row of the list is a pair of ONE provider: then the provider is not what tells two rows apart and no row says it.
    one_provider: bool,
}

impl Repeats {
    /// Whether no name is in the list twice. Only the tests ask it: a list that repeats nothing is drawn as it always was.
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// The names that more than one model of the agent has, and whether all the rows have one provider.
pub(super) fn repeating(rows: &[ModelRow]) -> Repeats {
    let mut seen = HashSet::new();
    let mut again = HashSet::new();
    for row in rows {
        let key = name_key(&row.title);
        if !seen.insert(key.clone()) {
            again.insert(key);
        }
    }
    let providers: Vec<Option<String>> = rows
        .iter()
        .map(|row| match reading(&row.value) {
            Reading::Pair { provider, .. } => Some(provider),
            _ => None,
        })
        .collect();
    let one_provider = providers.first().is_some_and(|first| first.is_some() && providers.iter().all(|provider| provider == first));
    Repeats { names: again, one_provider }
}

/// What a row says after its name: what tells it apart from the other rows of its name, when its name is one of the `repeating`, nothing otherwise. The words
/// are those of its value as a person reads it (`reading`): the model alone where every row has one provider, the provider and the model (`openai / gpt-5`)
/// where they do not, and a value that is not JSON text as it is (`openai/gpt-5`). A row whose words ARE its name (a list that is titled by its ids) says
/// nothing, because the same words twice tell nothing.
pub(super) fn id_note(repeats: &Repeats, row: &ModelRow) -> Option<String> {
    if !repeats.names.contains(&name_key(&row.title)) {
        return None;
    }
    let words = match reading(&row.value) {
        Reading::Pair { model, .. } if repeats.one_provider => model,
        Reading::Pair { provider, model } => joined(&provider, &model),
        Reading::Words(words) => words,
        Reading::Unreadable => return None,
    };
    (!words.is_empty() && words != row.title.trim()).then_some(words)
}

/// The id of a row, as it is drawn at the right of the row: small, in the faint ink, never wider than `ID_MAX` and never a part of the name, with
/// the room of one step of the ladder before it so that it does not touch the name of the longest row. Named `name` (`chat-menu-{id}-{value}-id`),
/// for a script to read that a row has one.
pub(super) fn quiet_id(words: SharedString, name: String, ink: impl Into<gpui::Hsla>) -> impl IntoElement {
    named(div().flex_none().ml_auto().pl(px(S2)).max_w(px(ID_MAX)).truncate().text_size(px(META)).text_color(ink).child(words), move || name.clone())
}
