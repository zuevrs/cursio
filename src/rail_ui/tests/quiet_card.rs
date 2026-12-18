//! The quiet column (`design21_rail_card_calm`, the owner's «дизайн карточек рейла стремный» of 2026-11-07 14:16, way A): the head is ONE line with a bare mark and the
//! state in one word, under it ONE line of facts with the cost last, the answer has no bar unless the card waits for the person, the reply is the Thread's field with
//! the send inside it and two quiet buttons after it, and the line of keys has two hints and says `esc` only once a key was pressed in the card. One test for each.
//! MENDED to the new fact (design58_rail_modern_look, his A885): the state is ONE small pill in the same line, the facts are ONE row of chips, the two buttons are
//! buttons with words in a foot under the field, and the line of keys is the caps of the keys on the things they press; each of them still stands in ONE line, ONE row
//! or ONE foot, and the tests below say so for each.
//! MENDED to the new fact (build_rail_card_inside_one_look, his A992a): the state is a dot and a word with no ground, the facts are ONE quiet line, and the foot is the quiet pictures of
//! `agent_row::action_button`; the tests below say each of them over the line that changed.

use super::*;
use crate::theme::Appearance;
use gpui_kit::{AbsoluteLength, Fill, StyleRefinement};

/// The Thread of the owner's picture: a model and its level, a cost, what it was asked, and an answer.
fn done_thread() -> Agent {
    Agent {
        place: Some("alpha".into()),
        task: Some("tell me a joke about the build".into()),
        for_secs: 39,
        how: Some("deepseek-official \u{b7} high".into()),
        ..agent(1, Look::Done)
    }
    .with_cost_usd(0.22)
    .with_last_reply("Why did the build go to therapy?\nIt had too many unresolved dependencies.")
}

/// A card in a window of its own size, drawn until it has drawn what was wanted of it.
fn open_card(cx: &mut gpui_kit::TestAppContext, card: &Card) -> (gpui_kit::AnyWindowHandle, Entity<CardView>) {
    let state = cx.new(|_| RailState {
        theme: Theme::new(Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
            .expect("a window");
        (handle, view)
    })
}

/// What a part was told, to read it back.
fn told(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

#[gpui_kit::test]
fn the_head_is_one_line_a_bare_mark_the_title_and_the_state_in_one_word(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // How an agent stands is ONE word in the head for every look: the reason a card waits is the word's tip, never a phrase after it.
    for look in [Look::Idle, Look::Working, Look::Waiting, Look::Done, Look::Error] {
        let said = worded(&agent(9, look));
        assert_eq!(said.as_ref(), agent(9, look).word(), "{look:?}: one word, with no `: reason` after it");
    }
    let card = plain_card(done_thread());
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-card-mark", "rail-card-title", "rail-card-state", "rail-card-close"]);
        let (surface, mark, title, state, close) =
            (seen.of("rail-card"), seen.of("rail-card-mark"), seen.of("rail-card-title"), seen.of("rail-card-state"), seen.of("rail-card-close"));
        // The mark stands alone at the size of an icon, with no tile of 36 points under it (the tile is the pill's, beside the card).
        assert!(is(mark[2], f64::from(crate::controls::ICON_LARGE)) && is(mark[3], f64::from(crate::controls::ICON_LARGE)), "a bare mark: {mark:?}");
        // One line: the mark, the title, the state and the way out are on one row of `HEAD_ROW`, in this order.
        let middle = |at: [f32; 4]| at[1] + at[3] / 2.0;
        for (name, part) in [("mark", mark), ("title", title), ("state", state), ("close", close)] {
            assert!((middle(part) - middle(title)).abs() <= 1.5, "{name} is on the line of the title: {part:?} and {title:?}");
            assert!(part[1] >= surface[1] + INSET as f32 - 1.0 && bottom(part) <= surface[1] + (INSET + rail::HEAD_ROW) as f32 + 1.0, "{name} is in the head's row: {part:?}");
        }
        assert!(mark[0] < title[0] && right(title) <= state[0] + 0.5 && right(state) <= close[0] + 0.5, "in this order: {mark:?} {title:?} {state:?} {close:?}");
        // MENDED to the new fact (build_rail_card_inside_one_look): the state is a dot and ONE word with no ground, one line of the second size of a card (`anatomy::SUB_LINE`) and no
        // taller (it was a pill of 20 on a ground of its colour), not a phrase on two lines.
        assert!(is(state[3], f64::from(anatomy::SUB_LINE)), "the state is {} high: {state:?}", anatomy::SUB_LINE);
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_head_says_the_place_and_the_time_and_the_model_and_the_cost_are_details(cx: &mut gpui_kit::TestAppContext) {
    // REPLACES `the_facts_are_one_quiet_line_with_the_cost_last_and_no_label` (the card that is about the answer): the model and the cost chips stood in the line under the head, the cost
    // last, and a window test said where each of them was. They are lines of the details now, behind the button of the head that opens them, so that pin of how that line was laid out is gone.
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(done_thread());
    // The words: the whole line still says where, for how long, what it runs on and the cost last, with no label; the head's line is the first two of them.
    let line = rail::facts_line(&card.agent).expect("a line of facts");
    assert_eq!(line.text(), "alpha \u{b7} 39s \u{b7} deepseek-official \u{b7} high \u{b7} $0.22");
    assert_eq!(rail::place_line(&card.agent).expect("a place").text(), "alpha \u{b7} 39s");
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(
            window,
            cx,
            &["rail-card", "rail-card-facts", "rail-card-fact-0", "rail-card-fact-1", "rail-card-fact-2", "rail-card-facts-cost", "rail-card-details", "rail-card-detail-model"],
        );
        assert!(seen.has("rail-card-facts") && seen.has("rail-card-fact-0") && seen.has("rail-card-fact-1"), "the place and the time: {:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(!seen.has("rail-card-fact-2") && !seen.has("rail-card-facts-cost"), "no model and no cost under the head: {:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(seen.has("rail-card-details") && !seen.has("rail-card-detail-model"), "the details are behind the button, which is shut: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_answer_has_a_bar_only_while_the_card_waits_for_the_person(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    // A card that is done, at work or has failed has said it in its head already; the one that waits has the bar, which says "this is what it needs".
    let says = |look: Look| Agent { message: Some("Codex wants to run cargo test".into()), ..agent(2, look) }.with_last_reply("Codex wants to run cargo test");
    for (look, bar) in [(Look::Waiting, true), (Look::Working, false), (Look::Done, false), (Look::Error, false)] {
        let card = plain_card(if look == Look::Done { done_thread() } else { says(look) });
        let (handle, _view) = open_card(cx, &card);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
            window.bounds_changed(cx);
            crate::probe::forget_named("rail-");
            let seen = drawn(window, cx, &["rail-card", "rail-card-facts", "rail-card-bar"]);
            let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
            assert!(blocks.iter().any(|block| matches!(block, Block::Said(_))), "{look:?} says something: {blocks:?}");
            assert_eq!(seen.has("rail-card-bar"), bar, "{look:?}: drawn {:?}", seen.0.keys().collect::<Vec<_>>());
        })
        .unwrap();
        rail::clear_slot_controls();
    }
}

#[test]
fn the_field_of_the_reply_is_the_threads_field_with_the_radius_of_a_control() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let style = told(capsule(theme));
        assert_eq!(style.background, Some(Fill::from(theme.field_ground())), "{appearance:?}: the Thread's own field token, not the sunken tone");
        let corner = &style.corner_radii;
        let want = Some(AbsoluteLength::from(px(design::Form::Control.corner().points())));
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [want; 4], "{appearance:?}: the radius of a control, not a capsule");
        // In Dark the field is a step lighter than the card; in Light the Thread's field is as white as the card and is told by its edge, as the Thread's is.
        if appearance == Appearance::Dark {
            assert_ne!(theme.field_ground(), design::fill(&theme, Tone::Floating), "{appearance:?}: a step apart from the card it stands on");
        }
    }
}

#[gpui_kit::test]
fn the_send_is_a_round_disc_in_the_field_and_nothing_is_under_the_field(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(done_thread());
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-reply", "rail-send", "rail-open"]);
        let (surface, reply, send) = (seen.of("rail-card"), seen.of("rail-reply"), seen.of("rail-send"));
        assert!(send[0] >= reply[0] && right(send) <= right(reply) + 0.5 && send[1] >= reply[1] && bottom(send) <= bottom(reply) + 0.5, "the send is in the field: {send:?} in {reply:?}");
        // MENDED to the new fact (build_rail_card_inside_one_look, his A992a): the send is the field's own round disc of `ICON_BUTTON` points (it was a square of 28 with a corner of
        // 6, a second button beside the field's cap), as far from the field's end as from its top and bottom, so that it sits in the round of the corner.
        assert!(is(send[2], f64::from(crate::controls::ICON_BUTTON)) && is(send[3], f64::from(crate::controls::ICON_BUTTON)), "a round disc of one size: {send:?}");
        assert!(is(send[1] + send[3] / 2.0 - (reply[1] + reply[3] / 2.0), 0.0), "in the middle of the field's height: {send:?} in {reply:?}");
        assert!(is(right(reply) - right(send), (REPLY - f64::from(crate::controls::ICON_BUTTON)) / 2.0), "as far from the end as from the top: {send:?} in {reply:?}");
        // MENDED to the new fact (the one-line head): `Open` and `Seen` were quiet pictures of a row's button in a foot under the field. The foot is gone: `Open` is a press on the
        // head (the box named `rail-open`, in the head's line, above the field) and `Seen` is a row of the overflow, which is shut.
        let open = seen.of("rail-open");
        assert!(bottom(open) <= reply[1], "the way to the Thread is the head's, over the field: {open:?} over {reply:?}");
        assert!(!seen.has("rail-seen") && !seen.has("rail-seen-key"), "{:?}", seen.0.keys().collect::<Vec<_>>());
        assert!(is(bottom(reply), f64::from(bottom(surface)) - INSET), "nothing is under the field: {reply:?} in {surface:?}");
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_keys_are_caps_on_what_they_press_and_the_overflow_says_the_key_of_seen(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let done = plain_card(done_thread());
    let working = plain_card(agent(3, Look::Working));
    // MENDED to the new fact (design58_rail_modern_look, then the one-line head): the line of two hints is gone and each key is a cap on the thing it presses (which card has which:
    // `key_caps.rs`). There is no foot to say `Esc` in: the tip of the close button says it, and a held answer has its cap beside the button that takes it back.
    let caps = |card: &Card| keycaps::caps_of(card);
    assert_eq!((caps(&done).reply, caps(&done).seen), (Some("R"), Some("E")));
    assert_eq!((caps(&working).reply, caps(&working).seen), (Some("R"), None));
    let (handle, view) = open_card(cx, &done);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&done) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-reply", "rail-reply-key", "rail-send"]);
        assert!(seen.has("rail-reply-key"), "R is a cap in the field while it is empty: {:?}", seen.0.keys().collect::<Vec<_>>());
        let (reply, key, send) = (seen.of("rail-reply"), seen.of("rail-reply-key"), seen.of("rail-send"));
        assert!(key[0] >= reply[0] && right(key) <= send[0] + 0.5 && key[1] >= reply[1] && bottom(key) <= bottom(reply) + 0.5, "the cap is in the field, before the send: {key:?} {send:?} in {reply:?}");
        assert!(!seen.has("rail-card-esc") && !seen.has("rail-seen-key"), "no Esc and no cap of Seen yet: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    // The overflow, once open, says the keys of the rows that have one, at the end of each, inside it.
    rail::toggle_details(&done.agent.key);
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&done) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-seen", "rail-seen-key", "rail-open-key"]);
        let (row, key) = (seen.of("rail-seen"), seen.of("rail-seen-key"));
        assert!(key[0] >= row[0] && right(key) <= right(row) + 0.5 && key[1] >= row[1] && bottom(key) <= bottom(row) + 0.5, "the cap is at the end of its row: {key:?} in {row:?}");
        assert!(seen.has("rail-open-key"), "`Enter` shows the pane while nothing is written: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_held_answer_has_the_button_that_takes_it_back_and_the_cap_of_the_key_that_does(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let held = rail::Pending { key: (None, 1), title: "Claude Code".into(), label: "Yes".into(), hold: 2.0, serial: 1, stage: rail::Stage::Held, option: 0 };
    let card = Card { pending: Some(held), ..plain_card(done_thread()) };
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-undo", "rail-card-esc"]);
        let (undo, esc, surface) = (seen.of("rail-undo"), seen.of("rail-card-esc"), seen.of("rail-card"));
        assert!(right(undo) <= esc[0] + 0.5, "the cap is beside the button: {undo:?} {esc:?}");
        assert!(bottom(esc) <= bottom(surface) && bottom(undo) <= bottom(surface), "inside the card: {esc:?} {undo:?} in {surface:?}");
        assert!(!seen.has("rail-reply") && !seen.has("rail-send"), "while an answer is held the field is not there: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    rail::clear_slot_controls();
}
