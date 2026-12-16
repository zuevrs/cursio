//! The model chip and the effort control against the odd shapes that what an agent reports can come in, for every dialect of `chat_options::fixtures`
//! (no window: the plan of the chip, of the first menu, of its lists and of the track of the levels, as data). The window's side of the same shapes is
//! `window_tests/models_odd_*.rs`; what an engine does with a pick is `acp/tests/models_odd_turn.rs`.
//!
//! What must hold of every shape (`holds`): the chip names the model that is in use and no other; a menu or a list that opens has something in it; a row of a
//! list asks for a value that the agent listed and no other; an effort has a word; a track has a stop for each level the agent listed, in its order, with the
//! handle at the level that is in use; and nothing panics.

use crate::chat;
use crate::chat_options::{self, ModelControl};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::cards::level_words;
use crate::chat_ui::effort_card::Stops;
use crate::chat_ui::model_menu::{self, Opens, Part};
use crate::chat_ui::model_search::{self, Line};
use serde_json::Value;

/// One dialect: the name of its fixture, who the agent says it is, and what it says of its session.
type Dialect = (&'static str, &'static str, Value);

/// The eleven fixtures of `chat_options::fixtures`.
fn dialects() -> Vec<Dialect> {
    vec![
        ("omp_non_reasoning", "omp", fixtures::omp_non_reasoning()),
        ("omp_reasoning", "omp", fixtures::omp_reasoning()),
        ("claude_code", "Claude Code", fixtures::claude_code()),
        ("codex", "Codex", fixtures::codex()),
        ("codex_new", "Codex", fixtures::codex_new()),
        ("cursor_select", "Cursor Agent", fixtures::cursor_select()),
        ("cursor_boolean", "Cursor Agent", fixtures::cursor_boolean()),
        ("opencode", "OpenCode", fixtures::opencode()),
        ("pi", "Pi", fixtures::pi()),
        ("dsh", "dsh", fixtures::dsh()),
        ("gemini", "Gemini CLI", fixtures::gemini()),
    ]
}

fn is_model(setting: &chat::Setting) -> bool {
    setting.id == "model" || setting.category == "model"
}

fn is_effort(setting: &chat::Setting) -> bool {
    setting.category == "thought_level" || setting.id == "thought_level"
}

fn choice(value: &str, name: &str) -> chat::Choose {
    chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() }
}

/// What the agent says, as the settings of the window (the real engine reads the payload).
fn settings_of(said: &Value) -> Vec<chat::Setting> {
    fixtures::learned(said)
}

fn control_of(who: &str, settings: &[chat::Setting]) -> ModelControl {
    chat_options::footer(who, settings).model.unwrap_or_else(|| panic!("{who}: no chip of the model for {settings:?}"))
}

/// What the effort control of a dialect is: a track of so many stops, a list of so many rows, an On and an Off, or none.
#[derive(Debug, PartialEq, Eq)]
enum Effort {
    Dial(usize),
    List(usize),
    Switch,
    None,
}

fn effort_of(control: &ModelControl) -> Effort {
    if let Some(stops) = Stops::of(control) {
        return Effort::Dial(stops.len());
    }
    match control.levels.as_slice() {
        [] => Effort::None,
        [on, off] if on.value == "true" && off.value == "false" => Effort::Switch,
        levels => Effort::List(levels.len()),
    }
}

/// What must be true of the control that any list of settings makes (the defects of the audit, one assertion each), and the control.
fn holds(case: &str, who: &str, settings: &[chat::Setting]) -> ModelControl {
    let control = control_of(who, settings);
    let listed: Vec<&str> = settings.iter().flat_map(|setting| setting.choices.iter().map(|choice| choice.value.as_str())).collect();
    // The chip names the model that is in use: the row that is lit, cut as a chip cuts it.
    let lit: Vec<&chat_options::ModelRow> = control.rows.iter().filter(|row| row.current).collect();
    if let [row] = lit.as_slice() {
        let named = control.chip.trim_end_matches('\u{2026}');
        assert!(!named.is_empty() && row.title.starts_with(named), "{case}: the chip says {:?} of the model in use, {:?}", control.chip, row.title);
    }
    // A row of a list asks for a value that the agent listed, and each once.
    let mut asked: Vec<&str> = Vec::new();
    for line in model_search::plan(&control, "") {
        if let Line::Model(row) = line {
            assert!(listed.contains(&row.value.as_str()), "{case}: the model row {:?} asks for a value that the agent never listed", row.value);
            asked.push(row.value.as_str());
        }
    }
    let mut once = asked.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), asked.len(), "{case}: a model is a row of the list once: {asked:?}");
    for level in &control.levels {
        assert!(listed.contains(&level.value.as_str()), "{case}: the level {:?} asks for a value that the agent never listed", level.value);
    }
    // A track has a stop for each level that the agent listed, in its order, and the handle is at the level that is in use.
    if let Some(stops) = Stops::of(&control) {
        let on_track: Vec<&str> = stops.stops.iter().map(|stop| stop.value.as_str()).collect();
        let listed_levels: Vec<&str> = control.levels.iter().map(|level| level.value.as_str()).collect();
        assert_eq!(on_track, listed_levels, "{case}: the stops are the levels that the agent listed, in its order");
        assert!(control.levels[stops.current].current, "{case}: the handle is at the level in use");
    }
    // What the chip opens has something in it.
    // MENDED to the new fact: Fast mode is a button of the fixed row, which no row of the list stands for, so it counts as one of the things that the first menu is opened for (`opens_with`).
    let rows = model_menu::rows(&control);
    match model_menu::opens_with(&rows, usize::from(control.fast.is_some())) {
        Opens::Nothing => assert!(control.rows.is_empty() && control.levels.is_empty() && control.fast.is_none(), "{case}: nothing to open, yet there is something"),
        Opens::List(Part::Model) => assert!(
            model_search::plan(&control, "").iter().any(|line| matches!(line, Line::Model(_))),
            "{case}: the list of models opens empty"
        ),
        Opens::List(Part::Effort) => assert!(!model_search::levels_plan(&control).is_empty(), "{case}: the list of levels opens empty"),
        Opens::List(part) => panic!("{case}: a list of {part:?} is not one of these"),
        Opens::Menu => assert!(rows.len() >= 2 || control.fast.is_some(), "{case}: a menu of one row and no button"),
    }
    // What the chip says after the name is a word, and where a level is in use that the agent names otherwise than it asks for it, the name and not the id.
    if let Some(words) = level_words(&control) {
        assert!(!words.trim().is_empty(), "{case}: the chip has an empty word of how much it thinks");
        for level in control.levels.iter().filter(|level| level.current && !level.value.is_empty() && !level.label.eq_ignore_ascii_case(&level.value)) {
            assert!(!words.eq_ignore_ascii_case(&level.value), "{case}: the chip says the id {:?} of a level that the agent names {:?}", level.value, level.label);
        }
    }
    control
}

// ---- the table of the dialects ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_table_of_the_dialects_what_the_chip_says_and_what_the_effort_control_is() {
    // (fixture, the name on the chip, the word after it, the effort control). The words are each agent's own; the control is `Stops::of`'s to say (a track
    // needs three to eight levels in an order), else the levels are the rows of a list, two of On and Off are a switch, and no levels are none.
    let table: [(&str, &str, Option<&str>, Effort); 11] = [
        ("omp_non_reasoning", "DeepSeek-V4.1-Flash", None, Effort::List(2)),
        ("omp_reasoning", "GLM-5.3-FlashX", Some("High"), Effort::Dial(6)),
        ("claude_code", "Default (recommended)", None, Effort::Dial(5)),
        ("codex", "gpt-5.4", Some("Medium"), Effort::Dial(4)),
        ("codex_new", "6.1 Sol", Some("Xhigh"), Effort::Dial(4)),
        ("cursor_select", "Claude 4.5 Sonnet", Some("High"), Effort::Dial(3)),
        ("cursor_boolean", "Claude 4.5 Sonnet", Some("Thinking on"), Effort::Switch),
        ("opencode", "Claude Sonnet 4.5", None, Effort::Dial(3)),
        ("pi", "Claude Sonnet 4.5", Some("Medium"), Effort::Dial(6)),
        ("dsh", "DeepSeek V3", None, Effort::Dial(4)),
        ("gemini", "Auto (Gemini 3)", None, Effort::None),
    ];
    for ((label, who, said), (named, chip, word, effort)) in dialects().into_iter().zip(table) {
        assert_eq!(label, named, "the table follows the fixtures");
        let control = holds(label, who, &settings_of(&said));
        assert_eq!(control.chip, chip, "{label}: the name on the chip");
        assert_eq!(level_words(&control).as_deref(), word, "{label}: the word after the name");
        assert_eq!(effort_of(&control), effort, "{label}: the effort control");
    }
}

// ---- the shapes ------------------------------------------------------------------------------------------------------------------------------

/// A shape: what to call it, and how it changes what an agent says.
type Shape = (&'static str, fn(Vec<chat::Setting>) -> Vec<chat::Setting>);

fn one_row(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for model in settings.iter_mut().filter(|setting| is_model(setting)) {
        let keep = model.choices.iter().find(|choice| choice.value == model.current).or(model.choices.first()).cloned().expect("a model to keep");
        model.current.clone_from(&keep.value);
        model.choices = vec![keep];
    }
    settings
}

fn sixty_rows(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for model in settings.iter_mut().filter(|setting| is_model(setting)) {
        model.choices.extend((0..60).map(|at| choice(&format!("vendor/model-{at}"), &format!("Model {at}"))));
        model.current = "vendor/model-45".into();
    }
    settings
}

fn model_gone(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for model in settings.iter_mut().filter(|setting| is_model(setting)) {
        model.current = "gone/model".into();
    }
    settings
}

fn model_without_a_name_in_use(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for model in settings.iter_mut().filter(|setting| is_model(setting)) {
        model.current = String::new();
    }
    settings
}

fn no_model_list(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    settings.retain(|setting| !is_model(setting));
    settings
}

fn no_effort(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    settings.retain(|setting| !is_effort(setting));
    settings
}

fn effort_in_use_not_listed(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        effort.current = "gone".into();
    }
    settings
}

fn ultra(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        effort.choices.push(choice("ultra", "Ultra"));
    }
    settings
}

fn a_new_top_word_in_use(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        effort.choices.push(choice("hyperdrive", "Hyperdrive"));
        effort.current = "hyperdrive".into();
    }
    settings
}

fn a_word_with_no_name(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        effort.choices.push(choice("turbo", ""));
    }
    settings
}

fn a_very_long_word_in_use(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    let long = "w".repeat(200);
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        effort.choices.push(choice(&long, &long));
        effort.current.clone_from(&long);
    }
    settings
}

fn two_rows_with_one_name(mut settings: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
        let first = effort.choices.first().cloned().expect("a level");
        effort.choices.push(choice(&format!("{}-again", first.value), &first.name));
    }
    settings
}

fn shapes() -> Vec<Shape> {
    vec![
        ("no list of models", no_model_list),
        ("one model", one_row),
        ("sixty models", sixty_rows),
        ("model in use is not listed", model_gone),
        ("model in use has no name", model_without_a_name_in_use),
        ("no effort", no_effort),
        ("effort in use is not listed", effort_in_use_not_listed),
        ("ultra", ultra),
        ("a new top word in use", a_new_top_word_in_use),
        ("a word with no name", a_word_with_no_name),
        ("a very long word in use", a_very_long_word_in_use),
        ("two rows with one name", two_rows_with_one_name),
    ]
}

/// Every dialect with every shape: the plan is made for each (nothing panics) and the audit's defects are asserted of each.
#[test]
fn every_shape_in_every_dialect_makes_a_plan_with_none_of_the_defects_of_the_audit() {
    let mut cells = 0;
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        for (shape, change) in shapes() {
            let settings = change(base.clone());
            holds(&format!("{label} / {shape}"), who, &settings);
            cells += 1;
        }
    }
    assert_eq!(cells, 11 * 12);
}

// ---- no list at all, and one row -------------------------------------------------------------------------------------------------------------

#[test]
fn an_agent_with_no_list_of_models_has_its_own_name_on_the_chip_and_opens_what_it_has_left() {
    for (label, who, said) in dialects() {
        let settings = no_model_list(settings_of(&said));
        let control = holds(label, who, &settings);
        assert_eq!(control.chip, who, "{label}: with no models the chip is the agent's name, and no model is made up");
        assert!(control.rows.is_empty(), "{label}");
        // MENDED to the new fact: Fast mode is a button of the fixed row, which no row of the list stands for, so it is counted as the one thing below the second hairline that
        // the first menu is opened for (`opens_with`); else the levels are the one list, and an agent with neither has a label.
        let wanted = if control.fast.is_some() {
            Opens::Menu
        } else if !control.levels.is_empty() {
            Opens::List(Part::Effort)
        } else {
            Opens::Nothing
        };
        assert_eq!(model_menu::opens_with(&model_menu::rows(&control), usize::from(control.fast.is_some())), wanted, "{label}");
    }
}

#[test]
fn a_setting_of_the_model_with_no_choices_is_no_list_and_no_panic() {
    for (label, who, said) in dialects() {
        let mut settings = settings_of(&said);
        for model in settings.iter_mut().filter(|setting| is_model(setting)) {
            model.choices.clear();
        }
        holds(&format!("{label} / empty list"), who, &settings);
    }
}

#[test]
fn one_model_is_a_row_with_no_field_and_its_name_on_the_chip() {
    for (label, who, said) in dialects() {
        let settings = one_row(settings_of(&said));
        let control = holds(label, who, &settings);
        assert!(!control.searchable, "{label}: no field to search one row");
        assert_eq!(control.rows.iter().filter(|row| row.current).count(), 1, "{label}: the one model is the one in use");
        let models = model_search::plan(&control, "").iter().filter(|line| matches!(line, Line::Model(_))).count();
        assert_eq!(models, control.rows.len(), "{label}: every row is in the list");
        let wanted = if control.levels.is_empty() && control.fast.is_none() { Opens::List(Part::Model) } else { Opens::Menu };
        // MENDED to the new fact: Fast mode is a button of the fixed row, one of the things below the second hairline that the first menu is opened for (`opens_with`).
        assert_eq!(model_menu::opens_with(&model_menu::rows(&control), usize::from(control.fast.is_some())), wanted, "{label}");
    }
}

// ---- sixty rows ------------------------------------------------------------------------------------------------------------------------------

#[test]
fn sixty_models_have_a_field_each_is_in_the_list_once_the_one_in_use_is_lit_and_a_search_finds_it() {
    for (label, who, said) in dialects() {
        let settings = sixty_rows(settings_of(&said));
        let control = holds(label, who, &settings);
        assert!(control.searchable, "{label}: a list of sixty is searched");
        assert_eq!(control.chip, "Model 45", "{label}: the chip names the model in use");
        let rows = |query: &str| -> Vec<(String, bool)> {
            model_search::plan(&control, query)
                .into_iter()
                .filter_map(|line| match line {
                    Line::Model(row) => Some((row.value.clone(), row.current)),
                    _ => None,
                })
                .collect()
        };
        let all = rows("");
        assert_eq!(all.len(), control.rows.len(), "{label}: every model is a row of the list");
        assert_eq!(all.iter().filter(|(_, current)| *current).map(|(value, _)| value.as_str()).collect::<Vec<_>>(), ["vendor/model-45"], "{label}: one row is lit, the one in use");
        // By the name, by the id the agent calls it, in any case, with the words in any order.
        for query in ["Model 45", "model 45", "VENDOR/MODEL-45", "45 model"] {
            assert!(rows(query).contains(&("vendor/model-45".to_string(), true)), "{label}: `{query}` finds the model in use");
        }
        assert_eq!(rows("model 45").len(), 1, "{label}: and only it");
        assert_eq!(model_search::plan(&control, "no such model at all"), [Line::Nothing], "{label}: a search that finds none says so");
        assert_eq!(rows("   ").len(), all.len(), "{label}: a query of spaces leaves every row");
    }
}

// ---- the effort words -------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_word_over_the_top_is_a_stop_of_the_track_in_the_agents_order_and_a_list_row_where_there_is_no_track() {
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        let before = control_of(who, &base);
        let settings = ultra(base.clone());
        let control = holds(&format!("{label} / ultra"), who, &settings);
        if before.levels.is_empty() {
            assert!(control.levels.is_empty(), "{label}: an agent with no levels has none for it");
            continue;
        }
        assert_eq!(control.levels.len(), before.levels.len() + 1, "{label}: the word is a level of the agent's");
        assert_eq!(control.levels.last().map(|level| (level.value.as_str(), level.label.as_str())), Some(("ultra", "Ultra")), "{label}: the last, as the agent has it");
        let rows = model_search::levels_plan(&control).iter().filter(|line| matches!(line, Line::Level(_))).count();
        assert_eq!(rows, control.levels.len(), "{label}: a row for each level");
        match (effort_of(&before), effort_of(&control)) {
            (Effort::Dial(was), Effort::Dial(now)) => assert_eq!(now, was + 1, "{label}: one stop more"),
            (Effort::Dial(was), now) => panic!("{label}: a track of {was} lost its track to {now:?}"),
            _ => {}
        }
    }
}

#[test]
fn a_new_word_on_top_that_is_in_use_is_drawn_as_the_agent_says_it_and_a_track_that_cannot_have_it_keeps_the_rows() {
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        if control_of(who, &base).levels.is_empty() {
            continue;
        }
        let settings = a_new_top_word_in_use(base.clone());
        let control = holds(&format!("{label} / hyperdrive"), who, &settings);
        let lit: Vec<&str> = control.levels.iter().filter(|level| level.current).map(|level| level.label.as_str()).collect();
        assert_eq!(lit, ["Hyperdrive"], "{label}: the word in use is the one that is lit, in the agent's words");
        if let Some(stops) = Stops::of(&control) {
            assert_eq!(stops.stops.last().map(|stop| stop.label.as_str()), Some("Hyperdrive"), "{label}: and the top of the track");
            assert_eq!(stops.current, stops.top(), "{label}: the handle is on it");
        }
        // The word after the name on the chip is the agent's, with a capital.
        assert_eq!(level_words(&control).as_deref(), Some("Hyperdrive"), "{label}");
    }
}

/// The effort in use that the agent never listed (`gone`, a level of another model): no stop and no row of the list is lit for it, and the chip says the agent's own word for its default
/// level, `Default` where its list has none, and not the word that nobody named. The row of the menu says the same.
#[test]
fn an_effort_in_use_that_the_agent_never_listed_lights_no_stop_and_the_chip_says_the_default_word() {
    let mut cells = 0;
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        if control_of(who, &base).levels.is_empty() || !base.iter().any(is_effort) {
            continue;
        }
        let control = holds(&format!("{label} / gone"), who, &effort_in_use_not_listed(base.clone()));
        assert_eq!(control.levels.iter().filter(|level| level.current).count(), 0, "{label}: no level is lit for a word that the agent never listed");
        let lit_rows = model_search::levels_plan(&control).iter().filter(|line| matches!(line, Line::Level(row) if row.current)).count();
        assert_eq!(lit_rows, 0, "{label}: no row of the list is lit");
        assert_eq!(Stops::of(&control), None, "{label}: no track has a handle to put");
        // An omp model that does not reason says no word after its name at all (the note under its levels says why).
        if control.levels_note.is_some() {
            assert_eq!(level_words(&control), None, "{label}");
            continue;
        }
        let own = control.levels.iter().map(|level| level.label.as_str()).find(|word| chat_options::is_usual(word) && !word.trim().is_empty()).unwrap_or("Default");
        assert_eq!(level_words(&control).as_deref(), Some(own), "{label}: the chip says the agent's default word, and not the id that it never listed");
        let row = model_menu::rows(&control).into_iter().find(|row| row.part == Part::Effort).map(|row| row.value);
        assert_eq!(row.as_deref(), Some(own), "{label}: the row of the menu says the same");
        cells += 1;
    }
    assert!(cells >= 7, "efforts were put in use ({cells})");
}

#[test]
fn a_very_long_word_is_one_level_whole_in_the_plan_and_two_rows_of_one_name_are_two_rows() {
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        if control_of(who, &base).levels.is_empty() {
            continue;
        }
        let long = a_very_long_word_in_use(base.clone());
        let control = holds(&format!("{label} / long"), who, &long);
        let lit: Vec<usize> = control.levels.iter().filter(|level| level.current).map(|level| level.label.chars().count()).collect();
        assert_eq!(lit.len(), 1, "{label}: one level is in use");
        assert!(lit[0] >= 200, "{label}: the plan keeps the word whole: {lit:?}");
        let twins = two_rows_with_one_name(base.clone());
        let control = holds(&format!("{label} / two of one name"), who, &twins);
        let (was, now) = (control_of(who, &base).levels.len(), control.levels.len());
        assert_eq!(now, was + 1, "{label}: the second row of the name is a level of its own, and not the first");
        let values: Vec<&str> = control.levels.iter().map(|level| level.value.as_str()).collect();
        let mut once = values.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), values.len(), "{label}: each row asks for its own value");
    }
}

/// A level that the agent lists with a blank name, first or after the first level: it is no stop of the track and no row of the list (a word is what a person reads a level by, and
/// the card leaves out what it has no word for), and the level in use, which comes after it where it is the first, is still the one that is lit.
#[test]
fn a_level_with_a_blank_name_is_no_stop_and_no_row_and_the_level_in_use_after_it_is_still_the_lit_one() {
    let mut cells = 0;
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        let before = control_of(who, &base);
        if before.levels.is_empty() || !base.iter().any(is_effort) {
            continue;
        }
        let lit = |control: &ModelControl| control.levels.iter().find(|level| level.current).map(|level| level.value.clone());
        let rows = |control: &ModelControl| model_search::levels_plan(control).iter().filter(|line| matches!(line, Line::Level(_))).count();
        let track = |control: &ModelControl| Stops::of(control).map(|stops| (stops.len(), stops.current, stops.default));
        for (place, blank) in [(0, ""), (1, "   ")] {
            let mut settings = base.clone();
            for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
                effort.choices.insert(place.min(effort.choices.len()), choice("nameless", blank));
            }
            let case = format!("{label} / a level named {blank:?} at {place}");
            let control = holds(&case, who, &settings);
            assert_eq!(control.levels.len(), before.levels.len(), "{case}: no level more than the ones with a name");
            assert!(control.levels.iter().all(|level| !level.label.trim().is_empty() && level.value != "nameless"), "{case}: no blank row");
            assert_eq!(rows(&control), rows(&before), "{case}: a row for each level that has a name");
            assert_eq!(lit(&control), lit(&before), "{case}: the level in use is the one that is lit");
            assert_eq!(track(&control), track(&before), "{case}: the stops are the ones of the levels with a name, and the handle is where it was");
            cells += 1;
        }
    }
    assert!(cells >= 14, "levels were added ({cells})");
}

// ---- a model with no effort after one that had it, and a model that is gone -------------------------------------------------------------------

#[test]
fn a_model_that_has_no_effort_after_one_that_had_loses_the_word_the_row_and_the_track() {
    for (label, who, said) in dialects() {
        let with = settings_of(&said);
        let before = control_of(who, &with);
        if before.levels.is_empty() {
            continue;
        }
        let without = no_effort(with.clone());
        let after = holds(&format!("{label} / no effort"), who, &without);
        assert!(after.levels.is_empty() && after.levels_id.is_none(), "{label}: no levels");
        assert_eq!(level_words(&after), None, "{label}: the chip says nothing after the name");
        assert!(model_menu::rows(&after).iter().all(|row| row.part != Part::Effort), "{label}: no row of Effort");
        assert_eq!(Stops::of(&after), None, "{label}: no track");
        assert_eq!(after.chip, before.chip, "{label}: the model is the one it was");
    }
    // omp says it another way: the model that does not reason keeps the two levels it has, and says so in a note, so its track is a list.
    let reasons = control_of("omp", &settings_of(&fixtures::omp_reasoning()));
    let does_not = control_of("omp", &settings_of(&fixtures::omp_non_reasoning()));
    assert_eq!((effort_of(&reasons), effort_of(&does_not)), (Effort::Dial(6), Effort::List(2)));
    assert_eq!((level_words(&reasons).as_deref(), level_words(&does_not)), (Some("High"), None));
    assert_eq!(does_not.levels_note.as_deref(), Some("This model has no thinking levels"));
}

/// Every level of every dialect in use in turn: the chip says the name that the agent gave it (or `Thinking on` and `Thinking off`, or nothing for the agent's own choice), and
/// never the id that a pick asks for where the agent named it otherwise (`xhigh` is `Extra High`).
#[test]
fn the_chip_says_the_agents_name_of_each_level_in_use_and_never_its_id() {
    let mut cells = 0;
    for (label, who, said) in dialects() {
        let base = settings_of(&said);
        for level in control_of(who, &base).levels {
            let mut settings = base.clone();
            for effort in settings.iter_mut().filter(|setting| is_effort(setting)) {
                effort.current.clone_from(&level.value);
            }
            let control = holds(&format!("{label} / {} in use", level.value), who, &settings);
            let words = level_words(&control);
            let named = words.as_deref().is_none_or(|words| words.eq_ignore_ascii_case(&level.label) || words.starts_with("Thinking "));
            assert!(named, "{label}: with `{}` in use the chip says {words:?} and the agent names it {:?}", level.value, level.label);
            cells += 1;
        }
    }
    assert!(cells >= 30, "levels were put in use ({cells})");
}

#[test]
fn a_model_in_use_that_is_not_listed_is_named_as_the_agent_says_and_never_as_a_row_that_is_listed() {
    for (label, who, said) in dialects() {
        let settings = model_gone(settings_of(&said));
        let control = holds(label, who, &settings);
        // MENDED to the new fact: the chip says the NAME of the model and leaves a provider before a slash to the menu and the tip (`chat_options::chip_name`), so `gone/model` is `model` on the chip.
        assert_eq!(control.chip, "model", "{label}: the chip names the model that the agent says is in use, without the provider");
        assert!(control.rows.iter().all(|row| !row.current), "{label}: no row of the list is lit for it");
        let models = model_menu::rows(&control).into_iter().find(|row| row.part == Part::Model);
        if let Some(row) = models {
            assert_eq!(row.value, control.chip, "{label}: the row of the menu says the same");
        }
    }
}
