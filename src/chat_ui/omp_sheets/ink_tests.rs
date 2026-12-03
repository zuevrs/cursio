//! What colours a fact and a chip of a row (b4888): the row's own flag, never the words. The price of a free model and the chip of the model in use were drawn in the good colour where their text was the window's
//! word for it (`free`, `current`), so a fact or a role that is called so was drawn as good news, and a word that a language says two ways was not.

use super::super::models::{PRICE_COLUMN, Role, props};
use super::*;
use crate::chat::ModelFact;
use crate::theme::Appearance;

fn model(value: &str) -> ModelFact {
    let (provider, id) = value.split_once('/').unwrap_or(("", value));
    ModelFact { value: value.into(), provider: provider.into(), id: id.into(), name: id.into(), ..ModelFact::default() }
}

#[test]
fn the_price_of_a_model_that_costs_nothing_is_the_good_colour_by_the_flag_of_its_row() {
    let theme = Theme::new(Appearance::Dark);
    let facts = vec![
        ModelFact { pricing: "free".into(), ..model("a/said-free") },
        ModelFact { price_in: Some(0.0), price_out: Some(0.0), ..model("a/zero-both-ways") },
        ModelFact { price_in: Some(3.0), price_out: Some(15.0), ..model("a/priced") },
        ModelFact { pricing: "included".into(), ..model("a/included") },
        ModelFact { pricing: "variable".into(), ..model("a/varies") },
    ];
    let items = props(&facts, "", &[], None).items;
    assert_eq!(items.len(), 5);
    for item in items.iter().filter(|item| item.label.ends_with("said-free") || item.label.ends_with("zero-both-ways")) {
        assert_eq!(item.good_facts, [PRICE_COLUMN], "{}", item.label);
        assert_eq!(fact_ink(item, PRICE_COLUMN, &theme), theme.ok, "{}: a model that costs nothing is good news", item.label);
        assert_eq!(fact_ink(item, 0, &theme), theme.text_dim, "{}: and only its price is", item.label);
    }
    for item in items.iter().filter(|item| item.label.ends_with("priced") || item.label.ends_with("included") || item.label.ends_with("varies")) {
        assert!(item.good_facts.is_empty(), "{}", item.label);
        assert_eq!(fact_ink(item, PRICE_COLUMN, &theme), theme.text_dim, "{}", item.label);
    }
}

#[test]
fn a_fact_that_says_the_word_is_not_good_news_where_its_row_does_not_say_so() {
    let theme = Theme::new(Appearance::Dark);
    // A column of another list that has a fact with the window's word for free in it (a session's folder, a prompt) is a fact like the others.
    let item = Item { facts: vec![tr!("free").to_string()], ..Item::default() };
    assert_eq!(fact_ink(&item, 0, &theme), theme.text_dim);
    let flagged = Item { facts: vec!["anything".to_string()], good_facts: vec![0], ..Item::default() };
    assert_eq!(fact_ink(&flagged, 0, &theme), theme.ok, "the row's flag is the whole of it");
    assert_eq!(fact_ink(&flagged, 5, &theme), theme.text_dim, "a place that the row has not flagged, or has not at all, is dim");
}

#[test]
fn the_chip_of_the_model_in_use_is_the_good_colour_and_a_role_called_current_is_a_role() {
    let theme = Theme::new(Appearance::Dark);
    let facts = vec![model("a/b")];
    let roles = vec![Role { name: "current".into(), model: "a/b".into(), thinking: String::new() }, Role { name: "smol".into(), model: "a/b".into(), thinking: String::new() }];
    let items = props(&facts, "a/b", &roles, None).items;
    let chips = &items[0].glance.as_ref().expect("a model is told in the preview").chips;
    assert_eq!(chips.len(), 3, "the chip of the model in use, and the two roles it is set for");
    assert!(chips[0].current && chip_ink(&chips[0], &theme) == theme.ok);
    for chip in &chips[1..] {
        assert!(!chip.current, "{}", chip.text);
        assert_eq!(chip_ink(chip, &theme), theme.text_dim, "{}: a role is a role, whatever it is called", chip.text);
    }
    assert_eq!(items[0].chips.iter().filter(|chip| chip.current).count(), 0, "the roles in the row are never the chip of the model in use");
}
