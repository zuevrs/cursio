//! The group `Storage` of the Diagnostics page (b3375, `diagnostics_page.rs`, `storage.rs`): how much disk Cursio's own folder takes, told by the kinds in it that a person may want to clear, and `Show folder`
//! on it. The count is made in the background when the page is opened and never in a test: a test says what it found (`diagnostics_counted`), as the page's own count does. A page that was not counted has no
//! such group at all, so the rows that were there are the rows that are there.

use super::*;
use crate::settings_ui::diagnostics_page::Kept;
use crate::storage::Usage;

const MB: u64 = 1024 * 1024;

/// What a count found: 3.5 GB in all, of which two are checkpoints, and the rest is told by kind (a tenth of it is old versions of the adapters).
fn found() -> Usage {
    Usage { total: 3584 * MB, checkpoints: 2048 * MB, pictures: 600 * MB, web: 300 * MB, adapters: 400 * MB, old_adapters: 150 * MB, updates: 100 * MB, more_than: false }
}

fn counted(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, kept: Kept) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.diagnostics_counted(kept, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// What the one search is given of the page, as (title, words under it).
fn rows(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<(&'static str, String)> {
    cx.update(|cx| view.read(cx).searchable_of(Page::Diagnostics).into_iter().map(|(title, detail, ..)| (title, detail)).collect())
}

fn detail_of(rows: &[(&'static str, String)], title: &str) -> String {
    rows.iter().find(|(own, _)| *own == title).map(|(_, said)| said.clone()).unwrap_or_else(|| panic!("no row {title:?} in {rows:?}"))
}

#[gpui_kit::test]
fn a_page_that_was_not_counted_has_no_storage_group_so_the_rows_that_were_there_are_the_rows_that_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("diagnostics-storage-show"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-")).collect::<Vec<_>>());
    let titles: Vec<&str> = rows(cx, &view).iter().map(|(title, _)| *title).collect();
    assert!(!titles.contains(&"Kept by Cursio"), "{titles:?}");
    assert!(!said(cx, &view).contains("diagnostics storage"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn while_the_count_is_out_there_is_one_row_that_says_so_and_still_shows_the_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counting);
    let rows = rows(cx, &view);
    assert!(detail_of(&rows, "Kept by Cursio").starts_with("Calculating total size"), "{rows:?}");
    for later in ["Checkpoints", "Pictures", "Web pages", "Agent adapters", "Downloaded updates", "Everything else"] {
        assert!(!rows.iter().any(|(title, _)| *title == later), "{later} waits for the count: {rows:?}");
    }
    assert!(drawn(cx, handle).has("diagnostics-storage-show"), "the folder can be shown while it is counted");
    assert!(said(cx, &view).contains("  diagnostics storage: counting\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn once_counted_the_whole_and_each_kind_have_a_row_and_a_size_and_the_rest_is_what_is_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counted(found()));
    let rows = rows(cx, &view);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| *title).collect();
    let at = |title: &str| titles.iter().position(|own| *own == title).unwrap_or_else(|| panic!("no row {title:?} in {titles:?}"));
    // MENDED to the new fact (the calm Diagnostics page): the whole is a row of the card of logs and storage, and so are the adapters while some of their versions are old (his A1374), after the checks that now
    // stand first; the other kinds follow one another behind `More`, and `Everything else` is what is left of them.
    assert!(at("Checkpoints") + 1 == at("Pictures") && at("Pictures") + 1 == at("Web pages") && at("Web pages") + 1 == at("Downloaded updates") && at("Downloaded updates") + 1 == at("Everything else"), "{titles:?}");
    assert!(at("Agents and plugins") < at("Kept by Cursio") && at("Kept by Cursio") + 1 == at("Agent adapters") && at("Agent adapters") < at("Checkpoints"), "the checks come first, then the whole and the old adapters in the card of logs and storage, and the kinds behind `More`: {titles:?}");
    assert!(detail_of(&rows, "Kept by Cursio").starts_with("3.5 GB in "), "{rows:?}");
    assert!(detail_of(&rows, "Kept by Cursio").contains(&crate::os_paths::shown(&crate::config::data_dir())), "the folder is named: {rows:?}");
    let seen = said(cx, &view);
    // MENDED to the new fact: the sizes are said by the one size function (a whole number from ten, as `600 MB`), and the rest is still the whole (3,584) less the kinds that are named (2,048, 600, 300,
    // 400 and 100): 136.
    let size = |megabytes: u64| crate::figures::size_words(megabytes * MB);
    let line = format!(
        "  diagnostics storage: total {}; checkpoints {}; pictures {}; web {}; adapters {} (old {}); updates {}; everything else {}; at least: false\n",
        size(3584),
        size(2048),
        size(600),
        size(300),
        size(400),
        size(150),
        size(100),
        size(136)
    );
    assert!(seen.contains(&line), "the rest is the whole less the kinds that are named: {seen}");
    let boxes = super::diagnostics::open_more(cx, handle, &view);
    for name in [
        "diagnostics-storage-checkpoints",
        "diagnostics-storage-pictures",
        "diagnostics-storage-web",
        "diagnostics-storage-adapters",
        "diagnostics-storage-updates",
        "diagnostics-storage-other",
    ] {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-storage")).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_adapters_have_a_button_that_removes_old_versions_only_where_there_are_old_versions_and_the_line_says_how_much(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counted(found()));
    let with_old = rows(cx, &view);
    assert_eq!(detail_of(&with_old, "Agent adapters"), "150 MB of old versions that nothing uses", "{with_old:?}");
    assert!(drawn(cx, handle).has("diagnostics-storage-remove-old"), "something is old, so the button is there");
    // Nothing old: the line says what the adapters are for, and there is no button to press for nothing.
    counted(cx, handle, &view, Kept::Counted(Usage { old_adapters: 0, ..found() }));
    let none_old = rows(cx, &view);
    assert!(detail_of(&none_old, "Agent adapters").starts_with("What Cursio runs to talk to your agents"), "{none_old:?}");
    assert!(!drawn(cx, handle).has("diagnostics-storage-remove-old"), "nothing to remove, no button");
    // And with nothing old they are one of the kinds behind `More`, not a row of the card (a calm page shows what a person can act on).
    let titles: Vec<&str> = none_old.iter().map(|(title, _)| *title).collect();
    let at = |title: &str| titles.iter().position(|own| *own == title).unwrap_or_else(|| panic!("no row {title:?} in {titles:?}"));
    assert!(at("Agents and plugins") < at("Agent adapters") && at("Web pages") + 1 == at("Agent adapters"), "{titles:?}");
}

#[gpui_kit::test]
fn the_button_that_removes_old_versions_waits_while_they_go_and_the_line_says_why_where_some_stayed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counted(found()));
    let storage = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).diagnostics.storage);
    let quiet = detail_of(&rows(cx, &view), "Agent adapters");
    // The button is taken into view of the window first, as a person scrolls to it.
    let press = |cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>| {
        super::cursor_rows::into_view(cx, handle, view, "diagnostics-storage-remove-old");
        click(cx, handle, "diagnostics-storage-remove-old");
    };
    // The press is taken: the count that stood is kept, as one that is being worked on, and the button is still the one place of it.
    press(cx, handle, &view);
    assert_eq!(storage(cx), Some(Kept::Removing(found())));
    assert!(drawn(cx, handle).has("diagnostics-storage-remove-old"), "the button stays where it was and says that it is at work");
    assert_eq!(detail_of(&rows(cx, &view), "Agent adapters"), quiet, "the line is what it was while they go");
    // A second press while they go starts nothing: the waiting button takes no click, and the press itself is taken only from a count that stands (what the click cannot show of the second).
    press(cx, handle, &view);
    assert_eq!(storage(cx), Some(Kept::Removing(found())));
    let again = cx.update(|cx| view.update(cx, |view, cx| view.diagnostics_removal_begins(cx)));
    assert!(!again, "a press while the old versions are being taken away is not taken");
    assert_eq!(storage(cx), Some(Kept::Removing(found())));
    // They went, and one stayed: the new count stands, and the line says why in place of its own.
    let after = Usage { old_adapters: 50 * MB, ..found() };
    cx.update(|cx| view.update(cx, |view, cx| view.diagnostics_removal_ends(Some("permission was denied".to_string()), after, cx)));
    drawn(cx, handle);
    assert_eq!(storage(cx), Some(Kept::Counted(after)));
    let stayed = detail_of(&rows(cx, &view), "Agent adapters");
    assert!(stayed.contains("permission was denied") && stayed != quiet, "{stayed}");
    assert!(drawn(cx, handle).has("diagnostics-storage-remove-old"), "what stayed can be tried again");
    // Pressing again takes the old reason away at once, while the new try goes, and a removal that left nothing old has no button and the plain line.
    press(cx, handle, &view);
    assert_eq!(storage(cx), Some(Kept::Removing(after)));
    let going = detail_of(&rows(cx, &view), "Agent adapters");
    assert!(!going.contains("permission was denied"), "the reason of the last try is not said over the new one: {going}");
    cx.update(|cx| view.update(cx, |view, cx| view.diagnostics_removal_ends(None, Usage { old_adapters: 0, ..found() }, cx)));
    let done = detail_of(&rows(cx, &view), "Agent adapters");
    assert!(!done.contains("permission was denied") && !drawn(cx, handle).has("diagnostics-storage-remove-old"), "{done}");
}

#[gpui_kit::test]
fn a_count_that_stopped_short_says_at_least(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counted(Usage { more_than: true, ..found() }));
    let rows = rows(cx, &view);
    assert!(detail_of(&rows, "Kept by Cursio").starts_with("At least 3.5 GB in "), "{rows:?}");
    assert!(said(cx, &view).contains("total 3.5 GB;") && said(cx, &view).contains("at least: true\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn show_folder_has_the_system_show_the_folder_cursio_keeps_and_nothing_else_is_started(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    counted(cx, handle, &view, Kept::Counted(found()));
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-storage-show");
    click(cx, handle, "diagnostics-storage-show");
    let (opened, folder) = (crate::files::opened(), crate::config::data_dir().to_string_lossy().into_owned());
    assert!(opened.iter().any(|line| line.ends_with(&folder)), "the folder that Cursio keeps was asked of the system: {opened:?} (wanted {folder})");
}

#[gpui_kit::test]
fn the_storage_rows_are_found_by_the_search_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // The count is asked for when the page is opened, so the rows are in the search once the page has them.
    counted(cx, handle, &view, Kept::Counted(found()));
    for (query, title) in [
        ("disk space", "Kept by Cursio"),
        ("how much", "Kept by Cursio"),
        ("checkpoints", "Checkpoints"),
        ("pictures", "Pictures"),
        ("browser cache", "Web pages"),
        ("adapters", "Agent adapters"),
        ("old versions", "Agent adapters"),
        ("storage", "Kept by Cursio"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, row, ..)| *page == Page::Diagnostics && *row == title), "{query:?}: {hits:?}");
    }
}
