//! The two font rows that change how a glyph sits in its cell: a row for the cell width, with arrows that move it five per cent at a time and stop
//! at the ends of what a cell may be, and a row for the stroke weight (his A1163d: it stands for the three rows of the weight, thicker text and thinner text) with three choices, a sentence
//! that says what it does, a press that picks its key, and a search that finds both.

use super::cursor_rows::into_view;
use super::*;
use crate::config::{CellWidth, StrokeWeight};

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_cell_width_and_one_for_the_stroke_weight_and_a_press_picks_each_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in [
        "font-cell-width-down",
        "font-cell-width-up",
        "font-stroke-weight-thinner",
        "font-stroke-weight-normal",
        "font-stroke-weight-thicker",
        "settings-row-cell-width",
        "settings-row-stroke-weight",
    ] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("font")).collect::<Vec<_>>());
    }
    // The three choices stand in one row, inside the card.
    let body = boxes.at("settings-body");
    let steps = into_view(cx, handle, &view, "font-stroke-weight-normal");
    let same_row = ["thinner", "normal", "thicker"].map(|name| steps.at(&format!("font-stroke-weight-{name}")).y);
    assert!(same_row.iter().all(|y| (*y - same_row[0]).abs() < 0.5), "the three stand in one row: {same_row:?}");
    let ends = ["font-stroke-weight-thinner", "font-stroke-weight-thicker"].map(|name| steps.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    let presses = [
        ("font-cell-width-up", Pick::FontCellWidth(CellWidth::Percent(105.0))),
        ("font-cell-width-down", Pick::FontCellWidth(CellWidth::Percent(95.0))),
        ("font-stroke-weight-thicker", Pick::StrokeWeight(StrokeWeight::Thicker)),
        ("font-stroke-weight-thinner", Pick::StrokeWeight(StrokeWeight::Thinner)),
        ("font-stroke-weight-normal", Pick::StrokeWeight(StrokeWeight::Normal)),
    ];
    for (name, pick) in &presses {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(pick), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), presses.len(), "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_arrows_of_the_width_stop_at_the_ends_and_a_width_in_points_is_shown_as_the_share_it_comes_to(cx: &mut TestAppContext) {
    // At the widest the up arrow does nothing, at the narrowest the down arrow does not, and each walks on to the end by multiples of five.
    for (written, up, down) in [
        ("\"130%\"", None, Some(125.0)),
        ("\"80%\"", Some(85.0), None),
        ("\"100%\"", Some(105.0), Some(95.0)),
        ("\"93%\"", Some(95.0), Some(90.0)),
        ("\"128%\"", Some(130.0), Some(125.0)),
        ("\"84%\"", Some(85.0), Some(80.0)),
    ] {
        let config = Config::parse(&format!("[font]\ncell_width = {written}\n")).unwrap();
        let (guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        for (name, want) in [("font-cell-width-up", up), ("font-cell-width-down", down)] {
            into_view(cx, handle, &view, name);
            let before = picked.borrow().len();
            click(cx, handle, name);
            let got = picked.borrow().get(before).cloned();
            assert_eq!(got, want.map(|share| Pick::FontCellWidth(CellWidth::Percent(share))), "{name} at {written}");
        }
        drop(guard);
    }
    // 13 pt text has an advance of about 7.8 points: 2 points more is 126 per cent, which is what the row says, and a press goes to 130.
    let config = Config::parse("[font]\nsize = 13\ncell_width = \"+2pt\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("cell: width +2pt (126%), stroke weight normal"), "{line}");
    into_view(cx, handle, &view, "font-cell-width-up");
    click(cx, handle, "font-cell-width-up");
    assert_eq!(*picked.borrow(), [Pick::FontCellWidth(CellWidth::Percent(130.0))]);
}

#[gpui_kit::test]
fn the_window_says_what_the_two_rows_are_set_to_and_the_sentences_are_in_the_words_of_the_page(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("cell: width 100% (100%), stroke weight normal"), "{}", said(cx, &view));
    drop(guard);
    // A file that still says the older `thicken` is read as it always was, and the one row shows the word that it comes to.
    let config = Config::parse("[font]\ncell_width = \"110%\"\nthicken = \"strong\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &config);
    assert!(said(cx, &view).contains("cell: width 110% (110%), stroke weight thicker"), "{}", said(cx, &view));
    use super::super::terminal_page::{CELL_WIDTH, STROKE_WEIGHT};
    for sentence in [CELL_WIDTH.0, STROKE_WEIGHT.0] {
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
    }
    assert!(CELL_WIDTH.0.contains("100%") && CELL_WIDTH.0.contains("middle of its cell"), "{}", CELL_WIDTH.0);
    assert!(STROKE_WEIGHT.0.contains("lighter") && STROKE_WEIGHT.0.contains("stroke"), "{}", STROKE_WEIGHT.0);
}

#[gpui_kit::test]
fn a_search_for_the_width_of_a_character_or_for_thicker_text_finds_the_two_rows(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1163d): the words of the row `Thicker text` are the words of `Stroke weight`, the one row of how thick the strokes are.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [
        ("cell width", "Cell width"),
        ("letter spacing", "Cell width"),
        ("adjust-cell-width", "Cell width"),
        ("thicker text", "Stroke weight"),
        ("embolden", "Stroke weight"),
        ("font-thicken", "Stroke weight"),
        ("thinner", "Stroke weight"),
        ("font-thin", "Stroke weight"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
    }
}
