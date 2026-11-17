//! The words on the card of an agent that has helpers, as the window draws it (the card of OpenCode that asked a helper about the weather): the words of
//! the answer are the words and not the marks they were written in, and the row of the helper does not say again the sentence that the card says above it.

use super::*;
use crate::wire::{Subagent, SubagentNote, note_subagent};

/// What the helper `general` said, whole, and what the manager quoted of it.
const SENTENCE: &str = "В Амстердаме сейчас **9–11°C**, ощущается как **6°C**. Облачно, лёгкий дождь. Влажность ~83%, ветер западный.";

/// The helper `general` as the agent tells it: it ends with its answer, of which the window keeps the first 60 letters, marks and all.
fn general() -> Subagent {
    let mut list = Vec::new();
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: Some("general".into()), task: Some("Узнай погоду в Амстердаме".into()), activity: None, done: false });
    note_subagent(&mut list, &SubagentNote { id: "g1".into(), name: None, task: None, activity: Some(SENTENCE.into()), done: true });
    list.remove(0)
}

/// The card of OpenCode, done, whose answer quotes what its helper said, and that helper under `Agents`.
fn weather_card(reply: &str) -> Card {
    let mut lead = agent(1, Look::Done);
    lead.name = "OpenCode".into();
    lead.task = Some("а запусти просто через сабагента".into());
    lead.subagents = vec![general()];
    rail::set_last_reply(&lead.key, Some(rail::last_reply_snippet(reply).join("\n")));
    plain_card(lead)
}

/// A window with the card in it, drawn at the height the card counts, and what it drew of the names in `wanted`.
fn drawn_card(cx: &mut gpui_kit::TestAppContext, card: &Card, wanted: &[&str]) -> Seen {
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
    let card = weather_card(&format!("Сабагент ответил:\n\n> {SENTENCE}"));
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
