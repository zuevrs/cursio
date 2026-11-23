//! The row `Tab icon tint` of the Appearance page (b3324, key `tab_icon_tint`): three choices, Off, Accent and Terminal, of which colour the pictures on the tab icons are drawn in where a tab icon shows its colour; a press on
//! each picks its word and writes nothing else, the line for a script says what the file has, the row stands in the card of the icons after the others (the rows before it keep their places), and the search finds it.

use super::keyboard_page::touch;
use super::*;
use crate::config::TabIconTint;

/// The titles of the rows of the Appearance page in the order they stand, and the line under each.
fn appearance_rows(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Option<String>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Appearance, window, cx)
                .iter()
                .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_page_has_three_choices_and_a_press_on_each_picks_its_word_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("tab icon tint: off\n"), "the tint is off until a choice or the file says otherwise: {}", said(cx, &view));
    let boxes = drawn(cx, handle);
    for name in ["tab-icon-tint-off", "tab-icon-tint-accent", "tab-icon-tint-terminal", "settings-row-tab-icon-tint"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("tint")).collect::<Vec<_>>());
    }
    for (name, source) in [("tab-icon-tint-accent", TabIconTint::Accent), ("tab-icon-tint-terminal", TabIconTint::Terminal), ("tab-icon-tint-off", TabIconTint::Off)] {
        touch(cx, handle, &view, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::TabIconTint(source)), "a press on {name}");
        // What the press writes, read back as the window reads the file.
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::TabIconTint(source).changes()).unwrap();
        assert_eq!(Config::parse(&written).unwrap().tab_icon_tint, source, "{written}");
    }
    assert_eq!(picked.borrow().len(), 3, "and each says only its own key: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_line_for_a_script_says_what_the_file_has_and_leaves_the_rule_of_the_colour_as_it_is(cx: &mut TestAppContext) {
    for (source, word) in [(TabIconTint::Off, "off"), (TabIconTint::Accent, "accent"), (TabIconTint::Terminal, "terminal")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config { tab_icon_tint: source, ..Config::default() });
        let line = said(cx, &view);
        assert!(line.contains(&format!("tab icon tint: {word}\n")), "{word}: {line}");
        assert!(line.contains("tab icon colour: always\n"), "the rule of the colour is not what this row says: {line}");
        assert!(line.contains("shell icons: drawn\n"), "nor the choice for the shells: {line}");
    }
}

#[gpui_kit::test]
fn the_row_stands_in_the_card_of_the_icons_after_the_others_and_says_what_it_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = appearance_rows(cx, handle, &view);
    let at = |title: &str| rows.iter().position(|(row, _)| *row == title).unwrap_or_else(|| panic!("{title} is a row of the page: {:?}", rows.iter().map(|(row, _)| *row).collect::<Vec<_>>()));
    assert!(at("Tab icon tint") > at("File icons"), "the rows of the icons that were there keep their order, and the new row is after them");
    assert!(at("Tab icon tint") < at("Tab details"), "and it is in the card of the icons, before the card of the list");
    let detail = rows[at("Tab icon tint")].1.clone().expect("the row says what it does").to_lowercase();
    assert!(detail.contains("colour") && detail.contains("icon"), "it says that it is about the colour of the icons: {detail}");
    assert!(!detail.ends_with('.'), "the page's sentences have no full stop: {detail}");
    assert!(detail.chars().count() <= 72, "a sentence that does not wrap in the page: {detail}");
}

#[gpui_kit::test]
fn a_search_for_the_tint_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["tab icon tint", "tint", "accent colour", "terminal colour", "icon colour source"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Tab icon tint"), "{query:?}: {found:?}");
    }
}
