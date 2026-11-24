//! The two rows for the extended palette on the Terminal page (`extended_palette`, build118 t3, and `extended_palette_dark` and `extended_palette_light`, b3499): each a switch that
//! is off until the file or a press says on, a file that says only `extended_palette` shows both on, the line `describe` says for a script, a press that writes the key of its own
//! family and nothing else, and a search that finds both by the words a person has for them.

use super::cursor_rows::into_view;
use super::*;

/// The switch and the title of each row, dark first.
const ROWS: [(&str, &str); 2] = [("extended-palette-dark", "settings-row-extended-palette-in-dark-themes"), ("extended-palette-light", "settings-row-extended-palette-in-light-themes")];

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_each_family_and_a_press_turns_that_one_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark off light off"), "both are off until one is turned on: {line}");
    let boxes = drawn(cx, handle);
    for (switch, title) in ROWS {
        for name in [switch, title] {
            assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("palette")).collect::<Vec<_>>());
        }
    }
    into_view(cx, handle, &view, "extended-palette-dark");
    click(cx, handle, "extended-palette-dark");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteDark(true)], "a press on the switch of a row that is off turns it on, and writes the key of its own family and nothing else");
    into_view(cx, handle, &view, "extended-palette-light");
    click(cx, handle, "extended-palette-light");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteDark(true), Pick::ExtendedPaletteLight(true)]);
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let on = Config::parse("[terminal]\nextended_palette = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &on);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light on"), "the old key is the word of both rows: {line}");
    into_view(cx, handle, &view, "extended-palette-light");
    click(cx, handle, "extended-palette-light");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteLight(false)], "and a press on one of them turns that family off");
}

#[gpui_kit::test]
fn a_family_that_the_file_says_is_shown_as_it_says_whatever_the_old_key_says(cx: &mut TestAppContext) {
    let both = Config::parse("[terminal]\nextended_palette = true\nextended_palette_light = false\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &both);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "{line}");
    drop(_guard);
    let alone = Config::parse("[terminal]\nextended_palette_dark = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &alone);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "{line}");
}

#[gpui_kit::test]
fn a_search_for_the_256_colours_finds_both_rows_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["extended palette", "256 colours", "colour cube", "palette generate", "ansi ramp"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        for title in ["Extended palette in dark themes", "Extended palette in light themes"] {
            assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
        }
    }
}
