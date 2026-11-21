//! The list of offers (`@` and `/`) in the empty Thread whose field stands in the middle of the pane (`build115_new_tab_starts_calm`, t2): it opens where it
//! always opened, over the field, and the field comes down only where the list does not clear the head of the pane. Opening it DOWN under the field
//! would not help anywhere, which is what this pins, so that nobody builds that rule again on the guess that it does.

use super::new_room_menu::{block_of, card_under_top};
use crate::chat_ui::field::{self, Shape};
use crate::chat_ui::newroom::covers_head;

/// The list of offers (`@` and `/`, t2) stands over the card as every list does. Mended for the foot row (A868 to A874): the block of the room is the card and the foot row
/// under it (`field::FOOT_ROW`, 20 now, as the line is 20 and its chips 20: it was 24 since the owner's A910, and 32 before), with nothing over the card, so the room under the card is the room over it and the
/// foot row's 20 more (it was less than the room over it, where the row of the room stood over the card and 3 points stood under it); the list is still opened over the field and not
/// down, so the one rule is `covers_head`, and this holds it to the pane heights from which a list of the most rows clears the head: `2 * list + 108` points of pane for the stacked card
/// (it was 120 with the card of 80 and the foot row of 24, 128 with the foot row of 32, and 67 before it) and `2 * list + 76` for the one row, whose block of the room is 32 lower.
#[test]
fn the_list_of_offers_has_the_foot_rows_room_more_under_the_field_than_over_it_and_the_one_rule_that_keeps_it_over_the_head_is_covers_head() {
    use crate::chat_ui::newroom::list_height;
    use crate::chat_ui::{OFFERS_SHOWN, S2};
    for shape in [Shape::Stacked, Shape::OneRow] {
        // The card, and the foot row that stands under it.
        let card = field::rest_height(shape);
        for height in 300..=1200 {
            let height = height as f32;
            let over = card_under_top(height, shape) - S2;
            let under = height - (card_under_top(height, shape) + card) - S2;
            assert!((under - (over + field::FOOT_ROW)).abs() <= 0.01, "{shape:?} at {height}: {under} under the card, {over} over it, and the foot row's room is the difference");
        }
        for heads in 0..=3 {
            for rows in 1..=OFFERS_SHOWN {
                let list = list_height(rows, heads);
                let from = 2.0 * list + 2.0 * S2 + block_of(shape);
                for height in (300..=1200).step_by(7) {
                    let height = height as f32;
                    assert_eq!(!covers_head(card_under_top(height, shape), 0.0, list), height >= from, "{shape:?}: {rows} rows and {heads} heads ({list} tall) in a pane of {height}: from {from}");
                }
            }
        }
        // A list that is three rows or fewer clears the head in every pane that the field stands in the middle of at all (the window's own least is 300).
        assert!(2.0 * list_height(3, 0) + 2.0 * S2 + block_of(shape) <= 300.0 + 100.0, "{shape:?}: a short list never moves the field in a pane of 400");
    }
    assert_eq!(2.0 * list_height(3, 0) + 108.0, 2.0 * list_height(3, 0) + 2.0 * S2 + block_of(Shape::Stacked), "the stacked card's rule is 108 now (120 with the card of 80 and the foot row of 24, 128 with the foot row of 32), the old 67 less the row over the card and the foot row more");
}
