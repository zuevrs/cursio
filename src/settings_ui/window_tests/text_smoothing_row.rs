//! Settings, Appearance: the row `Text smoothing` after `Text contrast` on a Mac (`font_smoothing`; b2899). Two choices, System and Thinner; a press picks that one and writes nothing else; the readout says
//! it; one line says it applies from the next start; and the search finds the row by what a person who finds the text too bold would type. Another system has no such row.

use super::keyboard_page::touch;
use super::*;

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
}

#[gpui_kit::test]
fn the_row_is_a_macs_only_and_stands_after_text_contrast(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = titles(cx, handle, &view);
    let contrast = rows.iter().position(|title| *title == "Text contrast").expect("the page has Text contrast");
    assert_eq!(rows.contains(&"Text smoothing"), cfg!(target_os = "macos"), "{rows:?}");
    if cfg!(target_os = "macos") {
        assert_eq!(rows[contrast + 1], "Text smoothing", "{rows:?}");
    }
}

#[gpui_kit::test]
fn a_press_picks_that_one_and_nothing_else_and_the_readout_says_it(cx: &mut TestAppContext) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let said_now = said(cx, &view);
    assert!(said_now.contains("text smoothing: system"), "{said_now}");
    assert!(said_now.contains("text contrast: normal"), "the other rows of the look say what they said: {said_now}");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "text-smoothing-thinner");
    touch(cx, handle, &view, "text-smoothing-system");
    assert_eq!(*picked.borrow(), [Pick::FontSmoothing(config::FontSmoothing::Antialiased), Pick::FontSmoothing(config::FontSmoothing::System)]);
    let config = Config { font_smoothing: config::FontSmoothing::Antialiased, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    let said_now = said(cx, &view);
    assert!(said_now.contains("text smoothing: antialiased"), "{said_now}");
}

#[gpui_kit::test]
fn the_row_says_in_one_line_when_it_applies(cx: &mut TestAppContext) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items.iter().find_map(|item| if let Item::Row(row) = item && row.title == "Text smoothing" { Some(row) } else { None }).expect("the row is on the page");
    let help = row.detail.as_ref().map(|detail| detail.0.to_string()).unwrap_or_default();
    assert!(help.contains("next start") && help.chars().count() <= 72 && !help.contains('\n') && !help.ends_with('.'), "one line of help that says when it applies, and not {help:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_finds_the_text_too_bold_would_type(cx: &mut TestAppContext) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["text smoothing", "smoothing", "antialiased", "bolder", "heavy"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Text smoothing"), "{query:?}: {found:?}");
    }
}
