//! The card of an agent in the order a person reads it (`build167_surfaces_strip_and_rail_card`, s5, the owner's A613): the head, what the agent said,
//! ONE quiet line of facts (what its Thread runs on and what the session cost: `deepseek-official · high · $0.20`), the reply field with its arrow, and
//! the keys. The black `Session cost` chip that stood between the head and the words is gone, and the arrow in the reply field says what it opens.

use super::*;

/// The Thread of the owner's picture: a model and its level, a cost, what it was asked, and an answer whose first line was cut by `last_reply_snippet`
/// (95 letters and an ellipsis) and that has a second line, which the box used to cut with an ellipsis of its own.
fn thread() -> Agent {
    Agent {
        place: Some("~".into()),
        task: Some("tell me a joke about the build".into()),
        for_secs: 120,
        how: Some("deepseek-official \u{b7} high".into()),
        ..agent(1, Look::Done)
    }
    .with_cost_usd(0.2)
    .with_last_reply(format!("{}\nand the second line of the answer", "Why did the build go to therapy? ".repeat(4)))
}

/// What the card draws, top to bottom: the named parts that stand one under another (the arrow and the send stand inside the reply field).
fn y_order(seen: &Seen, names: &[&'static str]) -> Vec<&'static str> {
    let mut named: Vec<(&'static str, f32)> = names.iter().map(|name| (*name, seen.of(name)[1])).collect();
    named.sort_by(|one, other| one.1.total_cmp(&other.1));
    named.into_iter().map(|(name, _)| name).collect()
}

#[gpui_kit::test]
fn the_card_reads_head_then_words_then_one_line_of_facts_then_the_reply_and_has_no_cost_chip(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(thread());
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        handle
    });
    // What the card is made of: what it was asked, what it said, and the facts after the words; no strip of limits, which is where the cost sat.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert_eq!(blocks.iter().map(Block::name).collect::<Vec<_>>(), ["task", "said", "facts"]);
    assert_eq!(blocks.last(), Some(&Block::Facts("deepseek-official \u{b7} high \u{b7} $0.20".into())));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-card-title", "rail-card-last-reply", "rail-card-facts", "rail-reply", "rail-open"]);
        // The chip is gone, and so is the old line of the model that stood over what it was asked.
        assert!(!seen.has("rail-card-cost") && !seen.has("rail-card-how"), "drawn: {:?}", seen.0.keys().collect::<Vec<_>>());
        // The order from the top: the head, the words, the facts, the reply field.
        assert_eq!(
            y_order(&seen, &["rail-reply", "rail-card-facts", "rail-card-title", "rail-card-last-reply"]),
            ["rail-card-title", "rail-card-last-reply", "rail-card-facts", "rail-reply"]
        );
        // The line of facts is one line of a label's height, under the words and a gap away from them, as wide as the body.
        let (said, facts, reply) = (seen.of("rail-card-last-reply"), seen.of("rail-card-facts"), seen.of("rail-reply"));
        assert!(is(facts[3], rail::FACTS), "{facts:?}");
        assert!(is(facts[1] - bottom(said), rail::BLOCK), "{said:?} then {facts:?}");
        assert!(is(facts[2], f64::from(seen.of("rail-card-blocks")[2])), "{facts:?}");
        assert!(bottom(facts) <= reply[1] + 1.0, "{facts:?} over {reply:?}");
        // The answer takes the rows it was counted for and no more, though its text was cut once already.
        assert!(is(said[3], rail::LINE * rail::lines_of(&card.agent.last_reply_lines().join("\n"), rail::SAID_LINES) as f64), "{said:?}");
        // The arrow in the field is named for what it opens, and stands inside the field with the other two.
        let (open, named) = (seen.of("rail-open"), seen.of("rail-open-thread"));
        assert_eq!(open, named, "the second name is the arrow's own box");
        assert!(open[0] >= reply[0] && right(open) <= right(reply) + 0.5 && open[1] >= reply[1] - 1.0 && bottom(open) <= bottom(reply) + 1.0, "{open:?} in {reply:?}");
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn an_agent_in_a_terminal_has_no_facts_and_its_arrow_is_not_the_threads(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // A Terminal says no model and has no cost: no line of facts, and the arrow that shows its pane does not say Thread.
    let card = plain_card(Agent { task: Some("Fix the build".into()), ..agent(2, Look::Working) });
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        handle
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-card-title", "rail-reply", "rail-open"]);
        assert!(!seen.has("rail-card-facts") && !seen.has("rail-open-thread"), "drawn: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    assert_eq!(rail::open_words(&card.agent), "Open in Cursio");
    assert_eq!(rail::open_words(&thread()), "Open in Thread");
    rail::clear_slot_controls();
}
