//! The two rows for the extended palette (`extended_palette`, build118 t3, and `extended_palette_dark` and `extended_palette_light`, b3499): each a switch that
//! is on until the file or a press says off (MENDED to the new fact when the default was turned on: it was off until one said on), a file that says only `extended_palette` shows both as it says, the line `describe` says for a script, a press that writes the key of its own
//! family and nothing else, and a search that finds both by the words a person has for them. MENDED to the new fact (b5001, his A1119): the rows stand on the Appearance page, each in the card of
//! its mode's strip under the looks (`theme_pair.rs`), where they stood on the Terminal page.

use super::cursor_rows::into_view;
use super::*;

/// The switch and the title of each row, dark first.
const ROWS: [(&str, &str); 2] = [("extended-palette-dark", "settings-row-extended-palette-in-dark-themes"), ("extended-palette-light", "settings-row-extended-palette-in-light-themes")];

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_each_family_in_the_card_of_its_mode_and_a_press_turns_that_one_on_and_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light on"), "both are on until one is turned off: {line}");
    let boxes = drawn(cx, handle);
    for (switch, title) in ROWS {
        for name in [switch, title] {
            assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("palette")).collect::<Vec<_>>());
        }
    }
    // Each stands in the card of its own mode, under that mode's strip, and not in the card of the other.
    for (mode, (_, title)) in ["dark", "light"].into_iter().zip(ROWS) {
        let (card, strip, row) = (boxes.at(&format!("theme-modes-card-{mode}")), boxes.at(&format!("theme-carousel-{mode}")), boxes.at(title));
        assert!(row.y >= strip.bottom() - 1.0, "{mode}: the row {row:?} stands under the strip {strip:?}");
        assert!(row.x >= card.x - 1.0 && row.right() <= card.right() + 1.0 && row.bottom() <= card.bottom() + 1.0, "{mode}: the row {row:?} is inside the card {card:?} of its mode");
    }
    into_view(cx, handle, &view, "extended-palette-dark");
    click(cx, handle, "extended-palette-dark");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteDark(false)], "a press on the switch of a row that is on turns it off, and writes the key of its own family and nothing else");
    into_view(cx, handle, &view, "extended-palette-light");
    click(cx, handle, "extended-palette-light");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteDark(false), Pick::ExtendedPaletteLight(false)]);
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let off = Config::parse("[terminal]\nextended_palette = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &off);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark off light off"), "the old key is the word of both rows, and a saved off stays off: {line}");
    into_view(cx, handle, &view, "extended-palette-light");
    click(cx, handle, "extended-palette-light");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPaletteLight(true)], "and a press on one of them turns that family on");
}

#[gpui_kit::test]
fn a_family_that_the_file_says_is_shown_as_it_says_whatever_the_old_key_says(cx: &mut TestAppContext) {
    let both = Config::parse("[terminal]\nextended_palette = true\nextended_palette_light = false\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &both);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "{line}");
    drop(_guard);
    let alone = Config::parse("[terminal]\nextended_palette = false\nextended_palette_dark = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &alone);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "{line}");
}

#[gpui_kit::test]
fn a_search_for_the_256_colours_finds_both_rows_on_the_appearance_page_and_goes_to_the_block(cx: &mut TestAppContext) {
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
            assert!(hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == title), "searching for {query:?} finds {title:?} on Appearance: {hits:?}");
            assert!(!hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "and no longer on Terminal, where the row is not: {hits:?}");
        }
    }
}
