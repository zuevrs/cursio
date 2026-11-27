//! Settings, Appearance: the row `Tab position` is four cards, a small window of the look in use for each place and its word under it (Rex Beta draws where its toolbar stands the same way, a picture
//! and a word for each side), and the card that is under the file's place is the one that is chosen. The cards keep the names the words of the old list had (`tabs-side-top` ...). Under the
//! card of the tab list stands one note that says `Tabs` and `Tab position` are one choice; it is no control and no search lists it.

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
    // All four are in the one row, the row of the title `Tab position`: under the row of the tab details and over the row of the list, whatever the height of the cards is.
    let (above, below) = (boxes.at("settings-row-tab-details"), boxes.at("settings-row-tab-list"));
    let first = places[0].1;
    assert!(first.y >= above.bottom() - 1.0 && first.bottom() <= below.y + 1.0, "the cards are in the row of the place, between the rows around it: {above:?} {first:?} {below:?}");
    // The searchable table lists the row once and by its title.
    let found = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance).iter().filter(|(title, ..)| *title == "Tab position").count());
    assert_eq!(found, 1);
}

#[gpui_kit::test]
fn one_note_stands_after_the_card_of_the_tab_list_and_no_search_lists_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (notes, next_is_a_heading) = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                let items = view.items(Page::Appearance, window, cx);
                let notes: Vec<(usize, &str)> = items.iter().enumerate().filter_map(|(at, item)| if let Item::Note(words) = item { Some((at, *words)) } else { None }).collect();
                let next = notes.first().and_then(|(at, _)| items.get(at + 1)).is_some_and(|item| matches!(item, Item::Heading(_)));
                (notes, next)
            })
        })
        .expect("the window is open");
    assert_eq!(notes.len(), 1, "the page has one note: {notes:?}");
    assert!(notes[0].1.contains("Tab position"), "it is about the row `Tab position`: {notes:?}");
    assert!(next_is_a_heading, "it closes the card of the list: a heading comes after it, never a row (which would open a card of its own)");
    // No search lists the note: the controls it is about are found where they are.
    let listed = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance).iter().any(|(title, detail, ..)| title.contains("one choice") || detail.contains("one choice")));
    assert!(!listed, "a search never lists a note");
}
