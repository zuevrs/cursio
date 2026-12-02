//! What the card of a side says when it failed (`fix174`, t5): a failure that is known is one plain sentence that says what could not be done
//! and what can be, and the agent's own text is one press away behind `Details`; a failure that is not known is said as it was. The picture that
//! this is for (2026-11-02, 10) said «No session: Invalid entry ID for forking: 01a19dcf-67d4-73f2-8379-f6fc06616d7e.», which is omp's word and
//! an id.

use super::*;
use super::super::edit_and_revert::click_named;

const ID: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

#[gpui_kit::test]
fn a_side_that_could_not_copy_the_session_says_one_plain_sentence_and_the_programs_text_is_behind_details(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    assert!(open(cx, handle, &view));
    let raw = format!("no session: Invalid entry ID for forking: {ID}");
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: raw.clone(), bad: true }, Event::Over]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view), Some(("failed", Some(raw.clone()))), "what the program said is what the card knows");
    let (line, details) = cx.update(|cx| view.read(cx).side_failure(cx)).expect("the card failed");
    assert!(line.ends_with(" could not copy this Thread. Try again after its next message."), "{line}");
    assert!(!line.contains(ID) && !line.to_lowercase().contains("entry id") && !line.to_lowercase().contains("no session"), "{line}");
    assert_eq!(details, raw, "the program's own words are kept whole");
    assert!(boxes.contains_key("chat-side-failed") && !boxes.contains_key("chat-side-field"));
    assert!(boxes.contains_key("chat-side-details"), "the agent's own words are one press away: {:?}", boxes.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-side-detail-lines"), "and are not in the way until they are asked for");
    // A press opens them under the sentence, and another folds them.
    press_named(cx, handle, "chat-side-details");
    let shown = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(shown.contains_key("chat-side-detail-lines"), "{:?}", shown.keys().filter(|name| name.starts_with("chat-side")).collect::<Vec<_>>());
    assert!(shown["chat-side-detail-lines"].1 > shown["chat-side-failed"].1, "the words are under the sentence");
    press_named(cx, handle, "chat-side-details");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).contains_key("chat-side-detail-lines"));
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread did not hear of it");
}

#[gpui_kit::test]
fn a_failure_that_is_not_known_is_said_as_it_was_and_has_no_details(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    cx.update(|cx| view.update(cx, |view, cx| view.side_hear_after(crate::chat_ui::side::STARTS_WITHIN, cx)));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-failed"));
    assert!(!boxes.contains_key("chat-side-details"), "nothing is held back where the sentence is all there is");
    assert_eq!(cx.update(|cx| view.read(cx).side_failure(cx)), Some(("It did not open within a minute.".to_string(), String::new())));
}

#[gpui_kit::test]
fn the_details_of_a_failed_side_stay_inside_a_card_and_inside_a_sheet(cx: &mut TestAppContext) {
    for (width, height) in [(860.0, 700.0), (400.0, 600.0), (300.0, 500.0)] {
        let (_guard, handle, _terminal, view, standing) = thread(cx, true);
        assert!(open(cx, handle, &view));
        let raw = format!("no session: omp could not copy the session {ID}: no file of it was found under /Users/ann/.omp/agent/sessions");
        side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: raw, bad: true }, Event::Over]);
        drawn(cx, handle, &view, width, height);
        press_named(cx, handle, "chat-side-details");
        let boxes = drawn(cx, handle, &view, width, height);
        let card = boxes.get("chat-side-card").copied().unwrap_or_else(|| panic!("a card at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
        let lines = boxes.get("chat-side-detail-lines").copied().unwrap_or_else(|| panic!("the words at {width}"));
        assert!(lines.0 >= card.0 - 0.5 && lines.0 + lines.2 <= card.0 + card.2 + 0.5, "{width}: the words ({lines:?}) are within the width of the card {card:?}");
        // MENDED to the new fact (b4647): the sheet stands on the Thread's field's edges, 8 points narrower at 300, and the program's words came to one line more than the sheet's room over the field
        // (348 in a pane of 500): they were cut off by the foot of the sheet. They scroll now: the area that holds the failure is inside the card, and the words begin inside it.
        let area = boxes.get("chat-side-failure").copied().unwrap_or_else(|| panic!("the area that holds the failure at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
        assert!(area.1 >= card.1 - 0.5 && area.1 + area.3 <= card.1 + card.3 + 0.5, "{width}: the area that holds the failure ({area:?}) is within the height of the card {card:?}: what is longer scrolls in it");
        assert!(lines.1 >= area.1 - 0.5 && lines.1 < area.1 + area.3, "{width}: and the words ({lines:?}) begin inside it");
        let close = boxes["chat-side-close"];
        assert!(close.1 >= card.1 && close.0 + close.2 <= card.0 + card.2 + 0.5, "{width}: the close button stays where it was");
    }
}
