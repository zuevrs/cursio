//! The list of offers (`@` and `/`) in the empty Thread whose field stands in the middle of the pane (`build115_new_tab_starts_calm`, t2): it opens where it
//! always opened, over the field, and the field comes down only where the list does not clear the head of the pane. Opening it DOWN under the field
//! would not help anywhere, which is what this pins, so that nobody builds that rule again on the guess that it does.

use super::new_room_menu::{block_of, card_under_top};
use crate::chat_ui::field::{self, Shape};
use crate::chat_ui::newroom::covers_head;

/// The list of offers (`@` and `/`, t2) stands over the card as every list does, and under the card there is never more room than over it: the card
/// is 83 tall (80 and the 3 under it; the one row is 47), so a list that is too tall for the room over the field is more too tall for the room under
/// it, and "open it down" would only move the field for another reason. The one rule is `covers_head`, and this holds it to the pane heights from
/// which a list of the most rows clears the head: `2 * list + 67` points of pane for the stacked card (the menus' `2 * menu - 29`, a menu being a
/// list that begins 48 lower) and `2 * list + 31` for the one row, whose block of the room is 36 lower.
#[test]
fn the_list_of_offers_never_has_more_room_under_the_field_than_over_it_so_the_one_rule_that_brings_the_field_down_is_the_whole_rule() {
    use crate::chat_ui::newroom::list_height;
    use crate::chat_ui::{OFFERS_SHOWN, S2};
    for shape in [Shape::Stacked, Shape::OneRow] {
        // The card and the 3 that stand under it.
        let card = 3.0 + field::rest_height(shape);
        for height in 300..=1200 {
            let height = height as f32;
            let over = card_under_top(height, shape) - S2;
            let under = height - (card_under_top(height, shape) + card) - S2;
            assert!(under < over, "{shape:?} at {height}: {under} under the card, {over} over it");
        }
        for heads in 0..=3 {
            for rows in 1..=OFFERS_SHOWN {
                let list = list_height(rows, heads);
                let from = 2.0 * list + 2.0 * S2 - 64.0 + block_of(shape);
                for height in (300..=1200).step_by(7) {
                    let height = height as f32;
                    assert_eq!(!covers_head(card_under_top(height, shape), 0.0, list), height >= from, "{shape:?}: {rows} rows and {heads} heads ({list} tall) in a pane of {height}: from {from}");
                }
            }
        }
        // A list that is three rows or fewer clears the head in every pane that the field stands in the middle of at all (the window's own least is 300).
        assert!(2.0 * list_height(3, 0) + 2.0 * S2 - 64.0 + block_of(shape) <= 300.0 + 100.0, "{shape:?}: a short list never moves the field in a pane of 400");
    }
    assert_eq!(2.0 * list_height(3, 0) + 67.0, 2.0 * list_height(3, 0) + 2.0 * S2 - 64.0 + block_of(Shape::Stacked), "the stacked card's rule is the old 67");
}
