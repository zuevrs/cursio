//! Settings, Terminal, `Spacing and weight`: the row `Bold and italic` after `Cell width`: three words, Font’s own, Drawn by hand and Regular only (`font.bold_italic`: both, drawn, neither). His A1163d: a
//! row of the faces and a switch `Force bold and italic styles` said one thing twice, so the switch is gone and its word is the middle one. A press picks that word and takes the older switch out of the
//! file, what the file then says is the faces that a pane draws a program's bold and italic text in (`termfont::Look::of`), the readout says the word, and the search finds the one row by what a person
//! who does not want slanted or heavy letters, or who sees a bold that is not bold, would type.

use super::cursor_rows::into_view;
use super::*;
use crate::font_cells::BoldItalic;

/// What a press on each word of the row names, in the order of the row.
const WORDS: [(&str, BoldItalic); 3] =
    [("font-bold-italic-font-s-own", BoldItalic::Both), ("font-bold-italic-drawn-by-hand", BoldItalic::Drawn), ("font-bold-italic-regular-only", BoldItalic::Neither)];

#[gpui_kit::test]
fn a_press_picks_the_word_and_the_file_it_writes_gives_a_pane_the_faces_the_word_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, WORDS[0].0);
    for name in ["settings-row-bold-and-italic", WORDS[0].0, WORDS[1].0, WORDS[2].0] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("bold")).collect::<Vec<_>>());
    }
    // The three words stand in one row, inside the card.
    let body = boxes.at("settings-body");
    let same_row = WORDS.map(|(name, _)| boxes.at(name).y);
    assert!(same_row.iter().all(|y| (*y - same_row[0]).abs() < 0.5), "the three stand in one row: {same_row:?}");
    let ends = [WORDS[0].0, WORDS[2].0].map(|name| boxes.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    for (name, how) in [WORDS[2], WORDS[1], WORDS[0]] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::FontBoldItalic(how)), "a press on {name}");
        // What the file says after the press, read back as the window reads it (from a file that still has the older switch on), and the faces that a pane is then drawn in.
        let written = crate::config_edit::apply("[font]\nforce_styles = true\n", &Pick::FontBoldItalic(how).changes()).unwrap();
        let font = Config::parse(&written).unwrap().font;
        assert_eq!(font.bold_italic, how, "{written}");
        assert!(!written.contains("force_styles"), "the older switch is taken out of the file: {written}");
        let look = crate::termfont::Look::of(&font, &[]);
        assert_eq!((look.draws_bold, look.draws_italic), (how.bold(), how.italic()), "{how:?}");
        assert_eq!(look.force_styles, how == BoldItalic::Drawn, "{how:?}: the faces are made by hand only for the word that says so");
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_switch_of_forcing_is_gone_and_the_row_stands_after_the_cell_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(
        !boxes.0.keys().any(|name| name.starts_with("font-force") || name.starts_with("settings-row-force-bold")),
        "no control of forcing is on the page: {:?}",
        boxes.0.keys().filter(|name| name.contains("force")).collect::<Vec<_>>()
    );
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let titles: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    assert!(!titles.contains(&"Force bold and italic styles"), "{titles:?}");
    let at = |title: &str| titles.iter().position(|found| *found == title).unwrap_or_else(|| panic!("{title} is a row of the page"));
    assert_eq!(at("Bold and italic"), at("Cell width") + 1, "the row is the next one after the cell's width");
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has_or_the_older_switch_comes_to(cx: &mut TestAppContext) {
    for (text, word) in [
        ("", "both"),
        ("[font]\nbold_italic = \"drawn\"\n", "drawn"),
        ("[font]\nforce_styles = true\n", "drawn"),
        ("[font]\nforce_styles = false\n", "both"),
        ("[font]\nbold_italic = \"both\"\nforce_styles = true\n", "drawn"),
        ("[font]\nbold_italic = \"neither\"\n", "neither"),
        ("[font]\nbold_italic = \"neither\"\nforce_styles = true\n", "neither"),
        // A word of one face has no word in the row; the readout says it as the file does.
        ("[font]\nbold_italic = \"bold\"\n", "bold"),
        ("[font]\nbold_italic = \"italic\"\n", "italic"),
    ] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("bold and italic: {word}\n")), "{text:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_one_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["bold and italic", "italic", "bold face", "font-bold-italic", "oblique", "force bold", "faux italic", "synthesize styles", "fake bold", "font-force-styles"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == "Bold and italic"), "searching for {query:?} finds the row on Terminal: {hits:?}");
        assert!(!hits.iter().any(|(_, found, ..)| *found == "Force bold and italic styles"), "searching for {query:?} does not find a row that is gone: {hits:?}");
    }
}
