//! `Check again` at the head of the Diagnostics page (`diagnostics_page.rs`): the one button that asks something of the computer stands where the page begins, on the line of the name of the first
//! card, and not in a row of a card further down, where a person who looked for it had to read the page first. What is read is where it stands against the name and the card in every state the first card
//! can be in (the first look out, something that needs attention, nothing wrong), that a press on it asks for a look again as it did, and that a search finds it. No size or gap is pinned.

use super::diagnostics::{found, home, rows};
use super::*;
use crate::doctor::standing::Look;
use crate::testkit::doctor::standing::sample_look_at;

fn quiet() -> Look {
    let mut look = sample_look_at(&home());
    look.agents.retain(|agent| !agent.here());
    look
}

/// Where `Check again` stands in a drawn page, against the name of the first card (`name`, as the scripts know it) and that card.
fn at_the_head(boxes: &Drawn, name: &str, state: &str) {
    for needed in ["diagnostics-check-again", name, "settings-card-0"] {
        assert!(boxes.has(needed), "{state}: {needed} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-") || key.starts_with("diagnostics-")).collect::<Vec<_>>());
    }
    let (again, name, card) = (boxes.at("diagnostics-check-again"), boxes.at(name), boxes.at("settings-card-0"));
    assert!(same(again.middle(), name.middle()), "{state}: the button is on the line of the name: {again:?} against {name:?}");
    assert!(again.x >= name.right(), "{state}: and at the right of it");
    assert!(again.bottom() <= card.y + 0.5, "{state}: and over the first card, not a row of it: {again:?} against {card:?}");
    assert!(again.right() <= card.right() + 0.5, "{state}: and not beyond the card's right edge");
}

#[gpui_kit::test]
fn check_again_stands_on_the_line_of_the_name_of_the_first_card_in_every_state_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The first look is out: the checks are the first card.
    at_the_head(&drawn(cx, handle), "settings-header-checks", "while the look is out");
    // Something needs attention: that card is the first, and the button stands over it.
    found(cx, handle, &view, sample_look_at(&home()));
    at_the_head(&drawn(cx, handle), "settings-header-needs-attention", "with faults");
    // Nothing is wrong: the checks are the first card again.
    found(cx, handle, &view, quiet());
    at_the_head(&drawn(cx, handle), "settings-header-checks", "with nothing wrong");
}

#[gpui_kit::test]
fn a_press_on_the_head_asks_for_a_look_again_and_the_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    found(cx, handle, &view, sample_look_at(&home()));
    drawn(cx, handle);
    // A copied command stands until the look is made again, as it did when the button was a row of the checks.
    cx.update(|cx| view.update(cx, |view, _| view.diagnostics.fix_copied = Some("claude".to_string())));
    click(cx, handle, "diagnostics-check-again");
    assert_eq!(cx.update(|cx| view.read(cx).diagnostics.fix_copied.clone()), None, "the press asked for the look");
    // The one search lists it first among the rows of the page, under the words that a person would type for it.
    let table = rows(cx, &view);
    assert_eq!(table.first().map(|(title, _)| *title), Some("Check again"), "{table:?}");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("refresh", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let hits = cx.update(|cx| view.read(cx).results_shown.clone());
    assert!(hits.iter().any(|(page, row, ..)| *page == Page::Diagnostics && *row == "Check again"), "{hits:?}");
}
