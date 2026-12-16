//! Settings, Terminal: no card of the page has more rows than the rule of the kit allows (b3894, `settings_kit_rules::CARD_ROWS`), and the page is so without a line of `LATER_CARDS` to lean on:
//! the card `Terminal font` had ten, then eleven rows, and the table said that it was to be cut into two cards when the page was looked at.

use super::kit_rules::pieces_of;
use super::*;
use crate::settings_kit_rules as rules;

#[gpui_kit::test]
fn no_card_of_the_terminal_page_has_more_rows_than_the_rule_allows_with_no_exception_to_lean_on_and_the_rows_of_the_font_keep_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Terminal, window, cx))).expect("the window is open");
    let pieces = pieces_of(&items);
    let long: Vec<String> = rules::cards_of(&pieces)
        .iter()
        // The folds of the page are cards of their own, and `LATER_CARDS` names the two that hold more than eight (`settings_kit_rules.rs`): what is held to the rule is every other card.
        .filter(|card| card.rows > rules::CARD_ROWS.1 && !card.head.as_deref().is_some_and(|head| head.starts_with("fold ")))
        .map(|card| format!("`{}` has {} rows", card.head.clone().unwrap_or_else(|| format!("the card from {}", card.first)), card.rows))
        .collect();
    assert!(long.is_empty(), "a card has no more than {} rows: {long:?}", rules::CARD_ROWS.1);
    // Cut in two, the rows of the font are the same and stand in the order that they had.
    // MENDED to the new fact (his A1163d): the weight, thicker text and thinner text are the one row `Stroke weight`, and the switch of forcing is a word of `Bold and italic`.
    // MENDED to the new fact (his A1163d, the criticism of the pack, rule 8): the weight stands under the face that it goes on top of, in the second card, so it moved from before `Font style` to after it.
    // MENDED to the new fact (the Terminal page made calm): the face and its size are the first card of the page, and the rest of the rows of the font stand in the fold `More`, in that order.
    let font = ["Line height", "Ligatures", "Font style", "Stroke weight", "Cell width", "Bold and italic"];
    let folded = items.iter().filter_map(|item| if let Item::Advanced(more) = item { Some(&more.items) } else { None }).flatten();
    let rows: Vec<&str> = folded.filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).filter(|title| font.contains(title)).collect();
    assert_eq!(rows, font, "the rows of the font are all there, in the order that they had");
    // MENDED to the new fact (the page in five tabs): there is no row outside the folds, so the face and its size are the first rows of the fold `Font` (the first of the tab Text), and the program
    // that the panes run is the first row of the fold `Commands`.
    let in_fold = |id: &str| -> Vec<&str> {
        items
            .iter()
            .find_map(|item| match item {
                Item::Advanced(more) if more.id == id => Some(more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(in_fold(terminal_folds::FONT_ID).iter().take(2).collect::<Vec<_>>(), [&"Font", &"Font size"], "the face and its size come first in the fold of the font");
    assert_eq!(in_fold(terminal_folds::COMMANDS_ID).first(), Some(&"Terminal command"), "the shell is the first row of the fold of the commands");
}
