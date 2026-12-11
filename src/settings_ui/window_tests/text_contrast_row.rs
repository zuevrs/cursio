//! Settings, Appearance: the row `Text contrast` at the end of the look's rows, before the import (`text_contrast`; b2025). Two choices, Normal and Higher; a press picks that
//! step and writes nothing else; the readout says it; and the search finds the row by what a person with weak eyes would type.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn a_press_picks_that_step_and_nothing_else_and_the_readout_says_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let said_now = said(cx, &view);
    assert!(said_now.contains("text contrast: normal"), "{said_now}");
    assert!(said_now.contains("pane style: comfortable"), "the other rows of the look say what they said: {said_now}");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "text-contrast-higher");
    touch(cx, handle, &view, "text-contrast-normal");
    assert_eq!(*picked.borrow(), [Pick::TextContrast(config::TextContrast::Higher), Pick::TextContrast(config::TextContrast::Normal)]);
    let config = Config { text_contrast: config::TextContrast::Higher, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    let said_now = said(cx, &view);
    assert!(said_now.contains("text contrast: higher"), "{said_now}");
}

#[gpui_kit::test]
fn the_row_says_in_one_short_line_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items.iter().find_map(|item| if let Item::Row(row) = item && row.title == "Text contrast" { Some(row) } else { None }).expect("the row is on the page");
    let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
    assert!(!help.is_empty() && help.chars().count() <= 42 && !help.contains('\n') && !help.ends_with('.'), "one short line of help, with no full stop, and not {help:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_with_weak_eyes_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["text contrast", "contrast", "legible", "brighter", "low vision"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Text contrast"), "{query:?}: {found:?}");
    }
}
