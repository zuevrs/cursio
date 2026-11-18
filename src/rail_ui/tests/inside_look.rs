//! The inside of an agent's card in ONE look (`build_rail_card_inside_one_look`, his A992a and A992b: the card was badly designed inside, and Open, Stop and the state looked
//! so-so). What the window draws of it, read by the names of the parts: every row that opens something has its chevron or its arrow in ONE place at its right end, the rows of
//! a list are as tall as a row of a list in a card, and how a helper stands is a dot and ONE word in the ink of that state and never the white of the text.

use super::card_words::drawn_card;
use super::*;
use crate::agent_row;
use crate::mark::Status;
use crate::theme::Appearance;
use crate::waiting::Kind;

/// One ask of the queue, as the card lists it under its own.
fn queued(pane: u32, kind: Kind) -> rail::Queued {
    rail::Queued { key: (None, pane), kind, who: "Codex \u{b7} tab 2".into(), title: "Which of the two?".into() }
}

/// The agents `kids` panes begun by the one agent (pane 1, which stands as `lead`), told to the rail as the window tells them.
fn family(lead: Look, kids: &[Look]) -> Card {
    rail::clear_slot_controls();
    let mut agents = vec![agent(1, lead)];
    for (at, look) in kids.iter().enumerate() {
        let pane = 2 + at as u32;
        let mut kid = agent(pane, *look);
        kid.seat = Some(format!("Pane {pane}"));
        agents.push(kid);
        rail::set_parent(&(None, pane), Some((None, 1)));
    }
    rail::set_family(&agents);
    plain_card(agents[0].clone())
}

#[gpui_kit::test]
fn a_row_that_opens_something_has_its_sign_in_one_place_at_its_right_end(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    // One card that has all three kinds of row: the line of what it does (`Thought`), the folded row over the helpers, opened, and the stack of the asks that wait.
    let mut card = family(Look::Working, &[Look::Done, Look::Working]);
    card.agent.activity = Some("Thought".to_string());
    card.stack.others = vec![queued(7, Kind::Question), queued(8, Kind::Permission)];
    assert!(rail::toggle_expanded(&card.agent.key));
    let names = [
        "rail-card-activity", "rail-card-activity-chevron", "rail-kids-toggle", "rail-kids-toggle-chevron", "rail-kid-1", "rail-kid-open-1", "rail-kid-2", "rail-kid-open-2",
        "rail-queued-1", "rail-queued-chevron-1", "rail-queued-2", "rail-queued-chevron-2",
    ];
    let seen = drawn_card(cx, &card, &names);
    // Each row and the box of the sign that says it opens: a chevron for a row that opens a list or a card, the arrow for a row of the open list. Every one is a box of
    // `BUTTON` across, at the end of its row and in the middle of its height, so the sign of "this opens" is at one place whichever row it is on.
    let rows = [
        ("rail-card-activity", "rail-card-activity-chevron"),
        ("rail-kids-toggle", "rail-kids-toggle-chevron"),
        ("rail-kid-1", "rail-kid-open-1"),
        ("rail-kid-2", "rail-kid-open-2"),
        ("rail-queued-1", "rail-queued-chevron-1"),
        ("rail-queued-2", "rail-queued-chevron-2"),
    ];
    for (row, sign) in rows {
        let (row_at, sign_at) = (seen.of(row), seen.of(sign));
        assert!(is(sign_at[2], f64::from(agent_row::BUTTON)), "{sign} is one box across: {sign_at:?}");
        assert!(is(right(row_at) - right(sign_at), 0.0), "{sign} is at the right end of {row}: {sign_at:?} in {row_at:?}");
        assert!(is(sign_at[1] + sign_at[3] / 2.0 - (row_at[1] + row_at[3] / 2.0), 0.0), "{sign} is in the middle of {row}'s height: {sign_at:?} in {row_at:?}");
    }
    // The rows that open a list or a line are `ACTIVITY` high and the rows of a list, helpers and asks alike, are `anatomy::ROW` high: two heights for two kinds, and not one
    // more for the stack.
    for row in ["rail-card-activity", "rail-kids-toggle"] {
        assert!(is(seen.of(row)[3], rail::ACTIVITY), "{row}: {:?}", seen.of(row));
    }
    for row in ["rail-kid-1", "rail-kid-2", "rail-queued-1", "rail-queued-2"] {
        assert!(is(seen.of(row)[3], f64::from(anatomy::ROW)), "{row} is a row of a list in a card: {:?}", seen.of(row));
    }
    // No second sign: the rows of the open list have the arrow and no chevron of their own, and the rows of the stack have the chevron and no arrow.
    for gone in ["rail-kid-chevron-1", "rail-kid-chevron-2", "rail-queued-open-1", "rail-queued-open-2"] {
        assert!(!seen.has(gone), "{gone} would be a second sign of the same thing: {:?}", seen.0.keys().collect::<Vec<_>>());
    }
    // The body is as tall as the blocks that were counted for it (`rail::body_height`): the new rows are the counted heights.
    let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
    let body = drawn_card(cx, &card, &["rail-card-body"]).of("rail-card-body");
    assert!(is(body[3], rail::body_height(&blocks, &card)), "{body:?} for {}", rail::body_height(&blocks, &card));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn how_a_helper_stands_is_a_dot_and_one_word_in_the_ink_of_its_state_and_never_the_white_of_the_text(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let looks = [Look::Working, Look::Waiting, Look::Done, Look::Error];
    let card = family(Look::Done, &looks);
    assert!(rail::toggle_expanded(&card.agent.key));
    let names: Vec<String> = (1..=looks.len()).flat_map(|n| [format!("rail-kid-{n}"), format!("rail-kid-word-{n}")]).collect();
    let seen = drawn_card(cx, &card, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let theme = Theme::new(Appearance::Dark);
    let inks = agent_row::inks_drawn();
    for (at, look) in looks.into_iter().enumerate() {
        let n = at + 1;
        let word = format!("rail-kid-word-{n}");
        let status = Status::of(look, look == Look::Done).expect("a state that has a dot");
        // The word is in the ink that reads as text (`Status::word_colour`), the dot before it in the colour of the state, and the white of the text is nobody's state.
        assert_eq!(inks.get(&word).copied(), Some((status.word_colour(theme), None)), "{look:?}: the word of the row is in the ink of its state");
        assert_eq!(inks.get(&format!("{word}-dot")).copied(), Some((status.colour(theme), None)), "{look:?}: the dot before it is the colour of the state");
        assert_ne!(inks[&word].0, theme.text, "{look:?}: never the white of the text");
        // The word stands inside its row, before the arrow that opens it: one dot and one word, and the mark of the row carries no dot of its own.
        let (row, word_at, open) = (seen.of(&format!("rail-kid-{n}")), seen.of(&word), seen.of(&format!("rail-kid-open-{n}")));
        assert!(word_at[0] >= row[0] && right(word_at) <= open[0] + 0.5, "{look:?}: the word is in its row before the arrow: {word_at:?} {open:?} in {row:?}");
    }
    rail::clear_slot_controls();
}
