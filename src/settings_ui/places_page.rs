//! The page `Places` (b2703): the places of the window that a plugin may fill, one block for each row of the table that the host checks (`plugin_host::places::TABLE`): what the place
//! is, how a plugin fills it, the shape of its data, the rule the shape cannot say, the permission that a plugin must have declared, and every limit that holds it.
//!
//! The page is written FROM that table and from nothing else: the blocks, their rows, the numbers and the words that find them in a search are all read from the rows of the table, so
//! a place that is added there is on this page with no line of its own, and a place that is not in the table cannot be filled, so none is missing here (`places_page_tests` adds a row
//! to a copy of the table and reads the page again). The page asks nothing of the host and starts nothing: it is the same list for every window, and says what is allowed, not what a
//! plugin did.
//!
//! A place is two cards: its facts, and its limits (a card is two rows to eight, `CARD_MOST`; a place with more limits than a card holds has several, of about one size). The title of every
//! row of the facts names its place, because the search goes to a row by its title and lights every row that has it: two places with rows of one title would be told apart by nobody.

use super::diagnostics_page::kept;
use super::*;
use crate::plugin_host::places::{self, Amount, Fill, Limit, Place};

/// The words that find a row of the page in a search, besides its own title and what it says; each block also adds the id and the words of its place.
const PLACE_WORDS: &str = "places place plugin plugins permission permissions capabilities declare declared limit limits shape data rule enforced allowed manifest";

/// The call that fills a place and the file that a manifest is: said as they are in every language, and given to the search with the words above.
const SET_CALL: &str = "ui.place.set";
const MANIFEST_FILE: &str = "plugin.toml";

/// The most rows that a card of a page holds (`settings_kit_rules::CARD_ROWS`: `places_page_tests` keeps the two numbers one).
const CARD_MOST: usize = 8;

/// The titles that name a place: each is a row of the table with the hole `{place}`, kept in a constant so that the English of it can be filled in by hand (`titled`).
const HOW_FILLED: &str = tr_const!("How {place} is filled");
const DATA_OF: &str = tr_const!("Data of {place}");
const RULE_OF: &str = tr_const!("Rule of {place}");
const PERMISSION_FOR: &str = tr_const!("Permission for {place}");
const LIMITS_OF: &str = tr_const!("Limits of {place}");
const MORE_LIMITS_OF: &str = tr_const!("More limits of {place}");

/// A title that names its place, as the `&'static str` that a row's title is, and with the English that the names of its controls are made of: `i18n::source` cannot find a
/// sentence with the place's id in it among the words of the table, so the page says it (a Russian window has the names that an English one has).
fn titled(key: &'static str, place: &str) -> &'static str {
    let shown = kept(&crate::i18n::told(key, &[], &[("place", &place)]));
    crate::i18n::spoken_as(shown, kept(&key.replace("{place}", place)));
    shown
}

/// A part of the page, in its order.
enum Part {
    Heading(&'static str),
    About(&'static str),
    Row(Planned),
}

/// One row, before it is built: what the page says and what the search is given.
struct Planned {
    title: &'static str,
    detail: Option<String>,
    words: &'static str,
    /// What stands at the right of the row, with the name that a test or a script finds it by.
    value: Option<(String, String)>,
}

/// A number as a person writes it: no point and no zero after it where there is none to say.
fn number(value: f32) -> String {
    if value.fract() == 0.0 { format!("{}", value as i64) } else { format!("{value}") }
}

/// A limit's amount, in words.
pub(super) fn amount_words(amount: Amount) -> String {
    match amount {
        Amount::Count(n) => n.to_string(),
        Amount::PerSecond(n) => tr_f!("{n} a second", n = n),
        Amount::Letters(n) => tr_n!(n, "{n} letter", "{n} letters"),
        Amount::Bytes(n) => tr_n!(n, "{n} byte", "{n} bytes"),
        Amount::MiB(n) => tr_f!("{n} MiB", n = n),
        Amount::Mpx(n) => tr_f!("{n} megapixels", n = n),
        Amount::Steps(top) => tr_f!("from 0 to {top}", top = number(top)),
        Amount::Points(far) => tr_f!("{far} points", far = number(far)),
    }
}

/// A sentence that begins with a capital and ends with a full stop: the table's words for what a place is begin with a small letter and have no stop, to be run into a line
/// (`Places: the ground behind an empty Thread, a chip by the title of each pane's head`).
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let mut said: String = letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect());
    if !said.is_empty() && !said.ends_with('.') {
        said.push('.');
    }
    said
}

/// How a place is filled, as the row says it at the right of its title: the call, or the table of the manifest that the place names.
fn filled_by(place: &Place) -> String {
    match place.fill {
        Fill::Call => SET_CALL.to_string(),
        Fill::Manifest(table) => tr_f!("{table} in plugin.toml", table = table),
    }
}

/// The page, planned from `table`: for each place a card of its facts (its name over a line that says what it is, then how it is filled, its data, its rule and its permission) and a
/// card of its limits.
fn plan_of(table: &[Place]) -> Vec<Part> {
    let mut plan = Vec::new();
    for place in table {
        let slug = place.id.replace('.', "-");
        let filled = filled_by(place);
        let words = kept(&format!("{PLACE_WORDS} {SET_CALL} {MANIFEST_FILE} {} {} {filled}", place.id, place.what));
        let row = |title: &'static str, detail: Option<String>, value: Option<(String, String)>| Part::Row(Planned { title, detail, words, value });
        plan.push(Part::Heading(place.id));
        plan.push(Part::About(kept(&sentence(tr!(place.what)))));
        plan.push(row(titled(HOW_FILLED, place.id), None, Some((filled, format!("place-{slug}-fill")))));
        plan.push(row(titled(DATA_OF, place.id), Some(place.shape.to_string()), None));
        plan.push(row(titled(RULE_OF, place.id), Some(tr!(place.rule).to_string()), None));
        plan.push(row(
            titled(PERMISSION_FOR, place.id),
            Some(tr_f!("Written as capabilities = [\"{word}\"] in plugin.toml.", word = place.permission)),
            Some((place.permission.to_string(), format!("place-{slug}-permission"))),
        ));
        let limits = (place.limits)();
        let limit_row = |at: usize, limit: &Limit| row(tr!(limit.what), None, Some((amount_words(limit.amount), format!("place-{slug}-limit-{at}"))));
        if limits.len() < 2 {
            // A card of one row is not a card: a place with one limit has it among its facts.
            plan.extend(limits.iter().enumerate().map(|(at, limit)| limit_row(at, limit)));
        } else {
            let each = limits.len().div_ceil(limits.len().div_ceil(CARD_MOST));
            for (card, some) in limits.chunks(each).enumerate() {
                plan.push(Part::Heading(titled(if card == 0 { LIMITS_OF } else { MORE_LIMITS_OF }, place.id)));
                plan.extend(some.iter().enumerate().map(|(at, limit)| limit_row(card * each + at, limit)));
            }
        }
    }
    plan
}

/// The page as it is for every window: the whole table.
fn places_plan() -> Vec<Part> {
    plan_of(&places::TABLE)
}

impl SettingsView {
    /// The items of the page.
    pub(super) fn places_items(&self, _cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        places_plan()
            .into_iter()
            .map(|part| match part {
                Part::Heading(title) => Item::Heading(title),
                Part::About(about) => Item::About(about),
                Part::Row(planned) => {
                    let detail = planned.detail.map(|words| (SharedString::from(words), theme.text_dim));
                    let control = match planned.value {
                        Some((text, probe)) => named(div().flex_none().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(text)), move || probe).into_any_element(),
                        None => div().into_any_element(),
                    };
                    self.row_told(planned.title, detail, planned.words, control)
                }
            })
            .collect()
    }

    /// What a search looks through on the page: the rows of the plan, without building a control.
    pub(super) fn places_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        places_plan()
            .into_iter()
            .filter_map(|part| match part {
                Part::Row(planned) => Some((planned.title, planned.detail.unwrap_or_default(), planned.words, None)),
                _ => None,
            })
            .collect()
    }

    /// The lines of the dump that scripts read, only while the page is open: the places in the order of the table, and for each how it is filled, the word it asks and how many limits it has.
    pub(super) fn places_describe(&self) -> String {
        if self.page != Page::Places {
            return String::new();
        }
        let mut out = format!("  places: {}\n", places::TABLE.iter().map(|place| place.id).collect::<Vec<_>>().join(", "));
        for place in &places::TABLE {
            let filled = match place.fill {
                Fill::Call => "call".to_string(),
                Fill::Manifest(table) => ["manifest", table].join(" "),
            };
            out.push_str(&format!("  place {}: filled by {filled}; permission {}; limits {}\n", place.id, place.permission, (place.limits)().len()));
        }
        out
    }
}

#[cfg(test)]
#[path = "places_page_tests.rs"]
mod places_page_tests;
