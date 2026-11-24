//! Settings, Terminal, calmed (`build170_settings_pages_calm` p5_terminal, rows 23, 24 and 25 of `research40`): `Scroll speed` and `Option as Meta` are one
//! chip each; and on the Projects page the head that stood over one row (`Worktrees`) is gone. The count of the rows of every card of the Terminal page was a
//! test here and was deleted (b3494, b3497: the card `Terminal font` had ten rows, which `settings_kit_rules::LATER_CARDS` said); that count is read for every page
//! by `window_tests/kit_rules.rs`, and the font is two cards now with no line of the table (`terminal_cards.rs`).

use super::kit_rules::pieces_of;
use super::*;
use crate::settings_kit_rules as rules;

#[gpui_kit::test]
fn scroll_speed_and_option_as_meta_are_one_chip_each_and_their_rows_have_the_pitch_of_their_sentence(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = drawn(cx, handle);
    for (select, row) in [("select-scroll-speed", "settings-row-scroll-speed"), ("select-option-as-meta", "settings-row-option-as-meta")] {
        let chip = boxes.at(select);
        assert!(chip.w <= 200.0, "{select} is one chip and not a track of five words: {chip:?}");
        let words = boxes.at(row);
        assert!(words.h <= 22.0 + 2.0 + 2.0 * 17.0 + 2.0, "{row}: the words are a title and at most two lines of help: {words:?}");
    }
}

#[gpui_kit::test]
fn the_head_over_the_one_row_of_the_worktrees_is_gone_and_no_card_of_the_projects_page_is_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let pieces = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| pieces_of(&view.items(Page::Projects, window, cx))))
        .expect("the window is open");
    let cards = rules::cards_of(&pieces);
    assert!(cards.iter().all(|card| card.head.as_deref() != Some("Worktrees")), "{cards:?}");
    for card in &cards {
        assert!(card.rows >= rules::CARD_ROWS.0 && card.rows <= rules::CARD_ROWS.1, "a card of {} rows, from {}: {cards:?}", card.rows, card.first);
    }
    assert!(!drawn(cx, handle).0.keys().any(|name| name == "settings-header-worktrees"), "the head is not drawn");
}
