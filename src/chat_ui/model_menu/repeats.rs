//! A list of models that has two rows of ONE name (fix137 i6): omp's own list had it (two models of one provider under one name, told apart only by
//! their ids, `src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl:13`), and a person could not tell which row was which. The id that the agent knows each
//! one by (`provider/id`) tells them apart, so a row whose name repeats says its id at the right, in the quiet colour, and a row whose name is in the
//! list ONCE says nothing more: a list without a repeat is drawn exactly as it was.

use super::*;
use crate::chat_options::ModelRow;
use std::collections::HashSet;

/// The longest the id may be before it is cut with an ellipsis, with the room before it: the name keeps the room (it shrinks and cuts before the id
/// does, so a long id must not take the row).
const ID_MAX: f32 = 176.0;

/// How a name is compared: without case and without the spaces around it, so `GPT-5` and `gpt-5 ` read as one name (they look alike to a person).
fn name_key(title: &str) -> String {
    title.trim().to_lowercase()
}

/// The names that more than one model of the agent has. They are read over ALL the rows of the agent and not over the ones that a search leaves,
/// as the marks of the companies are: a search that is down to one of two rows must not take the id away from it, the row would change under the
/// person's hand while words are typed.
pub(super) fn repeating(rows: &[ModelRow]) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut again = HashSet::new();
    for row in rows {
        let key = name_key(&row.title);
        if !seen.insert(key.clone()) {
            again.insert(key);
        }
    }
    again
}

/// What a row says after its name: its id (the value that the agent knows it by) when its name is one of the `repeating`, nothing otherwise.
/// A row whose id IS its name (a list that is titled by its ids) says nothing, because the same words twice tell nothing.
pub(super) fn id_note<'a>(repeats: &HashSet<String>, row: &'a ModelRow) -> Option<&'a str> {
    let id = row.value.trim();
    (!id.is_empty() && id != row.title.trim() && repeats.contains(&name_key(&row.title))).then_some(id)
}

/// The id of a row, as it is drawn at the right of the row: small, in the faint ink, never wider than `ID_MAX` and never a part of the name, with
/// the room of one step of the ladder before it so that it does not touch the name of the longest row. Named `name` (`chat-menu-{id}-{value}-id`),
/// for a script to read that a row has one.
pub(super) fn quiet_id(words: SharedString, name: String, ink: impl Into<gpui::Hsla>) -> impl IntoElement {
    named(div().flex_none().ml_auto().pl(px(S2)).max_w(px(ID_MAX)).truncate().text_size(px(META)).text_color(ink).child(words), move || name.clone())
}
