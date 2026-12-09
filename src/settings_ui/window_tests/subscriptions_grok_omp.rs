//! The cards of Grok and omp on the Subscriptions page. Their own programs print the limits of the plan, and the Thread asks them by itself, so the page has no card for either until one of them has said numbers
//! (a program that is not signed in, or has no plan data, shows nothing, and no card that says it was not asked); then it has a card with a block for each window and the sign that asks again. The windows are
//! GPUI's test platform: no program is started (the answer is the test's own, `limits::answer_usage_in_test`), and "on the computer" is what the test says (`limits::usage_present_in_test`).

use super::*;
use crate::limits::{self, Limits, Window};
use crate::testkit::limits::{UsageWhich, answer_usage_in_test, usage_present_in_test};

/// What a program says when it is asked: the 5 hours and the week.
fn said_when_asked() -> Limits {
    let now = limits::now();
    Limits { five_hour: Some(Window { used: 30.0, resets_at: now + 3 * 3600 }), week: Some(Window { used: 55.0, resets_at: now + 4 * 86_400 }), month: None, seen_at: now, plan: None }
}

fn names_of(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|key| key.starts_with("card-subscriptions")).collect()
}

#[gpui_kit::test]
fn grok_and_omp_that_are_here_and_have_said_nothing_have_no_card_and_no_sign(cx: &mut TestAppContext) {
    let _grok = usage_present_in_test(UsageWhich::Grok);
    let _omp = usage_present_in_test(UsageWhich::Omp);
    let (_guard, handle, _view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    for stem in ["card-subscriptions-grok-build", "card-subscriptions-omp"] {
        assert!(!boxes.0.keys().any(|key| key.starts_with(stem)), "{stem}: nothing was said, so there is no card, not even one that says it was not asked: {:?}", names_of(&boxes));
    }
}

#[gpui_kit::test]
fn what_grok_said_when_it_was_asked_is_a_card_with_a_block_for_each_window_and_the_sign_asks_again(cx: &mut TestAppContext) {
    let _here = usage_present_in_test(UsageWhich::Grok);
    let _answering = answer_usage_in_test(UsageWhich::Grok, Ok(said_when_asked()));
    assert!(limits::ask_now("Grok Build"), "the question is started where the program is here");
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-subscriptions-grok-build"), "it said numbers: its card is on the page: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-grok-build-0") && boxes.has("card-subscriptions-grok-build-1"), "the 5 hours and the week, a block each: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-grok-build-2"), "no third window was said: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-grok-build-refresh"), "with the sign that asks again: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-grok-build-unasked"), "and no line that says it was not asked: {:?}", names_of(&boxes));
    assert!(!boxes.0.keys().any(|key| key.starts_with("card-subscriptions-omp")), "omp said nothing: {:?}", names_of(&boxes));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert_eq!(rows.iter().filter(|row| row.0 == "Grok Build").count(), 1, "one card, found once by the search: {rows:?}");
    // The sign asks again, and the card is the same one.
    click(cx, handle, "card-subscriptions-grok-build-refresh");
    let boxes = drawn(cx, handle);
    assert_eq!(limits::ask_state_for("Grok Build"), limits::Ask::Idle, "and the sign is as it was");
    assert!(boxes.has("card-subscriptions-grok-build-0"), "{:?}", names_of(&boxes));
}

#[gpui_kit::test]
fn what_omp_said_is_its_card_after_the_cards_that_are_read_and_the_page_describes_it_for_a_script(cx: &mut TestAppContext) {
    let _here = usage_present_in_test(UsageWhich::Omp);
    let _answering = answer_usage_in_test(UsageWhich::Omp, Ok(said_when_asked()));
    assert!(limits::ask_if_due("omp"), "the Thread asks by itself where the program is here");
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-subscriptions-omp") && boxes.has("card-subscriptions-omp-0") && boxes.has("card-subscriptions-omp-1"), "{:?}", names_of(&boxes));
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(said.contains("subscription: omp: 5h 30%, week 55%"), "a script reads the numbers as it reads the others': {said}");
}
