//! The carousel of looks on the Appearance page (b3478), without a window: which cards there are, how they are cut into pages, and how the strip glides from one page to the next.

use super::*;
use crate::theme::{Appearance, Scheme, schemes};
use std::time::{Duration, Instant};
use crate::settings_ui::theme_carousel::{CARD, GAP, GLIDE, Glide, Pager, VIEW, cards, label};

const PITCH: f32 = Pager::PITCH;

/// A look of the catalogue's own make, under a name and an id that a test chooses.
fn look(id: &'static str, name: &str) -> &'static Scheme {
    let mut look = *schemes::default_for(Appearance::Dark);
    look.id = id;
    look.name = Box::leak(name.to_string().into_boxed_str());
    Box::leak(Box::new(look))
}

#[test]
fn there_is_one_card_for_each_look_in_the_order_of_the_picker_and_the_look_in_use_is_the_one_lit() {
    let all = theme_pair::looks();
    for chosen in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::Scheme("nord")] {
        let shown = cards(chosen);
        assert_eq!(shown.iter().map(|card| card.scheme.id).collect::<Vec<_>>(), all.iter().map(|look| look.id).collect::<Vec<_>>(), "the picker's own order");
        assert_eq!(shown.iter().filter(|card| card.chosen).count(), 1, "exactly one card is the look in use for {chosen:?}");
        assert_eq!(shown.iter().find(|card| card.chosen).map(|card| card.pick), Some(chosen), "and it is the one that picks {chosen:?}");
    }
    // The theme that follows the Mac is no look of the strip: its two sides are rows of their own.
    assert!(cards(ThemeChoice::Auto).iter().all(|card| !card.chosen));
    // What a card picks is the word that the file would say for that look, so that the choice written is the one the list of looks writes.
    for card in cards(ThemeChoice::Auto) {
        assert_eq!(card.pick, ThemeChoice::from_word(card.scheme.id), "{}", card.scheme.id);
    }
}

#[test]
fn no_two_cards_say_the_same_words_because_the_words_make_the_name_a_script_clicks() {
    let shown = cards(ThemeChoice::Auto);
    let mut seen = std::collections::BTreeSet::new();
    for card in &shown {
        assert!(!card.label.trim().is_empty(), "{} has no words", card.scheme.id);
        assert!(seen.insert(card.label), "two cards say {:?}", card.label);
    }
}

#[test]
fn a_long_name_is_cut_whole_at_a_letter_once_and_a_nameless_look_is_told_by_its_id() {
    let long = look("imported-long", &"W".repeat(300));
    let cut = label(long);
    assert!(cut.ends_with('\u{2026}') && cut.chars().count() <= 17, "{cut:?}");
    assert!(std::ptr::eq(cut, label(long)), "the same look has the same text each frame, made once");
    // A name of families of emoji: the cut never splits one (a family is seven `char`s with its joiners).
    let family = look("imported-family", &"\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}".repeat(20));
    let family_cut = label(family);
    assert_eq!(family_cut.trim_end_matches('\u{2026}').chars().count() % 7, 0, "{family_cut:?} ends inside a family");
    // A name that is nothing but spaces is the look's id, and a short name is the look's own.
    assert_eq!(label(look("imported-blank", "   ")), "imported-blank");
    assert_eq!(label(look("imported-short", "Nord")), "Nord");
    // The longest name that the catalogue has itself is not cut.
    for card in cards(ThemeChoice::Auto) {
        assert!(!card.label.ends_with('\u{2026}'), "{} is cut: {:?}", card.scheme.id, card.label);
    }
}

#[test]
fn a_page_is_as_many_whole_cards_as_the_window_holds_and_the_last_page_is_held_to_the_end() {
    let wide = Pager { cards: 25, view: VIEW };
    assert_eq!((wide.per_page(), wide.pages()), (3, 9));
    assert_eq!(wide.offset_of(0), 0.0);
    assert_eq!(wide.offset_of(1), 3.0 * PITCH, "a page begins at its first card");
    assert_eq!(wide.offset_of(8), wide.most(), "the last page is held to the end of the strip so that its window is full");
    assert!(wide.offset_of(8) < 24.0 * PITCH, "the last page has one card of its own and begins before it");
    assert_eq!(wide.offset_of(99), wide.offset_of(8), "a page past the end is the last page");
    // A window that holds two cards gives pages of two; one that holds less than a card gives pages of one.
    assert_eq!(Pager { cards: 25, view: 2.0 * CARD + GAP }.per_page(), 2);
    assert_eq!(Pager { cards: 5, view: 10.0 }.per_page(), 1);
    assert_eq!(Pager { cards: 5, view: 10.0 }.pages(), 5);
    // A window that is a hair under what three cards take (the rounding of a scale) still holds three.
    assert_eq!(Pager { cards: 25, view: VIEW - 0.0004 }.per_page(), 3);
}

#[test]
fn every_card_is_whole_inside_the_window_of_its_page_and_every_page_is_found_by_its_own_offset() {
    for cards in [0, 1, 2, 3, 4, 7, 25, 40] {
        for view in [CARD, CARD + 10.0, 2.0 * CARD + GAP, VIEW, 500.0, 1000.0] {
            let pager = Pager { cards, view };
            for card in 0..cards {
                let page = pager.page_of(card);
                let (from, to) = (pager.offset_of(page), pager.offset_of(page) + view);
                let (left, right) = (card as f32 * PITCH, card as f32 * PITCH + CARD);
                assert!(from - 0.01 <= left && right <= to + 0.01, "{cards} cards, window {view}: card {card} is {left}..{right} and its page {page} shows {from}..{to}");
            }
            for page in 0..pager.pages() {
                assert_eq!(pager.page_at(pager.offset_of(page)), page, "{cards} cards, window {view}: page {page} is not found by its offset");
            }
            assert!(pager.offset_of(pager.pages() - 1) <= pager.most() + 0.01, "{cards} cards, window {view}: the last page goes past the end");
        }
    }
}

#[test]
fn no_cards_still_make_one_page_that_is_where_the_strip_already_is() {
    let none = Pager { cards: 0, view: VIEW };
    assert_eq!((none.pages(), none.most(), none.offset_of(0), none.offset_of(5), none.page_at(123.0)), (1, 0.0, 0.0, 0.0, 0));
    // A strip that is moved by hand between two pages is on the page whose offset is the nearer.
    let wide = Pager { cards: 25, view: VIEW };
    assert_eq!(wide.page_at(wide.offset_of(1) + 10.0), 1);
    assert_eq!(wide.page_at(wide.offset_of(2) - 10.0), 2);
    assert_eq!(wide.page_at(-30.0), 0, "a strip pulled past its start is on the first page");
    assert_eq!(wide.page_at(1.0e6), 8, "and one pulled past its end is on the last");
}

#[test]
fn a_glide_begins_where_the_strip_is_ends_exactly_where_it_goes_and_never_turns_back() {
    let begin = Instant::now();
    for (from, to) in [(300.0_f32, 1000.0_f32), (1000.0, 300.0), (0.0, 0.0)] {
        let glide = Glide::new(from, to, begin);
        assert_eq!(glide.at(begin), from, "it begins where the strip is");
        assert_eq!(glide.at(begin + GLIDE.time), to, "and ends exactly where it goes");
        assert_eq!(glide.at(begin + GLIDE.time * 5), to, "and stays there");
        assert!(!glide.over(begin), "it has only begun");
        assert!(glide.over(begin + GLIDE.time));
        let mut last = from;
        for ms in 0..=GLIDE.time.as_millis() as u64 {
            let at = glide.at(begin + Duration::from_millis(ms));
            let (low, high) = (from.min(to), from.max(to));
            assert!((low - 0.01..=high + 0.01).contains(&at), "{ms} ms: {at} is not between {from} and {to}");
            // Monotone, in the direction it goes.
            assert!((at - last) * (to - from) >= -0.01, "{ms} ms: {at} turned back from {last}");
            last = at;
        }
    }
    // Ease in and out: half the time is half the way, and the first and the last tenth go less than a tenth of it.
    let glide = Glide::new(300.0, 1000.0, begin);
    assert!((glide.at(begin + GLIDE.time / 2) - 650.0).abs() < 1.0);
    assert!(glide.at(begin + GLIDE.time / 10) - 300.0 < 70.0);
    assert!(1000.0 - glide.at(begin + GLIDE.time * 9 / 10) < 70.0);
    // A clock that reads a hair before the start (two reads of it in two threads) is the start, not a place before it.
    if let Some(before) = begin.checked_sub(Duration::from_millis(5)) {
        assert_eq!(glide.at(before), 300.0);
    }
}
