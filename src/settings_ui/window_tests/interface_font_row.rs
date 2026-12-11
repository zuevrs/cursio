//! Settings, Appearance, `Interface font`: the row after `Compact layout` in the card of the size and the text (`ui_font`). A list of families that has the system's own first and the one that the file names ticked, though no
//! scan of this machine found it; a choice picks that family, and the file it writes names it (the system's own is the empty one); the readout says it; and the search finds the row by what a person who wants
//! another font for the window would type.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn the_row_stands_after_compact_layout_and_never_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    // MENDED to the new fact (the calm Appearance page, rule 8): `Compact layout` ends the first card and the row is one of those behind `More`, so it is no longer the next one; the pin of the row that
    // comes right after, in the card with `Interface size`, is deleted (a pin of look) and it is held that the row comes after `Compact layout`.
    assert!(at("Interface font") > at("Compact layout"), "the row is after Compact layout");
    assert!(at("Interface font") > 2, "it is not one of the first rows of the page");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-interface-font"), "the row has a probe name; what is: {:?}", boxes.0.keys().filter(|name| name.contains("font")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_list_has_the_systems_own_first_and_the_family_the_file_names_ticked_and_a_choice_picks_that_family(cx: &mut TestAppContext) {
    let named = Config::parse("ui_font = \"Window Stand-in Sans\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &named);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-interface-font");
    touch(cx, handle, &view, "select-interface-font");
    let boxes = drawn(cx, handle);
    let rows: Vec<String> = boxes.0.keys().filter(|name| name.starts_with("interface-font-") && !name.ends_with("-lead")).cloned().collect();
    assert!(rows.iter().any(|name| name == "interface-font-system"), "the system's own is a row of the list: {rows:?}");
    assert!(rows.iter().any(|name| name == "interface-font-window-stand-in-sans"), "the family the file names is a row though no scan of the system found it: {rows:?}");
    assert!(boxes.has("select-interface-font-tick"), "and it is the one that is ticked");
    // The system's own: no family named, which is the empty one.
    click(cx, handle, "interface-font-system");
    assert_eq!(picked.borrow().last(), Some(&Pick::UiFont(String::new())), "the system's own is the empty family");
    let written = crate::config_edit::apply("ui_font = \"Window Stand-in Sans\"\n", &Pick::UiFont(String::new()).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().ui_font, "", "{written}");
    // The one the file names: a pick of it is that family, and the file it writes names it.
    touch(cx, handle, &view, "select-interface-font");
    drawn(cx, handle);
    click(cx, handle, "interface-font-window-stand-in-sans");
    let Some(Pick::UiFont(family)) = picked.borrow().last().cloned() else { panic!("a press on the family picks it, and picked {:?}", picked.borrow().last()) };
    assert_eq!(family, "Window Stand-in Sans");
    let written = crate::config_edit::apply("", &Pick::UiFont(family.clone()).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().ui_font, family, "{written}");
    assert_eq!(picked.borrow().len(), 2, "one pick for each choice: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_family_the_file_has_or_the_system(cx: &mut TestAppContext) {
    for (text, family) in [("", "system"), ("ui_font = \"Window Stand-in Sans\"\n", "Window Stand-in Sans"), ("ui_font = \"   \"\n", "system")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("interface font: {family}\n")), "{text:?}: {}", said(cx, &view));
        // The rows beside it say what they said.
        assert!(said(cx, &view).contains("pane style: comfortable"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_another_font_for_the_window_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["interface font", "window font", "ui font", "typeface", "menus font"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Appearance && *found == "Interface font"), "searching for {query:?} finds the row on Appearance: {hits:?}");
    }
}
