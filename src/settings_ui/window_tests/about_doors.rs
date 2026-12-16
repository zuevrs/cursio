//! About, the doors (`about_links.rs`): a row for each of the guide, the way to tell what is wrong, the licenses and the list of the settings, the card `Help`, each with one button that opens one
//! thing, after the version, the build and the official build, and found by the words a person looks for them by. The way out of the app is apart from them, in a fold of its own. Nothing is opened:
//! GPUI's test platform keeps the address that a press asked for.

use super::keyboard_page::touch;
use super::*;

/// What each door opens in a build that carries no docs of its own (a test binary has none beside it): the end of the address, which is the part that says which door it is.
const OPENS: [(about_links::Door, &str); 4] = [
    (about_links::Door::Guide, "docs/GUIDE.md"),
    (about_links::Door::Reference, "docs/REFERENCE.md"),
    (about_links::Door::Feedback, "/issues/new/choose"),
    (about_links::Door::Licenses, "NOTICES.md"),
];

/// The fold of the way out of the app opened, as a script presses `settings-advanced-about-more`: the page is taken down to its line first, as a script would scroll.
fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    super::agent_list::scrolled_to(cx, handle, view, "settings-advanced-about-more");
    click(cx, handle, "settings-advanced-about-more");
    drawn(cx, handle);
}

// MENDED to the new fact: the list of the settings is a row of the card of help and not behind the fold, which holds the way out of the app and nothing else.
#[gpui_kit::test]
fn each_door_has_its_row_and_its_button_and_the_way_out_of_the_app_is_apart_in_a_fold_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let boxes = drawn(cx, handle);
    for door in about_links::Door::ALL {
        assert!(boxes.has(door.probe()), "{door:?} has its button: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("leave-mac-open"), "the way out of the app is behind its own fold, shut at rest");
    open_more(cx, handle, &view);
    assert!(drawn(cx, handle).has("leave-mac-open"), "and drawn once the fold is open");
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    let at = |title: &str| rows.iter().position(|row| row.0 == title).unwrap_or_else(|| panic!("the page has {title}: {rows:?}"));
    let doors: Vec<usize> = about_links::Door::ALL.iter().map(|door| at(door.title())).collect();
    assert!(doors.windows(2).all(|pair| pair[0] < pair[1]) && doors[0] > at("Official build"), "the doors stand in their order, after the version, the build and the official build: {doors:?}");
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
