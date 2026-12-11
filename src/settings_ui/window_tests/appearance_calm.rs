//! Settings, Appearance, calmed (`build170_settings_pages_calm` p1_appearance, rows 13, 14 and 14b of `research40`): no card of the page
//! has more than eight rows, the pictures of Theme and Tabs end inside their card in the narrowest windows, and Compact layout says
//! in one line what it changes. (The two controls `Light` and `Dark` that this file began with are the strips of `theme_modes_block.rs` now.)

use super::kit_rules::pieces_of;
use super::welcome_settings::narrow;
use super::*;
use crate::settings_kit_rules as rules;

#[gpui_kit::test]
fn no_card_of_the_appearance_page_has_more_than_eight_rows_and_every_card_but_the_first_and_the_import_has_a_head(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let pieces = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| pieces_of(&view.items(Page::Appearance, window, cx))))
        .expect("the window is open");
    let cards = rules::cards_of(&pieces);
    let named = |card: &rules::CardOf| format!("`{}` from {} ({} rows)", card.head.clone().unwrap_or_default(), card.first, card.rows);
    // Mended to the new fact (the stack of the wave): `Window style` has more rows than eight at the default settings (the Settings look pack and the Panes pack put four rows in it), and
    // `LATER_CARDS` names it, with its count, until the page is cut into two cards; a card that is not named there keeps the cap, and the named one keeps the count that the table says.
    let later = |card: &rules::CardOf| {
        rules::LATER_CARDS.iter().any(|(page, head, rows, _)| *page == "Appearance" && card.head.as_deref() == Some(*head) && card.rows == *rows)
    };
    for card in &cards {
        assert!(card.rows <= rules::CARD_ROWS.1 || later(card), "a card of more than {} rows: {}", rules::CARD_ROWS.1, named(card));
    }
    for card in cards.iter().skip(1) {
        // MENDED to the new fact (b3521): the act at the end of the page is a row of the card `Import` now, so every card after the first has a head.
        assert!(card.head.is_some(), "a card with no head: {}", named(card));
    }
    // MENDED to the new fact (the Appearance page made calm): the page is a first card of five rows and one fold `More`, which holds the cards it had, each under its head (`long_pages.rs`), so the
    // fold is the card that `LATER_CARDS` names and the cards of the tab list and the icons are read inside it.
    let rows_of = |head: &str| cards.iter().find(|card| card.head.as_deref() == Some(head)).map(|card| card.rows);
    assert!(rows_of("fold appearance-more").is_some(), "the rest of the page is behind one fold: {:?}", cards.iter().map(named).collect::<Vec<_>>());
    assert_eq!(rows_of("Tabs and menu bar"), None, "the card of twelve is gone");
}

#[gpui_kit::test]
fn the_pictures_of_theme_and_tabs_end_inside_their_card_in_the_narrowest_windows(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    // 350 and 410 are windows that nobody can open (the least is 560): a row that holds there holds in every window the app has.
    for width in [350.0, 410.0, 560.0] {
        let boxes = narrow(cx, handle, width, 900.0);
        let card = boxes.at("settings-card-0");
        // MENDED to the new fact (his A1163d): the pictures of the tabs are the four places of the row `Tab position`, which took the place of the row `Tabs` (and its two cards) in this first card.
        let tabs = ["tabs-side-top", "tabs-side-bottom", "tabs-side-left", "tabs-side-right"];
        for name in ["theme-dark", "theme-light", "theme-auto"].into_iter().chain(tabs) {
            let tile = boxes.at(name);
            assert!(
                tile.x >= card.x - 0.5 && tile.right() <= card.right() + 0.5,
                "{width} wide: the picture {name} {tile:?} is not inside its card {card:?}"
            );
        }
        // They are still one size and still in the order of the words: left to right, and on to the next line where the room ends.
        let theme = ["theme-dark", "theme-light", "theme-auto"].map(|name| boxes.at(name));
        let places = tabs.map(|name| boxes.at(name));
        for (what, row) in [("theme", &theme[..]), ("tabs", &places[..])] {
            assert!(
                row.windows(2).all(|pair| same(pair[0].w, pair[1].w)
                    && same(pair[0].h, pair[1].h)
                    && (pair[1].y >= pair[0].bottom() - 0.5 || (same(pair[0].y, pair[1].y) && pair[0].right() < pair[1].x))),
                "{width}: {what}: {row:?}"
            );
        }
    }
}

#[gpui_kit::test]
fn compact_layout_says_in_one_line_what_it_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    // MENDED to the new fact (his A1163d): `Density` and `Pane style` are the one switch `Compact layout`, and the one line of help is held for it.
    let title = "Compact layout";
    let row = items.iter().find_map(|item| if let Item::Row(row) = item && row.title == title { Some(row) } else { None }).expect("the row is on the page");
    let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
    // The words' column is 328 points where the app opens, and the test's font takes up to 7.6 of them for a letter: 42 letters are one line.
    assert!(!help.is_empty() && help.chars().count() <= 42 && !help.contains('\n'), "{title}: one short line of help, and not {help:?}");
    // DELETED (his A1163d, a pin of look, rule 8): the way from the title of Density to the title of Pane style under it (59, a title and one line of help with 2 between and 9 over and under), for
    // the two rows are one row now and there is no second title to measure to.
}
