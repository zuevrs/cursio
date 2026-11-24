//! Settings, Terminal, `Spacing and weight`: the row `Thinner text` right after `Thicker text`: three choices, Off, Light and Strong (`font.thin`). A press picks that word and writes nothing else, what the file
//! then says is the weight that a pane is drawn at (`termfont::Look::of`), the readout says the word, and the search finds the row by what a person who wants thinner strokes would type.

use super::cursor_rows::into_view;
use super::*;
use crate::config::Thin;

#[gpui_kit::test]
fn a_press_picks_the_word_and_the_file_it_writes_draws_the_text_lighter_than_its_weight_by_the_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["font-thin-off", "font-thin-light", "font-thin-strong", "settings-row-thinner-text"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("thin")).collect::<Vec<_>>());
    }
    // The three choices stand in one row, inside the card.
    let body = boxes.at("settings-body");
    let steps = into_view(cx, handle, &view, "font-thin-light");
    let same_row = ["off", "light", "strong"].map(|name| steps.at(&format!("font-thin-{name}")).y);
    assert!(same_row.iter().all(|y| (*y - same_row[0]).abs() < 0.5), "the three stand in one row: {same_row:?}");
    let ends = ["font-thin-off", "font-thin-strong"].map(|name| steps.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    let plain = crate::termfont::Look::of(&Config::default().font, &[]).weight.number();
    for (name, how) in [("font-thin-light", Thin::Light), ("font-thin-strong", Thin::Strong), ("font-thin-off", Thin::Off)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::FontThin(how)), "a press on {name}");
        // What the file says after the press, read back as the window reads it, and the weight that a pane is then drawn at.
        let written = crate::config_edit::apply("", &Pick::FontThin(how).changes()).unwrap();
        let font = Config::parse(&written).unwrap().font;
        assert_eq!(font.thin, how, "{written}");
        let drawn_at = crate::termfont::Look::of(&font, &[]).weight.number();
        assert_eq!(drawn_at < plain, how != Thin::Off, "{how:?}: a pane is drawn lighter than it was only when the word says so ({drawn_at} and {plain})");
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has(cx: &mut TestAppContext) {
    for (text, word) in [("", "off"), ("[font]\nthin = \"light\"\n", "light"), ("[font]\nthin = \"strong\"\n", "strong")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("thinner text: {word}\n")), "{text:?}: {}", said(cx, &view));
        // The row beside it says what it said.
        assert!(said(cx, &view).contains("thicker text off"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_row_stands_right_after_thicker_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Terminal, window, cx))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    assert_eq!(at("Thinner text"), at("Thicker text") + 1, "the row is the next one after its other way");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_thinner_strokes_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["thinner text", "thin strokes", "smoothing", "font-thin", "antialiasing"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == "Thinner text"), "searching for {query:?} finds the row on Terminal: {hits:?}");
    }
}
