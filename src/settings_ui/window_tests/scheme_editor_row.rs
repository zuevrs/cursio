//! Settings, Appearance: the row `Scheme editor` (`build185_rex_theme_editor`, e1). Two buttons that ask the window for the sheet that edits a colour scheme:
//! `Edit...` is `EditLook { new: false }` and `New scheme...` is `EditLook { new: true }`; neither writes a setting; the row stands after `Buttons`
//! and before the import (`pane_style_row` pins the place), and the search finds it by the words of a person who wants a scheme of their own.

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
fn each_button_asks_the_window_for_the_sheet_and_writes_no_setting(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (asked, _asking) = looks_asked(cx, &view);
    let (picked, _picking) = listen(cx, &view);
    touch(cx, handle, &view, "edit-scheme");
    touch(cx, handle, &view, "new-scheme");
    assert_eq!(*asked.borrow(), [false, true], "the first button edits, the second starts a new scheme");
    assert!(picked.borrow().is_empty(), "opening the sheet writes no setting: {:?}", picked.borrow());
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
