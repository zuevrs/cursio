//! The row `Show agents that run outside Cursio` of the Rail page (his A1107a, the form `rail_outside`, `hide_default`): the switch of `[rail] outside`, which is off until a person turns it on. One
//! row, with a line under its title that says what it is for, a probe name that a script presses (`rail-outside`), a press that picks the other end of the key, a sheet that takes up a file that
//! says the other, and a search that finds it by its title, its line and its keywords. The words of the row and of its line are asked for through `tr!`, so Russian has them. What the key does to
//! the rail is in `workspace/rail_outside_tests.rs`; what the server does with it is in `server.rs`.

use super::agent_list::{found, open_again};
use super::*;
use crate::i18n::Lang;

const TITLE: &str = "Show agents that run outside Cursio";
const ABOUT: &str = "Chats of Cursor, sessions in iTerm or over ssh: they tell Cursio about themselves through hooks";

/// The config with the switch as the test says it.
fn with(outside: bool) -> Config {
    let mut config = Config::default();
    config.rail.outside = outside;
    config
}

/// What the page lists for this row, as its title and the line under it.
fn the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, title: &str) -> Vec<(String, Option<String>)> {
    let rows = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.rail_items(cx))).expect("the window is open");
    rows.into_iter()
        .filter_map(|item| match item {
            Item::Row(row) if row.title == title => Some((row.title.to_string(), row.detail.map(|(words, _)| words.to_string()))),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_rail_page_has_one_row_for_the_agents_outside_cursio_with_its_line_under_the_title_and_a_probe_name_for_scripts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let rows = the_row(cx, handle, &view, TITLE);
    assert_eq!(rows, [(TITLE.to_string(), Some(ABOUT.to_string()))], "one row, titled and told as the owner worded it");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("rail-outside"), "the switch is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-row-show-agents-that-run-outside-cursio"), "and so is the row's title: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The old title is gone from the page, as a row and as a name.
    assert!(the_row(cx, handle, &view, "Show agents started outside Cursio").is_empty());
    assert!(!boxes.has("settings-row-show-agents-started-outside-cursio"));
}

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    // The file says nothing: the sheet says they are hidden, and a press turns them on.
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("agents started outside Cursio: hidden"), "{}", said(cx, &view));
    click(cx, handle, "rail-outside");
    assert_eq!(*picked.borrow(), [Pick::RailOutside(true)]);
    // The file says true: the sheet says they are shown, and a press turns them off.
    open_again(cx, handle, &view, &with(true));
    drawn(cx, handle);
    assert!(said(cx, &view).contains("agents started outside Cursio: shown"), "{}", said(cx, &view));
    click(cx, handle, "rail-outside");
    assert_eq!(*picked.borrow(), [Pick::RailOutside(true), Pick::RailOutside(false)]);
}

#[gpui_kit::test]
fn a_file_that_changes_the_key_is_taken_up_by_the_open_sheet_at_once_in_both_directions(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    assert!(said(cx, &view).contains("agents started outside Cursio: hidden"));
    open_again(cx, handle, &view, &with(true));
    assert!(said(cx, &view).contains("agents started outside Cursio: shown"), "{}", said(cx, &view));
    open_again(cx, handle, &view, &with(false));
    assert!(said(cx, &view).contains("agents started outside Cursio: hidden"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_search_finds_the_row_by_the_words_of_its_title_its_line_and_its_keywords(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let row = format!("rail/{TITLE}");
    // The title, the keywords that were always there, and the words of the line under the title (what the row says is what finds it).
    for typed in ["outside", "agents that run outside", "iterm", "cursor", "ssh", "hooks", "chats", "themselves"] {
        let rows = found(cx, handle, &view, typed);
        assert_eq!(rows.iter().filter(|found| **found == row).count(), 1, "{typed:?} finds the row once, on the Rail page: {rows:?}");
    }
    // The row of the hooks' list on the Agents page still comes first for the word that both have: a person who looks for hooks looks for what installs them.
    let rows = found(cx, handle, &view, "hooks");
    let (list, ours) = (rows.iter().position(|row| row == "agents/Agents on this computer"), rows.iter().position(|found| *found == row));
    assert!(list.is_some() && list < ours, "the list of the agents comes before the row of the rail: {rows:?}");
}

#[gpui_kit::test]
fn the_title_and_the_line_are_said_in_russian_when_the_window_speaks_it(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let rows = the_row(cx, handle, &view, "Показывать агентов, запущенных вне Cursio");
    assert_eq!(
        rows,
        [("Показывать агентов, запущенных вне Cursio".to_string(), Some("Чаты Cursor, сессии в iTerm или по ssh: они сами сообщают о себе через хуки".to_string()))],
        "the row is in Russian, as the owner worded it, and not in English"
    );
    // The probe name is made of the English, so a script presses the same control in either language.
    assert!(drawn(cx, handle).has("rail-outside"));
}
