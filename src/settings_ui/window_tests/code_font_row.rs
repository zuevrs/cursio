//! Settings, Terminal, `Code, diffs and previews`: the rows `Code font` and `Code size`, a card of their own under the font (`font.code_family`, `font.code_size`). A choice from the list of families and a press on the arrows of the size
//! each pick one key and write nothing else; what the file then says is the family and the size that code is set at (`FontConfig::code_mono`, `code_share`); the readout says both, and the search finds the rows by what a person who
//! wants another font for code, or a larger one, would type.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn a_press_on_the_arrows_of_the_size_picks_a_larger_or_a_smaller_share_and_the_file_it_writes_sets_code_by_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["settings-row-code-font", "settings-row-code-size", "select-code-font"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("code")).collect::<Vec<_>>());
    }
    let usual = Config::default().font.code_share();
    for (name, larger) in [("code-size-up", true), ("code-size-down", false)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        let Some(Pick::FontCodeSize(percent)) = picked.borrow().last().cloned() else { panic!("a press on {name} picks a size, and picked {:?}", picked.borrow().last()) };
        assert_eq!(percent > 100.0, larger, "{name}: the share goes {}", if larger { "up" } else { "down" });
        // What the file says after the press, read back as the window reads it: code is set larger or smaller than it was, and nothing else of the font moved.
        let written = crate::config_edit::apply("", &Pick::FontCodeSize(percent).changes()).unwrap();
        let font = Config::parse(&written).unwrap().font;
        assert_eq!(font.code_share() > usual, larger, "{written}");
        assert_eq!((font.size, font.thin, font.code_mono().to_string()), (Config::default().font.size, Config::default().font.thin, Config::default().font.family), "{written}");
    }
    assert_eq!(picked.borrow().len(), 2, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_list_of_families_has_the_panes_own_first_and_the_one_the_file_names_ticked_and_a_choice_picks_that_family(cx: &mut TestAppContext) {
    let named = Config::parse("[font]\ncode_family = \"Code Stand-in Mono\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &named);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-code-font");
    touch(cx, handle, &view, "select-code-font");
    let boxes = drawn(cx, handle);
    let rows: Vec<String> = boxes.0.keys().filter(|name| name.starts_with("code-font-") && !name.ends_with("-lead")).cloned().collect();
    assert!(rows.iter().any(|name| name == "code-font-same-as-the-panes"), "the words that say the panes' own are a row of the list: {rows:?}");
    assert!(rows.iter().any(|name| name == "code-font-code-stand-in-mono"), "the family the file names is a row though no scan of the system found it: {rows:?}");
    assert!(boxes.has("select-code-font-tick"), "and it is the one that is ticked");
    // A choice of the panes' own: no family of its own.
    click(cx, handle, "code-font-same-as-the-panes");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontCodeFamily(String::new())), "the panes' own is the empty family");
    let written = crate::config_edit::apply("[font]\ncode_family = \"Code Stand-in Mono\"\n", &Pick::FontCodeFamily(String::new()).changes()).unwrap();
    let font = Config::parse(&written).unwrap().font;
    assert_eq!(font.code_mono(), font.family, "{written}");
    // A choice of another family of the list: that family is the pick, and the file it writes sets code in it.
    touch(cx, handle, &view, "select-code-font");
    // The one that is highest in the list, which is the one that is in the window: a list that is open under the chip goes down the page, and a row at its foot is under the window's edge.
    let other = drawn(cx, handle)
        .0
        .iter()
        .filter(|(name, _)| name.starts_with("code-font-") && !name.ends_with("-lead") && *name != "code-font-same-as-the-panes" && *name != "code-font-code-stand-in-mono")
        .min_by(|first, second| first.1.y.total_cmp(&second.1.y))
        .map(|(name, _)| name.clone())
        .expect("the list holds a family besides the two");
    click(cx, handle, &other);
    let Some(Pick::FontCodeFamily(family)) = picked.borrow().last().cloned() else { panic!("a press on {other} picks a family, and picked {:?}", picked.borrow().last()) };
    assert_eq!(format!("code-font-{}", crate::probe::slug(&family, String::new)), other, "the row is called by the family it picks");
    let written = crate::config_edit::apply("", &Pick::FontCodeFamily(family.clone()).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().font.code_mono(), family, "{written}");
    assert_eq!(picked.borrow().len(), 2, "one pick for each choice: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_family_and_the_size_the_file_has(cx: &mut TestAppContext) {
    for (text, family, size) in [("", "same as the panes", "100%"), ("[font]\ncode_family = \"Code Stand-in Mono\"\ncode_size = 130\n", "Code Stand-in Mono", "130%")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse(text).unwrap());
        assert!(said(cx, &view).contains(&format!("code: font {family}, size {size}\n")), "{text:?}: {}", said(cx, &view));
        // The row beside it says what it said.
        assert!(said(cx, &view).contains("stroke weight normal"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_rows_are_a_card_of_their_own_after_the_font(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    assert_eq!(at("Code size"), at("Code font") + 1, "the size is the row after the family");
    assert!(at("Code font") > at("Bold and italic"), "the card stands under the font and not in it");
    // DELETED (rule 8, a pin of look): that the card has a word over it. The head of a group is the quiet name of its rows inside `More` now, and no `Item::Heading`.
}

#[gpui_kit::test]
fn the_search_finds_the_rows_by_what_a_person_who_wants_another_font_for_code_or_a_larger_one_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [("code font", "Code font"), ("diff font", "Code font"), ("code size", "Code size"), ("bigger code", "Code size"), ("preview size", "Code size")] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title} on Terminal: {hits:?}");
    }
}
