//! The quiet column (`design21_rail_card_calm`, the owner's «дизайн карточек рейла стремный» of 2026-11-07 14:16, way A): the head is ONE line with a bare mark and the
//! state in one word, under it ONE line of facts with the cost last, the answer has no bar unless the card waits for the person, the reply is the Thread's field with
//! the send inside it and two quiet buttons after it, and the line of keys has two hints and says `esc` only once a key was pressed in the card. One test for each.

use super::*;
use crate::design::card as anatomy;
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
        // The state is a line of the quiet size (a dot and a word), not a phrase on two lines.
        assert!(state[3] <= anatomy::SUB_LINE + 0.5, "{state:?}");
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_facts_are_one_line_with_the_cost_last_and_no_label(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(done_thread());
    // The words: where, for how long, what it runs on, and the cost LAST, joined by middle dots; a label (`Model`, `Cost`) is not part of it.
    let line = rail::facts_line(&card.agent).expect("a line of facts");
    assert_eq!(line.text(), "alpha \u{b7} 39s \u{b7} deepseek-official \u{b7} high \u{b7} $0.22");
    assert_eq!(line.cost.as_deref(), Some("$0.22"));
    assert!(!line.text().contains("Cost") && !line.text().contains("Model") && !line.text().contains("Folder"), "{}", line.text());
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-card-title", "rail-card-facts", "rail-card-facts-cost"]);
        let (title, facts, cost) = (seen.of("rail-card-title"), seen.of("rail-card-facts"), seen.of("rail-card-facts-cost"));
        // ONE line of the quiet size under the head, and the cost is the last thing in it, at its end and inside it.
        assert!(is(facts[3], rail::FACTS), "one line: {facts:?}");
        assert!(facts[1] >= bottom(title) - 1.0, "under the head: {title:?} then {facts:?}");
        assert!(cost[0] > facts[0] + facts[2] / 2.0 && right(cost) <= right(facts) + 0.5, "the cost is last: {cost:?} in {facts:?}");
        assert!(f64::from(cost[3]) <= rail::FACTS, "{cost:?}");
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
        let want = Some(AbsoluteLength::from(px(design::R_CONTROL)));
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [want; 4], "{appearance:?}: the radius of a control, not a capsule");
        // In Dark the field is a step lighter than the card; in Light the Thread's field is as white as the card and is told by its edge, as the Thread's is.
        if appearance == Appearance::Dark {
            assert_ne!(theme.field_ground(), design::fill(&theme, Tone::Floating), "{appearance:?}: a step apart from the card it stands on");
        }
    }
}

#[gpui_kit::test]
fn the_send_is_inside_the_field_and_the_arrow_and_the_check_are_two_quiet_buttons_after_it(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let card = plain_card(done_thread());
    let (handle, _view) = open_card(cx, &card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(rail::card_height(&card) as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        let seen = drawn(window, cx, &["rail-card", "rail-reply", "rail-send", "rail-open", "rail-seen"]);
        let (reply, send, open, check) = (seen.of("rail-reply"), seen.of("rail-send"), seen.of("rail-open"), seen.of("rail-seen"));
        assert!(send[0] >= reply[0] && right(send) <= right(reply) + 0.5 && send[1] >= reply[1] && bottom(send) <= bottom(reply) + 0.5, "the send is in the field: {send:?} in {reply:?}");
        assert!(open[0] >= right(reply) - 0.5 && check[0] >= right(open) - 0.5, "the arrow, then the check, after the field: {reply:?} {open:?} {check:?}");
        // Quiet: two buttons of the size of an icon button, no taller than the field.
        for (name, part) in [("open", open), ("seen", check)] {
            assert!(is(part[2], f64::from(crate::controls::ICON_BUTTON)) && is(part[3], f64::from(crate::controls::ICON_BUTTON)), "{name}: {part:?}");
        }
    })
    .unwrap();
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_line_of_keys_has_two_hints_and_esc_is_there_only_once_a_key_was_pressed_in_the_card(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let done = plain_card(done_thread());
    let working = plain_card(agent(3, Look::Working));
    // Two hints at most (what to do, and what marks it seen), and `j/k` is no hint of the card.
    assert_eq!(hint_of(&done, false), "r reply \u{b7} e seen");
    assert_eq!(hint_of(&working, false), "r reply");
    for card in [&done, &working] {
        for keyed in [false, true] {
            assert!(!hint_of(card, keyed).contains("j/k"), "{keyed}: {}", hint_of(card, keyed));
        }
        assert!(hint_of(card, true).ends_with("esc close") && !hint_of(card, false).contains("esc"), "esc only once a key was pressed");
    }
    // The keyboard comes into the card by a key (the shell's `open_card` asks for it without typing), and a pointer opens it without.
    let (handle, view) = open_card(cx, &done);
    assert!(!view.read_with(cx, |view, _| view.keyed), "a card that a pointer opened has no keys yet");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.take_keyboard(false, window, cx));
    })
    .unwrap();
    assert!(view.read_with(cx, |view, _| view.keyed), "a card that a key opened says `esc`");
    rail::clear_slot_controls();
}
