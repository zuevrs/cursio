//! The list that opens under a model line of the sheet of an assistant: what the window knows of the models of one agent, narrowed by the words that were typed.
//!
//! WHAT IT KNOWS is what the agent said when a Thread of it listed its models (`small_jobs::listed`: this run's list, else one that was kept from an earlier run). Nothing is asked of the agent to
//! fill the list: the sheet starts no program and makes no connection for it (`models_probe` has no part here), so an agent that no Thread ever listed has no list, the list says so, and an id that is
//! typed is still taken. The words of the search, the provider that each model stands under and the cut of a long list are the Thread's own (`chat_ui::model_search`), so the same words find the same
//! models in the sheet and in the menu of a Thread.
//!
//! WHAT A PICK WRITES is the value of one of four entries and nothing else: the agent's own choice (no model, so the agent picks), a model that it listed, the model that is set and that the agent does
//! not list (it stays in the list, lit, so that it can be seen and taken out, as the page of an agent keeps a word that is set and not offered: `agent_page::starts`), and the words that were typed, as the
//! id to use. A live list takes precedence over saved or typed ids.

use crate::chat_options::{ModelRow, providers};
use crate::chat_ui::model_search::{self, Line};

/// What a row of the list writes when it is picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// The agent's own choice: no model is written.
    Own,
    /// A model that the agent listed, by its value, with the name that the agent gave it.
    Listed { value: String, title: String },
    /// The model that is set and that the agent does not list.
    Kept { value: String },
    /// What was typed, as the id to use: offered for any id that no model of the list has.
    Typed { value: String },
}

impl Entry {
    /// What a pick of it writes: the empty word is the agent's own choice.
    pub(super) fn value(&self) -> &str {
        match self {
            Entry::Own => "",
            Entry::Listed { value, .. } | Entry::Kept { value } | Entry::Typed { value } => value,
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    /// The provider that the row stands under, told once before the first of its rows.
    pub(super) heading: Option<String>,
    pub(super) entry: Entry,
    /// Whether it is the choice that stands now.
    pub(super) lit: bool,
}

/// What the list says and offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offer {
    pub(super) rows: Vec<Row>,
    /// The quiet lines under the rows: that the list was cut, that there is no list, when a list of an earlier run was seen.
    pub(super) notes: Vec<String>,
}

impl Offer {
    pub(super) fn contains(&self, value: &str) -> bool {
        self.rows.iter().any(|row| row.entry.value() == value)
    }

    /// A saved list is only a hint. Preserve a withdrawn id on the form,
    /// but do not offer it as a new choice after a live refusal.
    pub(super) fn available(mut self, agent: &str) -> Self {
        self.rows.retain(|row| match &row.entry {
            Entry::Kept { value } | Entry::Typed { value } => offered(agent, value),
            Entry::Own | Entry::Listed { .. } => true,
        });
        self
    }

    // A provider can refresh the list between a key press and Return.
    // The empty id is an explicit choice too. A missing row has no target.
    pub(super) fn pick(&self, at: usize) -> Option<String> {
        self.rows.get(at).map(|row| row.entry.value().to_owned())
    }

    pub(super) fn position_of(&self, pick: Option<&str>) -> Option<usize> {
        let value = pick?;
        self.rows.iter().position(|row| row.entry.value() == value)
    }

    /// The row that is lit: where the keys begin when the list opens.
    pub(super) fn lit_at(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.lit)
    }

    /// The place of the row `at` among what the list draws, where a heading is a line of its own before the first row of its provider.
    pub(super) fn child_of(&self, at: usize) -> usize {
        let last = at.min(self.rows.len().saturating_sub(1));
        last + self.rows.iter().take(last + 1).filter(|row| row.heading.is_some()).count()
    }
}

/// What is known of the agent whose models the list is for.
pub(super) struct Source<'a> {
    /// The agent's name as its card has it: what tells whether its ids name a provider (`chat_options::providers`).
    pub(super) name: &'a str,
    /// The models it listed: the value and the name of each, in its order.
    pub(super) listed: &'a [(String, String)],
    /// How long ago the list was seen, in words, where it is one of an earlier run.
    pub(super) ago: Option<String>,
}

fn row_of(value: &str, title: &str, current: bool) -> ModelRow {
    ModelRow { value: value.to_string(), title: title.to_string(), tip: None, thinks: false, group: String::new(), current }
}

// Apply the Thread menu's address and credential exclusions to assistant rows too.
fn safe_for_menu(text: &str) -> bool {
    !text.contains("://") && !text.split(|ch: char| ch.is_whitespace() || "/\\:@,=".contains(ch)).any(crate::report::is_key_shape)
}

fn provider_title<'a>(value: &'a str, name: &'a str) -> &'a str {
    let name = name.trim();
    if crate::assistants::names::line(name, "model", false).is_ok() && safe_for_menu(name) {
        name
    } else {
        value
    }
}

// The closed seat has no provider heading. Resolve labels against the full
// catalogue before filtering so a search and a reopen show the same identity.
pub(super) fn titles(listed: &[(String, String)]) -> std::collections::HashMap<&str, &str> {
    let mut labels = std::collections::HashMap::with_capacity(listed.len());
    let mut owners = std::collections::HashMap::with_capacity(listed.len());
    for (value, name) in listed {
        if labels.contains_key(value.as_str()) || !usable(value) {
            continue;
        }
        let title = provider_title(value, name);
        labels.insert(value.as_str(), title);
        // Reserve ids too, so a fallback cannot impersonate a different row.
        for word in [title, value.as_str()] {
            let owner = owners.entry(crate::assistants::names::typed_key(word)).or_insert(Some(value.as_str()));
            if *owner != Some(value.as_str()) {
                *owner = None;
            }
        }
    }
    for (&value, title) in &mut labels {
        if owners.get(&crate::assistants::names::typed_key(title)) == Some(&None) {
            *title = value;
        }
    }
    labels
}

/// A selection has to survive both the saved seat and the launch parser unchanged.
/// In particular, never turn a provider-supplied option into an ACP flag.
pub(in crate::workspace) fn usable(id: &str) -> bool {
    !id.starts_with('-') && !id.contains(" -- ")
        && crate::assistants::names::line(id, "model", false).is_ok_and(|saved| saved == id)
        && safe_for_menu(id)
}

pub(super) fn offered(agent: &str, model: &str) -> bool {
    model.is_empty() || (usable(model) && crate::small_jobs::is_listed(agent, model) != Some(false))
}

/// The list for `query`, where `set` is the model that stands now (the empty word is the agent's own choice).
///
/// With nothing typed the agent's own choice stands first, then the models; the model that is set stays among them, lit, where the agent does not list it. A word typed narrows the models as the
/// Thread's menu narrows them, and the agent's own choice is no model that a word finds, so it goes while one is typed; what was typed is then offered last as an id to use, unless a model of the
/// list has exactly that value.
pub(super) fn offer(source: &Source<'_>, set: &str, query: &str) -> Offer {
    let set = set.trim();
    let typed = query.trim();
    let mut seen = std::collections::HashSet::new();
    let labels = titles(source.listed);
    let kept = usable(set) && !labels.contains_key(set);
    let mut models: Vec<ModelRow> = Vec::with_capacity(source.listed.len() + 1);
    if kept {
        models.push(row_of(set, set, true));
    }
    for (value, name) in source.listed {
        if !labels.contains_key(value.as_str()) || !seen.insert(value) {
            continue;
        }
        models.push(row_of(value, provider_title(value, name), !set.is_empty() && value == set));
    }
    let models = providers::grouped(models, source.name);
    // A long list draws its first rows and the model that is set (`model_search::capped`): the list says how many it left out, and what is typed finds them.
    let (lines, left) = model_search::capped(model_search::plan_rows(&models, query), &|row| row.current || row.value == typed);
    let mut rows: Vec<Row> = Vec::with_capacity(lines.len() + 2);
    if typed.is_empty() {
        rows.push(Row { heading: None, entry: Entry::Own, lit: set.is_empty() });
    }
    let mut heading: Option<String> = None;
    for line in lines {
        match line {
            Line::Group(name) => heading = Some(name.to_string()),
            Line::Model(row) => {
                let entry = if kept && row.value == set {
                    Entry::Kept { value: row.value.clone() }
                } else {
                    Entry::Listed { value: row.value.clone(), title: labels[row.value.as_str()].to_owned() }
                };
                rows.push(Row { heading: heading.take(), entry, lit: row.current });
            }
            _ => {}
        }
    }
    if usable(typed) && !models.iter().any(|row| row.value == typed) {
        rows.push(Row { heading: None, entry: Entry::Typed { value: typed.to_string() }, lit: false });
    }
    let mut notes = Vec::new();
    if left > 0 {
        notes.push(model_search::more_words(left));
    }
    if seen.is_empty() {
        notes.push(crate::models_probe::no_list_words());
    } else if let Some(ago) = &source.ago {
        notes.push(tr_f!("As {} listed them {ago}", source.name, ago = ago));
    }
    Offer { rows, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(models: &[(&str, &str)]) -> Vec<(String, String)> {
        models.iter().map(|(value, name)| (value.to_string(), name.to_string())).collect()
    }

    fn values(offer: &Offer) -> Vec<&str> {
        offer.rows.iter().map(|row| row.entry.value()).collect()
    }

    fn source<'a>(name: &'a str, models: &'a [(String, String)]) -> Source<'a> {
        Source { name, listed: models, ago: None }
    }

    #[test]
    fn aliases_are_distinct_before_and_after_filtering_and_catalogue_changes() {
        let mut catalogue = listed(&[("west/r", "Rapid"), ("east/s", " rapid "), ("north/t", "west/r"), ("local", "Reader")]);
        for _ in 0..2 {
            let labels = titles(&catalogue);
            assert_eq!(labels["local"], "Reader");
            let filtered = offer(&source("service", &catalogue), "", "rapid");
            assert!(values(&filtered).contains(&"west/r") && values(&filtered).contains(&"east/s"));
            for id in ["west/r", "east/s", "north/t"] {
                assert_eq!(labels[id], id);
                let menu = offer(&source("service", &catalogue), id, id);
                let at = menu.lit_at().unwrap();
                assert_eq!(menu.pick(at).as_deref(), Some(id));
                assert!(matches!(&menu.rows[at].entry, Entry::Listed { title, .. } if title == id));
            }
            catalogue.reverse();
        }
        catalogue.retain(|(id, _)| id == "west/r");
        assert_eq!(titles(&catalogue)["west/r"], "Rapid");
    }

    #[test]
    fn untrusted_labels_fall_back_to_the_id_and_unsafe_routes_cannot_be_retyped() {
        let catalogue = listed(&[("plain", "left\u{202e}right"), ("next", "https://invalid.example"), ("https://invalid.example", "Other")]);
        let labels = titles(&catalogue);
        assert_eq!(labels["plain"], "plain");
        assert_eq!(labels["next"], "next");
        let bad = &catalogue[2].0;
        assert!(!labels.contains_key(bad.as_str()));
        assert!(offer(&source("service", &catalogue), bad, bad).rows.is_empty());
        assert!(!offered("service", bad));
        let reopened = offer(&source("service", &catalogue), bad, "");
        assert!(reopened.lit_at().is_none());
        assert!(reopened.position_of(Some(bad)).is_none());
        let own = reopened.position_of(Some("")).unwrap();
        assert_eq!(reopened.pick(own).as_deref(), Some(""));
        assert_eq!(values(&reopened), ["", "plain", "next"]);
    }

    #[test]
    fn provider_options_must_round_trip_through_the_seat() {
        let options = listed(&[("local/v4", "A"), ("--mode", "B"), ("other\r--tools", "C"), (" alias ", "D")]);
        let card = source("service", &options);
        for invalid in ["--mode", "a -- b", "other\r--tools"] {
            assert!(!usable(invalid));
            assert!(!values(&offer(&card, invalid, invalid)).contains(&invalid));
        }
        assert_eq!(values(&offer(&card, "", "")), ["", "local/v4"]);
        assert!(values(&offer(&card, "", "custom/v5")).contains(&"custom/v5"));
    }

    #[test]
    fn refresh_never_turns_a_pick_into_a_neighbour_or_default() {
        let menu = |ids: &[(&str, &str)]| offer(&source("service", &listed(ids)), "", "");
        let before = menu(&[("a/light", "Light"), ("b/light", "Light")]);
        let pick = before.pick(values(&before).iter().position(|id| *id == "a/light").unwrap());
        for after in [menu(&[]), menu(&[("b/light", "Light")])] {
            assert_eq!(after.position_of(pick.as_deref()), None);
            assert_eq!(after.position_of(None), None);
        }
        let restored = menu(&[("b/light", "Light"), ("a/light", "New")]);
        let at = restored.position_of(pick.as_deref()).unwrap();
        assert_eq!(restored.pick(at), pick);
        assert_eq!(restored.pick(restored.position_of(Some("")).unwrap()).as_deref(), Some(""));
    }

    #[test]
    fn repeated_ids_have_one_keyboard_target_per_agent() {
        for agent in ["claude", "codex", "claude"] {
            let models = listed(&[("", ""), ("x", agent), ("x", "duplicate"), ("y", agent), ("z", "Distinct"), ("z", "again")]);
            let choices = offer(&source(agent, &models), "x", "");
            assert_eq!(values(&choices), ["", "x", "y", "z"]);
            assert_eq!(choices.rows.iter().filter(|row| row.lit).count(), 1);
            // Shared display names now fall back to the distinct ids. The first title of a unique model still wins.
            for row in &choices.rows {
                if let Entry::Listed { value, title } = &row.entry {
                    assert_eq!(title.as_str(), if value == "z" { "Distinct" } else { value.as_str() });
                }
            }
        }
    }

    /// The agent's own choice is the first row and is lit while no model is set; a pick of it writes nothing.
    #[test]
    fn the_agents_own_choice_comes_first_and_is_lit_when_none_is_set() {
        let models = listed(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5")]);
        let offer = offer(&source("Claude Code", &models), "", "");
        assert_eq!(offer.rows[0].entry, Entry::Own);
        assert!(offer.rows[0].lit);
        assert_eq!(offer.rows[0].entry.value(), "");
        assert_eq!(values(&offer), ["", "opus", "sonnet"]);
        assert_eq!(offer.lit_at(), Some(0));
        assert!(offer.notes.is_empty());
    }

    /// A model that is set and that the list has is lit where the list has it, and not offered twice.
    #[test]
    fn a_listed_model_that_is_set_is_the_lit_row() {
        let models = listed(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5")]);
        let offer = offer(&source("Claude Code", &models), "sonnet", "");
        assert_eq!(values(&offer), ["", "opus", "sonnet"]);
        assert_eq!(offer.lit_at(), Some(2));
        assert_eq!(offer.rows[2].entry, Entry::Listed { value: "sonnet".into(), title: "Sonnet 4.5".into() });
        assert!(!offer.rows[0].lit);
    }

    /// A model that is set and that no list has stays in the list, lit and as it was written, so that it is seen and can be taken out; it is not dropped.
    #[test]
    fn a_set_model_that_the_agent_does_not_list_is_kept_lit_and_unchanged() {
        let models = listed(&[("opus", "Opus 4.5")]);
        let offer = offer(&source("Claude Code", &models), "my-own/model-7", "");
        assert_eq!(values(&offer), ["", "my-own/model-7", "opus"]);
        assert_eq!(offer.rows[1].entry, Entry::Kept { value: "my-own/model-7".into() });
        assert!(offer.rows[1].lit);
        assert_eq!(offer.lit_at(), Some(1));
        // The same where nothing is listed at all.
        let none: Vec<(String, String)> = Vec::new();
        let offer = offer_with_none(&none, "my-own/model-7");
        assert_eq!(values(&offer), ["", "my-own/model-7"]);
    }

    fn offer_with_none(models: &[(String, String)], set: &str) -> Offer {
        offer(&source("Claude Code", models), set, "")
    }

    /// An agent that no Thread listed has no list: the list says so, in the words the tab of the Thread's menu has, and no row of a model is made up.
    #[test]
    fn an_agent_with_no_list_says_so_and_offers_only_its_own_choice() {
        let none: Vec<(String, String)> = Vec::new();
        let offer = offer_with_none(&none, "");
        assert_eq!(values(&offer), [""]);
        assert_eq!(offer.notes, [crate::models_probe::no_list_words()]);
    }

    /// A word narrows the models as the Thread's menu does (name, provider and route), and the agent's own choice goes while a word is typed.
    #[test]
    fn a_word_narrows_the_models_and_drops_the_agents_own_choice() {
        let models = listed(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5"), ("haiku", "Haiku 4.5")]);
        let offer = offer(&source("Claude Code", &models), "", "son");
        assert_eq!(values(&offer), ["sonnet", "son"]);
        assert!(offer.rows.iter().all(|row| row.entry != Entry::Own));
    }

    /// What is typed is offered, last, as the id to use, so that a model that no list has can be chosen; where a model of the list has exactly that value it is that row, and no second one.
    #[test]
    fn what_is_typed_is_offered_as_an_id_unless_a_model_has_exactly_that_value() {
        let models = listed(&[("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini")]);
        let found = offer(&source("Codex", &models), "", "gpt-5");
        assert_eq!(values(&found), ["gpt-5", "gpt-5-mini"]);
        assert!(found.rows.iter().all(|row| !matches!(row.entry, Entry::Typed { .. })));
        let new = offer(&source("Codex", &models), "", "gpt-6-preview");
        assert_eq!(values(&new), ["gpt-6-preview"]);
        assert_eq!(new.rows[0].entry, Entry::Typed { value: "gpt-6-preview".into() });
        // The words around what was typed are not part of the id.
        let padded = offer(&source("Codex", &models), "", "  gpt-6-preview ");
        assert_eq!(values(&padded), ["gpt-6-preview"]);
        // Words that only spaces make narrow nothing and offer no id.
        let spaces = offer(&source("Codex", &models), "", "   ");
        assert_eq!(values(&spaces), ["", "gpt-5", "gpt-5-mini"]);
    }

    /// An agent whose ids are `provider/model` has its models under the provider, a heading for each, as the Thread's menu has them; the model that is set stays among them.
    #[test]
    fn provider_ids_stand_under_a_heading_and_the_child_places_count_it() {
        let models = listed(&[("anthropic/opus", "opus"), ("openai/gpt-5", "gpt-5"), ("anthropic/sonnet", "sonnet")]);
        let offer = offer(&source("omp", &models), "openai/gpt-5", "");
        let headings: Vec<Option<&str>> = offer.rows.iter().map(|row| row.heading.as_deref()).collect();
        assert_eq!(headings, [None, Some("anthropic"), None, Some("openai")]);
        assert_eq!(values(&offer), ["", "anthropic/opus", "anthropic/sonnet", "openai/gpt-5"]);
        assert_eq!(offer.lit_at(), Some(3));
        // The own-choice row is child 0, the first heading 1, its row 2, the second row 3, the second heading 4, its row 5.
        assert_eq!([0, 1, 2, 3].map(|at| offer.child_of(at)), [0, 2, 3, 5]);
    }

    /// A long list draws its first rows and the model that is set, says how many it left out, and what is typed finds the others.
    #[test]
    fn a_long_list_is_cut_keeps_the_set_model_and_says_how_many_it_left() {
        let models: Vec<(String, String)> = (0..200).map(|at| (format!("model-{at:03}"), format!("Model {at:03}"))).collect();
        let offer = offer(&source("Codex", &models), "model-199", "");
        let listed_rows = offer.rows.iter().filter(|row| matches!(row.entry, Entry::Listed { .. })).count();
        assert_eq!(listed_rows, model_search::MOST_DRAWN + 1);
        assert!(offer.rows.iter().any(|row| row.lit && row.entry.value() == "model-199"));
        assert_eq!(offer.notes, [model_search::more_words(200 - model_search::MOST_DRAWN - 1)]);
        let found = super::offer(&source("Codex", &models), "model-199", "model-150");
        assert_eq!(values(&found), ["model-150"]);
        assert!(found.notes.is_empty());
    }

    #[test]
    fn exact_id_survives_a_broad_search_and_reopening_for_another_agent() {
        let mut models: Vec<_> = (0..200).map(|i| (format!("base-{i}"), format!("Base {i}"))).collect();
        models.push(("base".into(), "Base".into()));
        let found = offer(&source("A", &models), "base-199", "base");
        assert_eq!(values(&found).into_iter().filter(|id| *id == "base").count(), 1);
        assert!(found.rows.iter().any(|row| matches!(&row.entry, Entry::Listed { value, .. } if value == "base")));
        let other = offer(&source("B", &[]), "", "base");
        assert!(matches!(&other.rows[0].entry, Entry::Typed { .. }));
        let reopened = offer(&source("A", &models), "base", "");
        assert_eq!(reopened.rows[reopened.lit_at().unwrap()].entry.value(), "base");
    }

    /// A list of an earlier run says when it was seen, once, under its rows: the agent may list other models now.
    #[test]
    fn a_list_of_an_earlier_run_says_when_it_was_seen() {
        let models = listed(&[("opus", "Opus 4.5")]);
        let source = Source { name: "Claude Code", listed: &models, ago: Some("3d ago".into()) };
        let offer = offer(&source, "", "");
        assert_eq!(offer.notes, ["As Claude Code listed them 3d ago"]);
    }
}
