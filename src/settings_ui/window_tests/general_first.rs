//! The General page, which stands first in the list (`build242_settings_names_icons_general`, item 3): the settings open on it, it holds the four rows that
//! stood at the end of Appearance (`New tab opens`, and under `Startup` the menu bar icon, the login item and the sleep of the Mac), Appearance has none of
//! them any more, the search finds each on General, and the controls of the four are where the scripts of the suite look for them once they go to General.
//! Mended to the NEW fact (b3176, his A1065a): the row of the menu bar icon is `Show app icon` on a Mac now, a choice of three words in place of the switch, so the second row is
//! titled so and its control is the first word of the three (`app_icon_row.rs` holds the row; a PC keeps the switch).

use super::welcome_settings::narrow;
use super::*;

/// The four rows, in the order General draws them.
const THE_FOUR: [&str; 4] = ["New tab opens", "Show app icon", "Open at login", "Keep awake"];

/// The rows that General draws now, in the order the page has them. Mended to the NEW fact (the page in the calm shape): six rows stand in two sections, after the line of the updates (`Open at login` and
/// `Window on launch` first, then `New tab opens`, `Display language`, the icon and `Keep awake`) and the six that a person sets once are behind `More`: `Trackpad gestures`, `App icon artwork`, `Hide
/// private info` and the three `Ask before` rows. MENDED again (the page is cut in two sections): the two rows of a start come before the four of the app, and the table of the search is in that order too.
const GENERAL: [&str; 12] = [
    "Open at login",
    "Window on launch",
    "New tab opens",
    "Display language",
    "Show app icon",
    "Keep awake",
    "Trackpad gestures",
    "App icon artwork",
    "Hide private info",
    "Ask before closing",
    "Ask before unpinning",
    "Ask before archiving",
];

/// What a script presses for each of them, and none is a name that Appearance still draws.
const THEIR_CONTROLS: [&str; 4] = ["settings-new-tab", "app-icon-dock-and-menu-bar", "login-item", "keep-awake-off"];

/// The titles of the rows of a page, as `items` draws them, and the word that stands over the first of its groups. MENDED to the new fact (`updates_page.rs`): General opens with the one line `Updates`,
/// which is a pointer and no row, and which has no heading of its own, so the word is the first heading and the rows of `GENERAL` are the first rows.
fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> (Vec<&'static str>, Option<&'static str>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(page, window, cx);
            let head = items.iter().find_map(|item| if let Item::Heading(word) = item { Some(*word) } else { None });
            let titles = titles_of(&items);
            (titles, head)
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_settings_open_on_general_so_that_going_there_is_no_visit_and_going_to_appearance_is_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert!(said(cx, &view).contains("page: general\n"), "{}", said(cx, &view));
    // The window opened on slot 0 (`set_last_page_idx(0)` in `settings_window`), and a press on the page that is open adds nothing to Back.
    let visits = cx.update(|cx| view.read(cx).visits.len());
    assert_eq!(visits, 1, "a window that opens on General has one page behind it, and going to General again is no new one");
    drawn(cx, handle);
    click(cx, handle, "page-appearance");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("page: appearance\n"), "{}", said(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).visits.len()), 2, "Appearance is a visit of its own");
}

// MENDED to the new fact (`pack_wv_set_sound_keys_1122`, item 5): General has a second card after the four, `Ask first` (`ask_first_rows.rs`), so the four are the first four rows and no
// longer the only ones.
#[gpui_kit::test]
fn general_has_six_rows_under_app_after_the_updates_line_and_what_is_set_once_behind_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (titles, head) = rows_of(cx, handle, &view, Page::General);
    // Mended to the new fact (the page in the calm shape): the rows that a person sets once are behind `More`, after the six. MENDED again (the page is cut in two sections): the word over the first of
    // them is `Startup` (the second, `App`, is held by the test of the sections below).
    assert_eq!(head, Some("Startup"), "the word over the first rows");
    // Mended to the new fact (his A1062f): the row `Display language` stands after the four, in the same group.
    // MENDED to the new fact (`hide_private`, his screen share): the switch `Hide private info` is the last row of that group, after the language.
    // MENDED to the new fact (the Updates page): the rows of the Software Update card went to the page `Updates`, and the one line that points to it is a pointer, no row, so the rows of `GENERAL`
    // are the first rows.
    assert_eq!(titles[..GENERAL.len()], GENERAL, "the rows of General, in the order the page has them: six, and behind More the six that are set once");
    // Each control is drawn and named as it was, so that a script presses what it pressed.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("link-updates"), "and the line `Updates` that opens the page is on it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for name in THEIR_CONTROLS {
        assert!(boxes.has(name), "{name} is drawn on General: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(boxes.has("settings-row-new-tab-opens") && boxes.has("settings-row-keep-awake"), "the titles of the rows keep their names");
}

/// The rows of General under each word that stands over rows, in the order the page has them.
fn sections_of_general(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Vec<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut sections: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
            for item in view.items(Page::General, window, cx) {
                match item {
                    Item::Heading(word) => sections.push((word, Vec::new())),
                    Item::Row(row) => {
                        if let Some(last) = sections.last_mut() {
                            last.1.push(row.title);
                        }
                    }
                    _ => {}
                }
            }
            sections
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_two_rows_of_a_start_have_a_section_of_their_own_and_the_four_that_follow_have_the_next(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let sections = sections_of_general(cx, handle, &view);
    let rows: Vec<&[&str]> = sections.iter().map(|(_, rows)| rows.as_slice()).collect();
    assert_eq!(
        rows,
        [&["Open at login", "Window on launch"][..], &["New tab opens", "Display language", "Show app icon", "Keep awake"][..]],
        "what is done when Cursio starts is one section and what the app is while it runs the next: {sections:?}"
    );
    assert!(sections[0].0 != sections[1].0, "each section has a word of its own: {sections:?}");
}

#[gpui_kit::test]
fn appearance_has_none_of_the_four_and_its_search_is_not_given_them_and_general_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (titles, _) = rows_of(cx, handle, &view, Page::Appearance);
    for title in THE_FOUR {
        assert!(!titles.contains(&title), "{title} is a row of General, not of Appearance: {titles:?}");
    }
    let (planned_appearance, planned_general): (Vec<&str>, Vec<&str>) = cx.update(|cx| {
        view.read_with(cx, |view, _| {
            (view.searchable_of(Page::Appearance).iter().map(|row| row.0).collect(), view.searchable_of(Page::General).iter().map(|row| row.0).collect())
        })
    });
    for title in THE_FOUR {
        assert!(!planned_appearance.contains(&title), "the search is not given {title} under Appearance");
    }
    // MENDED to the new fact (item 5): the four stand first; the card `Ask first` that follows them is the search's too.
    // Mended to the new fact (his A1062f): the search is given the row `Display language` after the four, as the page has it.
    // MENDED to the new fact (`hide_private`): the switch for a screen share is planned after the language, as the page has it.
    // MENDED to the new fact (his A1119, `general_updates.rs`): the card `Updates` opens the page, so it is the first thing the search is given of General and the rows that were first follow it.
    // MENDED again (the Updates page): the rows of that card are the Updates page's, and the line on General that points to it is no setting, so the search is given the rows that were first.
    assert_eq!(planned_general[..GENERAL.len()], GENERAL, "the search is given the four under General, the language and the switch for a screen share after them, in the order the page has them");
    // Appearance is shorter by what left it, and has no `Startup` word.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Appearance, window, cx));
            assert!(!items.iter().any(|item| matches!(item, Item::Heading("Startup"))), "the Startup block went with its rows");
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_search_finds_each_of_the_four_on_general_by_what_a_person_types_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    for (typed, title) in [
        ("new tab", "New tab opens"),
        ("shell", "New tab opens"),
        ("menu bar", "Show app icon"),
        ("tray", "Show app icon"),
        ("dock", "Show app icon"),
        ("login", "Open at login"),
        ("startup", "Open at login"),
        ("awake", "Keep awake"),
        ("caffeinate", "Keep awake"),
    ] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::General && hit.title == title),
            "{typed:?} finds `{title}` on General; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
        assert!(
            !found.iter().any(|hit| hit.page == Page::Appearance && THE_FOUR.contains(&hit.title)),
            "{typed:?} finds no row of the four under Appearance: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}

#[gpui_kit::test]
fn under_760_points_general_is_the_first_chip_of_the_strip_and_no_name_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // Mended to the new fact (the fold `Advanced`): the chips of the pages behind it are drawn once the fold is open.
    open_list_fold(cx, &view);
    let boxes = narrow(cx, handle, 700.0, 800.0);
    let chips: Vec<(Page, Spot)> = Page::listed_pages().into_iter().map(|page| (page, boxes.at(&format!("page-{}", page.name())))).collect();
    let first = chips[0];
    assert_eq!(first.0, Page::General);
    assert!(chips.iter().all(|(_, chip)| chip.y > first.1.y - 0.5 && (chip.y > first.1.y + 0.5 || chip.x >= first.1.x - 0.5)), "General is where the strip begins: {chips:?}");
    assert!(!boxes.0.keys().any(|name| name.starts_with("settings-group-")), "the strip names no group: it stays as it was");
}
