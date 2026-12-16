//! The card of an agent in the order a person reads it (`build167_surfaces_strip_and_rail_card`, s5, the owner's A613): the head, what the agent said,
//! the reply field with its arrow, and the keys, with ONE quiet line of facts (what its Thread runs on and what the session cost: `deepseek-official · high ·
//! $0.20`). The black `Session cost` chip that stood between the head and the words is gone, and the arrow in the reply field says what it opens.
//! MENDED to the new fact (design21_rail_card_calm): the line of facts stands UNDER THE HEAD, before the words, and begins with where the agent is and for
//! how long (`rail::facts_line`), which used to be the line under the name.
//! MENDED to the new fact (design58_rail_modern_look, his A885): the line is a row of chips (`rail::CHIPS` high, `rail_ui::chips`), and the arrow is `Open`, a button with its word in the foot.
//! MENDED to the new fact (build_rail_card_inside_one_look, his A992a): the facts are ONE quiet line of `rail::FACTS` (the second line of a card), not four chips, and `Open` is the
//! quiet picture of `agent_row::action_button` in the foot (its word is its tip).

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
fn the_card_reads_head_then_one_line_of_facts_then_the_words_then_the_reply_and_has_no_cost_chip(cx: &mut gpui_kit::TestAppContext) {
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
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        handle
    });
    // What the body is made of: what it was asked and what it said, and the row of the details, which holds the model and the cost; no strip of limits, which is where the cost sat, and
    // no facts, which the head has. MENDED to the new fact (the card that is about the answer): the body ended at what it said, and the model and the cost were in the head's line.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert_eq!(blocks.iter().map(Block::name).collect::<Vec<_>>(), ["task", "said", "details"]);
    assert_eq!(rail::facts_line(&card.agent).unwrap().text(), "Home \u{b7} 2m \u{b7} deepseek-official \u{b7} high \u{b7} $0.20");
    assert_eq!(rail::place_line(&card.agent).unwrap().text(), "Home \u{b7} 2m");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(
            window,
            cx,
            &["rail-card", "rail-card-title", "rail-card-last-reply", "rail-card-facts", "rail-card-cost", "rail-card-facts-cost", "rail-card-details", "rail-reply", "rail-open"],
        );
        // The chip is gone, and so is the old line of the model that stood over what it was asked.
        assert!(!seen.has("rail-card-cost") && !seen.has("rail-card-how"), "drawn: {:?}", seen.0.keys().collect::<Vec<_>>());
        // The cost is not in the line under the head: it is a line of the details, behind the row that opens them. MENDED to the new fact (the card that is about the answer): it was the
        // fact that ended that line (before it, the last of four chips).
        assert!(!seen.has("rail-card-facts-cost") && seen.has("rail-card-details"), "drawn: {:?}", seen.0.keys().collect::<Vec<_>>());
        // The order from the top: the head, the facts, the words, the reply field.
        assert_eq!(
            y_order(&seen, &["rail-reply", "rail-card-facts", "rail-card-title", "rail-card-last-reply"]),
            ["rail-card-title", "rail-card-facts", "rail-card-last-reply", "rail-reply"]
        );
        // The facts are ONE line (MENDED to the new fact, build_rail_card_inside_one_look: a line of `FACTS`, the second line of a card, where there was a row of chips), a gap under
        // the head's line, as wide as the card's inside.
        let (said, facts, reply, surface) = (seen.of("rail-card-last-reply"), seen.of("rail-card-facts"), seen.of("rail-reply"), seen.of("rail-card"));
        assert!(is(facts[3], rail::FACTS), "{facts:?}");
        assert!(is(facts[1] - surface[1], INSET + rail::HEAD_ROW + rail::HEAD_GAP), "{surface:?} then {facts:?}");
        assert!(is(facts[2], f64::from(surface[2]) - INSET * 2.0), "{facts:?}");
        assert!(bottom(facts) <= said[1] + 1.0 && bottom(said) <= reply[1] + 1.0, "{facts:?} over {said:?} over {reply:?}");
        // The answer takes the rows it was counted for and no more, though its text was cut once already.
        assert!(is(said[3], rail::LINE * rail::lines_of(&card.agent.last_reply_lines().join("\n"), rail::SAID_LINES) as f64), "{said:?}");
        // The button is named for what it opens. MENDED to the new fact (design21_rail_card_calm, design58_rail_modern_look, then build_rail_card_inside_one_look): the field has ONE
        // thing inside it, the send, and `Open` is the quiet picture of a row's button (`agent_row::BUTTON` across, its words are its tip) in the foot UNDER the field.
        let (open, named) = (seen.of("rail-open"), seen.of("rail-open-thread"));
        assert_eq!(open, named, "the second name is the button's own box");
        assert!(open[1] >= bottom(reply) + rail::FOOT_GAP as f32 - 1.0 && is(open[3], f64::from(crate::agent_row::BUTTON)), "{open:?} under {reply:?}");
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn an_agent_in_a_terminal_has_no_facts_and_its_arrow_is_not_the_threads(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // A Terminal says no model and has no cost: its line of facts is where it is and for how long and no more (no cost text), and the arrow that shows its
    // pane does not say Thread.
    let card = plain_card(Agent { task: Some("Fix the build".into()), ..agent(2, Look::Working) });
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
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-card-title", "rail-card-facts", "rail-card-cost", "rail-card-facts-cost", "rail-reply", "rail-open"]);
        assert!(
            seen.has("rail-card-facts") && !seen.has("rail-card-cost") && !seen.has("rail-card-facts-cost") && !seen.has("rail-open-thread"),
            "drawn: {:?}",
            seen.0.keys().collect::<Vec<_>>()
        );
    })
    .unwrap();
    assert_eq!(rail::open_words(&card.agent), "Open in Cursio");
    assert_eq!(rail::open_words(&thread()), "Open in Thread");
    rail::clear_slot_controls();
}
