//! Settings, Terminal: no card of the page has more rows than the rule of the kit allows (b3894, `settings_kit_rules::CARD_ROWS`), and the page is so without a line of `LATER_CARDS` to lean on:
//! the card `Terminal font` had ten, then eleven rows, and the table said that it was to be cut into two cards when the page was looked at.

use super::kit_rules::pieces_of;
use super::*;
use crate::settings_kit_rules as rules;

#[gpui_kit::test]
fn no_card_of_the_terminal_page_has_more_rows_than_the_rule_allows_with_no_exception_to_lean_on_and_the_rows_of_the_font_keep_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let pieces = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| pieces_of(&view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let long: Vec<String> = rules::cards_of(&pieces)
        .iter()
        .filter(|card| card.rows > rules::CARD_ROWS.1)
        .map(|card| format!("`{}` has {} rows", card.head.clone().unwrap_or_else(|| format!("the card from {}", card.first)), card.rows))
        .collect();
    assert!(long.is_empty(), "a card has no more than {} rows: {long:?}", rules::CARD_ROWS.1);
    // Cut in two, the rows of the font are the same and stand in the order that they had.
    let font = ["Family", "Size", "Line height", "Ligatures", "Weight", "Font style", "Cell width", "Thicker text", "Thinner text", "Force bold and italic styles", "Bold and italic"];
    let rows: Vec<&str> = pieces.iter().filter_map(|piece| if let rules::Piece::Row(title) = piece { Some(title.as_str()) } else { None }).filter(|title| font.contains(title)).collect();
    assert_eq!(rows, font, "the rows of the font are all there, in the order that they had");
}
