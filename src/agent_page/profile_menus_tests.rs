//! The menus of the form of a profile (b2925, design69 item 10, his A991b `d69_place = B`): the entries that the rows Model, Effort and Mode of the page of the same agent have, for
//! the same agent and from what it listed, as plain facts. Nothing is read of a home and no agent is run.

use super::starts::*;
use crate::vendors::VendorId;

fn listed(models: &[(&str, &str)]) -> Vec<(String, String)> {
    models.iter().map(|(value, name)| (value.to_string(), name.to_string())).collect()
}

/// The rows of the page of an agent whose file says nothing and whose table says nothing, with these models listed.
fn page_of(card: VendorId, models: &[(String, String)]) -> Vec<Row> {
    rows(&Inputs { card, file: &[], label: None, can_write: true, unreadable: None, table: None, models })
}

fn parts(menus: &[ProfileMenu]) -> Vec<Part> {
    menus.iter().map(|menu| menu.part).collect()
}

/// What a menu offers as (the word that is written, the words that it shows).
fn entries(choices: &[Choice]) -> Vec<(Option<&str>, &str)> {
    choices.iter().map(|choice| (choice.value.as_deref(), choice.shown.as_str())).collect()
}

#[test]
fn the_form_has_a_menu_for_each_row_of_the_page_of_its_agent_with_the_entries_of_that_row() {
    let models = listed(&[("flash", "Flash"), ("pro", "Pro")]);
    for &vendor in crate::testkit::vendors::all() {
        let page = page_of(vendor, &models);
        let menus = profile_menus(Some(vendor), &models, [None; 3]);
        assert_eq!(parts(&menus), page.iter().map(|row| row.part).collect::<Vec<_>>(), "{vendor:?}: a menu for each row of the page and for none that the page has not");
        for (menu, row) in menus.iter().zip(&page) {
            // Codex's Mode is two menus on the page (its approval and its sandbox) and one word in a profile: the form has its own, which the next test says.
            if let [control] = row.controls.as_slice() {
                assert_eq!(menu.choices, control.choices, "{vendor:?} {:?}: the entries are the page's", menu.part);
            }
            assert_eq!(menu.lit, 0, "{vendor:?} {:?}: nothing is said, so the agent's own default is lit", menu.part);
            assert_eq!(menu.choices[0], Choice { value: None, shown: "Default".to_string() }, "{vendor:?} {:?}: the first entry is the agent's own default", menu.part);
        }
    }
}

#[test]
fn before_an_agent_is_chosen_each_menu_has_only_the_agents_own_default() {
    let menus = profile_menus(None, &[], [None; 3]);
    assert_eq!(parts(&menus), [Part::Model, Part::Effort, Part::Mode]);
    for menu in &menus {
        assert_eq!(entries(&menu.choices), [(None, "Default")], "{:?}", menu.part);
        assert_eq!(menu.lit, 0);
    }
}

#[test]
fn the_models_are_those_the_agent_listed_by_their_names_and_a_pick_writes_the_value() {
    let models = listed(&[("flash", "Flash"), ("pro-3", "")]);
    let menus = profile_menus(Some(VendorId::Gemini), &models, [None; 3]);
    assert_eq!(entries(&menus[0].choices), [(None, "Default"), (Some("flash"), "Flash"), (Some("pro-3"), "pro-3")], "a model with no name is shown by its value");
    let none = profile_menus(Some(VendorId::Gemini), &[], [None; 3]);
    assert_eq!(entries(&none[0].choices), [(None, "Default")], "an agent that listed no model offers only its own default, as its page does");
}

#[test]
fn a_word_that_is_said_and_that_the_agent_does_not_offer_stays_in_its_menu_lit() {
    let models = listed(&[("flash", "Flash")]);
    let level = VendorId::Claude.spec().terminal_picks.effort.as_ref().and_then(|flag| flag.levels.first()).copied().expect("the card of Claude Code names its levels of effort");
    let menus = profile_menus(Some(VendorId::Claude), &models, [Some("old-one"), Some(level), Some("unheard-of")]);
    assert_eq!(parts(&menus), [Part::Model, Part::Effort, Part::Mode]);
    let model = &menus[0];
    assert_eq!((model.choices[model.lit].value.as_deref(), model.lit), (Some("old-one"), 2), "a word that is not listed is put last and lit: it can be seen, and taken out");
    let effort = &menus[1];
    assert_eq!(effort.choices[effort.lit].value.as_deref(), Some(level), "a word that is offered is the entry that is lit");
    let mode = &menus[2];
    assert_eq!(mode.choices[mode.lit].value.as_deref(), Some("unheard-of"));
    assert_eq!(mode.choices.iter().filter(|choice| choice.value.as_deref() == Some("unheard-of")).count(), 1, "once");
    // The words said before an agent is chosen are kept too, in the menus that it has (a script that types them first).
    let before = profile_menus(None, &[], [Some("opus"), None, Some("plan")]);
    assert_eq!((entries(&before[0].choices), before[0].lit), (vec![(None, "Default"), (Some("opus"), "opus")], 1));
    assert_eq!((entries(&before[2].choices), before[2].lit), (vec![(None, "Default"), (Some("plan"), "plan")], 1));
}

#[test]
fn omp_has_no_menu_as_its_page_has_no_row() {
    assert!(profile_menus(Some(VendorId::Omp), &listed(&[("x", "X")]), [None; 3]).is_empty());
    assert!(page_of(VendorId::Omp, &[]).is_empty());
}

#[test]
fn the_mode_of_codex_in_a_profile_is_one_word_of_the_modes_of_its_card_that_do_not_give_it_everything() {
    let menus = profile_menus(Some(VendorId::Codex), &[], [None; 3]);
    assert_eq!(parts(&menus), [Part::Model, Part::Effort, Part::Mode], "one Mode, and no menu for its approval or its sandbox: those are keys of its own file, and a profile writes none");
    let spec = VendorId::Codex.spec();
    let mode = &menus[2];
    assert!(mode.choices.len() > 1, "{:?}", mode.choices);
    for choice in &mode.choices[1..] {
        let value = choice.value.as_deref().expect("every entry after the first is a word");
        let row = spec.power.mode_power.iter().find(|row| row.id == value).unwrap_or_else(|| panic!("{value} is a mode of the card of Codex"));
        assert_ne!(row.level, crate::vendors::power::Level::Full, "{value}: a mode that skips every ask is the Thread's own to pick, as on the page");
    }
    // Its effort is the one of its page, which is the words of its own file's key.
    let page = page_of(VendorId::Codex, &[]);
    let effort = page.iter().find(|row| row.part == Part::Effort).expect("the page of Codex has an Effort row");
    assert_eq!(menus[1].choices, effort.controls[0].choices);
}
