//! A list of models that has two rows of ONE name (fix137 i6): omp's own list had it (two models of one provider under one name, told apart only by
//! their ids, `src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl:13`), and a person could not tell which row was which. The id that the agent knows each
//! one by (`provider/id`) tells them apart, so a row whose name repeats says its id on a line of its own under the name, in the quiet colour (b1889: at the
//! right of a name that takes the whole row it had no room and was not said at all), and a row whose name is in the list ONCE says nothing more: a list
//! without a repeat is drawn exactly as it was.
//!
//! What a row says is never a raw value (fix370): dsh words a model's value as JSON text, `["acme","fast"]`, the pair that its router knows the model by, and a
//! person reads that as `provider / model`. So a value that is JSON text is read, and the row says the part that tells it apart from the other rows (`fast`);
//! where every row of the list has the same provider the provider tells nothing and is not said at all.

use crate::chat_options::{ModelControl, ModelRow};
use crate::chat_ui::model_name::{self, Shown};
use crate::chat_ui::model_search::{Route, route_of};
use crate::graphemes;
use crate::theme::Theme;
use crate::vendors::VendorAcpQuirks;
use std::collections::HashSet;

/// How a name is compared: without case and without the spaces around it, so `GPT-5` and `gpt-5 ` read as one name (they look alike to a person).
fn name_key(title: &str) -> String {
    title.trim().to_lowercase()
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
    // Only a value that is a pair (JSON text) names a provider of its own; a catalogue of hundreds reads none of the others.
    let provider = |row: &ModelRow| if row.value.trim_start().starts_with('[') { route_of(&row.value).provider } else { String::new() };
    let providers: Vec<String> = rows.iter().map(provider).collect();
    let one_provider = providers.first().is_some_and(|first| !first.is_empty() && providers.iter().all(|other| other == first));
    Repeats { names: again, one_provider }
}

/// What a row says after its name: what tells it apart from the other rows of its name, when its name is one of the `repeating`, nothing otherwise. The words
/// are those of its value as a person reads it (`route_of`, the one reading that the search has too): the model alone where every row has one provider, the provider
/// and the model (`openai / gpt-5`) where they do not, and a value that is not JSON text as it is (`openai/gpt-5`). Under a label that says the provider of the row
/// (`ModelRow::group`) the provider is not said again: `claude-sonnet-4` under `anthropic`, not `anthropic/claude-sonnet-4`. A part that holds an address or a key is
/// not there (`route_of`). A row whose words ARE its name (a list that is titled by its ids) says nothing, because the same words twice tell nothing.
pub(super) fn id_note(repeats: &Repeats, row: &ModelRow) -> Option<String> {
    if !repeats.names.contains(&name_key(&row.title)) {
        return None;
    }
    let route = route_of(&row.value);
    let words = if route.provider.is_empty() {
        under_label(&route.id, &row.group).to_string()
    } else if repeats.one_provider || same_words(&route.provider, &row.group) {
        route.id
    } else {
        route.text()
    };
    (!words.is_empty() && words != row.title.trim()).then_some(words)
}

/// Whether two texts are the same words to a person: without the case and the spaces round them.
fn same_words(one: &str, other: &str) -> bool {
    let (one, other) = (one.trim(), other.trim());
    !one.is_empty() && crate::fold::lower(one) == crate::fold::lower(other)
}

/// What an id says under a label that is its provider: the words after `provider/` where the id begins with the label's words, so that the provider is said once, by the label.
/// An id that does not begin so, or that would be left with nothing, is as it was.
fn under_label<'a>(words: &'a str, label: &str) -> &'a str {
    let label = label.trim();
    if label.is_empty() {
        return words;
    }
    match words.get(..label.len()) {
        Some(start) if start.eq_ignore_ascii_case(label) => match words[label.len()..].strip_prefix('/') {
            Some(rest) if !rest.trim().is_empty() => rest.trim(),
            _ => words,
        },
        _ => words,
    }
}

/// Whether the names are one name: the same words without the case, as the list reads them (`name_key`), found without building a text for each row of a catalogue of hundreds (the chip asks
/// it of every row in every frame).
fn same_name(one: &str, other: &str) -> bool {
    let (one, other) = (one.trim(), other.trim());
    if one.is_ascii() && other.is_ascii() { one.eq_ignore_ascii_case(other) } else { one.to_lowercase() == other.to_lowercase() }
}

/// Whether a text may be said as it stands: it holds no address and no word that has the shape of a key (`report::is_key_shape`, the one list of them). The value of a row is the agent's own
/// word, and one that is an address with its user and key in it, or a key, is not for a tooltip or a chip to repeat.
fn is_plain(text: &str) -> bool {
    let ends = |ch: char| ch.is_whitespace() || matches!(ch, '=' | '/' | '\\' | ':' | '@' | ',' | '"' | '\'' | '[' | ']' | '{' | '}');
    !text.contains("://") && !text.split(ends).any(crate::report::is_key_shape)
}

/// What the chip of the model in use says after its name where another model of the agent has the same name (two routes to one model): the fewest words that tell it from the others, and all
/// that is safe to say of where it comes from, for its tooltip.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct ChipRoute {
    pub(in crate::chat_ui) short: String,
    pub(in crate::chat_ui) whole: String,
}

/// The `ChipRoute` of the model in use among the rows of the agent, none where no other row has its name, where no words tell them apart, or where the words that do are not safe to say. Read over
/// ALL the rows, as the list's second lines are, so that what a search leaves of the list does not change it. The words are tried from the provider the agent listed the row under, to the
/// provider its value names, to the end of its id, to the whole of it, and the first that no other row of the name has is the one said: the shortest unambiguous reading, never a guess.
pub(in crate::chat_ui) fn chip_route(control: &ModelControl) -> Option<ChipRoute> {
    chip_route_of(&control.rows)
}

/// `chip_route` for the rows of the agent alone.
pub(super) fn chip_route_of(rows: &[ModelRow]) -> Option<ChipRoute> {
    route_among(rows, rows.iter().find(|row| row.current)?)
}

/// What the model that holds `value` says of where it comes from, read as `chip_route` reads the model in use but for a model that is not in use: the note that the Thread keeps of a choice and the rows
/// of `/model` say it in the same words as the chip does after the choice, so that two models of one name stay two wherever the choice is read.
pub(in crate::chat_ui) fn chip_route_for(rows: &[ModelRow], value: &str) -> Option<ChipRoute> {
    route_among(rows, rows.iter().find(|row| row.value == value)?)
}

/// The `ChipRoute` of `current`, one of `rows`, among the rows that have its name.
fn route_among(rows: &[ModelRow], current: &ModelRow) -> Option<ChipRoute> {
    let twins: Vec<&ModelRow> = rows.iter().filter(|row| same_name(&row.title, &current.title)).collect();
    if twins.len() < 2 {
        return None;
    }
    // The ways to say a row, from the shortest and most readable to the whole of it; a way that a row has not got is empty.
    let ways = |row: &ModelRow| -> [String; 4] {
        let Route { provider, id } = route_of(&row.value);
        // The end of an id written `provider/model`: not a place, so it is cut at the `/` that the agent writes on every system.
        let end = id.split('/').next_back().unwrap_or_default().trim().to_string();
        let whole = Route { provider: provider.clone(), id }.text();
        [row.group.trim().to_string(), provider, end, whole]
    };
    // A group on one route can be the last segment of another. Compare the actual
    // short choices across columns before falling back to the full safe route.
    let mine = ways(current);
    let theirs: Vec<_> = twins.into_iter().filter(|row| !std::ptr::eq(*row, current)).map(ways).collect();
    let short = mine[distinct_route(&mine, &theirs)?].clone();
    // The tooltip says where the model comes from as its route reads, with the provider that the agent listed it under in front of that where the route does not say it already.
    let [label, _, _, route] = &mine;
    let whole = if route.is_empty() {
        short.clone()
    } else if label.is_empty() || crate::fold::lower(route).contains(&crate::fold::lower(label)) {
        route.clone()
    } else {
        format!("{label} \u{b7} {route}")
    };
    Some(ChipRoute { short, whole })
}

fn distinct_route(mine: &[String; 4], theirs: &[[String; 4]]) -> Option<usize> {
    let keys = |parts: &[String; 4]| parts.each_ref().map(|word| crate::fold::lower(word.trim()));
    route_index(&keys(mine), &theirs.iter().map(keys).collect::<Vec<_>>())
}

fn route_index(mine: &[String; 4], theirs: &[[String; 4]]) -> Option<usize> {
    let unique = |at: usize| !mine[at].is_empty() && theirs.iter().all(|other| other[at] != mine[at]);
    let at = (0..mine.len()).find(|&at| unique(at))?;
    let ambiguous = theirs.iter().flatten().any(|word| word == &mine[at]);
    Some(if ambiguous && unique(3) { 3 } else { at })
}

#[cfg(test)]
mod route_tests {
    use super::route_index;

    #[test]
    fn a_group_and_another_routes_model_id_must_not_identify_both_choices() {
        let a = ["flash", "", "alpha", "local/alpha"].map(String::from);
        let b = ["", "", "flash", "remote/flash"].map(String::from);
        let first = route_index(&a, std::slice::from_ref(&b)).unwrap();
        let second = route_index(&b, std::slice::from_ref(&a)).unwrap();
        assert_ne!(a[first], b[second]);
        let hidden = std::array::from_fn(|_| String::new());
        assert!(route_index(&hidden, &[a, b]).is_none());
    }
}

/// The ellipsis that stands where the middle of a name was taken out.
const MIDDLE: &str = "\u{2026}";

/// How few chars of a name a cut leaves, its head and its tail together: `De…` tells nothing, so a name is never cut to a letter or two. Where the room is
/// smaller than these take, the name keeps them and the row clips at its own edge, as every row does where its words are too wide.
const NAME_LEAST: usize = 8;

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

/// What a row says in the room it has for its words: the name as `name_in` makes it, the second text under it where the row has one (cut at its end with the
/// ellipsis to the room of the row; none where not even a few letters of it fit), and the tooltip.
pub(super) struct Told {
    pub(super) name: Shown,
    pub(super) second: Option<String>,
    pub(super) tip: Option<String>,
}

/// What a row of the list says. `room` is all that the row has for a line of words, with the mark, the brain and the star taken off: the name is cut to it, and the
/// second text, which has a line of its own under the name, is cut to it too, whatever the name takes (it was given what the name left, and a name that took
/// the row left it nothing, b1889). `name_width` and `second_width` measure a text in the font of each, the window's own in a window.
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
        let cut = model_name::shown(words, room, second_width);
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
    let lines: Vec<&str> = [Some(title), Some(value).filter(|value| *value != title && is_plain(value)), description].into_iter().flatten().filter(|line| !line.is_empty()).collect();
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
