//! Settings, Terminal, `Terminal font`: the row `Stroke weight`, the one row of how thick the strokes of the text are (his A1163d, "the same thing twice": a row of the weight, one of thicker text and one of
//! thinner text said it three times). Three words, Thinner, Normal and Thicker (`font.stroke_weight`). A press picks that word and nothing else, what the file then says is how a pane is drawn
//! (`termfont::Look::of`), a file that still says the older `weight`, `thicken` or `thin` is shown as the word it comes to, and the search finds the one row by what a person who wants thinner or heavier
//! strokes would type.

use super::cursor_rows::into_view;
use super::*;
use crate::config::StrokeWeight;

#[gpui_kit::test]
fn a_press_picks_the_word_and_the_file_it_writes_draws_the_text_as_the_word_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["font-stroke-weight-thinner", "font-stroke-weight-normal", "font-stroke-weight-thicker", "settings-row-stroke-weight"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("stroke")).collect::<Vec<_>>());
    }
    // The three choices stand in one row, inside the card.
    let body = boxes.at("settings-body");
    let steps = into_view(cx, handle, &view, "font-stroke-weight-normal");
    let same_row = ["thinner", "normal", "thicker"].map(|name| steps.at(&format!("font-stroke-weight-{name}")).y);
    assert!(same_row.iter().all(|y| (*y - same_row[0]).abs() < 0.5), "the three stand in one row: {same_row:?}");
    let ends = ["font-stroke-weight-thinner", "font-stroke-weight-thicker"].map(|name| steps.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    let usual = crate::termfont::Look::of(&Config::default().font, &[]);
    for (name, how) in [("font-stroke-weight-thinner", StrokeWeight::Thinner), ("font-stroke-weight-thicker", StrokeWeight::Thicker), ("font-stroke-weight-normal", StrokeWeight::Normal)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::StrokeWeight(how)), "a press on {name}");
        // What the file says after the press, read back as the window reads it, and how a pane is then drawn.
        let written = crate::config_edit::apply("", &Pick::StrokeWeight(how).changes()).unwrap();
        let font = Config::parse(&written).unwrap().font;
        assert_eq!(font.stroke_weight, Some(how), "{written}");
        let look = crate::termfont::Look::of(&font, &[]);
        assert_eq!(look.weight.number() < usual.weight.number(), how == StrokeWeight::Thinner, "{how:?}: a pane is drawn lighter than it was only when the word says so");
        assert_eq!(look.thicken != usual.thicken, how == StrokeWeight::Thicker, "{how:?}: a pane has a second stroke only when the word says so");
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_three_rows_that_said_it_are_gone_and_the_one_stands_under_the_font_style(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let boxes = drawn(cx, handle);
    let older: Vec<_> = boxes.0.keys().filter(|name| name.starts_with("font-weight") || name.starts_with("font-thicken") || name.starts_with("font-thin") || name.starts_with("font-force")).collect();
    assert!(older.is_empty(), "no control of the older three keys is on the page: {older:?}");
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let titles: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    for gone in ["Weight", "Thicker text", "Thinner text", "Force bold and italic styles"] {
        assert!(!titles.contains(&gone), "{gone} is not a row of the page any more: {titles:?}");
    }
    let at = |title: &str| titles.iter().position(|found| *found == title).unwrap_or_else(|| panic!("{title} is a row of the page"));
    // MENDED to the new fact (his A1163d, the criticism of the pack, rule 8): the one row stands under `Font style`, the face that it goes on top of, in the card `Spacing and weight`.
    assert_eq!(at("Stroke weight"), at("Font style") + 1, "the one row is under the face it goes on top of");
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has_or_the_older_keys_come_to(cx: &mut TestAppContext) {
    for (text, word) in [
        ("", "normal"),
        ("[font]\nstroke_weight = \"thinner\"\n", "thinner"),
        ("[font]\nstroke_weight = \"thicker\"\n", "thicker"),
        ("[font]\nthin = \"light\"\n", "thinner"),
        ("[font]\nthin = \"strong\"\n", "thinner"),
        ("[font]\nthicken = \"light\"\n", "thicker"),
        ("[font]\nthicken = \"strong\"\n", "thicker"),
        ("[font]\nweight = \"light\"\n", "thinner"),
        ("[font]\nweight = \"medium\"\n", "thicker"),
        ("[font]\nweight = 350\n", "thinner"),
        ("[font]\nweight = 700\n", "thicker"),
        // The older keys that push both ways come to nothing, and a word that is said is the whole word.
        ("[font]\nweight = \"medium\"\nthin = \"light\"\n", "normal"),
        ("[font]\nstroke_weight = \"thicker\"\nthin = \"strong\"\nweight = \"light\"\n", "thicker"),
        ("[font]\nstroke_weight = \"normal\"\nthicken = \"strong\"\n", "normal"),
    ] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("stroke weight {word}")), "{text:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_one_row_by_what_a_person_who_wants_thinner_or_heavier_strokes_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["stroke weight", "thinner", "thicker", "thin strokes", "font weight", "smoothing", "font-thin", "font-thicken", "antialiasing", "embolden"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == "Stroke weight"), "searching for {query:?} finds the row on Terminal: {hits:?}");
        for old in ["Weight", "Thicker text", "Thinner text"] {
            assert!(!hits.iter().any(|(_, found, ..)| *found == old), "searching for {query:?} does not find a row that is gone ({old}): {hits:?}");
        }
    }
}
