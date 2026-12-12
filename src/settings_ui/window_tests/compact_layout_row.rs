//! Settings, Appearance: the one switch `Compact layout` (his A1163d: `Density` and `Pane style` were two rows of one choice, the rows of the lists and the head of a pane). A press writes both keys, in the same
//! word; the switch reads on while either key says compact, whatever put it so; the two old rows are gone from the page and from the search, and the one row is found by the words of both.

use super::keyboard_page::touch;
use super::*;
use crate::config_edit;

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            flat_items(view.items(Page::Appearance, window, cx)).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
        })
    })
    .expect("the window is open")
}

/// What the page built for the switch `compact-layout`: what each of its states picks, and the state it was drawn in.
fn compact_switch(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<(Pick, Pick, bool)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            BUILT_SWITCHES.with(|built| built.borrow_mut().clear());
            let _ = flat_items(view.items(Page::Appearance, window, cx));
            BUILT_SWITCHES.with(|built| built.borrow().iter().find(|(name, ..)| name == "compact-layout").map(|(_, on, off, drawn)| (on.clone(), off.clone(), *drawn)))
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_one_switch_stands_where_density_stood_and_the_two_old_rows_and_their_controls_are_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = titles(cx, handle, &view);
    let at = rows.iter().position(|title| *title == "Compact layout").expect("the page has the switch");
    // Mended to the NEW fact: the first card ends with what a tab says and the list's own row, so these stand between the switch and the rows behind `Advanced`.
    assert_eq!(rows[at..at + 3], ["Compact layout", "Tab status", "Tab list"], "{rows:?}");
    assert!(!rows.contains(&"Density") && !rows.contains(&"Pane style"), "the two rows that said it twice are gone: {rows:?}");
    // Nothing that a script clicks without scrolling in a window 700 high moved: the row is below the controls of the first screen.
    assert_eq!(rows[..2], ["Theme", "Tab position"], "{rows:?}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("compact-layout"), "the switch is named for a script: {:?}", boxes.0.keys().filter(|name| name.contains("compact")).collect::<Vec<_>>());
    for gone in ["density-compact", "density-comfortable", "pane-style-compact", "pane-style-comfortable"] {
        assert!(!boxes.has(gone), "{gone} is not a control of the page any more");
    }
}

#[gpui_kit::test]
fn a_press_picks_the_switch_and_the_pick_writes_both_keys_in_the_same_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (on, off, drawn_on) = compact_switch(cx, handle, &view).expect("the page builds the switch");
    assert_eq!((on.clone(), off.clone(), drawn_on), (Pick::Compact(true), Pick::Compact(false), false), "off as the page opens");
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "compact-layout");
    assert_eq!(*picked.borrow(), [Pick::Compact(true)]);
    // What the pick writes: the two keys, and only them, and a file that reads both back.
    let text = config_edit::apply("# mine\ntabs = \"vertical\"\n", &Pick::Compact(true).changes()).unwrap();
    let config = Config::parse(&text).unwrap();
    assert_eq!((config.density, config.pane_style), (config::Density::Compact, config::PaneStyle::Compact), "{text}");
    assert!(text.contains("# mine") && text.contains("tabs"), "what someone wrote of their own is still there: {text}");
    let back = config_edit::apply(&text, &Pick::Compact(false).changes()).unwrap();
    let config = Config::parse(&back).unwrap();
    assert_eq!((config.density, config.pane_style), (config::Density::Comfortable, config::PaneStyle::Comfortable), "{back}");
}

#[gpui_kit::test]
fn the_switch_reads_on_while_either_key_says_compact_and_a_press_then_puts_both_comfortable(cx: &mut TestAppContext) {
    for (text, on) in [
        ("", false),
        ("density = \"comfortable\"\npane_style = \"comfortable\"\n", false),
        ("density = \"compact\"\n", true),
        ("pane_style = \"compact\"\n", true),
        ("density = \"compact\"\npane_style = \"compact\"\n", true),
    ] {
        let config = Config::parse(text).unwrap();
        assert_eq!(config.compact_layout(), on, "{text:?}");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let (turn_on, turn_off, drawn_on) = compact_switch(cx, handle, &view).expect("the page builds the switch");
        assert_eq!((turn_on, turn_off, drawn_on), (Pick::Compact(true), Pick::Compact(false), on), "{text:?}");
        // Pressed from either state it goes to the other, and what the file says afterwards is the same word for both keys.
        let written = config_edit::apply(text, &Pick::Compact(!on).changes()).unwrap();
        let after = Config::parse(&written).unwrap();
        assert_eq!(after.density == config::Density::Compact, !on, "{text:?} -> {written}");
        assert_eq!(after.pane_style == config::PaneStyle::Compact, !on, "{text:?} -> {written}");
    }
}

#[gpui_kit::test]
fn the_palette_and_menu_lines_that_write_one_key_are_as_they_were_and_the_switch_shows_them(cx: &mut TestAppContext) {
    // The doors that are not rows of Settings keep writing the key each of them was made for.
    let density = config_edit::apply("", &Pick::Density(config::Density::Compact).changes()).unwrap();
    assert_eq!(Config::parse(&density).unwrap().pane_style, config::PaneStyle::Comfortable, "{density}");
    let head = config_edit::apply("", &Pick::PaneStyle(config::PaneStyle::Compact).changes()).unwrap();
    assert_eq!(Config::parse(&head).unwrap().density, config::Density::Comfortable, "{head}");
    // And the switch shows the half-done state as on, so that a person who sees it off knows that everything is comfortable.
    let config = Config::parse(&head).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    assert_eq!(compact_switch(cx, handle, &view).map(|(_, _, drawn)| drawn), Some(true));
}

#[gpui_kit::test]
fn the_search_finds_the_one_row_by_the_words_of_both_old_rows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["compact layout", "density", "pane style", "head", "header", "compact", "padding", "comfortable"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Compact layout"), "{query:?}: {found:?}");
        assert!(!found.iter().any(|(_, title, ..)| *title == "Density" || *title == "Pane style"), "{query:?}: the old rows are not found any more: {found:?}");
    }
}
