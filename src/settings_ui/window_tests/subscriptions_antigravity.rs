//! The card of Antigravity on the Subscriptions page. Antigravity tells nothing of itself (it writes no file of its quotas), so where it is on the computer and has not been asked the page has a card
//! with the sign that asks it, and what it says when it is asked is on the card at once, with a block for each window, as the card of any agent has. The windows are GPUI's test platform: no program
//! is started (the answer is the test's own, `limits::answer_antigravity_in_test`), and "on the computer" is what the test says (`limits::antigravity_present_in_test`).

use super::*;
use crate::limits::{self, Limits, Window};

/// What Antigravity says when it is asked: the 5 hours and the week.
fn said_when_asked() -> Limits {
    let now = limits::now();
    Limits {
        five_hour: Some(Window { used: 42.0, resets_at: now + 3 * 3600 }),
        week: Some(Window { used: 61.0, resets_at: now + 4 * 86_400 }),
        month: None,
        seen_at: now,
        plan: None,
    }
}

fn names_of(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|key| key.starts_with("card-subscriptions")).collect()
}

#[gpui_kit::test]
fn an_antigravity_that_is_on_the_computer_and_has_not_been_asked_has_a_card_with_the_sign_and_one_that_is_not_has_none(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("card-subscriptions-antigravity"), "no Antigravity here: nothing to press: {:?}", names_of(&boxes));
        let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
        assert!(rows.iter().all(|row| row.0 != "Antigravity"), "and the search does not list it: {rows:?}");
    }
    let _here = crate::testkit::limits::antigravity_present_in_test();
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-subscriptions-antigravity"), "Antigravity is here and has said nothing: its card is on the page: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-antigravity-refresh"), "with the sign that asks it: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-antigravity-unasked"), "and the line that says what the sign does: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-antigravity-0"), "nothing was said, so no block of a window: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-codex") && !boxes.has("card-subscriptions-claude-code"), "the other two told nothing and have no card: {:?}", names_of(&boxes));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert!(rows.iter().any(|row| row.0 == "Antigravity"), "a card on the page is found by the search: {rows:?}");
}

#[gpui_kit::test]
fn a_press_of_the_sign_of_antigravity_puts_what_it_said_on_its_card_at_once_and_what_went_wrong_is_said_in_its_head(cx: &mut TestAppContext) {
    let _here = crate::testkit::limits::antigravity_present_in_test();
    let (_guard, handle, _view) = settings_window(cx, Page::Subscriptions, &Config::default());
    drawn(cx, handle);
    // Asked, Antigravity is not signed in: the head says so, and the card is still the one that has no numbers.
    {
        let _answering = crate::testkit::limits::answer_antigravity_in_test(Err(crate::testkit::limits::AntigravityFailure::SignIn));
        click(cx, handle, "card-subscriptions-antigravity-refresh");
        let boxes = drawn(cx, handle);
        assert_eq!(limits::ask_state_for("Antigravity"), limits::Ask::Failed("Sign in to Antigravity to refresh".to_string()));
        assert!(boxes.has("card-subscriptions-antigravity-head-note"), "the head says why: {:?}", names_of(&boxes));
        assert!(boxes.has("card-subscriptions-antigravity-unasked") && !boxes.has("card-subscriptions-antigravity-0"), "and nothing was said: {:?}", names_of(&boxes));
        assert_eq!(limits::ask_state_for("Codex"), limits::Ask::Idle, "Codex's own question is not the one that went wrong");
    }
    // Asked again, it says the 5 hours and the week: a block for each, and no line that asks to be pressed.
    let _answering = crate::testkit::limits::answer_antigravity_in_test(Ok(said_when_asked()));
    click(cx, handle, "card-subscriptions-antigravity-refresh");
    let boxes = drawn(cx, handle);
    assert_eq!(limits::ask_state_for("Antigravity"), limits::Ask::Idle, "and the sign is as it was");
    assert!(boxes.has("card-subscriptions-antigravity-0") && boxes.has("card-subscriptions-antigravity-1"), "the 5 hours and the week, a block each: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-antigravity-2"), "no third window was said: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-antigravity-unasked"), "the line that asks to be pressed is gone: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-antigravity-refresh"), "the sign stays, to ask again: {:?}", names_of(&boxes));
}
