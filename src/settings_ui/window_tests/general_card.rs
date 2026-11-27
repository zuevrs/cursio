//! The Software Update card that opens General (b4155; `about_page.rs`, `update_items`; Rex Beta's settings open on a card of its app): the list of pages opens on General, the card is the rows `Updates`
//! (the version in one word and `Check now`), `Look for updates`, `Download updates` and `Update channel`, the first row of the next card follows it, About keeps the version, the server and ONE line that
//! points to General, a search finds each row of the card once and on General, and the rows that moved are still found by the words they had on About.

use super::*;
use crate::settings_ui::about_page::version_word;

/// The rows of the card, in the order the page draws them. A PC has one row more after the download (`install_updates_row.rs`).
const THE_CARD: [&str; 4] = ["Updates", "Look for updates", "Download updates", "Update channel"];

/// The probe names of those rows, and of the first row of the card under them, in the order of the page.
const THEIR_NAMES: [&str; 5] =
    ["settings-row-updates", "settings-row-look-for-updates", "settings-row-download-updates", "settings-row-update-channel", "settings-row-new-tab-opens"];

/// What a search is given of a page, by title.
fn planned(cx: &mut TestAppContext, view: &Entity<SettingsView>, page: Page) -> Vec<&'static str> {
    cx.update(|cx| view.read(cx).searchable_of(page).iter().map(|row| row.0).collect())
}

#[gpui_kit::test]
fn the_list_opens_on_general_and_the_page_opens_with_the_card_of_the_updates_in_this_order(cx: &mut TestAppContext) {
    // The page order: General is the first of the list and About the last (a person who looks for the version or the update finds both ends of it).
    let pages = Page::listed_pages();
    assert_eq!(pages.first().copied(), Some(Page::General), "the list opens on General");
    assert_eq!(pages.last().copied(), Some(Page::About), "and ends on About");
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // The order of the page: the card first, and under it the first row of the next card.
    let titles = planned(cx, &view, Page::General);
    assert_eq!(titles[..THE_CARD.len()], THE_CARD, "the search is given the card first: {titles:?}");
    assert_eq!(titles[THE_CARD.len()], "New tab opens", "the first row of the next card follows the card of the updates");
    let boxes = drawn(cx, handle);
    let mut last = f32::MIN;
    for name in THEIR_NAMES {
        assert!(boxes.has(name), "{name} is drawn on General: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row")).collect::<Vec<_>>());
        let spot = boxes.at(name);
        assert!(spot.y > last - 0.5, "{name} stands under the row before it ({spot:?})");
        last = spot.bottom();
    }
}

#[gpui_kit::test]
fn the_first_row_of_the_card_has_the_version_and_the_button_and_the_button_is_known_by_both_its_names(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["general-version", "general-check-now", "about-check-now"] {
        assert!(boxes.has(name), "{name} is on the first row of the card: {:?}", boxes.0.keys().filter(|name| name.contains("check") || name.contains("version")).collect::<Vec<_>>());
    }
    let (version, button) = (boxes.at("general-version"), boxes.at("general-check-now"));
    assert!(version.right() <= button.x + 0.5, "the version comes before the button: {version:?} {button:?}");
    let (row, line) = (boxes.at("settings-row-updates"), boxes.at("settings-row-look-for-updates"));
    // The button is taller than the title's line and is centred on it, so it is the middles that say it is on the first row, and the box of the row after it begins below.
    assert!((button.middle() - row.middle()).abs() <= 3.0 && button.bottom() <= line.y + 0.5, "the button is on the first row, over the row of the look: {button:?} {row:?} {line:?}");
    // The scripts that pressed the button where it was first press the same box.
    let old = boxes.at("about-check-now");
    assert!(same(button.x, old.x) && same(button.y, old.y) && same(button.w, old.w) && same(button.h, old.h), "two names, one box: {button:?} {old:?}");
}

#[test]
fn the_version_is_said_in_one_word_and_a_build_written_after_a_space_is_left_out() {
    assert_eq!(version_word("0.1.0-alpha.3"), "0.1.0-alpha.3");
    assert_eq!(version_word("0.1.0 (4c2f9a1)"), "0.1.0");
    assert_eq!(version_word("  0.2.0   build 7"), "0.2.0");
    assert_eq!(version_word(""), "");
    // What the window reads is the number that the crate was built with, which has no space in it, so the row says it whole.
    assert_eq!(version_word(env!("CARGO_PKG_VERSION")), env!("CARGO_PKG_VERSION"));
}

#[gpui_kit::test]
fn the_search_finds_each_row_of_the_card_once_and_on_general_and_no_other_page_plans_one_of_them(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for title in THE_CARD {
        let found = cx.update(|cx| view.read(cx).found_rows(title));
        let own: Vec<Page> = found.iter().filter(|hit| hit.title == title).map(|hit| hit.page).collect();
        assert_eq!(own, [Page::General], "`{title}` is found once, on General: {own:?}");
    }
    for page in Page::ALL.into_iter().filter(|page| *page != Page::General) {
        let titles = planned(cx, &view, page);
        for title in THE_CARD {
            assert!(!titles.contains(&title), "{title} is a row of General, and {page:?} plans it too: {titles:?}");
        }
    }
}

#[gpui_kit::test]
fn the_rows_that_moved_from_about_are_found_by_the_words_they_had_there_and_by_the_words_of_the_card(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (typed, title) in [
        // The words of the rows that were About's (`about_updates.rs` had them in the same table).
        ("github", "Look for updates"),
        ("npm", "Look for updates"),
        ("checksum", "Download updates"),
        ("sha256", "Download updates"),
        ("finder", "Download updates"),
        ("stable", "Update channel"),
        ("preview", "Update channel"),
        ("prerelease", "Update channel"),
        // And the words of the card that was General's first.
        ("last checked", "Updates"),
        ("software", "Updates"),
    ] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::General && hit.title == title),
            "{typed:?} finds `{title}` on General; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
        assert!(found.iter().all(|hit| hit.page != Page::About || hit.title != title), "{typed:?} finds no row of the card under About: {:?}", found.iter().map(|hit| hit.title).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn about_has_one_line_that_points_to_general_and_a_press_on_it_opens_general_where_the_rows_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("link-updates-on-general") && boxes.has("about-version"), "the version and the line are on About: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for gone in ["update-check", "update-download-switch", "about-download", "about-channel", "about-check-now", "about-update", "general-check-now"] {
        assert!(!boxes.has(gone), "{gone} is a control of General, and About draws it too: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // One door and not two: a search is not given the line, so the rows are found where they are.
    let titles = planned(cx, &view, Page::About);
    assert!(!titles.contains(&"Updates"), "the line that points to General is no row of the search: {titles:?}");
    click(cx, handle, "link-updates-on-general");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("page: general\n"), "{}", said(cx, &view));
    assert!(boxes.has("general-check-now") && !boxes.has("link-updates-on-general"), "General is open, with the button of the card: {:?}", boxes.0.keys().collect::<Vec<_>>());
}
