//! Settings, Terminal, `Terminal font`: the row `Bold and italic` after `Thinner text`: four choices, Both, Bold only, Italic only and Neither (`font.bold_italic`). A press picks that word and
//! writes nothing else, what the file then says is the faces that a pane draws a program's bold and italic text in (`termfont::Look::of`), the readout says the word, the row stands after
//! `Thinner text`, and the search finds the row by what a person who does not want slanted or heavy letters would type.

use super::cursor_rows::into_view;
use super::select::choose;
use super::*;
use crate::font_cells::BoldItalic;

#[gpui_kit::test]
fn a_choice_picks_the_word_and_the_file_it_writes_gives_a_pane_the_faces_the_word_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "select-font-bold-italic");
    for name in ["select-font-bold-italic", "settings-row-bold-and-italic"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("bold")).collect::<Vec<_>>());
    }
    click(cx, handle, "select-font-bold-italic");
    let list = drawn(cx, handle);
    for name in ["font-bold-italic-both", "font-bold-italic-bold-only", "font-bold-italic-italic-only", "font-bold-italic-neither"] {
        assert!(list.has(name), "{name} is in the list: {:?}", list.0.keys().filter(|name| name.starts_with("font-bold-italic")).collect::<Vec<_>>());
    }
    for (turn, (name, how)) in [
        ("font-bold-italic-bold-only", BoldItalic::Bold),
        ("font-bold-italic-italic-only", BoldItalic::Italic),
        ("font-bold-italic-neither", BoldItalic::Neither),
        ("font-bold-italic-both", BoldItalic::Both),
    ]
    .into_iter()
    .enumerate()
    {
        // The list that was opened above to look at its rows is still open for the first press; a press on a row puts it away, and the others open it again.
        if turn == 0 {
            click(cx, handle, name);
        } else {
            into_view(cx, handle, &view, "select-font-bold-italic");
            choose(cx, handle, "select-font-bold-italic", name);
        }
        assert_eq!(picked.borrow().last(), Some(&Pick::FontBoldItalic(how)), "a press on {name}");
        // What the file says after the press, read back as the window reads it, and the faces that a pane is then drawn in.
        let written = crate::config_edit::apply("", &Pick::FontBoldItalic(how).changes()).unwrap();
        let font = Config::parse(&written).unwrap().font;
        assert_eq!(font.bold_italic, how, "{written}");
        let look = crate::termfont::Look::of(&font, &[]);
        assert_eq!((look.draws_bold, look.draws_italic), (how.bold(), how.italic()), "{how:?}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has(cx: &mut TestAppContext) {
    for (text, word) in [("", "both"), ("[font]\nbold_italic = \"bold\"\n", "bold"), ("[font]\nbold_italic = \"italic\"\n", "italic"), ("[font]\nbold_italic = \"neither\"\n", "neither")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("bold and italic: {word}\n")), "{text:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_row_stands_right_after_thinner_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Terminal, window, cx))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    assert_eq!(at("Bold and italic"), at("Thinner text") + 1, "the row is the next one after the weight's other rows");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["bold and italic", "italic", "bold face", "font-bold-italic", "oblique"] {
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
    }
}
