//! The card in every way a person may have it: on either side of the screen, dark or light, in English or in Russian, with a short answer, a long one, a question and a failure, and an agent
//! whose name and folder are long, with the overflow shut and open. None of it says how a card looks. What is read is that every part that is there stands inside the card, that the parts of the
//! head stand in one line, one after the other and none on another, with the name never cut to nothing, that the rows of the open overflow stand one under the other, and that what the card
//! counted for its body is what it drew.
//! MENDED to the new fact (the one-line head): the buttons of the foot and the height of Open are gone with the foot; the head's line and the overflow's rows are what is read in their place.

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

/// Whether every part of the card that was drawn stands inside it, the head is one line of parts one after the other, the rows of an open overflow stand one under the other, and what was
/// counted for the body is what was drawn.
fn holds_together(seen: &Seen, card: &Card, why: &str) {
    let width = CARD_WIDTH;
    for name in [
        "rail-card-title",
        "rail-card-facts",
        "rail-card-state",
        "rail-card-more",
        "rail-card-close",
        "rail-card-head",
        "rail-card-said",
        "rail-card-last-reply",
        "rail-card-details-list",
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
    // The head: the name, the facts that fit, how it stands, the overflow and the way out, in this order along one line, and none on another.
    let mut head: Vec<(&str, [f32; 4])> = ["rail-card-title", "rail-card-facts", "rail-card-state", "rail-card-more", "rail-card-close"]
        .into_iter()
        .filter(|name| seen.has(name))
        .map(|name| (name, seen.of(name)))
        .collect();
    for pair in head.windows(2) {
        assert!(right(pair[0].1) <= pair[1].1[0] + 1.0, "{why}: {} runs into {}: {:?} {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
    }
    let level = seen.of("rail-card-close");
    head.retain(|(name, _)| *name != "rail-card-facts");
    for (name, at) in &head {
        assert!(is(at[1] + at[3] / 2.0, f64::from(level[1] + level[3] / 2.0)), "{why}: {name} is level with the way out in the one line: {at:?} and {level:?}");
    }
    // A long name gives way to the facts and the rest, and is never cut to nothing.
    assert!(seen.of("rail-card-title")[2] >= 30.0, "{why}: the name keeps its first letters: {:?}", seen.of("rail-card-title"));
    // The press on the head is the part of the line before how it stands.
    if seen.has("rail-card-head") {
        let target = seen.of("rail-card-head");
        assert!(right(target) <= seen.of("rail-card-state")[0] + 1.0, "{why}: {target:?} runs over the state");
    }
    // The overflow, when it is open: its rows stand one under the other and the list is as tall as it was counted for.
    if rail::details_open(&card.agent.key) {
        let mut rows: Vec<[f32; 4]> = ACTS.into_iter().filter(|name| seen.has(name)).map(|name| seen.of(name)).collect();
        rows.sort_by(|one, other| one[1].total_cmp(&other[1]));
        assert_eq!(rows.len(), rail::details::acts_of(&card.agent).len(), "{why}: a row for each act");
        for pair in rows.windows(2) {
            assert!(bottom(pair[0]) <= pair[1][1] + 1.0, "{why}: {:?} runs into {:?}", pair[0], pair[1]);
        }
        let list = seen.of("rail-card-details-list");
        let counted = rail::details::height(rows.len(), rail::blocks_of(card, rail::limits_told(&card.agent)).iter().find_map(|block| if let Block::Details(lines) = block { Some(lines.len()) } else { None }).unwrap_or(0));
        assert!(is(list[3], counted), "{why}: {list:?} for {counted}");
    } else {
        assert!(!seen.has("rail-card-details-list"), "{why}: a shut overflow draws nothing");
    }
    let blocks = rail::blocks_of(card, rail::limits_told(&card.agent));
    if !blocks.is_empty() {
        let (body, column) = (seen.of("rail-card-body"), seen.of("rail-card-blocks"));
        assert!(is(body[3], rail::body_height(&blocks, card)), "{why}: {body:?}");
        assert!(bottom(column) <= bottom(body) + 1.0, "{why}: {column:?} outgrows {body:?}");
    }
}

/// The rows of the overflow, by the names a script knows them by.
const ACTS: [&str; 7] = ["rail-card-open-row", "rail-seen", "rail-stop", "rail-card-pin", "rail-card-mute", "rail-sort-mode", "rail-dismiss"];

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
                    for open in [false, true] {
                        if open != rail::details_open(&card.agent.key) {
                            rail::toggle_details(&card.agent.key);
                        }
                        show(cx, &scene, Some(card.clone()));
                        let seen = cx
                            .update_window(scene.handle, |_, window, cx| {
                                window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(card) as f32)));
                                window.bounds_changed(cx);
                                crate::probe::forget_named("rail-");
                                drawn(window, cx, &["rail-card", "rail-open", "rail-card-body"])
                            })
                            .unwrap();
                        let why = format!("{lang:?}, theme {look}, side {at}, {name}, overflow {}", if open { "open" } else { "shut" });
                        assert!(seen.has("rail-card") && seen.has("rail-open"), "{why}: {:?}", seen.0.keys().collect::<Vec<_>>());
                        holds_together(&seen, card, &why);
                    }
                }
            }
        }
    }
    rail::clear_slot_controls();
}
