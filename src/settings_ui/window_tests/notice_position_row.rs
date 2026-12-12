//! Settings, Notifications: the row `Notification position` (`notifications.position`; b3506, Rex Beta has the same choice, where the notices of its window appear). ONE choice of six places, a
//! small screen with a place to press for each (`notify_grid::notice_places`); a press on a place picks that place and writes nothing else; the
//! line that a script reads says the place by the word of the file; and the search finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;

/// The six places by the word of the file and by the name of the box that the list draws for it.
const PLACES: [(&str, &str); 6] = [
    ("bottom_center", "bottom-center"),
    ("bottom_left", "bottom-left"),
    ("bottom_right", "bottom-right"),
    ("top_left", "top-left"),
    ("top_center", "top-center"),
    ("top_right", "top-right"),
];

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            titles_of(&view.items(Page::Notifications, window, cx))
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_page_has_one_row_for_the_place_of_the_notice_and_a_press_on_a_place_picks_that_place_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let rows = titles(cx, handle, &view);
    assert_eq!(rows.iter().filter(|row| **row == "Notification position").count(), 1, "the page has the row once: {rows:?}");
    let line = said(cx, &view);
    assert!(line.contains("notice position: bottom_center\n"), "the foot of the middle is the place until the file says another: {line}");
    let (picked, _listening) = listen(cx, &view);
    // The six places are on the page itself (a small screen with a place to press for each), not behind a chip.
    into_view(cx, handle, &view, "notice-position-top-right");
    let open = drawn(cx, handle);
    for (word, probe) in PLACES {
        assert!(open.has(&format!("notice-position-{probe}")), "{word} is one of the six places; what is: {:?}", open.0.keys().filter(|name| name.contains("notice-position")).collect::<Vec<_>>());
    }
    click(cx, handle, "notice-position-top-right");
    let picks = picked.borrow();
    assert_eq!(picks.len(), 1, "a press on a place is one pick: {picks:?}");
    assert!(format!("{:?}", picks[0]).contains("TopRight"), "and it is the place that was pressed: {picks:?}");
}

#[gpui_kit::test]
fn tab_comes_to_the_picture_once_and_the_arrows_choose_a_place_from_the_one_that_stands(cx: &mut TestAppContext) {
    use config::NoticePosition::{BottomLeft, BottomRight, TopCenter, TopLeft};
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(tab_to(cx, handle, &view, "notice-position", 60), "Tab comes to the picture: one stop for the six places");
    assert!(keyboard_is(cx, &view).1, "a key put the keyboard there, so the ring is drawn round the picture");
    // The page opens on the foot of the middle. Right and Left go one place on and one back, Up and Down to the other row in the same column, Home and End to the first and the last.
    for (key, place) in [("right", BottomRight), ("left", BottomLeft), ("up", TopCenter), ("down", TopCenter), ("home", TopLeft), ("end", BottomRight)] {
        picked.borrow_mut().clear();
        tap(cx, handle, key);
        assert_eq!(*picked.borrow(), [Pick::NoticePosition(place)], "{key}");
    }
    assert_eq!(keyboard_is(cx, &view).0, "notice-position", "the keyboard stays on the picture whatever it chose");
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_place_that_the_file_says(cx: &mut TestAppContext) {
    for (word, _) in PLACES {
        let config = Config::parse(&format!("[notifications]\nposition = \"{word}\"\n")).expect("a config the test wrote");
        let (_guard, _handle, view) = settings_window(cx, Page::Notifications, &config);
        let line = said(cx, &view);
        assert!(line.contains(&format!("notice position: {word}\n")), "{word}: {line}");
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_call_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["notice position", "where notices appear", "toast", "corner", "banner position"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Notifications && *title == "Notification position"), "{query:?}: {found:?}");
    }
}
