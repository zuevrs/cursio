//! Settings, Terminal, calmed (`build170_settings_pages_calm` p5_terminal, rows 23, 24 and 25 of `research40`): the thirteen rows that stood
//! under no head are cards of their own, each under the word that says what its rows are for; the head that stood over one row
//! (`Computers`) is gone and its row stands with the others of its kind; `Scroll speed` and `Option as Meta` are one chip each.

use super::kit_rules::pieces_of;
use super::*;
use crate::settings_kit_rules as rules;

#[gpui_kit::test]
fn no_card_of_the_terminal_page_has_more_than_eight_rows_or_stands_without_a_head(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let pieces = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| pieces_of(&view.items(Page::Terminal, window, cx))))
        .expect("the window is open");
    let cards = rules::cards_of(&pieces);
    let named = |card: &rules::CardOf| format!("`{}` from {} ({} rows)", card.head.clone().unwrap_or_default(), card.first, card.rows);
    assert!(cards.len() >= 8, "{:?}", cards.iter().map(named).collect::<Vec<_>>());
    for card in &cards {
        // `Selection` is a row and a block of colours (the page's later item); every other card is two to eight rows under a word, the first too.
        if card.head.as_deref() == Some("Selection") {
            continue;
        }
        assert!(card.head.is_some(), "a card with no head: {}", named(card));
        assert!(card.rows <= rules::CARD_ROWS.1, "a card of more than {} rows: {}", rules::CARD_ROWS.1, named(card));
        assert!(card.rows >= rules::CARD_ROWS.0, "a card of one row: {}", named(card));
    }
    assert!(cards.iter().all(|card| card.head.as_deref() != Some("Computers")), "the head over the one row is gone");
}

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
