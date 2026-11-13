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
use crate::chat_ui::model_name::{self, Shown};
use crate::graphemes;
use crate::theme::Theme;
use crate::vendors::VendorAcpQuirks;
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

/// The ellipsis that stands where the middle of a name was taken out.
const MIDDLE: &str = "\u{2026}";

/// How few chars of a name a cut leaves, its head and its tail together: `De…` tells nothing, so a name is never cut to a letter or two. Where the room is
/// smaller than these take, the name keeps them and the row clips at its own edge, as every row does where its words are too wide.
const NAME_LEAST: usize = 8;

/// What stands between the name and the second text of a row: the gap that the children of a row are set apart by (`S2 - 2`) and the second text's own padding.
pub(super) const BETWEEN: f32 = (S2 - 2.0) + S2;

/// The fewest chars of a second text that is cut and still said, the ellipsis among them: a stub of a letter or two tells nothing, so the row says none of it
/// (its tooltip says all).
const SECOND_LEAST: usize = 4;

/// The name of `name` as it is when `kept` of its chars stay: the start of it, the ellipsis, and the end of it. The end takes the smaller half, as the end of a
/// file's name does (`graphemes::middle`), and both are whole clusters (`graphemes::head`, `tail`), so a family of emoji or a letter with its accents is never
/// torn. A space or a mark of punctuation that the cut leaves before the ellipsis, or a space after it, is not kept.
fn without_middle(name: &str, kept: usize) -> String {
    let end = kept / 2;
    let start = graphemes::head(name, kept - end).trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    format!("{start}{MIDDLE}{}", graphemes::tail(name, end).trim_start())
}

/// The name as a row shows it in `room` points, where `measure` is the width of a text in the row's own font. A name that fits is whole. Only a name that is
/// wider than the room ALONE is cut, and in the middle: its start and its end stay (what tells `…Flash (official API)` from `…Flash (z.ai)` is at the end),
/// the most of them that fit with the ellipsis between, and never fewer than `NAME_LEAST` chars of them.
fn name_in(name: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> Shown {
    let total = name.chars().count();
    if measure(name) <= room || total <= NAME_LEAST + 1 {
        return Shown { text: name.to_string(), whole: true };
    }
    // The width of a cut grows with the count that stays, so the count is found by halves: `fits` is one that fits (or the least that a cut may leave), `over`
    // one that does not (the whole name was too wide).
    let (mut fits, mut over) = (NAME_LEAST, total);
    while over - fits > 1 {
        let middle = fits + (over - fits) / 2;
        if measure(&without_middle(name, middle)) <= room {
            fits = middle;
        } else {
            over = middle;
        }
    }
    Shown { text: without_middle(name, fits), whole: false }
}

/// What a row says in the room it has for its words: the name as `name_in` makes it, the second text after it where the row has one (cut at its end with the
/// ellipsis to what the name leaves, and never past `ID_MAX`; none where not even a few letters of it fit), and the tooltip.
pub(super) struct Told {
    pub(super) name: Shown,
    pub(super) second: Option<String>,
    pub(super) tip: Option<String>,
}

/// What a row of the list says. The NAME has its room first (`room` is all that the row has for its name and its second text, with the mark, the brain and the
/// star taken off): the second text gets what is left. `name_width` and `second_width` measure a text in the font of each, the window's own in a window.
pub(super) fn told(
    title: &str,
    description: Option<&str>,
    value: &str,
    second: Option<&str>,
    room: f32,
    name_width: &dyn Fn(&str) -> f32,
    second_width: &dyn Fn(&str) -> f32,
) -> Told {
    let name = name_in(title, room, name_width);
    let said = second.and_then(|words| {
        let left = (room - name_width(&name.text) - BETWEEN).min(ID_MAX - S2);
        let cut = model_name::shown(words, left, second_width);
        (cut.whole || cut.text.chars().count() >= SECOND_LEAST).then_some(cut.text)
    });
    Told { tip: tip_of(&name, title, value, description, second.is_some()), name, second: said }
}

/// What the tooltip of a row says. A row that has a second text says all that tells it apart: the whole name, the value as the agent has it, and then what the
/// agent says of it. Any other row says what `model_name::tip_for` does: the whole name where it was cut, and then what the agent says of it.
fn tip_of(name: &Shown, title: &str, value: &str, description: Option<&str>, has_second: bool) -> Option<String> {
    if !has_second {
        return model_name::tip_for(name, title, description);
    }
    let (title, value) = (title.trim(), value.trim());
    let lines: Vec<&str> = [Some(title), Some(value).filter(|value| *value != title), description].into_iter().flatten().filter(|line| !line.is_empty()).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// What a row says after its name, and whether the row is quiet.
pub(super) struct Second {
    pub(super) words: String,
    /// Whether the card of the agent says that the row is only another spelling of a row the list has (`VendorAcpQuirks::is_spelling_of_another`): it stays a row
    /// and says its second text, in the quietest ink.
    pub(super) quiet: bool,
}

/// What a row says after its name (`id_note`) and whether it is quiet. `card` is the word of the agent's card on its models' rows, none for an agent that is none
/// of the cards: the window never names an agent itself.
pub(super) fn second_of(repeats: &Repeats, row: &ModelRow, card: Option<&dyn VendorAcpQuirks>) -> Option<Second> {
    let words = id_note(repeats, row)?;
    let quiet = card.is_some_and(|card| row.tip.as_deref().is_some_and(|description| card.is_spelling_of_another(description)));
    Some(Second { words, quiet })
}

/// The ink of the second text of a row. What tells a row from its twins is read to choose by, so it is `text_dim`; the second text of a row that is only another
/// spelling of a twin is `text_faint`, the faintest ink that words may have (`FAINT_LEAST`): nothing is dimmer, and the row stays where it is.
pub(super) fn second_ink(theme: &Theme, quiet: bool) -> gpui::Hsla {
    if quiet { theme.text_faint } else { theme.text_dim }
}

/// The id of a row, as it is drawn at the right of the row: small, in the ink that the caller gives it (`second_ink`), never wider than `ID_MAX` and never a part of the name, with
/// the room of one step of the ladder before it so that it does not touch the name of the longest row. Named `name` (`chat-menu-{id}-{value}-id`),
/// for a script to read that a row has one.
pub(super) fn quiet_id(words: SharedString, name: String, ink: impl Into<gpui::Hsla>) -> impl IntoElement {
    named(div().flex_none().ml_auto().pl(px(S2)).max_w(px(ID_MAX)).truncate().text_size(px(META)).text_color(ink).child(words), move || name.clone())
}
