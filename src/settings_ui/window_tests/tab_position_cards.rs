//! Settings, Appearance: the row `Tab position` is four cards, a small window of the look in use for each place and its word under it (Rex Beta draws where its toolbar stands the same way, a picture
//! and a word for each side), and the card that is under the file's place is the one that is chosen. The cards keep the names the words of the old list had (`tabs-side-top` ...). It is the ONE row that says
//! where the tabs stand (his A1163d): it stands under `Theme`, in the place of the row `Tabs` (Horizontal | Vertical), and no line under the card of the tab list says that two rows are one choice.

use super::*;
use std::collections::BTreeSet;

/// The distinct `(words, chosen)` pairs the frames since the last `forget_spoken` gave to a screen reader.
fn heard() -> BTreeSet<(String, bool)> {
    controls::spoken_choices().into_iter().collect()
}

/// A config that puts the tabs at a place, as the file says it.
fn at(place: &str) -> Config {
    let text = match place {
        "top" => "tabs = \"horizontal\"\n",
        "bottom" => "tabs = \"horizontal\"\nstrip_at = \"bottom\"\n",
        "left" => "tabs = \"vertical\"\n",
        _ => "tabs = \"vertical\"\ntabs_side = \"right\"\n",
    };
    Config::parse(text).unwrap()
}

#[gpui_kit::test]
fn each_place_is_a_card_and_only_the_place_the_file_has_says_it_is_chosen(cx: &mut TestAppContext) {
    for place in ["top", "bottom", "left", "right"] {
        let (guard, handle, _view) = settings_window(cx, Page::Appearance, &at(place));
        controls::forget_spoken();
        let boxes = drawn(cx, handle);
        let seen = heard();
        for word in ["top", "bottom", "left", "right"] {
            assert!(boxes.has(&format!("tabs-side-{word}")), "{place}: the card {word} is on the page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("tabs-side")).collect::<Vec<_>>());
            let words = format!("{}{}", word[..1].to_uppercase(), &word[1..]);
            assert!(seen.contains(&(words.clone(), word == place)), "{place}: {words} says whether it is the chosen: {seen:?}");
        }
        assert!(!boxes.has("select-tabs-side"), "{place}: the four places are no list under a chip any more");
        drop(guard);
    }
    controls::forget_spoken();
}

#[gpui_kit::test]
fn the_four_cards_are_one_row_of_the_page_and_stand_in_the_order_of_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let mut places: Vec<(&str, Spot)> = ["top", "bottom", "left", "right"].iter().map(|word| (*word, boxes.at(&format!("tabs-side-{word}")))).collect();
    // Where the window has the room they are on one line, and where it has not the last ones are on a second: in either case the order of reading is the order of the words.
    places.sort_by(|a, b| (a.1.y.round(), a.1.x).partial_cmp(&(b.1.y.round(), b.1.x)).unwrap());
    assert_eq!(places.iter().map(|(word, _)| *word).collect::<Vec<_>>(), ["top", "bottom", "left", "right"], "{places:?}");
    // All four are in the one row, the row of the title `Tab position`: under the row of the theme and over the row of the interface size, whatever the height of the cards is (MENDED to the new fact, his A1163d: the
    // row stood between `Tab details` and `Tab list`, in the card of the list, and is the second row of the page now).
    let (above, below) = (boxes.at("settings-row-theme"), boxes.at("settings-row-interface-size"));
    let first = places[0].1;
    assert!(first.y >= above.bottom() - 1.0 && first.bottom() <= below.y + 1.0, "the cards are in the row of the place, between the rows around it: {above:?} {first:?} {below:?}");
    // The searchable table lists the row once and by its title.
    let found = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance).iter().filter(|(title, ..)| *title == "Tab position").count());
    assert_eq!(found, 1);
}

/// The rows of the Appearance page under each heading, in the order of the page, and the words of its notes: a note is a line under a card.
fn rows_under_the_headings(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Vec<(&'static str, Vec<&'static str>)>, Vec<&'static str>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The first card of the page has no head; the rest of the page is in the fold `More`, under the heads it had.
            let mut cards: Vec<(&'static str, Vec<&'static str>)> = vec![("first", Vec::new())];
            let mut notes = Vec::new();
            let mut walk = view.items(Page::Appearance, window, cx);
            walk = walk
                .into_iter()
                .flat_map(|item| match item {
                    Item::Advanced(more) => more.items,
                    other => vec![other],
                })
                .collect();
            for item in walk {
                match item {
                    Item::Heading(head) => cards.push((head, Vec::new())),
                    Item::Row(row) => {
                        if let Some((_, rows)) = cards.last_mut() {
                            rows.push(row.title);
                        }
                    }
                    Item::Note(words) => notes.push(words),
                    _ => {}
                }
            }
            (cards, notes)
        })
    })
    .expect("the window is open")
}

/// His A1163d (2026-11-29, «зачем нам несколько мест в настройках по расположению табов»): where the tabs stand is ONE choice, the row `Tab position` with a card for each of the four places, in the
/// first card of the page under `Theme`. There is no row `Tabs` (Horizontal | Vertical) that says the same thing, no second pair of cards for the layout, and no line under the list's card that
/// admits it; and a person who types what the old row was found by (`vertical`, `horizontal`, `sidebar`, `strip`, `layout`) is taken to the one row.
#[gpui_kit::test]
fn where_the_tabs_stand_is_one_row_of_four_cards_and_no_row_called_tabs_says_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (cards, notes) = rows_under_the_headings(cx, handle, &view);
    let all_rows: Vec<&str> = cards.iter().flat_map(|(_, rows)| rows.iter().copied()).collect();
    assert!(!all_rows.contains(&"Tabs"), "the row `Tabs` is gone: {cards:?}");
    assert_eq!(all_rows.iter().filter(|title| title.contains("position")).count(), 1, "one row says where the tabs stand: {cards:?}");
    let rows_of = |head: &str| cards.iter().find(|(name, _)| *name == head).map(|(_, rows)| rows.clone());
    assert!(rows_of("first").is_some_and(|rows| rows.starts_with(&["Theme", "Tab position"])), "the place stands under the theme in the first card, where the layout stood: {cards:?}");
    // DELETED (rule 8, a pin of look): that the card of the list, under its head `Tab list`, begins with `Tab details`. The head is the quiet name of its rows inside `More` and no item that a test reads; that the
    // place is said once is held by the count of the rows above.
    assert!(!notes.iter().any(|words| words.contains("Tab position") || words.contains("one choice")), "no line says that two rows are one choice: there is one row: {notes:?}");
    // The four cards are on the page under their old names, and the cards of the layout are not.
    let boxes = drawn(cx, handle);
    for word in ["top", "bottom", "left", "right"] {
        assert!(boxes.has(&format!("tabs-side-{word}")), "the card {word} is on the page");
    }
    assert!(!boxes.0.keys().any(|name| name.starts_with("tabs-layout")), "no card chooses the layout beside the places: {:?}", boxes.0.keys().filter(|name| name.starts_with("tabs-")).collect::<Vec<_>>());
    // What the old row was found by finds this one, and nothing is called `Tabs` among the hits.
    for query in ["vertical", "horizontal", "sidebar", "strip", "layout"] {
        let found = cx.update(|cx| view.read(cx).found_rows(query));
        assert!(
            found.iter().any(|hit| hit.page == Page::Appearance && hit.title == "Tab position"),
            "{query:?} finds the row `Tab position`: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
        assert!(!found.iter().any(|hit| hit.title == "Tabs"), "{query:?} finds no row `Tabs`");
    }
}
