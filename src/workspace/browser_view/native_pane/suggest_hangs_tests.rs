//! Where the card of rows stands (his A1062, 2026-11-22, the picture of 18:35: the card began some 300 points left of the address field, at the edge of the pane, and he had said
//! before that the line came out crooked): it hangs from the field's own box, on its left edge, as wide as the field and under it.
use super::scene_tests::{SEEN, type_in_the_field, with_pages_seen};
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_card_of_rows_hangs_from_the_address_field_and_not_from_the_edge_of_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    let row = kit::spots(cx, handle, "native-suggest-row-").get("native-suggest-row-0").copied().expect("the first row is drawn");
    let field = kit::spots(cx, handle, "browser-url").get("browser-url").copied().expect("the address field's box is drawn");
    assert!(field[0] > 100.0, "the buttons of the head stand before the field, so the field is not at the pane's edge: {field:?}");
    assert!(row[0] >= field[0] - 1.0 && row[0] - field[0] <= 20.0, "the card starts at the field's left edge (its own padding apart), not at the pane's: row {row:?}, field {field:?}");
    assert!(row[0] + row[2] <= field[0] + field[2] + 1.0, "and it is no wider than the field: row {row:?}, field {field:?}");
    assert!(row[1] >= field[1] + field[3], "and it stands under the field: row {row:?}, field {field:?}");
}
