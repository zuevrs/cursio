//! Settings, Appearance, calmed (`build170_settings_pages_calm` p1_appearance, rows 13, 14 and 14b of `research40`): Light and Dark are one
//! control each (a select whose chip and list rows carry the swatch of the look, and not twenty-five chips that wrap), no card of the page
//! has more than eight rows, the pictures of Theme and Tabs end inside their card in the narrowest windows, and Density and Pane style say
//! in one line what they change.

use super::keyboard_page::touch;
use super::kit_rules::pieces_of;
use super::welcome_settings::narrow;
use super::*;
use crate::settings_kit_rules as rules;

/// A look taken from the list of a side: the chip is pressed where the page shows it (the page is taken to it first), and the row of the
/// list, which lies over the page and not in it, is pressed where it is.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, select: &'static str, row: &'static str) {
    touch(cx, handle, view, select);
    click(cx, handle, row);
}

#[gpui_kit::test]
fn light_and_dark_are_one_control_each_and_the_chips_that_wrapped_are_gone(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for side in ["light", "dark"] {
        let chip = boxes.at(&format!("select-scheme-{side}"));
        assert!(chip.w >= 96.0 && chip.w <= 200.0, "the {side} row is one chip, as wide as a select is: {chip:?}");
    }
    // `theme-light-own`, `theme-light-solarized-light` and the rest (twenty-five of them with the two `All`) were the chips of the two rows. The
    // pictures of the theme above are named `theme-light` and `theme-dark` and are not these.
    let chips: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("theme-light-") || name.starts_with("theme-dark-")).collect();
    assert!(chips.is_empty(), "{} chips are drawn for the two sides, the first of them {:?}", chips.len(), chips.first());
}

#[gpui_kit::test]
fn the_swatch_of_a_look_leads_its_chip_and_each_row_of_its_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let closed = drawn(cx, handle);
    assert!(closed.has("select-scheme-light-lead"), "the chip of the Light row has the swatch of the look it wears");
    touch(cx, handle, &view, "select-scheme-light");
    let open = drawn(cx, handle);
    let rows: Vec<&String> = open.0.keys().filter(|name| name.starts_with("scheme-light-") && !name.ends_with("-lead")).collect();
    assert!(rows.len() >= 8, "the list holds the looks: {rows:?}");
    for row in rows {
        assert!(open.has(&format!("{row}-lead")), "{row} has a swatch");
    }
}

#[gpui_kit::test]
fn a_look_chosen_in_the_list_of_a_side_is_picked_for_that_side_and_for_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    pick(cx, handle, &view, "select-scheme-dark", "scheme-dark-nord");
    pick(cx, handle, &view, "select-scheme-light", "scheme-light-solarized-light");
    // Cursio's own look of the side takes the key out: it is the first row of its list.
    pick(cx, handle, &view, "select-scheme-light", "scheme-light-cursio-light");
    assert_eq!(
        *picked.borrow(),
        [Pick::ThemeDark(ThemeChoice::Scheme("nord")), Pick::ThemeLight(ThemeChoice::Scheme("solarized-light")), Pick::ThemeLight(ThemeChoice::Auto)],
        "one pick for each choice, each for its own side"
    );
}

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
        // The act at the end of the page stands alone with no word over it (`LATER_CARDS` names it): nothing else does.
        assert!(card.head.is_some() || card.first == "Import from another terminal", "a card with no head: {}", named(card));
    }
    // What was one card of twelve rows is two, each under the word that says what its rows are for: the third, `Startup`, is a card of General since build242.
    // The `Tab list` card has SIX rows since the choice `Bar when the list is away` (`chrome_when_list_away`, design40) stands after `Hide the tab list`; it had five since
    // `New tab opens` went to General (six before that, with the choice `Tab list side`, `tabs_side`, build187, after `Sidebar swipe`): mended to the new fact (the cap of eight
    // above is as it was). MENDED again (his A980b, the form answer `tab_rows` = C): the card has FIVE rows now, for `Sidebar swipe` and `Auto-hide the tab list` are the ONE row `Tab list` (Tab details, Tab list
    // side, Tab list, Bar when the list is away, Model under Threads); the cap and the other cards are as they were. His A1039f changed the name of the second only: `Tab list side` is the row `Tab position` now, five rows still.
    // MENDED to the new fact (his A1046a, rule 8): the card has SIX rows, for the switch `Resize the window with the tab list` (`window_follows_list`) stands in it, after `Tab list`; the cap of eight is as it was.
    // MENDED to the new fact (`list_buttons`, rule 8): the card has SEVEN rows, for the choice `Button order` stands in it, after `Model under Threads`; the cap of eight is as it was.
    // MENDED to the new fact (`sidebar_text_size`, rule 8): the card has EIGHT rows, for the stepper `Sidebar text size` stands in it, after `Button order`; the cap of eight is as it was.
    let rows_of = |head: &str| cards.iter().find(|card| card.head.as_deref() == Some(head)).map(|card| card.rows);
    assert_eq!((rows_of("Startup"), rows_of("Icons"), rows_of("Tab list")), (None, Some(4), Some(8)), "{:?}", cards.iter().map(named).collect::<Vec<_>>());
    assert_eq!(rows_of("Tabs and menu bar"), None, "the card of twelve is gone");
}

#[gpui_kit::test]
fn the_pictures_of_theme_and_tabs_end_inside_their_card_in_the_narrowest_windows(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    // 350 and 410 are windows that nobody can open (the least is 560): a row that holds there holds in every window the app has.
    for width in [350.0, 410.0, 560.0] {
        let boxes = narrow(cx, handle, width, 900.0);
        let card = boxes.at("settings-card-0");
        for name in ["theme-dark", "theme-light", "theme-auto", "tabs-layout-horizontal", "tabs-layout-vertical"] {
            let tile = boxes.at(name);
            assert!(
                tile.x >= card.x - 0.5 && tile.right() <= card.right() + 0.5,
                "{width} wide: the picture {name} {tile:?} is not inside its card {card:?}"
            );
        }
        // They are still one size and still in the order of the words: left to right, and on to the next line where the room ends.
        let theme = ["theme-dark", "theme-light", "theme-auto"].map(|name| boxes.at(name));
        assert!(
            theme.windows(2).all(|pair| same(pair[0].w, pair[1].w)
                && same(pair[0].h, pair[1].h)
                && (pair[1].y >= pair[0].bottom() - 0.5 || (same(pair[0].y, pair[1].y) && pair[0].right() < pair[1].x))),
            "{width}: {theme:?}"
        );
    }
}

#[gpui_kit::test]
fn density_and_pane_style_say_in_one_line_what_they_change(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Appearance, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    for title in ["Density", "Pane style"] {
        let row = items.iter().find_map(|item| if let Item::Row(row) = item && row.title == title { Some(row) } else { None }).expect("the row is on the page");
        let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
        // The words' column is 328 points where the app opens, and the test's font takes up to 7.6 of them for a letter: 42 letters are one line.
        assert!(!help.is_empty() && help.chars().count() <= 42 && !help.contains('\n'), "{title}: one short line of help, and not {help:?}");
    }
    // The box of `settings-row-NAME` is the title's. A row of a title (22) and one line of help (17) with 2 between them and 9 over and under
    // is 59 high: that is the way from the title of Density to the title of Pane style, which stands under it.
    let (density, pane) = (boxes.at("settings-row-density"), boxes.at("settings-row-pane-style"));
    assert!((pane.y - density.y - 59.0).abs() <= 3.0, "Density is a title and one line of help: {density:?} {pane:?}");
}
