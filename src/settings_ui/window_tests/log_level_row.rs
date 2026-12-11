//! The rows `Log level` and `Logs` of the Diagnostics page (b3638, after Rex Beta's `Set Log Level` and its output channel): the level is a choice of four words that writes `log_level` (off unless the file says another), `Open log`
//! (a button of the row `Logs` since his A1163d, beside `Show folder`; the row `Window log` was its own) has the system open the window's own log in the person's editor for text, and the search finds both rows by what a person
//! would type. The windows are GPUI's test platform: nothing is written and nothing is started (`files::opened`).

use super::cursor_rows::into_view;
use super::*;
use crate::config::LogLevel;

#[gpui_kit::test]
fn the_level_is_a_choice_of_four_words_that_asks_for_the_one_that_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-log-level");
    // The words stand in the list under the chip, and only while it is open.
    assert!(!drawn(cx, handle).has("log-level-warnings"), "the list is shut");
    click(cx, handle, "select-log-level");
    let boxes = drawn(cx, handle);
    for word in ["off", "errors", "warnings", "info"] {
        assert!(boxes.has(&format!("log-level-{word}")), "{word} is a word of the list: {:?}", boxes.0.keys().filter(|name| name.starts_with("log-level")).collect::<Vec<_>>());
    }
    click(cx, handle, "log-level-warnings");
    assert_eq!(*picked.borrow(), [Pick::LogLevel(LogLevel::Warn)]);
}

#[gpui_kit::test]
fn off_is_what_the_program_ships_and_has_no_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Diagnostics, &Config::default());
    assert!(!drawn(cx, handle).has("log-level-reset"), "nothing to put back");
}

#[gpui_kit::test]
fn a_level_that_the_file_names_is_the_one_that_is_chosen_and_has_its_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::parse("log_level = \"info\"\n").unwrap());
    // Mended to the new fact (the page in the calm shape): the row is one that a person sets once, so it stands behind `More` and a script opens that first.
    assert!(drawn_to(cx, handle, &view, "log-level").has("log-level-reset"), "a level that is not off has its way back");
}

#[gpui_kit::test]
fn open_log_has_the_system_open_the_window_log_and_nothing_else_is_started(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    drawn(cx, handle);
    into_view(cx, handle, &view, "diagnostics-open-log");
    click(cx, handle, "diagnostics-open-log");
    let opened = crate::files::opened();
    assert!(opened.iter().any(|line| line.ends_with(crate::window_log::FILE)), "the window's log was asked of the system: {opened:?}");
}

#[gpui_kit::test]
fn the_rows_are_found_by_the_search_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [("log level", "Log level"), ("verbosity", "Log level"), ("window log", "Logs"), ("output channel", "Logs"), ("open log", "Logs")] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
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
