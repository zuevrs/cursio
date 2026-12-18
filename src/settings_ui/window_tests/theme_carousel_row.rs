//! The strips of the block `Color schemes` on the Appearance page (b3478, Rex Beta's strip of cards with a pocket for each page of it, one for each mode): the looks of ONE mode in a strip that shows
//! a page of cards at a time, and a row of pockets under it. A press on a pocket takes the strip to its page, a press on a card picks that look as the block says (`theme_modes_block.rs`), a look that is
//! worn is brought into view, the Tab key stops on one card of each strip and not on thirty, and a catalogue of odd looks (a name of three hundred letters, thirty more looks) leaves the strips whole.

use super::cursor_rows::into_view;
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::welcome_settings::narrow;
use super::*;
use crate::theme::{Scheme, schemes};
use super::super::theme_carousel::{self, Pager, VIEW, cards};
use super::super::theme_pair::{MODES, Wears, mode_word};

/// A file that says nothing about the looks.
const NOTHING_SAID: Wears = Wears { theme: ThemeChoice::Auto, light: ThemeChoice::Auto, dark: ThemeChoice::Auto };

/// The name that a script clicks a card by.
fn card_name(label: &str) -> String {
    format!("look-{}", crate::probe::slug(label, String::new))
}

/// The name of the strip of a mode, and of the pocket of one of its pages.
fn strip_of(mode: Appearance) -> String {
    format!("theme-carousel-{}", mode_word(mode))
}

fn pocket_of(mode: Appearance, page: usize) -> String {
    format!("theme-pocket-{}-{page}", mode_word(mode))
}

/// How a strip stands now, as the page's own dump says it: the page in view, how many there are.
fn standing(cx: &mut TestAppContext, view: &Entity<SettingsView>, mode: Appearance) -> (usize, usize) {
    let said = said(cx, view);
    let prefix = format!("theme carousel {}: page ", mode_word(mode));
    let line = said.lines().find_map(|line| line.trim().strip_prefix(prefix.as_str())).expect("the window says where the strip stands");
    let (page, rest) = line.split_once(" of ").expect("page N of M");
    (page.parse().expect("a page number"), rest.split(',').next().and_then(|pages| pages.parse().ok()).expect("how many pages"))
}

/// Lets the glide of the strips run out: the motion clock goes past its time and frames follow (the offset that a frame sets is read by the one after it).
fn glide_ends(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    crate::widgets::advance_clock(theme_carousel::GLIDE.time * 2);
    drawn(cx, handle);
    drawn(cx, handle);
}

/// The built-in looks and these more, each of the person's own and each of one kind.
fn with_looks(more: impl IntoIterator<Item = (String, Appearance)>) -> &'static [Scheme] {
    let mut all: Vec<Scheme> = schemes::all().to_vec();
    for (at, (name, family)) in more.into_iter().enumerate() {
        let mut look = *schemes::default_for(family);
        look.id = Box::leak(format!("imported-carousel-{at}").into_boxed_str());
        look.name = Box::leak(name.into_boxed_str());
        look.family = family;
        all.push(look);
    }
    Box::leak(all.into_boxed_slice())
}

#[gpui_kit::test]
fn each_strip_shows_its_first_cards_and_has_a_pocket_for_every_page_and_names_them_for_a_script(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for mode in MODES {
        let boxes = into_view(cx, handle, &view, &strip_of(mode));
        let strip = boxes.at(&strip_of(mode));
        let shown = cards(mode, NOTHING_SAID);
        // The first page: three cards inside the strip, and the card after them beyond its right edge.
        for card in &shown[..3] {
            let spot = boxes.at(&card_name(card.label));
            assert!(spot.x >= strip.x - 1.0 && spot.right() <= strip.right() + 1.0, "{mode:?}: {} {spot:?} is not inside the strip {strip:?}", card.label);
        }
        let fourth = boxes.at(&card_name(shown[3].label));
        assert!(fourth.x >= strip.right() - 1.0, "{mode:?}: the fourth card {fourth:?} is beyond the strip {strip:?}");
        // One pocket for each page and no more, in a row under the strip.
        let pages = Pager { cards: shown.len(), view: VIEW }.pages();
        assert!(pages > 1, "{mode:?}: the strip is longer than a page");
        for page in 0..pages {
            let pocket = boxes.at(&pocket_of(mode, page));
            assert!(pocket.y >= strip.bottom() - 1.0, "{mode:?}: pocket {page} {pocket:?} is under the strip {strip:?}");
        }
        assert!(!boxes.has(&pocket_of(mode, pages)), "{mode:?}: there is no pocket past the last page");
        assert_eq!(standing(cx, &view, mode), (1, pages), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn a_press_on_a_pocket_takes_its_strip_to_its_page_and_only_its_strip_and_a_press_on_the_first_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for mode in MODES {
        let other = if mode == Appearance::Light { Appearance::Dark } else { Appearance::Light };
        into_view(cx, handle, &view, &strip_of(mode));
        let shown = cards(mode, NOTHING_SAID);
        let pager = Pager { cards: shown.len(), view: VIEW };
        click(cx, handle, &pocket_of(mode, 1));
        glide_ends(cx, handle);
        let after = drawn(cx, handle);
        let offset = cx.update(|cx| view.read(cx).carousel_of(mode).offset());
        assert!((offset - pager.offset_of(1)).abs() < 1.5, "{mode:?}: the strip is at {offset}, the second page begins at {}", pager.offset_of(1));
        assert_eq!(standing(cx, &view, mode).0, 2);
        assert_eq!(standing(cx, &view, other).0, 1, "{mode:?}: the other strip stays where it was");
        let (strip, first_of_page, first_of_all) = (after.at(&strip_of(mode)), after.at(&card_name(shown[3].label)), after.at(&card_name(shown[0].label)));
        assert!(first_of_page.x >= strip.x - 1.0 && first_of_page.right() <= strip.right() + 1.0, "{mode:?}: the first card of the page {first_of_page:?} is in the strip {strip:?}");
        assert!(first_of_all.right() <= strip.x + 1.0, "{mode:?}: and the first card of all {first_of_all:?} is gone off its left edge");
        let last = pager.pages() - 1;
        click(cx, handle, &pocket_of(mode, last));
        glide_ends(cx, handle);
        assert_eq!(standing(cx, &view, mode).0, last + 1);
        // The last page is held to the end: the last card is inside the strip, with its right edge at the strip's.
        let at_end = drawn(cx, handle);
        let (strip, last_card) = (at_end.at(&strip_of(mode)), at_end.at(&card_name(shown[shown.len() - 1].label)));
        assert!(last_card.right() <= strip.right() + 1.0 && last_card.x >= strip.x - 1.0, "{mode:?}: the last card {last_card:?} is in the strip {strip:?}");
        click(cx, handle, &pocket_of(mode, 0));
        glide_ends(cx, handle);
        assert_eq!(standing(cx, &view, mode).0, 1);
    }
}

#[gpui_kit::test]
fn a_press_on_a_card_picks_that_look_for_its_mode_and_a_look_that_is_worn_is_brought_into_view_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, &strip_of(Appearance::Dark));
    let shown = cards(Appearance::Dark, NOTHING_SAID);
    click(cx, handle, &card_name(shown[1].label));
    assert_eq!(*picked.borrow(), [shown[1].pick.clone()], "the card of the Dark strip writes the Dark side: {:?}", shown[1].pick);
    // The file now says that look for the dark side (the shell does it after it has worn the pick): the card is lit and the strip goes to the page that holds the look.
    let last = shown.last().expect("looks");
    let config = Config { theme_dark: ThemeChoice::Scheme(last.scheme.id), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    glide_ends(cx, handle);
    let after = drawn(cx, handle);
    let (strip, card) = (after.at(&strip_of(Appearance::Dark)), after.at(&card_name(last.label)));
    assert!(card.x >= strip.x - 1.0 && card.right() <= strip.right() + 1.0, "the look worn {card:?} is in the strip {strip:?}");
    let pages = Pager { cards: shown.len(), view: VIEW }.pages();
    assert_eq!(standing(cx, &view, Appearance::Dark), (pages, pages));
    assert!(said(cx, &view).contains(&format!("in use {}", last.scheme.id)), "{}", said(cx, &view));
    assert_eq!(standing(cx, &view, Appearance::Light).0, 1, "the Light strip was not moved by it");
    // Once: the hand moves the strip to the first page and the next frames leave it there.
    click(cx, handle, &pocket_of(Appearance::Dark, 0));
    glide_ends(cx, handle);
    drawn(cx, handle);
    assert_eq!(standing(cx, &view, Appearance::Dark).0, 1, "a strip that was taken by hand is not pulled back to the look worn");
}

// MENDED to the new fact: an arrow key from the card of a strip used to PICK the card it came to, as in a row of segments. In a strip of looks it now shows that look on the window and picks
// nothing (`theme_carousel_try.rs`), and Enter keeps it. The stops of the Tab key are as they were.
#[gpui_kit::test]
fn the_tab_key_stops_on_one_card_of_each_strip_and_the_arrows_go_on_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    let (light, dark) = (cards(Appearance::Light, NOTHING_SAID), cards(Appearance::Dark, NOTHING_SAID));
    let mut stops = Vec::new();
    for _ in 0..140 {
        tap(cx, handle, "tab");
        stops.push(keyboard_is(cx, &view).0);
    }
    let in_strips: std::collections::BTreeSet<&String> = stops.iter().filter(|name| name.starts_with("look-")).collect();
    // The look that a mode wears is the stop of its strip: with the file silent, Cursio's own look of each.
    let (light_stop, dark_stop) = (card_name(light[0].label), card_name(dark[0].label));
    assert_eq!(in_strips, [&light_stop, &dark_stop].into_iter().collect(), "one card of each strip is a stop, and not {} of them: {stops:?}", light.len() + dark.len());
    // From that card the arrows go to the next and show it on the window, and the keyboard goes with them; Enter keeps the look that is shown.
    assert!(tab_to(cx, handle, &view, &dark_stop, 140), "Tab comes to the card of the Dark strip");
    tap(cx, handle, "right");
    assert_eq!(keyboard_is(cx, &view).0, card_name(dark[1].label));
    assert!(picked.borrow().is_empty(), "an arrow only shows the look it comes to: {:?}", picked.borrow());
    tap(cx, handle, "enter");
    assert_eq!(*picked.borrow(), [dark[1].pick.clone()]);
}

#[gpui_kit::test]
fn a_search_for_the_looks_finds_the_block_once_by_the_words_of_the_rows_it_took_the_place_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(!said(cx, &view).contains("theme carousel"), "the strips are the Appearance page's: {}", said(cx, &view));
    for query in ["color schemes", "carousel", "gallery", "swatch", "while your mac is light", "light look", "while the system is dark", "color scheme"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        let found: Vec<_> = hits.iter().filter(|(page, found, _)| *page == Page::Appearance && *found == "Color schemes").collect();
        assert_eq!(found.len(), 1, "searching for {query:?} finds the block once on Appearance: {hits:?}");
        assert!(!hits.iter().any(|(_, found, _)| *found == "Light" || *found == "Dark"), "the two rows that said it before are gone: {hits:?}");
    }
}

#[gpui_kit::test]
fn thirty_more_looks_and_a_name_of_three_hundred_letters_leave_every_card_whole_and_every_page_a_pocket(cx: &mut TestAppContext) {
    let looks = with_looks((0..30).map(|at| (if at == 3 { "W".repeat(300) } else { format!("Look number {at}") }, if at % 2 == 0 { Appearance::Dark } else { Appearance::Light })));
    super::super::theme_pair::set_test_looks(Some(looks));
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for mode in MODES {
        let boxes = into_view(cx, handle, &view, &strip_of(mode));
        let shown = cards(mode, NOTHING_SAID);
        assert_eq!(shown.len(), looks.iter().filter(|look| look.family == mode).count(), "{mode:?}: the strip has every look of its mode");
        let pager = Pager { cards: shown.len(), view: VIEW };
        for page in 0..pager.pages() {
            assert!(boxes.has(&pocket_of(mode, page)), "{mode:?}: pocket {page} of {}", pager.pages());
        }
        assert!(!boxes.has(&pocket_of(mode, pager.pages())));
        // The card of the long name is as wide as any other and no wider than its place in the strip.
        for card in shown.iter().take(4) {
            let spot = boxes.at(&card_name(card.label));
            assert!(spot.w <= theme_carousel::CARD + 1.0, "{mode:?}: {} is {} wide, a card's place is {}", card.label, spot.w, theme_carousel::CARD);
        }
    }
    super::super::theme_pair::set_test_looks(None);
}

#[gpui_kit::test]
fn in_a_narrow_window_each_strip_shrinks_to_the_row_and_its_pockets_are_counted_for_what_it_shows(cx: &mut TestAppContext) {
    for width in [640.0, 520.0, 420.0] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        narrow(cx, handle, width, 900.0);
        for mode in MODES {
            into_view(cx, handle, &view, &strip_of(mode));
            drawn(cx, handle);
            let boxes = drawn(cx, handle);
            let (strip, body) = (boxes.at(&strip_of(mode)), boxes.at("settings-body"));
            assert!(strip.x >= body.x - 1.0 && strip.right() <= body.right() + 1.0, "{width}: the strip {strip:?} is inside the page {body:?}");
            assert!(strip.w <= VIEW + 1.0, "{width}: the strip {strip:?} is no wider than three cards");
            let prefix = format!("theme-pocket-{}-", mode_word(mode));
            let pocket_count = boxes.0.keys().filter(|name| name.starts_with(&prefix)).count();
            let (_, pages) = standing(cx, &view, mode);
            assert_eq!(pocket_count, pages, "{width}: one pocket for each page that the dump counts");
            assert!(strip.w + 1.0 >= theme_carousel::CARD, "{width}: the strip holds at least one whole card: {strip:?}");
        }
    }
}
