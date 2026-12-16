//! The card in every way a person may have it: on either side of the screen, dark or light, in English or in Russian, with a short answer, a long one, a question and a failure, and an agent
//! whose name and folder are long. None of it says how a card looks. What is read is that every part that is there stands inside the card, that the buttons of the foot stand one after
//! the other and none on another, that Open is as high as a button of a row is, and that what the card counted for its body is what it drew.

use super::scene::{scene, show};
use super::*;
use crate::i18n::Lang;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;

/// The cards: what a person sees of an agent that was greeted, one that said a great deal, one that asks, and one that failed. The names and the folder are long on purpose.
fn matrix_cards() -> Vec<(&'static str, Card)> {
    let long = |pane: u32, look: Look| Agent {
        name: "An Agent With A Very Long Name That Goes On".into(),
        place: Some("/Users/me/a-folder-with-a-very-long-name-for-a-project/and/a/deeper/one".into()),
        how: Some("deepseek-official \u{b7} high".into()),
        for_secs: 5 * 3600 + 20 * 60,
        task: Some("tell me what went wrong with the build of the app that we shipped last week".into()),
        ..agent(pane, look)
    };
    let greeting = plain_card(Agent { message: Some("Hello! What shall we work on?".into()), activity: Some("Read 3 files".into()), ..long(1, Look::Done) }.with_cost_usd(0.04));
    let answer = "The build was red for three reasons and the first of them is the one that matters: a test that waited on the clock. ".repeat(12);
    let long_answer = plain_card(Agent { message: Some(answer), ..long(2, Look::Done) }.with_cost_usd(12.5));
    let mut asking = plain_card(Agent { message: Some("Allow the agent to run cargo test?".into()), ..long(3, Look::Waiting) });
    asking.menu = Some(crate::menu::Menu {
        kind: crate::menu::Kind::List,
        question: Some("Allow the agent to run cargo test?".into()),
        options: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        cursor: None,
        more: false,
    });
    let failed = plain_card(Agent { message: Some("the model is overloaded (try later)".into()), ..long(4, Look::Error) });
    vec![("greeting", greeting), ("long answer", long_answer), ("question", asking), ("failure", failed)]
}

/// Whether every part of the card that was drawn stands inside it, the buttons of the foot stand one after the other, and what was counted for the body is what was drawn.
fn holds_together(seen: &Seen, card: &Card, why: &str) {
    let width = CARD_WIDTH;
    for name in [
        "rail-card-title",
        "rail-card-facts",
        "rail-card-said",
        "rail-card-last-reply",
        "rail-card-details",
        "rail-card-activity",
        "rail-reply",
        "rail-send",
        "rail-open",
        "rail-seen",
        "rail-stop",
    ] {
        if !seen.has(name) {
            continue;
        }
        let at = seen.of(name);
        assert!(f64::from(at[0]) >= -1.0 && f64::from(right(at)) <= width + 1.0, "{why}: {name} stands outside the card of {width} points: {at:?}");
    }
    let mut foot: Vec<[f32; 4]> = ["rail-open", "rail-seen", "rail-stop"].into_iter().filter(|name| seen.has(name)).map(|name| seen.of(name)).collect();
    foot.sort_by(|one, other| one[0].total_cmp(&other[0]));
    for pair in foot.windows(2) {
        assert!(right(pair[0]) <= pair[1][0] + 1.0, "{why}: {:?} runs into {:?}", pair[0], pair[1]);
    }
    assert!(is(seen.of("rail-open")[3], f64::from(agent_row::BUTTON)), "{why}: Open is as high as a button of a row: {:?}", seen.of("rail-open"));
    let blocks = rail::blocks_of(card, rail::limits_told(&card.agent));
    if !blocks.is_empty() {
        let (body, column) = (seen.of("rail-card-body"), seen.of("rail-card-blocks"));
        assert!(is(body[3], rail::body_height(&blocks, card)), "{why}: {body:?}");
        assert!(bottom(column) <= bottom(body) + 1.0, "{why}: {column:?} outgrows {body:?}");
    }
}

#[gpui_kit::test]
fn the_card_holds_together_on_either_side_dark_or_light_in_both_languages_for_short_and_long_words(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let cards = matrix_cards();
    let first = cards[0].1.agent.clone();
    let scene = scene(cx, &first, cards.iter().map(|(_, card)| card.agent.clone()).collect());
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::testkit::i18n::forced::speak(lang);
        for (look, appearance) in [Appearance::Dark, Appearance::Light].into_iter().enumerate() {
            for (at, side) in [Side::Left, Side::Right].into_iter().enumerate() {
                cx.update(|cx| {
                    scene.state.update(cx, |state, cx| {
                        state.theme = Theme::new(appearance);
                        state.side = side;
                        cx.notify();
                    })
                });
                for (name, card) in &cards {
                    show(cx, &scene, Some(card.clone()));
                    let seen = cx
                        .update_window(scene.handle, |_, window, cx| {
                            window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
                            window.bounds_changed(cx);
                            crate::probe::forget_named("rail-");
                            drawn(window, cx, &["rail-card", "rail-open", "rail-card-body"])
                        })
                        .unwrap();
                    let why = format!("{lang:?}, theme {look}, side {at}, {name}");
                    assert!(seen.has("rail-card") && seen.has("rail-open"), "{why}: {:?}", seen.0.keys().collect::<Vec<_>>());
                    holds_together(&seen, card, &why);
                }
            }
        }
    }
    rail::clear_slot_controls();
}
