//! The card of an agent in the order a person reads it (`build167_surfaces_strip_and_rail_card`, s5, the owner's A613): the head, what the agent said,
//! the reply field with its arrow, and the keys, with ONE quiet line of facts (what its Thread runs on and what the session cost: `deepseek-official · high ·
//! $0.20`). The black `Session cost` chip that stood between the head and the words is gone, and the arrow in the reply field says what it opens.
//! MENDED to the new fact (design21_rail_card_calm): the line of facts stands UNDER THE HEAD, before the words, and begins with where the agent is and for
//! how long (`rail::facts_line`), which used to be the line under the name.
//! MENDED to the new fact (design58_rail_modern_look, his A885): the line is a row of chips (`rail::CHIPS` high, `rail_ui::chips`), and the arrow is `Open`, a button with its word in the foot.
//! MENDED to the new fact (build_rail_card_inside_one_look, his A992a): the facts are ONE quiet line of `rail::FACTS` (the second line of a card), not four chips, and `Open` is the
//! quiet picture of `agent_row::action_button` in the foot (its word is its tip).
//! MENDED to the new fact (the one-line head): the facts stand in the head's own line after the name, and `Open` is a press on that part of the head.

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

#[gpui_kit::test]
fn the_card_reads_the_head_with_its_facts_in_the_line_then_the_words_then_the_reply_and_has_no_cost_chip(cx: &mut gpui_kit::TestAppContext) {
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
    // What the body is made of: what it was asked and what it said, and nothing for the details, which hold the model and the cost and stand in the overflow of the head while it is open; no
    // strip of limits, which is where the cost sat, and no facts, which the head has. MENDED to the new fact (the one-line head): the body ended in a row that opens the details.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    assert_eq!(blocks.iter().map(Block::name).collect::<Vec<_>>(), ["task", "said"]);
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
        // The cost is not in the head's line: it is a line of the details, in the overflow that the head's button opens. MENDED to the new fact (the card that is about the answer): it was the
        // fact that ended the line under the head (before it, the last of four chips).
        assert!(!seen.has("rail-card-facts-cost") && seen.has("rail-card-details"), "drawn: {:?}", seen.0.keys().collect::<Vec<_>>());
        // The head's line has the name and then the facts after it, on the one line; under it the words, then the reply field.
        // MENDED to the new fact (the one-line head): the facts were a line of their own under the name.
        let (title, facts, said, reply) = (seen.of("rail-card-title"), seen.of("rail-card-facts"), seen.of("rail-card-last-reply"), seen.of("rail-reply"));
        assert!(right(title) <= facts[0] + 1.0, "the facts follow the name: {title:?} then {facts:?}");
        assert!(is(title[1] + title[3] / 2.0 - (facts[1] + facts[3] / 2.0), 0.0), "on the one line: {title:?} and {facts:?}");
        assert!(bottom(title) <= said[1] + 1.0 && bottom(facts) <= said[1] + 1.0 && bottom(said) <= reply[1] + 1.0, "{title:?} over {said:?} over {reply:?}");
        // The answer takes the rows it was counted for and no more, though its text was cut once already.
        assert!(is(said[3], rail::LINE * rail::lines_of(&card.agent.last_reply_lines().join("\n"), rail::SAID_LINES) as f64), "{said:?}");
        // The press on the head is named for what it opens, and the second name is the same box.
        let (open, named) = (seen.of("rail-open"), seen.of("rail-open-thread"));
        assert_eq!(open, named, "the second name is the same box");
        assert!(bottom(open) <= said[1] + 1.0, "it is the head's: {open:?} over {said:?}");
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
