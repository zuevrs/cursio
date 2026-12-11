//! Settings, Appearance: the row `Scheme editor` (`build185_rex_theme_editor`, e1). One button asks the window for the sheet that edits a colour scheme: `Edit...` is
//! `EditLook { new: false }`; it writes no setting; the row stands after `Buttons` and before the import, and the search finds it by the
//! words of a person who wants a scheme of their own. The second button, `New scheme...`, is gone (his A1163d: two doors to one sheet): a new scheme starts with the `+ New` over a strip.

use super::keyboard_page::touch;
use super::*;

/// What the page asked the window for, as the `new` of each `EditLook`.
fn looks_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<bool>>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(Vec::<bool>::new()));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::EditLook { new } = event {
                heard.borrow_mut().push(*new);
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn the_one_button_asks_the_window_for_the_sheet_and_writes_no_setting(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (asked, _asking) = looks_asked(cx, &view);
    let (picked, _picking) = listen(cx, &view);
    touch(cx, handle, &view, "edit-scheme");
    assert_eq!(*asked.borrow(), [false], "the button edits the scheme in use");
    assert!(picked.borrow().is_empty(), "opening the sheet writes no setting: {:?}", picked.borrow());
}

/// The row has no second door for a new scheme (his A1163d): the strips of looks have `+ New`, which starts a copy of Cursio's own look of its mode, and the row's sentence says where.
#[gpui_kit::test]
fn the_row_has_no_second_door_for_a_new_scheme_and_says_where_the_one_door_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = super::cursor_rows::into_view(cx, handle, &view, "edit-scheme");
    assert!(boxes.has("edit-scheme") && !boxes.has("new-scheme"), "one button in the row: {:?}", boxes.0.keys().filter(|name| name.ends_with("-scheme")).collect::<Vec<_>>());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items.iter().find_map(|item| if let Item::Row(row) = item { Some(row).filter(|row| row.title == "Scheme editor") } else { None }).expect("the page has the row");
    let detail = row.detail.as_ref().map(|(words, _)| words.to_string()).expect("the row says what it does");
    assert!(detail.contains("+ New") && detail.chars().count() <= 72, "the sentence points at the one door and stays one line: {detail}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_words_of_a_person_who_wants_a_scheme_of_their_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["scheme editor", "swatch", "hex"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Scheme editor"), "{query:?}: {found:?}");
    }
}
