//! The details of the card, drawn (`rail::details`, `rail_ui::details`): the button at the end of the head is shut until the person opens it, by a press on it or by the key `d`, and under the
//! head, once it is open, there is a line for what the agent did, what it runs on and what it cost, after the rows of what can be done. A short answer is the card: what the agent did stands
//! behind the button, and not between the question and the answer. These tests decide what is on the card and when, and read no size, no place and no colour.
//! MENDED to the new fact (the one-line head): it was a row of its own under the body, which is gone with the foot.

use super::card_words::drawn_card;
use super::scene::{scene, show};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, KeyDownEvent, TestAppContext};

/// The Thread that was said hello to: a short greeting for an answer, what it did before it, and what it runs on and what the session cost.
fn greeted() -> Agent {
    Agent {
        task: Some("hello".into()),
        message: Some("Hello! What shall we work on?".into()),
        activity: Some("Read 3 files".into()),
        how: Some("omp \u{b7} high".into()),
        ..agent(1, Look::Done)
    }
    .with_cost_usd(0.04)
}

/// One key pressed on the card's window, after a frame is drawn, as a hand would.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(KeyDownEvent {
                keystroke: crate::testkit::keys::parse(keystroke).expect("a keystroke"),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
    })
    .unwrap();
}

/// The window is the height that the card counts now (it is taller or shorter once the details are open or shut), and what it draws of the names in `wanted` is read.
fn drawn_again(cx: &mut TestAppContext, handle: AnyWindowHandle, card: &Card, wanted: &[&str]) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        drawn(window, cx, wanted)
    })
    .unwrap()
}

fn drawn_names(seen: &Seen) -> Vec<&String> {
    seen.0.keys().collect()
}

#[gpui_kit::test]
fn a_short_greeting_is_what_the_card_says_and_what_the_agent_did_waits_behind_the_button_of_the_details(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(greeted());
    let seen = drawn_card(cx, &card, &["rail-card", "rail-card-said", "rail-card-details"]);
    assert!(seen.has("rail-card-said"), "what it said is on the card: {:?}", drawn_names(&seen));
    assert!(!seen.has("rail-card-activity"), "what it did is not a line between what it was asked and what it said: {:?}", drawn_names(&seen));
    assert!(seen.has("rail-card-details"), "the button that opens it is: {:?}", drawn_names(&seen));
    assert!(!seen.has("rail-card-detail-doing") && !seen.has("rail-card-detail-model") && !seen.has("rail-card-detail-cost"), "and the details are shut: {:?}", drawn_names(&seen));
    // What was counted is what was drawn: a short answer does not leave room in the card that nothing fills.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{:?}", seen.of("rail-card-body"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_details_open_by_a_press_on_their_button_and_by_the_key_d_and_shut_by_either(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let told = greeted();
    let key = told.key.clone();
    let card = plain_card(told.clone());
    let scene = scene(cx, &told, vec![told.clone()]);
    show(cx, &scene, Some(card.clone()));
    let shut = drawn_again(cx, scene.handle, &card, &["rail-card-details"]);
    assert!(shut.has("rail-card-details") && !shut.has("rail-card-detail-model"), "shut: {:?}", drawn_names(&shut));

    // The key that the button's tip says opens them.
    press(cx, scene.handle, "d");
    assert!(rail::details_open(&key), "the key opened them");
    let open = drawn_again(cx, scene.handle, &card, &["rail-card-detail-model"]);
    for line in ["rail-card-detail-doing", "rail-card-detail-model", "rail-card-detail-cost"] {
        assert!(open.has(line), "{line} is a line of the open details: {:?}", drawn_names(&open));
    }

    // A press on the button shuts them, and the key opens them again: one switch, however it is thrown.
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-details")).unwrap();
    assert!(!rail::details_open(&key), "a press on the button shut them");
    let again = drawn_again(cx, scene.handle, &card, &["rail-card-details"]);
    assert!(!again.has("rail-card-detail-model"), "{:?}", drawn_names(&again));
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-card-details")).unwrap();
    assert!(rail::details_open(&key), "and a press opened them");
    press(cx, scene.handle, "d");
    assert!(!rail::details_open(&key), "the key shut them");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_key_d_opens_the_overflow_of_a_card_that_tells_nothing_too_for_it_lists_what_can_be_done(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // MENDED to the new fact (the one-line head): an agent that tells no model, no cost and no work had no row, and a `d` on its card was a letter that is no key of the card. The overflow
    // lists what can be done with a card as well as the details, and every card has that, so the key is the card's everywhere and the button is on every head.
    let bare = Agent { message: Some("Done.".into()), ..agent(2, Look::Done) };
    let key = bare.key.clone();
    let scene = scene(cx, &bare, vec![bare.clone()]);
    show(cx, &scene, Some(plain_card(bare)));
    press(cx, scene.handle, "d");
    assert!(rail::details_open(&key), "the overflow opened");
    press(cx, scene.handle, "d");
    assert!(!rail::details_open(&key), "and shut");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_long_answer_is_cut_to_the_lines_the_card_gives_it_and_the_rest_is_for_the_thread(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let long = "The build was red for three reasons and the first of them is the one that matters: a test that waited on the clock. ".repeat(12);
    let told = Agent { message: Some(long.clone()), how: Some("omp".into()), ..agent(3, Look::Done) };
    let card = plain_card(told);
    let said = rail::said_of(&card).expect("it says its answer");
    assert_eq!(rail::lines_of(&said, rail::SAID_LINES), rail::SAID_LINES, "the answer is longer than the box it has");
    let seen = drawn_card(cx, &card, &["rail-card", "rail-card-said", "rail-open"]);
    assert!(f64::from(seen.of("rail-card-said")[3]) <= rail::LINE * rail::SAID_LINES as f64 + 1.5, "{:?}", seen.of("rail-card-said"));
    // The card is no taller for it than the lines it gives to an answer, and the way to the rest is the head's press.
    assert!(seen.has("rail-open") && seen.has("rail-open-thread"), "{:?}", drawn_names(&seen));
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{:?}", seen.of("rail-card-body"));
    rail::clear_slot_controls();
}
