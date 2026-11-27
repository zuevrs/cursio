//! Settings, General, the card that opens the page (`about_page.rs`, `update_items`; Rex Beta's page opens with its app card): `Updates`, the line under it that says when the
//! look last had an answer, and `Check now` (a button that scripts also know by the name it had on About, where these rows were first). The state is one (`About`), so a press is seen at once; the line is
//! said only where the file of the check names a time. The row `Update channel` says the line of the channel that is chosen. The six tiles of the icon's artwork are told by their names and by what a press picks.

use super::keyboard_page::touch;
use super::*;
use crate::config::{AppIconArt, UpdateChannel};
use std::time::{SystemTime, UNIX_EPOCH};

/// The seconds since 1970 of now, as the file of the check counts them.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970").as_secs()
}

/// What a page's search is given under the title of a row.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, page: Page, title: &str) -> String {
    let rows = cx.update(|cx| view.read(cx).searchable_of(page));
    rows.into_iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not a row of the page")).1
}

/// The file of the check says that the last answer came this many seconds ago.
fn answered_ago(cx: &mut TestAppContext, view: &Entity<SettingsView>, secs: u64) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.answered = now() - secs;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn general_opens_with_a_card_that_checks_for_updates_above_the_rows_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["general-check-now", "settings-row-updates", "settings-row-new-tab-opens"] {
        assert!(boxes.has(name), "{name} is drawn on General: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row") || name.contains("check")).collect::<Vec<_>>());
    }
    assert!(boxes.at("general-check-now").y < boxes.at("settings-row-new-tab-opens").y, "the card opens the page");
    assert!(boxes.at("settings-row-updates").y < boxes.at("settings-row-new-tab-opens").y);
}

#[gpui_kit::test]
fn the_card_says_when_the_look_last_had_an_answer_and_says_nothing_where_the_file_names_none(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "", "a look that never ran: nothing is said of when");
    answered_ago(cx, &view, 300);
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Last checked 5m ago");
    answered_ago(cx, &view, 3 * 3600);
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Last checked 3h ago");
    answered_ago(cx, &view, 30);
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Last checked just now");
    // A time that is ahead of this clock (two clocks that differ) is said as just now, never as a negative span.
    cx.update(|cx| view.update(cx, |view, _| view.about.answered = now() + 3600));
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Last checked just now");
}

#[gpui_kit::test]
fn the_first_row_says_the_time_and_a_sentence_of_a_press_takes_its_place_and_the_row_of_the_look_keeps_its_own_words(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    answered_ago(cx, &view, 600);
    // MENDED to the new fact (the rows of the updates moved from About to General): the time is said under the title of the first row of the card, and the row of the look keeps the words that say what it asks.
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Last checked 10m ago");
    assert_eq!(detail(cx, &view, Page::General, "Look for updates"), about_page::LOOK_DETAIL);
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked("Cursio is up to date (0.1.0-alpha.3)".to_string(), cx)));
    // The sentence of a press is the newest word (the page reads the file again with it, and a window of a test has no file to read).
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "Cursio is up to date (0.1.0-alpha.3)");
    assert_eq!(detail(cx, &view, Page::General, "Look for updates"), about_page::LOOK_DETAIL);
}

#[gpui_kit::test]
fn a_newer_version_has_its_own_row_under_the_first_and_the_first_does_not_say_it_twice(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some(("0.1.0-alpha.99".to_string(), "https://example.invalid/latest".to_string()));
            cx.notify();
        })
    });
    let installed = cx.update(|cx| view.read(cx).about.installed.clone());
    // MENDED to the new fact: the first row no longer says `is out, you have` (the row under it, `A newer version is out`, says the two versions and has the button).
    assert_eq!(detail(cx, &view, Page::General, "A newer version is out"), format!("{installed} \u{2192} 0.1.0-alpha.99"));
    assert_eq!(detail(cx, &view, Page::General, "Updates"), "", "the first row does not say it twice");
    // With the look turned off nothing newer is told (`about_newer`), so the card has no row of it.
    let off = Config { check_updates: Some(false), ..Config::default() };
    cx.update(|cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx)));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    assert!(rows.iter().all(|row| row.0 != "A newer version is out"), "no row of a newer version while the look is off");
}

#[gpui_kit::test]
fn the_button_of_the_card_asks_the_window_once_and_is_known_by_the_name_it_had_on_about(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::CheckForUpdates) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "general-check-now");
    assert_eq!(*asked.borrow(), 1, "one press, one ask of the window");
    assert!(picked.borrow().is_empty(), "no key of the file is written by a check ({:?})", picked.borrow());
    assert!(cx.update(|cx| view.read(cx).about.checking), "the one state says that the look is out");
    // MENDED to the new fact (the button of About's row is this button now): the scripts that press `about-check-now` find the same box, with the words that say the look is out.
    let boxes = drawn(cx, handle);
    let (new, old) = (boxes.at("general-check-now"), boxes.at("about-check-now"));
    assert!(same(new.x, old.x) && same(new.y, old.y) && same(new.w, old.w) && same(new.h, old.h), "two names, one box: {new:?} {old:?}");
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked("Cursio is up to date (0.1.0-alpha.3)".to_string(), cx)));
    assert!(!cx.update(|cx| view.read(cx).about.checking), "the sentence ends the wait");
}

#[gpui_kit::test]
fn the_search_finds_the_card_by_what_a_person_who_wants_a_newer_cursio_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for query in ["check for updates", "last checked", "newer version", "update now"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::General && *title == "Updates"), "{query:?}: {found:?}");
    }
}

#[gpui_kit::test]
fn the_row_of_the_channel_says_the_line_of_the_channel_that_is_chosen_and_not_of_both(cx: &mut TestAppContext) {
    // One window, whose file changes under it as the shell tells it after a pick: a second window would wait for the first one's lock for ever.
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    let said = detail(cx, &view, Page::General, "Update channel");
    assert_eq!(said, about_page::channel_detail(UpdateChannel::Stable));
    assert!(!said.contains("Preview") && !said.contains("none exists today"), "Stable says its own: {said}");
    let preview = Config { update_channel: Some(UpdateChannel::Preview), ..Config::default() };
    cx.update(|cx| view_show(&view, &preview, cx));
    let said = detail(cx, &view, Page::General, "Update channel");
    assert_eq!(said, about_page::channel_detail(UpdateChannel::Preview));
    assert!(said.contains("none exists today"), "Preview says that no preview exists today: {said}");
}

/// The window tells the page that the file changed, as the shell does after a pick.
fn view_show(view: &Entity<SettingsView>, config: &Config, cx: &mut gpui_kit::App) {
    view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx));
}

#[gpui_kit::test]
fn the_icon_artwork_is_six_tiles_with_the_names_a_script_clicks_and_a_press_picks_what_it_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    let tiles = ["app-icon-art-automatic", "app-icon-art-light", "app-icon-art-dark", "app-icon-art-ember", "app-icon-art-moss", "app-icon-art-slate"];
    for name in tiles {
        assert!(boxes.has(name), "{name} is a tile of the row: {:?}", boxes.0.keys().filter(|name| name.starts_with("app-icon")).collect::<Vec<_>>());
    }
    // One row of tiles, in the order of the words they had.
    assert!(boxes.at(tiles[0]).x < boxes.at(tiles[1]).x && boxes.at(tiles[1]).x < boxes.at(tiles[2]).x);
    assert_eq!(boxes.at(tiles[0]).y, boxes.at(tiles[2]).y);
    // The tile is a picture and a name, taller than a line of words.
    assert!(boxes.at(tiles[1]).h > crate::settings_ui::presets::PICTURE.1, "{:?}", boxes.at(tiles[1]));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, tiles[2]);
    touch(cx, handle, &view, tiles[1]);
    assert_eq!(*picked.borrow(), [Pick::AppIconArt(AppIconArt::Dark), Pick::AppIconArt(AppIconArt::Light)]);
}
