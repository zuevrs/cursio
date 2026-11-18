//! The rows of the card that open something: `Thought` and `Explored 2 files` (the card's line of what the agent does) and `2 helpers` (the row that opens the
//! list of what stands under the agent: its helpers and the panes it began, his A991g) are one row in one look: as tall as each other, their words in the same place
//! and the same weight, and the chevron that says "opens" at the right end of each. They had three looks: the panes had the chevron at the left, an indent of their own,
//! bold words and a taller row. MENDED to the new fact (his A991g): the card no longer says `Started 1 subagent` (the one row says it), so the sample line is another one.

use super::card_words::drawn_card;
use super::*;
use gpui_kit::StyleRefinement;

/// What a part was told, to read it back.
fn told(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

/// The card of an agent that says what it does (`line`) and has two panes under it, which are two helpers of it.
fn card_of_a_family(line: &str) -> Card {
    let mut lead = a_family().remove(0);
    lead.activity = Some(line.to_string());
    plain_card(lead)
}

#[gpui_kit::test]
fn the_rows_that_open_something_are_one_row_one_height_with_the_chevron_at_the_right_end(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let rows = ["rail-card-activity", "rail-kids-toggle"];
    for line in ["Thought", "Explored 2 files"] {
        let card = card_of_a_family(line);
        assert_eq!(rail::blocks_of(&card, false).iter().map(rail::Block::name).collect::<Vec<_>>(), ["activity", "kids"], "{line}");
        let all: Vec<String> = rows.iter().flat_map(|row| ["", "-words", "-chevron"].map(|part| format!("{row}{part}"))).collect();
        let seen = drawn_card(cx, &card, &all.iter().map(String::as_str).collect::<Vec<_>>());
        let (thought, panes) = (seen.of(rows[0]), seen.of(rows[1]));
        // One height, and one place: the same box across the card.
        assert!(is(thought[3], rail::ACTIVITY) && is(panes[3], rail::ACTIVITY), "{line}: {thought:?} against {panes:?}");
        assert!(is(panes[0] - thought[0], 0.0) && is(panes[2] - thought[2], 0.0), "{line}: {thought:?} against {panes:?}");
        // The words begin where the row begins, with no indent of their own, and are as wide as the row leaves them.
        let (words_of_thought, words_of_panes) = (seen.of("rail-card-activity-words"), seen.of("rail-kids-toggle-words"));
        assert!(is(words_of_thought[0] - thought[0], 0.0) && is(words_of_panes[0] - panes[0], 0.0), "{line}: {words_of_thought:?} {words_of_panes:?}");
        assert!(is(words_of_panes[2] - words_of_thought[2], 0.0), "{line}: {words_of_thought:?} {words_of_panes:?}");
        // The chevron is the last thing of the row, of one size, in the middle of its height.
        let (chevron_of_thought, chevron_of_panes) = (seen.of("rail-card-activity-chevron"), seen.of("rail-kids-toggle-chevron"));
        assert!(is(right(thought) - right(chevron_of_thought), 0.0) && is(right(panes) - right(chevron_of_panes), 0.0), "{line}: {chevron_of_thought:?} {chevron_of_panes:?}");
        assert!(is(chevron_of_panes[2] - chevron_of_thought[2], 0.0) && is(chevron_of_panes[3] - chevron_of_thought[3], 0.0), "{line}: {chevron_of_thought:?} {chevron_of_panes:?}");
        assert!(is(chevron_of_thought[1] + chevron_of_thought[3] / 2.0 - (thought[1] + thought[3] / 2.0), 0.0), "{line}: {chevron_of_thought:?} in {thought:?}");
        assert!(is(chevron_of_panes[1] + chevron_of_panes[3] / 2.0 - (panes[1] + panes[3] / 2.0), 0.0), "{line}: {chevron_of_panes:?} in {panes:?}");
        // The card is as tall as it counted: the rows are counted at one height too.
        let blocks = rail::blocks_of(&card, rail::limits_told(&card.agent));
        assert!(is(seen.of("rail-card-body")[3], rail::body_height(&blocks, &card)), "{line}: {:?}", seen.of("rail-card-body"));
    }
    rail::clear_slot_controls();
}

#[test]
fn the_words_of_a_row_that_opens_something_are_regular_at_twelve_and_not_bold() {
    let theme = Theme::new(crate::theme::Appearance::Dark);
    for ink in [theme.text_dim, theme.warn] {
        let style = told(opening_words("3 helpers done", ink));
        // A weight that is not set is the regular one; the line of the panes was semibold, and no other row of the card that opens something is.
        assert!(style.text.font_weight.is_none_or(|weight| weight.0 <= FontWeight::NORMAL.0), "{:?}", style.text.font_weight);
        assert!(style.text.font_size == Some(px(12.0).into()), "{:?}", style.text.font_size);
    }
}
