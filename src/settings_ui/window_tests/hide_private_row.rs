//! Settings, General: the switch `Hide emails and custom model names` (`hide_private`). It is the last row of the page's first card, after the rows about how Cursio starts and never first; a press
//! picks the key the other way from what the file has; and the search finds it by what a person who is about to share a screen would type.

use super::cursor_rows::into_view;
use super::*;

const ROW: &str = "settings-row-hide-emails-and-custom-model-names";

#[gpui_kit::test]
fn a_press_on_the_switch_picks_the_key_the_other_way_from_what_the_file_has(cx: &mut TestAppContext) {
    for (text, want) in [("", true), ("hide_private = false\n", true), ("hide_private = true\n", false)] {
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::parse(text).unwrap());
        let (picked, _listening) = listen(cx, &view);
        let boxes = drawn(cx, handle);
        for name in ["hide-private", ROW] {
            assert!(boxes.has(name), "{name} is on the General page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("hide") || name.starts_with("settings-row")).collect::<Vec<_>>());
        }
        into_view(cx, handle, &view, "hide-private");
        click(cx, handle, "hide-private");
        assert_eq!(*picked.borrow(), [Pick::HidePrivate(want)], "a press with {text:?} in the file");
    }
}

#[gpui_kit::test]
fn the_switch_is_the_last_row_of_the_pages_first_card_after_how_cursio_starts_and_is_never_the_first_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::General, window, cx))).expect("the window is open");
    // Mended to the new fact (the stack of the wave): the card `Ask first` (`ask_first.rs`) stands after this card now, so the switch is the last row of the FIRST card, the rows before the next
    // head, and no longer of the page; the page has two cards and not one.
    // MENDED to the new fact (his A1119, `general_updates.rs`): the card `Updates` stands before the first head, so the rows are read from that head on.
    let rows: Vec<&str> = items
        .iter()
        .skip_while(|item| !matches!(item, Item::Heading(_)))
        .skip(1)
        .take_while(|item| !matches!(item, Item::Heading(_)))
        .filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None })
        .collect();
    assert_eq!(rows.last(), Some(&"Hide emails and custom model names"), "the row is the last of the first card: {rows:?}");
    assert!(rows.len() >= 2, "rows of the card stand before it: {rows:?}");
    // A card is two to eight rows under a head, so the switch is one more row of the card that is there and not a card of its own.
    assert_eq!(items.iter().filter(|item| matches!(item, Item::Heading(_))).count(), 2, "the page has two cards: the first and `Ask first`");
}

#[gpui_kit::test]
fn the_search_finds_the_switch_by_what_a_person_about_to_share_a_screen_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["hide emails", "screen share", "custom model names", "streaming", "hide-private", "privacy"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::General && *found == "Hide emails and custom model names"), "searching for {query:?} finds the switch on General: {hits:?}");
    }
}