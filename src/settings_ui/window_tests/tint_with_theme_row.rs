//! Settings, Appearance: the switch `Tint bars` (it was `Tint with theme`) after `Text contrast`, before the import (`tint_with_theme`; b3480). On until the file says off; a press picks the other end and
//! writes nothing else; the readout says it; one short line says what OFF does; and the search finds the row by what a person who wants a neutral window would type.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn a_press_picks_the_other_end_and_nothing_else_and_the_readout_says_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let said_now = said(cx, &view);
    assert!(said_now.contains("tint with theme: on"), "{said_now}");
    assert!(said_now.contains("text contrast: normal"), "the other rows of the look say what they said: {said_now}");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "tint-with-theme");
    let off = Config { tint_with_theme: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    let said_now = said(cx, &view);
    assert!(said_now.contains("tint with theme: off"), "{said_now}");
    touch(cx, handle, &view, "tint-with-theme");
    assert_eq!(*picked.borrow(), [Pick::TintWithTheme(false), Pick::TintWithTheme(true)]);
}

#[gpui_kit::test]
fn the_row_says_in_one_short_line_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items.iter().find_map(|item| if let Item::Row(row) = item && row.title == "Tint bars" { Some(row) } else { None }).expect("the row is on the page");
    let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
    assert!(!help.is_empty() && help.chars().count() <= 72 && !help.contains('\n') && !help.ends_with('.'), "one line of help, with no full stop, and not {help:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_a_neutral_window_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["tint with theme", "tint", "neutral", "sidebar", "window surfaces"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Tint bars"), "{query:?}: {found:?}");
    }
}
