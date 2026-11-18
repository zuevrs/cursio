//! The words on the card of an agent that has helpers, as the window draws it (the card of OpenCode that asked a helper about the weather): the words of
//! the answer are the words and not the marks they were written in, and the sentence that the helper answered stands on the card once: the helper is a row of the
//! opened list with its name and its word (his A991g), and it has no line of its own for what it answered.

use super::*;
use crate::wire::{Subagent, SubagentNote, note_subagent};

/// What the helper `general` said, whole, and what the manager quoted of it.
const SENTENCE: &str = "В Амстердаме сейчас **9–11°C**, ощущается как **6°C**. Облачно, лёгкий дождь. Влажность ~83%, ветер западный.";

/// The helper `general` as the agent tells it: it ends with its answer, of which the window keeps the first 60 letters, marks and all.
fn general(task: Option<&str>) -> Subagent {
    let mut list = Vec::new();
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: Some("general".into()), task: task.map(str::to_string), activity: None, done: false });
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: None, task: None, activity: Some(SENTENCE.into()), done: true });
    list.remove(0)
}

/// The card of OpenCode, done, whose answer is `reply`, and its helper (asked `task`) in the one row over what stands under it.
fn weather_card(reply: &str, task: Option<&str>) -> Card {
    let mut lead = agent(1, Look::Done);
    lead.name = "OpenCode".into();
    lead.task = Some("а запусти просто через сабагента".into());
    lead.subagents = vec![general(task)];
    rail::set_last_reply(&lead.key, Some(rail::last_reply_snippet(reply).join("\n")));
    plain_card(lead)
}

/// A window with the card in it, drawn at the height the card counts, and what it drew of the names in `wanted`.
pub(super) fn drawn_card(cx: &mut gpui_kit::TestAppContext, card: &Card, wanted: &[&str]) -> Seen {
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        handle
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        drawn(window, cx, wanted)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_box_of_an_answer_with_marks_is_named_for_the_last_reply_and_is_as_tall_as_its_words(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = weather_card(&format!("Сабагент ответил:\n\n> {SENTENCE}"), None);
    let seen = drawn_card(cx, &card, &["rail-card-last-reply", "rail-card-body"]);
    // The scripts know the box of what the agent said last by this name: the words in it are made from the marks, and the name is the same.
    assert!(seen.has("rail-card-last-reply") && !seen.has("rail-card-said"), "{:?}", seen.0.keys().collect::<Vec<_>>());
    let said = rail::said_of(&card).expect("it says its answer");
    assert!(!said.contains('*') && !said.contains('>'), "{said:?}");
    assert!(is(seen.of("rail-card-last-reply")[3], rail::LINE * rail::lines_of(&said, rail::SAID_LINES) as f64), "{:?}", seen.of("rail-card-last-reply"));
    // What was counted is what was drawn.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{:?}", seen.of("rail-card-body"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_helper_that_answered_is_a_row_of_the_opened_list_with_no_line_for_its_sentence_that_the_card_says_above(cx: &mut gpui_kit::TestAppContext) {
    // MENDED to the new fact (his A991g): the helper had a row of the block `Agents` with a line under its name for what it did last or was asked, unless the card
    // said those words above (`rail-helper-says-1`); it is one row of the list that the folded row opens now, its name and its word, and the card says the sentence once.
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let quote = format!("Сабагент ответил:\n\n> {SENTENCE}");
    for task in [None, Some("Узнай погоду в Амстердаме")] {
        let card = weather_card(&quote, task);
        // Folded: the answer in its box and the one row; no block of helpers.
        let seen = drawn_card(cx, &card, &["rail-card-last-reply", "rail-kids-toggle"]);
        assert!(seen.has("rail-card-last-reply") && seen.has("rail-kids-toggle"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        for gone in ["rail-helper-1", "rail-helper-word-1", "rail-helper-says-1", "rail-helper-open-1", "rail-kid-1"] {
            assert!(!seen.has(gone), "{gone} is not on the folded card: {:?}", seen.0.keys().collect::<Vec<_>>());
        }
        // Opened: one row for the helper, as tall as the card counts it, with its word and no line of what it answered or was asked.
        assert!(rail::toggle_expanded(&card.agent.key));
        let seen = drawn_card(cx, &card, &["rail-kid-1", "rail-kid-word-1", "rail-kid-open-1"]);
        assert!(seen.has("rail-kid-1") && seen.has("rail-kid-word-1") && seen.has("rail-kid-open-1"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(!seen.has("rail-kid-says-1") && !seen.has("rail-kid-2"), "one row, and a name and a word in it: {:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(is(seen.of("rail-kid-1")[3], rail::KID_ROW), "{:?}", seen.of("rail-kid-1"));
        rail::clear_slot_controls();
    }
}
