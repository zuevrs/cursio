//! The switch `Show ignored files` of the Projects page (`show_ignored_files`): one row after the Editor row, which is the other row of the Files panel, in sight and not behind a fold; on
//! until the file says it is off (mended: it was off until the file said on), and a press picks the other end. The words under the title say what the Files panel lists then, a search finds
//! the row by the words a person looks for it by, and the line that a script reads says the state. What the key does to the tree is in `disk_ignored_tests`. Nothing here pins a size, a colour or a word.

use super::*;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_row_stands_in_sight_right_after_the_editor_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let items = items_of(cx, handle, &view);
    // MENDED to the new fact: the row is the other row of the Files panel and stands with the Editor row; it is no longer the first of the rows behind `More`.
    assert!(items.iter().any(|item| matches!(item, Item::Row(row) if row.title == "Show ignored files")), "the row is in sight, not behind a fold");
    let titles: Vec<&str> = flat_rows(&items).into_iter().map(|row| row.title).collect();
    let at = |title: &str| titles.iter().position(|have| *have == title).unwrap_or_else(|| panic!("{title} is a row of the page: {titles:?}"));
    assert_eq!(at("Show ignored files"), at("Editor") + 1, "the Files panel's rows stand together: {titles:?}");
    let described = flat_rows(&items).into_iter().find_map(|row| if row.title == "Show ignored files" { Some(row.detail.is_some()) } else { None });
    assert_eq!(described, Some(true), "the row says under its title what the Files panel lists then");
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-show-ignored-files"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-row-show-ignored-files"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("  files: show ignored on\n"), "{}", said(cx, &view));
    // The file says nothing: the switch is on, so a press turns it off.
    click(cx, handle, "settings-show-ignored-files");
    assert_eq!(*picked.borrow(), [Pick::ShowIgnoredFiles(false)]);
    // The file says it is off: a press turns it on.
    show(cx, handle, &view, &Config { show_ignored_files: false, ..Config::default() });
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    assert!(said(cx, &view).contains("  files: show ignored off\n"), "{}", said(cx, &view));
    click(cx, handle, "settings-show-ignored-files");
    assert_eq!(*picked.borrow(), [Pick::ShowIgnoredFiles(false), Pick::ShowIgnoredFiles(true)]);
}

#[gpui_kit::test]
fn a_search_finds_the_row_by_the_words_a_person_looks_for_it_by(cx: &mut TestAppContext) {
    for typed in ["ignored files", "gitignore", "node_modules", "files panel"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with("/Show ignored files")), "{typed:?} finds the row: {found:?}");
    }
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `show_ignored_files` |")).expect("REFERENCE.md has a row for show_ignored_files");
    assert!(row.contains("Show ignored files"), "the row of the key says where it is set in Settings: {row}");
}
