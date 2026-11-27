//! The rows of the card that opens General for the look, the download and the channel (`about_page.rs`, `update_items`; `build135_updates_download` t1, t3, t5 and t6; they were About's rows and
//! MOVED to General with the Software Update card): `Check now` on the first row and the sentence that a press comes to under its words, the row of a newer version that says where its download stands and has `Show in Finder` as its
//! main button once the file is whole, the switch of the download (dimmed where the look is off), and the choice of the channel. The windows are GPUI's test
//! platform; nothing is read from the data folder, nothing is asked of a network and `open` is only written down (`files::opened`).

use super::welcome_settings::narrow;
use super::*;
use crate::config_edit::Pick;
use crate::update_check::download::{Failure, Standing};
use std::path::PathBuf;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

/// The page told of a newer version, as the check's file would tell it when the page was opened.
fn a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

/// The window tells the page where the download stands.
fn tell(cx: &mut TestAppContext, view: &Entity<SettingsView>, standing: Standing) {
    cx.update(|cx| view.update(cx, |view, cx| view.update_standing(standing, cx)));
}

/// What the page says under the title of a row, as a search reads it.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, title: &str) -> String {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    rows.into_iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not a row of the page")).1
}

fn the_file() -> PathBuf {
    PathBuf::from("/stand-in/updates/v0.1.0-alpha.99/Cursio-0.1.0-alpha.99-arm64.dmg")
}

#[gpui_kit::test]
fn check_now_asks_the_window_and_the_sentence_that_comes_back_stands_under_the_words_of_its_row(cx: &mut TestAppContext) {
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
    // MENDED to the new fact: the button is on the first row of the card (`Updates`), where its sentence stands, and the row of the switch keeps the words that say what is asked.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-check-now") && boxes.has("general-check-now"), "the button is on the first row, known by both its names");
    assert_eq!(detail(cx, &view, "Updates"), "", "no sentence before a press");
    assert_eq!(detail(cx, &view, "Look for updates"), about_page::LOOK_DETAIL, "the row of the switch says what is asked");
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "about-check-now");
    assert_eq!(*asked.borrow(), 1, "one press, one ask of the window");
    assert!(picked.borrow().is_empty(), "the button is not a press of the row: the look stays as it was and no key is written ({:?})", picked.borrow());
    assert!(cx.update(|cx| view.read(cx).about.checking), "the button says it is looking until the sentence comes back");
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked("Cursio is up to date (0.1.0-alpha.3)".to_string(), cx)));
    assert!(!cx.update(|cx| view.read(cx).about.checking));
    assert_eq!(detail(cx, &view, "Updates"), "Cursio is up to date (0.1.0-alpha.3)", "the sentence is under the title of the first row");
    assert_eq!(detail(cx, &view, "Look for updates"), about_page::LOOK_DETAIL, "and the row of the switch keeps its own words");
    // The page opened again keeps what it was told: the sentence stays while the settings are open.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert_eq!(detail(cx, &view, "Updates"), "Cursio is up to date (0.1.0-alpha.3)");
}

#[gpui_kit::test]
fn the_row_of_a_newer_version_says_where_the_download_stands_and_its_main_button_shows_the_whole_file_in_finder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    a_newer(cx, &view);
    let installed = cx.update(|cx| view.read(cx).about.installed.clone());
    let versions = format!("{installed} \u{2192} {NEWEST}");
    assert_eq!(detail(cx, &view, "A newer version is out"), versions, "nothing is said of a download that is not asked for");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update") && !boxes.has("about-update-show"), "`Update` is the button until the file is whole");
    for (standing, line) in [
        (Standing::Waiting, "Waiting: an agent is at work"),
        (Standing::Going, "Downloading"),
        (Standing::Failed("Bad checksum, so the file was removed".to_string()), "Bad checksum, so the file was removed"),
    ] {
        tell(cx, &view, standing);
        assert_eq!(detail(cx, &view, "A newer version is out"), format!("{versions}\n{line}"));
        assert!(!drawn(cx, handle).has("about-update-show"), "{line}: no file, no `Show in Finder`");
    }
    tell(cx, &view, Standing::Whole(the_file()));
    assert_eq!(detail(cx, &view, "A newer version is out"), format!("{versions}\nDownloaded and checked"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update-show") && boxes.has("about-update"), "the whole file has its button, and the page of the release is the quieter one beside it");
    assert!(boxes.at("about-update").right() <= boxes.at("about-update-show").x + 0.5, "the page of the release first, the file after it");
    click(cx, handle, "about-update-show");
    let opened = crate::files::opened();
    assert_eq!(opened.last().map(String::as_str), Some("-R /stand-in/updates/v0.1.0-alpha.99/Cursio-0.1.0-alpha.99-arm64.dmg"), "shown in Finder, never opened: {opened:?}");
    click(cx, handle, "about-update");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST), "the quieter button still opens the page of the release");
}

#[gpui_kit::test]
fn a_row_that_changes_its_words_keeps_its_height_and_nothing_is_cut_at_410_700_and_1100_points(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // The sentence of a press first (the page reads its file again), then the news of a newer version that the file would have told.
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked("Cursio is up to date (0.1.0-alpha.3)".to_string(), cx)));
    a_newer(cx, &view);
    for width in [1100.0, 700.0, 410.0] {
        let mut below = Vec::new();
        for standing in [Standing::Waiting, Standing::Going, Standing::Whole(the_file())] {
            tell(cx, &view, standing.clone());
            let boxes = narrow(cx, handle, width, 900.0);
            let body = boxes.at("settings-body");
            // Whatever the state says, the rows under the row of the newer version stand where they stood: its height did not change.
            below.push((standing, boxes.at("update-check").y));
            for name in ["about-update", "about-check-now", "update-check", "update-download-switch", "about-channel"] {
                if !boxes.has(name) {
                    continue;
                }
                let spot = boxes.at(name);
                assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{width}: {name} {spot:?} is whole in the body {body:?}");
            }
            if let Standing::Whole(_) = below.last().unwrap().0 {
                let (update, show) = (boxes.at("about-update"), boxes.at("about-update-show"));
                assert!(show.right() <= body.right() + 0.5 && update.x >= body.x - 0.5, "{width}: both buttons are in the body: {update:?} {show:?}");
                assert!(update.right() <= show.x + 0.5 || update.bottom() <= show.y + 0.5, "{width}: the two buttons do not lie over each other: {update:?} {show:?}");
            }
            // The rows come in their order, none over another.
            // MENDED to the new fact: the rows are the card that opens General, and the first row of the card under it is the last of these.
            let titles = [
                "settings-row-updates",
                "settings-row-a-newer-version-is-out",
                "settings-row-look-for-updates",
                "settings-row-download-updates",
                "settings-row-update-channel",
                "settings-row-new-tab-opens",
            ];
            let mut last = f32::MIN;
            for title in titles {
                assert!(boxes.has(title), "{width}: {title} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
                let spot = boxes.at(title);
                assert!(spot.y > last - 0.5, "{width}: {title} stands under the row before it ({spot:?})");
                last = spot.y;
            }
        }
        let first = below[0].1;
        assert!(below.iter().all(|(_, y)| same(*y, first)), "{width}: the row keeps its height as the words change: {below:?}");
    }
}

#[gpui_kit::test]
fn the_switch_of_the_download_is_on_from_the_start_and_the_first_press_says_false(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(drawn(cx, handle).has("update-download-switch"));
    assert_eq!(detail(cx, &view, "Download updates"), about_page::DOWNLOAD_DETAIL);
    click(cx, handle, "update-download-switch");
    assert_eq!(*picked.borrow(), [Pick::DownloadUpdates(false)], "the key is true when it is not said, so the first press turns it off");
    let off = Config { download_updates: Some(false), ..Config::default() };
    cx.update(|cx| view.update(cx, |view, cx| {
        view.config = off;
        cx.notify();
    }));
    click(cx, handle, "update-download-switch");
    assert_eq!(*picked.borrow(), [Pick::DownloadUpdates(false), Pick::DownloadUpdates(true)]);
}

#[gpui_kit::test]
fn where_the_look_is_off_the_download_switch_is_dimmed_says_so_and_takes_no_press(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::General, &off);
    let (picked, _listening) = listen(cx, &view);
    assert!(drawn(cx, handle).has("update-download-switch"), "the switch is there, dimmed");
    assert_eq!(detail(cx, &view, "Download updates"), about_page::DOWNLOAD_OFF_DETAIL);
    click(cx, handle, "update-download-switch");
    assert!(picked.borrow().is_empty(), "a switch that is off with the look takes no press: {:?}", picked.borrow());
    // The file's own word is kept for when the look is back on.
    assert!(!off.downloads() && off.download_updates());
}

#[gpui_kit::test]
fn the_channel_is_a_choice_of_two_that_says_that_no_preview_exists_today(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-channel-stable") && boxes.has("about-channel-preview"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("about-channel-stable").x < boxes.at("about-channel-preview").x, "stable first");
    // MENDED to the new fact (`general_updates.rs`): the line under the row is the chosen channel's own, so a file that says nothing (Stable) has the line of Stable, and the line of
    // Preview, which is where it says that no preview exists today, stands under the row once the file says Preview.
    let said = detail(cx, &view, "Update channel");
    assert_eq!(said, about_page::channel_detail(crate::config::UpdateChannel::Stable));
    assert!(about_page::channel_detail(crate::config::UpdateChannel::Preview).contains("none exists today"), "the row of Preview says it");
    click(cx, handle, "about-channel-preview");
    assert_eq!(*picked.borrow(), [Pick::UpdateChannel(crate::config::UpdateChannel::Preview)]);
    // Nothing offers a channel that is not built.
    assert!(!boxes.0.keys().any(|name| name.contains("bleeding") || name.contains("nightly") || name.contains("edge")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_rows_are_found_by_a_search_and_stand_in_the_card_that_opens_general_in_their_order(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    let titles: Vec<&str> = rows.iter().map(|row| row.0).collect();
    // MENDED to the new fact (the rows moved from About to General with the Software Update card): the card is `Updates`, the look, the download and the channel, and the first row of the card
    // under it follows. `Press Return for me when I update an agent` (build139, t3) stays on About, between the line that points to General and the file's row (`about.rs`).
    assert_eq!(titles[..5], ["Updates", "Look for updates", "Download updates", "Update channel", "New tab opens"]);
    let words = |title: &str| rows.iter().find(|row| row.0 == title).unwrap().2;
    for (title, typed) in [("Look for updates", "check now"), ("Download updates", "checksum"), ("Download updates", "finder"), ("Update channel", "preview"), ("Update channel", "pre-release")] {
        assert!(words(title).contains(typed.split_whitespace().next().unwrap()), "{title} is found by `{typed}`");
    }
}

/// The sentences that Cursio words itself for a download that failed (`Failure::words`): the ones that carry the system's own words (`Net`, `Disk`,
/// `Unchecked`) are as long as those are, and are said whole, so they are not here.
fn failure_sentences() -> Vec<(String, String)> {
    let all = [
        ("Refused", Failure::Refused),
        ("Gone", Failure::Gone),
        ("Foreign", Failure::Foreign),
        ("BadSum", Failure::BadSum),
        ("Sum", Failure::Sum),
        ("TooBig", Failure::TooBig),
        ("Short", Failure::Short),
    ];
    all.into_iter().map(|(name, failure)| (name.to_string(), failure.words())).collect()
}

#[gpui_kit::test]
fn the_sentence_of_a_failed_download_is_one_line_at_700_points_as_it_is_for_a_whole_file(cx: &mut TestAppContext) {
    // b904: `golden_update_failed_700` drew the sentence of a bad sum on two lines, `... and was` and `removed` alone under it, so the row of the
    // newer version was a line taller than it is in every other state (the test above keeps its height for the three that were looked at; a
    // failure was not one of them). The row that says the file is whole is one line under its versions, and a failure takes the same.
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update(|cx| view.update(cx, |view, cx| view.update_checked("Cursio is up to date (0.1.0-alpha.3)".to_string(), cx)));
    a_newer(cx, &view);
    tell(cx, &view, Standing::Whole(the_file()));
    let one_line = narrow(cx, handle, 700.0, 900.0).at("update-check").y;
    let mut longer = Vec::new();
    for (name, words) in failure_sentences() {
        tell(cx, &view, Standing::Failed(words.clone()));
        let y = narrow(cx, handle, 700.0, 900.0).at("update-check").y;
        if !same(y, one_line) {
            longer.push(format!("{name}: {words:?} ({:+.0} points)", y - one_line));
        }
    }
    assert!(longer.is_empty(), "a sentence that takes more than one line makes its row taller at 700 points:\n{}", longer.join("\n"));
}

#[gpui_kit::test]
fn the_switch_of_the_download_is_known_as_about_download_beside_its_own_name_dimmed_or_not(cx: &mut TestAppContext) {
    // b904: the page names its controls `about-check-now` and `about-channel`, and the switch of the download had `update-download-switch` and no
    // name of the same kind. It has both now, for one box; the old name is the one that every script and test of the page already presses.
    for (look, which) in [(None, "on"), (Some(false), "dimmed")] {
        let config = Config { check_updates: look, ..Config::default() };
        let (_guard, handle, _view) = settings_window(cx, Page::General, &config);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("about-download") && boxes.has("update-download-switch"), "{which}: both names are drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
        let (new, old) = (boxes.at("about-download"), boxes.at("update-download-switch"));
        assert!(same(new.x, old.x) && same(new.y, old.y) && same(new.w, old.w) && same(new.h, old.h), "{which}: one box under two names: {new:?} {old:?}");
    }
}
