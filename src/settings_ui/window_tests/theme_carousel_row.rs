//! The row `Color schemes` of the Appearance page (b3478, Rex Beta's strip of cards with a pocket for each page of it): one card for each look in a strip that shows a page of cards at a time,
//! and a row of pockets under it. A press on a pocket takes the strip to its page, a press on a card picks that look as the cards of the theme do, a look picked from anywhere is brought into view,
//! the Tab key stops on one card of the strip and not on thirty, and a catalogue of odd looks (a name of three hundred letters, thirty more looks) leaves the strip whole.

use super::cursor_rows::into_view;
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::welcome_settings::narrow;
use super::*;
use crate::theme::{Scheme, schemes};
use super::super::theme_carousel::{self, Pager, VIEW, cards};

/// The name that a script clicks a card by.
fn card_name(label: &str) -> String {
    format!("look-{}", crate::probe::slug(label, String::new))
}

/// How the strip stands now, as the page's own dump says it: the page in view, how many there are.
fn standing(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (usize, usize) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("theme carousel: page ")).expect("the window says where the strip stands");
    let (page, rest) = line.split_once(" of ").expect("page N of M");
    (page.parse().expect("a page number"), rest.split(',').next().and_then(|pages| pages.parse().ok()).expect("how many pages"))
}

/// Lets the glide of the strip run out: the motion clock goes past its time and frames follow (the offset that a frame sets is read by the one after it).
fn glide_ends(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    crate::widgets::advance_clock(theme_carousel::GLIDE.time * 2);
    drawn(cx, handle);
    drawn(cx, handle);
}

/// The built-in looks and these more, each of the person's own.
fn with_looks(more: impl IntoIterator<Item = String>) -> &'static [Scheme] {
    let mut all: Vec<Scheme> = schemes::all().to_vec();
    for (at, name) in more.into_iter().enumerate() {
        let mut look = *schemes::default_for(Appearance::Dark);
        look.id = Box::leak(format!("imported-carousel-{at}").into_boxed_str());
        look.name = Box::leak(name.into_boxed_str());
        all.push(look);
    }
    Box::leak(all.into_boxed_slice())
}

#[gpui_kit::test]
fn the_strip_shows_the_first_cards_and_has_a_pocket_for_every_page_and_names_them_for_a_script(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = into_view(cx, handle, &view, "theme-carousel");
    let strip = boxes.at("theme-carousel");
    let shown = cards(ThemeChoice::Auto);
    // The first page: three cards inside the strip, and the card after them beyond its right edge.
    for card in &shown[..3] {
        let spot = boxes.at(&card_name(card.label));
        assert!(spot.x >= strip.x - 1.0 && spot.right() <= strip.right() + 1.0, "{} {spot:?} is not inside the strip {strip:?}", card.label);
    }
    let fourth = boxes.at(&card_name(shown[3].label));
    assert!(fourth.x >= strip.right() - 1.0, "the fourth card {fourth:?} is beyond the strip {strip:?}");
    // One pocket for each page and no more, in a row under the strip.
    let pages = Pager { cards: shown.len(), view: VIEW }.pages();
    assert!(pages > 1, "the catalogue is longer than a page");
    for page in 0..pages {
        let pocket = boxes.at(&format!("theme-pocket-{page}"));
        assert!(pocket.y >= strip.bottom() - 1.0, "pocket {page} {pocket:?} is under the strip {strip:?}");
    }
    assert!(!boxes.has(&format!("theme-pocket-{pages}")), "there is no pocket past the last page");
    assert_eq!(standing(cx, &view), (1, pages), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_press_on_a_pocket_takes_the_strip_to_its_page_and_a_press_on_the_first_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "theme-carousel");
    let shown = cards(ThemeChoice::Auto);
    let pager = Pager { cards: shown.len(), view: VIEW };
    click(cx, handle, "theme-pocket-1");
    glide_ends(cx, handle);
    let after = drawn(cx, handle);
    let offset = cx.update(|cx| view.read(cx).carousel.offset());
    assert!((offset - pager.offset_of(1)).abs() < 1.5, "the strip is at {offset}, the second page begins at {}", pager.offset_of(1));
    assert_eq!(standing(cx, &view).0, 2);
    let (strip, first_of_page, first_of_all) = (after.at("theme-carousel"), after.at(&card_name(shown[3].label)), after.at(&card_name(shown[0].label)));
    assert!(first_of_page.x >= strip.x - 1.0 && first_of_page.right() <= strip.right() + 1.0, "the first card of the page {first_of_page:?} is in the strip {strip:?}");
    assert!(first_of_all.right() <= strip.x + 1.0, "and the first card of all {first_of_all:?} is gone off its left edge");
    let last = pager.pages() - 1;
    click(cx, handle, &format!("theme-pocket-{last}"));
    glide_ends(cx, handle);
    assert_eq!(standing(cx, &view).0, last + 1);
    // The last page is held to the end: the last card is inside the strip, with its right edge at the strip's.
    let at_end = drawn(cx, handle);
    let (strip, last_card) = (at_end.at("theme-carousel"), at_end.at(&card_name(shown[shown.len() - 1].label)));
    assert!(last_card.right() <= strip.right() + 1.0 && last_card.x >= strip.x - 1.0, "the last card {last_card:?} is in the strip {strip:?}");
    click(cx, handle, "theme-pocket-0");
    glide_ends(cx, handle);
    assert_eq!(standing(cx, &view).0, 1);
}

#[gpui_kit::test]
fn a_press_on_a_card_picks_that_look_and_a_look_chosen_from_elsewhere_is_brought_into_view(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "theme-carousel");
    let shown = cards(ThemeChoice::Auto);
    click(cx, handle, &card_name(shown[1].label));
    assert_eq!(*picked.borrow(), [Pick::Theme(shown[1].pick)], "the card picks its look as a card of the theme does");
    // The window is told that the look is the one in use (the shell does it after it has worn the pick): the card is lit and the strip goes to the page that holds the look.
    let last = shown.last().expect("looks");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&Config::default(), last.pick, cx))).expect("the window is open");
    glide_ends(cx, handle);
    let after = drawn(cx, handle);
    let (strip, card) = (after.at("theme-carousel"), after.at(&card_name(last.label)));
    assert!(card.x >= strip.x - 1.0 && card.right() <= strip.right() + 1.0, "the look in use {card:?} is in the strip {strip:?}");
    let pages = Pager { cards: shown.len(), view: VIEW }.pages();
    assert_eq!(standing(cx, &view), (pages, pages));
    assert!(said(cx, &view).contains(&format!("in use {}", last.scheme.id)), "{}", said(cx, &view));
    // Once: the hand moves the strip to the first page and the next frames leave it there.
    click(cx, handle, "theme-pocket-0");
    glide_ends(cx, handle);
    drawn(cx, handle);
    assert_eq!(standing(cx, &view).0, 1, "a strip that was taken by hand is not pulled back to the look in use");
}

#[gpui_kit::test]
fn the_tab_key_stops_on_one_card_of_the_strip_and_the_arrows_go_on_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    let shown = cards(ThemeChoice::Auto);
    let mut stops = Vec::new();
    for _ in 0..130 {
        tap(cx, handle, "tab");
        stops.push(keyboard_is(cx, &view).0);
    }
    let in_strip: Vec<&String> = stops.iter().filter(|name| name.starts_with("look-")).collect();
    assert!(!in_strip.is_empty(), "the strip is a stop of the Tab key: {stops:?}");
    assert_eq!(in_strip.iter().collect::<std::collections::BTreeSet<_>>().len(), 1, "one card of the strip is the stop, and not {} of them: {in_strip:?}", shown.len());
    // From that card the arrows go to the next and choose it, as in a row of segments, and the keyboard goes with the choice.
    let (first, second) = (card_name(shown[0].label), card_name(shown[1].label));
    assert_eq!(in_strip[0], &first, "with no look in use the first card of the page in view is the stop");
    assert!(tab_to(cx, handle, &view, &first, 130), "Tab comes to the card again");
    tap(cx, handle, "right");
    assert_eq!(keyboard_is(cx, &view).0, second);
    assert_eq!(*picked.borrow(), [Pick::Theme(shown[1].pick)]);
}

#[gpui_kit::test]
fn a_search_for_the_looks_finds_the_row_and_the_dump_says_nothing_of_it_on_another_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(!said(cx, &view).contains("theme carousel:"), "the strip is the Appearance page's: {}", said(cx, &view));
    for query in ["color schemes", "carousel", "gallery", "swatch"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Color schemes"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn thirty_more_looks_and_a_name_of_three_hundred_letters_leave_every_card_whole_and_every_page_a_pocket(cx: &mut TestAppContext) {
    let looks = with_looks((0..30).map(|at| if at == 3 { "W".repeat(300) } else { format!("Look number {at}") }));
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = into_view(cx, handle, &view, "theme-carousel");
    let shown = cards(ThemeChoice::Auto);
    assert_eq!(shown.len(), looks.len());
    let pager = Pager { cards: shown.len(), view: VIEW };
    for page in 0..pager.pages() {
        assert!(boxes.has(&format!("theme-pocket-{page}")), "pocket {page} of {}", pager.pages());
    }
    assert!(!boxes.has(&format!("theme-pocket-{}", pager.pages())));
    // The card of the long name is as wide as any other and no wider than its place in the strip.
    for card in shown.iter().take(4) {
        let spot = boxes.at(&card_name(card.label));
        assert!(spot.w <= theme_carousel::CARD + 1.0, "{} is {} wide, a card's place is {}", card.label, spot.w, theme_carousel::CARD);
    }
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn in_a_narrow_window_the_strip_shrinks_to_the_row_and_its_pockets_are_counted_for_what_it_shows(cx: &mut TestAppContext) {
    for width in [640.0, 520.0, 420.0] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        narrow(cx, handle, width, 900.0);
        into_view(cx, handle, &view, "theme-carousel");
        drawn(cx, handle);
        let boxes = drawn(cx, handle);
        let (strip, body) = (boxes.at("theme-carousel"), boxes.at("settings-body"));
        assert!(strip.x >= body.x - 1.0 && strip.right() <= body.right() + 1.0, "{width}: the strip {strip:?} is inside the page {body:?}");
        assert!(strip.w <= VIEW + 1.0, "{width}: the strip {strip:?} is no wider than three cards");
        let pocket_count = boxes.0.keys().filter(|name| name.starts_with("theme-pocket-")).count();
        let (_, pages) = standing(cx, &view);
        assert_eq!(pocket_count, pages, "{width}: one pocket for each page that the dump counts");
        assert!(strip.w + 1.0 >= theme_carousel::CARD, "{width}: the strip holds at least one whole card: {strip:?}");
    }
}
