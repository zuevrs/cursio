//! About, the card `Help and feedback` (`about_links.rs`): a row for each of the guide, the list of the settings, the way to tell what is wrong and the licenses, each with
//! one button that opens one thing, after the rows of the updates, and found by the words a person looks for them by. Nothing is opened: GPUI's test platform keeps the
//! address that a press asked for.

use super::keyboard_page::touch;
use super::*;

/// What each door opens in a build that carries no docs of its own (a test binary has none beside it): the end of the address, which is the part that says which door it is.
const OPENS: [(about_links::Door, &str); 4] = [
    (about_links::Door::Guide, "docs/GUIDE.md"),
    (about_links::Door::Reference, "docs/REFERENCE.md"),
    (about_links::Door::Feedback, "/issues/new/choose"),
    (about_links::Door::Licenses, "NOTICES.md"),
];

#[gpui_kit::test]
fn each_door_has_its_row_and_its_button_after_the_rows_of_the_updates(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    for (door, _) in OPENS {
        assert!(boxes.has(door.probe()), "{door:?} has its button: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    let at = |title: &str| rows.iter().position(|row| row.0 == title).unwrap_or_else(|| panic!("the page has {title}: {rows:?}"));
    let file = at(rows.iter().map(|row| row.0).find(|title| title.contains("file")).expect("the row of the settings file"));
    let doors: Vec<usize> = OPENS.iter().map(|(door, _)| at(door.title())).collect();
    assert!(doors.windows(2).all(|pair| pair[0] < pair[1]) && doors[0] > file, "the doors stand in their order, after the updates and the file: {doors:?} after {file}");
}

#[gpui_kit::test]
fn a_press_opens_what_the_door_is_for_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    for (door, tail) in OPENS {
        touch(cx, handle, &view, door.probe());
        let opened = cx.opened_url().unwrap_or_default();
        assert!(opened.starts_with("https://github.com/") && opened.ends_with(tail), "{door:?} opens the page that says it: {opened}");
    }
    assert!(picked.borrow().is_empty(), "a door is no setting: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_doors_are_found_by_the_words_a_person_looks_for_them_by(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, door) in [
        ("documentation", about_links::Door::Guide),
        ("every setting", about_links::Door::Reference),
        ("bug", about_links::Door::Feedback),
        ("suggest", about_links::Door::Feedback),
        ("third party", about_links::Door::Licenses),
        ("open source", about_links::Door::Licenses),
    ] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::About && *title == door.title()), "{query:?} finds {door:?}: {found:?}");
    }
}
