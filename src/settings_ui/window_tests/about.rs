//! The About page of the settings (`about_page.rs`): the last page of the list, the version that runs and the line that points to the updates. The row of a newer version that has
//! its button only when the check found one, and the switch of the daily look (`check_updates`), are the Software Update card that opens General now (MENDED to that new fact:
//! their tests are the General ones in this file, with the page changed). The windows are GPUI's test platform:
//! nothing is read from the data folder (a build that is told no repository asks nothing and reads nothing) and no page is opened.

use super::*;
use crate::config_edit::Pick;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";

/// The rows that the search lists for what was typed.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

/// The page told of a newer version, as the check's file would tell it when the page was opened.
fn told_of_a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some(("0.1.0-alpha.99".to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

#[test]
fn the_about_page_is_the_last_of_the_list_so_that_the_place_a_person_kept_is_where_it_was() {
    assert_eq!(Page::ALL.last().copied(), Some(Page::About));
    // Mended to the new fact (build242, item 3): General is the first slot, so the list has fifteen slots and every page stands one place further than it did
    // (Plugins is the thirteenth, from zero, and was the twelfth). The place that a person kept is a value of the running program only, so no one's place is lost.
    // Mended again to the new fact (`build280_subscriptions_place`): the Subscriptions page stands between the Rail and Customize, so the list has sixteen slots and the pages
    // after it stand one place further (Plugins is the fourteenth, from zero).
    // Mended again to the new fact (b2609): the Diagnostics page stands just before About, so the list has seventeen slots and About is the seventeenth; the pages before Diagnostics
    // keep their places (Plugins is still the fourteenth), and the group of About has two pages.
    // Mended again to the new fact (b2608): the page of macOS permissions stands between Computers and Automations, so the list has seventeen slots and Automations and Plugins
    // stand one place further (Plugins is the fifteenth, from zero).
    // With both pages (the batch that brought the two together): the list has eighteen slots, Diagnostics is the seventeenth and About the eighteenth, and the page of macOS permissions
    // stands between Computers and Automations, so Plugins is the fifteenth from zero.
    // Mended again to the new fact (b2703): the page of the places that a plugin may fill stands right after the plugins, so the list has nineteen slots, Diagnostics is the eighteenth and
    // About the nineteenth, and Plugins is still the fifteenth from zero.
    // Mended again to the new fact (b2756): the Accounts page stands right after the page of the plans, so the list has twenty slots and About is the twentieth, and Plugins is the sixteenth from zero.
    // Mended again to the new fact (b2449): the page `Set up this PC` stands right after the Computers, so the list has twenty-one slots and Plugins is the seventeenth from zero.
    assert_eq!(Page::ALL.len(), 21);
    // The pages that were there before it keep their places among themselves (a place is kept by its number).
    assert_eq!(Page::ALL.iter().position(|page| *page == Page::Plugins), Some(17));
    assert_eq!((Page::About.title(), Page::About.name().as_str()), ("About", "about"));
    // It is a group of its own, and the group has no word over it: About and the Diagnostics page that stands over it (b2609: the group had About alone, and the count was 1).
    assert!(Page::ALL.iter().filter(|page| page.group() == Page::About.group()).count() == 2);
}

#[gpui_kit::test]
fn the_page_has_the_version_that_runs_and_a_line_that_points_to_the_updates_on_general_and_no_switch_or_button(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    // MENDED to the new fact: the switch of the daily look, the button and the row of a newer version are the card that opens General; About keeps the version and one line that points there.
    assert!(boxes.has("page-about") && boxes.has("about-version") && boxes.has("link-updates-on-general"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("update-check") && !boxes.has("about-update") && !boxes.has("about-check-now"), "the rows of the updates are on General: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("page-about").y > boxes.at("page-plugins").y, "the page is under the last of the others");
    assert!(boxes.at("about-version").y < boxes.at("link-updates-on-general").y, "the version first, the line that points to General under it");
    assert!(boxes.at("link-updates-on-general").bottom() <= boxes.at("settings-body").bottom(), "the line is on the first screen of the page");
}

/// The one quiet line under the version that says how to update by hand (`fix293_update_by_hand`, his A679). It is there when nothing newer is known (and
/// Cursio may not even be allowed to read the page of the releases, so it never will be) and it is there, the same line in the same place, when a newer
/// version is listed. It is the words of the row `Version`, under its title, so the page's other rows are as they were.
#[gpui_kit::test]
fn the_version_has_one_quiet_line_that_says_how_to_update_by_hand_whether_a_newer_version_is_listed_or_not(cx: &mut TestAppContext) {
    #[cfg(not(windows))]
    let line = "To update by hand, open the new dmg and drag Cursio onto the old one in Applications.";
    #[cfg(windows)]
    let line = "To update by hand, unpack the new zip into the folder of the old one.";
    // What the page's rows say of updating by hand, read from the items that it draws: the row `Version` has it under its title and no other row has any like it.
    let said = |cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>| -> Vec<(&'static str, String)> {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.about_items(cx)
                    .into_iter()
                    .filter_map(|item| match item {
                        Item::Row(row) => row.detail.map(|(text, _)| (row.title, text.to_string())),
                        _ => None,
                    })
                    .filter(|(_, text)| text.starts_with("To update by hand"))
                    .collect()
            })
        })
        .expect("the window is open")
    };
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update-by-hand") && !boxes.has("about-update"), "nothing newer is known and the line is there: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let alone = boxes.at("about-update-by-hand");
    assert!(boxes.at("settings-row-version").y < alone.y && alone.bottom() <= boxes.at("link-updates-on-general").y, "the line stands under the title Version and above the line that points to General");
    assert_eq!(said(cx, handle, &view), [("Version", line.to_string())], "ONE line, and the Version row's");
    // The search is told the same words for the row, so that the line is also found by what it says.
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    assert!(rows.iter().any(|(title, detail, ..)| *title == "Version" && detail == line), "{rows:?}");

    told_of_a_newer(cx, &view);
    let boxes = drawn(cx, handle);
    // MENDED to the new fact: the row of a newer version is on General (`about_updates.rs`), so a newer version changes nothing on this page: the line stays where it was.
    assert!(boxes.has("about-update-by-hand") && !boxes.has("about-update"), "a newer version is listed and the line stays: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(same(boxes.at("about-update-by-hand").y, alone.y), "the line is where it was");
    assert_eq!(said(cx, handle, &view), [("Version", line.to_string())], "still ONE line, with a newer version listed");
}

#[gpui_kit::test]
fn the_switch_is_on_from_the_start_and_the_first_press_says_false_for_the_key_of_the_config(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "update-check");
    assert_eq!(*picked.borrow(), [Pick::CheckUpdates(false)], "the key is true when it is not said, so the first press turns it off");
}

#[gpui_kit::test]
fn a_config_that_says_false_has_the_switch_off_and_the_press_turns_it_on(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::General, &off);
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "update-check");
    assert_eq!(*picked.borrow(), [Pick::CheckUpdates(true)]);
}

#[gpui_kit::test]
fn a_newer_version_has_its_row_with_an_update_button_that_opens_the_page_and_the_switch_off_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    told_of_a_newer(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("settings-row-updates").y < boxes.at("about-update").y && boxes.at("about-update").y < boxes.at("update-check").y, "the first row of the card, newer, switch");
    click(cx, handle, "about-update");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST));
    // The check is turned off: what it found is not on the page.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config.check_updates = Some(false);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("about-update") && boxes.has("update-check"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_for_update_finds_the_page_and_the_words_of_the_switch_are_those_of_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["update", "updates", "newer version", "github"] {
        let found = search_titles(cx, handle, &view, typed);
        // MENDED to the new fact: the rows of the updates are on General, so the search names that page.
        assert!(found.iter().any(|(page, title)| *page == Page::General && *title == "Look for updates"), "{typed}: {found:?}");
    }
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    let titles: Vec<&str> = rows.iter().map(|(title, ..)| *title).collect();
    // The rows of the updates were About's and are the card that opens General now (`general_card.rs` has the order of the page): `Updates` is the first row, then the look, the download and the
    // channel (`build135_updates_download`), and the first row of the next card follows.
    assert_eq!(titles[..5], ["Updates", "Look for updates", "Download updates", "Update channel", "New tab opens"], "no row of a newer version while none is known");
    let look = rows.iter().find(|(title, ..)| *title == "Look for updates").unwrap();
    // Mended to the new fact (`build135_updates_download` t4): the look is also made when a person presses `Check now`, so the row says so.
    assert_eq!(look.1, "Asks GitHub, npm and your agents' download pages which versions are newest: once a day when Cursio starts, and when you press Check now");
    told_of_a_newer(cx, &view);
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    let titles: Vec<&str> = rows.iter().map(|(title, ..)| *title).collect();
    assert_eq!(
        titles[..6],
        ["Updates", "A newer version is out", "Look for updates", "Download updates", "Update channel", "New tab opens"],
        "the row of a newer version comes right after the first row"
    );
    // About keeps its own rows, in the order that the page draws them: the line that points to General is not one of them (a search does not list it).
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    let titles: Vec<&str> = rows.iter().map(|(title, ..)| *title).collect();
    assert_eq!(
        titles,
        ["Version", "Server", "Press Return for me when I update an agent", "Settings file", "Guide", "List of settings", "Send feedback", "Open source licenses"],
        "the row of the file ends the card of the page, and the help and feedback card follows it"
    );
}

#[test]
fn a_build_that_asks_nothing_knows_of_no_newer_version_whatever_a_file_says() {
    // No repository is told to a test binary (`release_repo`), so the page does not read the data folder at all.
    let about = about_page::About::read(&Config::default());
    assert_eq!(about.installed, env!("CARGO_PKG_VERSION"));
    assert!(about.newer.is_none());
    let off = about_page::About::read(&Config { check_updates: Some(false), ..Config::default() });
    assert!(off.newer.is_none());
}
