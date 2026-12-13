//! The row for the extended palette on the Appearance page (`extended_palette`, build118 t3, and `extended_palette_dark` and `extended_palette_light`, b3499): ONE switch for the looks of both modes
//! that writes both family keys, on until the file or a press says off (MENDED to the new fact when the default was turned on: it was off until one said on), shown on only where both families have it, with
//! the line `describe` says for a script, and a search that finds it by the words a person has for it and by the titles of the two rows it was made from. MENDED to the new fact (the one row, his A1394): the
//! two rows stood each in the card of its mode's strip (b5001); one row stands after the block of the looks and a press writes both keys.

use super::agent_list::found;
use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_appearance_page_has_one_row_for_both_families_and_a_press_writes_both_keys(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light on"), "both are on until one is turned off: {line}");
    let boxes = into_view(cx, handle, &view, "extended-palette");
    for name in ["extended-palette", "settings-row-extended-palette"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("palette")).collect::<Vec<_>>());
    }
    for gone in ["extended-palette-dark", "extended-palette-light"] {
        assert!(!boxes.has(gone), "{gone}: the page has one switch for the palette, not one for each family");
    }
    click(cx, handle, "extended-palette");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPalettes(false)], "a press on a row that is on turns it off, for both families");
    // What the press writes, read back as the window reads the file: both keys, and what the file had is as it was.
    for on in [false, true] {
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::ExtendedPalettes(on).changes()).unwrap();
        let config = Config::parse(&written).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        assert_eq!((config.terminal.extended_palette_for(true), config.terminal.extended_palette_for(false)), (on, on), "{written}");
    }
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let off = Config::parse("[terminal]\nextended_palette = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &off);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark off light off"), "the old key is the word of both families, and a saved off stays off: {line}");
    into_view(cx, handle, &view, "extended-palette");
    click(cx, handle, "extended-palette");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPalettes(true)], "and a press on it turns both on");
}

#[gpui_kit::test]
fn a_file_that_has_only_one_family_on_shows_the_row_off_and_a_press_turns_both_on(cx: &mut TestAppContext) {
    let both = Config::parse("[terminal]\nextended_palette = true\nextended_palette_light = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &both);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "what the file says of each family is read as it says: {line}");
    into_view(cx, handle, &view, "extended-palette");
    click(cx, handle, "extended-palette");
    assert_eq!(*picked.borrow(), [Pick::ExtendedPalettes(true)], "the row is on only where both are, so a press turns both on");
    drop(_guard);
    let alone = Config::parse("[terminal]\nextended_palette = false\nextended_palette_dark = true\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &alone);
    let line = said(cx, &view);
    assert!(line.contains("extended palette dark on light off"), "{line}");
}

#[gpui_kit::test]
fn a_search_finds_the_row_by_what_a_person_has_for_it_and_by_the_titles_of_the_two_it_was_made_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["extended palette", "256 colours", "colour cube", "palette generate", "ansi ramp", "extended light palette", "extended dark palette"] {
        let hits = found(cx, handle, &view, query);
        assert!(hits.iter().any(|hit| hit == "appearance/Extended palette"), "searching for {query:?} finds the row on Appearance: {hits:?}");
        // The Terminal page has the row that forces the theme's palette, which these words find too: what is not there is a row of the extended palette.
        assert!(!hits.iter().any(|hit| hit.starts_with("terminal/") && hit.to_lowercase().contains("extended")), "and not on Terminal, where the row is not: {hits:?}");
    }
}
