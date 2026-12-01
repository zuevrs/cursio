//! Settings, Appearance: the row `Interface style` is two cards, a live miniature of the window in Glass and one in Classic (`build119`, t3).
//! Side by side where the row has the room, one over the other where it has not (a window of 410 points or less, or the most that Interface size
//! makes of a window), the note under them, inside the page at every width. A press picks a style, the arrows go from card to card and pick,
//! Enter and Space pick the card that has the keyboard; Reduce transparency dims the Glass card and says Classic is used; the search finds the row
//! by the words of the two styles.

// The cards are of the Glass and the Classic, and the Glass is where the system lets the desktop through (`theme::glass_supported`, a Mac): where it is not, the row
// has no pair of cards, and the tests of the cards are not there either (all but the search, which finds the row by its words on any system).
#[cfg(unix)]
use super::keyboard_page::touch;
#[cfg(unix)]
use super::rows_keyboard::{keyboard_is, tab_to, tap};
#[cfg(unix)]
use super::theme_pair_fit::{dressed, meet, whole_again};
#[cfg(unix)]
use super::welcome_settings::narrow;
use super::*;
#[cfg(unix)]
use crate::config::InterfaceStyle;

/// The two cards and the note, as the eye sees them.
#[cfg(unix)]
fn row(boxes: &Drawn) -> (Spot, Spot, Spot) {
    (boxes.at("style-card-glass"), boxes.at("style-card-classic"), boxes.at("style-note"))
}

/// Puts Reduce transparency back to off, whatever a test did before it failed: the window tests of one run share the one flag.
#[cfg(unix)]
struct Pretend;

#[cfg(unix)]
impl Pretend {
    fn reduce_transparency() -> Pretend {
        crate::access::pretend_reduce_transparency(true);
        Pretend
    }
}

#[cfg(unix)]
impl Drop for Pretend {
    fn drop(&mut self) {
        crate::access::pretend_reduce_transparency(false);
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_a_wide_window_the_two_cards_stand_side_by_side_with_the_note_under_them(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = narrow(cx, handle, 900.0, 800.0);
    let (glass, classic, note) = row(&boxes);
    let body = boxes.at("settings-body");
    assert!(same(glass.y, classic.y), "the cards stand on one line: {glass:?} {classic:?}");
    assert!(glass.right() <= classic.x + 1.0, "Glass is the first and stands to the left of Classic: {glass:?} {classic:?}");
    assert!(same(glass.w, classic.w) && same(glass.h, classic.h), "the cards are as big as each other: {glass:?} {classic:?}");
    let (width, height) = crate::settings_ui::style_cards::CARD_PICTURE;
    assert!(glass.w >= crate::scale::lens(width) && glass.h >= crate::scale::lens(height), "a card holds its picture: {glass:?}");
    assert!(note.y >= glass.bottom() - 1.0, "the note is under the cards: {note:?} {glass:?}");
    assert!(glass.x >= body.x - 1.0 && classic.right() <= body.right() + 1.0, "the cards are inside the page {body:?}: {glass:?} {classic:?}");
    // The words of the row stand in a column of their own, and no card is under them.
    if boxes.has("settings-row-interface-style") {
        let title = boxes.at("settings-row-interface-style");
        for card in [glass, classic] {
            assert!(!meet(title, card), "the words of the row {title:?} go under a card {card:?}");
        }
    }
    // The row stands at the end of the page, after every row that a script clicks without scrolling and before the import.
    assert!(boxes.at("compact-layout").bottom() <= glass.y + 1.0, "the compact switch is above the cards");
    assert!(boxes.at("tab-facts-last").bottom() <= glass.y + 1.0, "the last of the tab details is above the cards");
    assert!(boxes.at("import-terminal").y >= note.bottom() - 1.0, "the import is under the note");
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_a_narrow_window_the_cards_stand_one_over_the_other_and_stay_inside_the_page(cx: &mut TestAppContext) {
    for width in [410.0, 350.0, 300.0] {
        let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
        let boxes = narrow(cx, handle, width, 800.0);
        let (glass, classic, note) = row(&boxes);
        let body = boxes.at("settings-body");
        assert!(same(glass.x, classic.x), "{width}: the cards stand in one column: {glass:?} {classic:?}");
        assert!(glass.bottom() <= classic.y + 1.0, "{width}: Glass is over Classic: {glass:?} {classic:?}");
        assert!(!meet(glass, classic), "{width}: the cards do not meet: {glass:?} {classic:?}");
        assert!(note.y >= classic.bottom() - 1.0, "{width}: the note is under the cards: {note:?} {classic:?}");
        for (name, spot) in [("Glass", glass), ("Classic", classic), ("the note", note)] {
            assert!(spot.x >= body.x - 1.0 && spot.right() <= body.right() + 1.0, "{width}: {name} {spot:?} is inside the page {body:?}");
        }
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn at_the_most_that_interface_size_makes_of_a_window_the_cards_still_do_not_meet_and_stay_inside_the_page(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [410.0, 700.0, 900.0] {
            let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
            dressed(cx, handle, &view, crate::config::UiScale::MOST, appearance);
            let boxes = narrow(cx, handle, width, 800.0);
            let (glass, classic, note) = row(&boxes);
            let body = boxes.at("settings-body");
            let at = format!("{appearance:?} at {width} points, 140 per cent");
            assert!(!meet(glass, classic), "{at}: the cards do not meet: {glass:?} {classic:?}");
            assert!(!meet(note, glass) && !meet(note, classic), "{at}: the note {note:?} is under the cards {glass:?} {classic:?}");
            for (name, spot) in [("Glass", glass), ("Classic", classic), ("the note", note)] {
                assert!(spot.x >= body.x - 1.0 && spot.right() <= body.right() + 1.0, "{at}: {name} {spot:?} is inside the page {body:?}");
            }
            whole_again();
        }
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_picks_a_style_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "style-card-glass");
    touch(cx, handle, &view, "style-card-classic");
    assert_eq!(*picked.borrow(), [Pick::InterfaceStyle(InterfaceStyle::Glass), Pick::InterfaceStyle(InterfaceStyle::Classic)]);
    // The row's old name for a choice of two segments is gone with them.
    assert!(!drawn(cx, handle).has("interface-style-glass"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_arrows_go_from_card_to_card_and_pick_and_enter_and_space_pick_the_card_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let glass = Pick::InterfaceStyle(InterfaceStyle::Glass);
    let classic = Pick::InterfaceStyle(InterfaceStyle::Classic);
    let press = |cx: &mut TestAppContext, key: &str| -> String {
        tap(cx, handle, key);
        keyboard_is(cx, &view).0
    };
    assert!(tab_to(cx, handle, &view, "style-card-glass", 250), "Tab comes to the first card");
    assert_eq!(press(cx, "right"), "style-card-classic", "the keyboard goes with the choice");
    assert_eq!(*picked.borrow(), std::slice::from_ref(&classic));
    assert_eq!(press(cx, "right"), "style-card-glass", "from the last it comes round to the first");
    assert_eq!(press(cx, "left"), "style-card-classic", "and back the other way");
    assert_eq!(press(cx, "home"), "style-card-glass");
    assert_eq!(press(cx, "end"), "style-card-classic");
    assert_eq!(*picked.borrow(), [classic.clone(), glass.clone(), classic.clone(), glass.clone(), classic.clone()]);
    // Enter and Space choose the card that has the keyboard, which stays on it.
    picked.borrow_mut().clear();
    assert_eq!(press(cx, "space"), "style-card-classic");
    assert!(!picked.borrow().is_empty() && picked.borrow().iter().all(|pick| *pick == classic), "{:?}", picked.borrow());
    picked.borrow_mut().clear();
    assert_eq!(press(cx, "left"), "style-card-glass");
    picked.borrow_mut().clear();
    assert_eq!(press(cx, "enter"), "style-card-glass");
    assert!(!picked.borrow().is_empty() && picked.borrow().iter().all(|pick| *pick == glass), "{:?}", picked.borrow());
}

#[cfg(unix)]
#[gpui_kit::test]
fn under_reduce_transparency_the_glass_card_is_dimmed_and_the_note_says_classic_is_used(cx: &mut TestAppContext) {
    let wear_glass = Config { interface_style: InterfaceStyle::Glass, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &wear_glass);
    // Without the setting the note is the plain one and no card is dimmed.
    let said_now = said(cx, &view);
    assert!(said_now.contains("interface style: glass; cards: glass, classic; miniatures of: dark; note: Glass lets the desktop show faintly through the window"), "{said_now}");
    // (Declared after the window's guard, so that it is put back before another window test can start.)
    let _pretend = Pretend::reduce_transparency();
    let said_now = said(cx, &view);
    assert!(
        said_now.contains("interface style: glass; cards: glass (dimmed), classic; miniatures of: dark; note: Reduce transparency is on in System Settings: Classic is used"),
        "{said_now}"
    );
    // The card is dimmed and not taken away: it can still be chosen, for the day the setting of the system is off.
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "style-card-glass");
    assert_eq!(*picked.borrow(), [Pick::InterfaceStyle(InterfaceStyle::Glass)]);
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_the_words_of_the_two_styles(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["interface style", "glass", "classic", "translucent", "see through"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Interface style"), "{query:?}: {found:?}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_scheme_that_is_put_on_while_the_settings_are_open_is_the_one_the_miniatures_are_drawn_in_from_the_same_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut seen = Vec::new();
    for id in ["dark", "nord", "light", "solarized-light", "dark"] {
        let scheme = crate::theme::schemes::find(id).expect("a scheme of the catalogue");
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::from_scheme(scheme), cx))).expect("the window is open");
        // No frame is drawn between the change and the question: the miniatures are made of the theme the window wears, not of a copy.
        seen.push(said(cx, &view).lines().find(|line| line.contains("miniatures of: ")).expect("the row says it").trim().to_string());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("style-card-glass") && boxes.has("style-card-classic"), "{id}: both cards are drawn");
    }
    for (line, id) in seen.iter().zip(["dark", "nord", "light", "solarized-light", "dark"]) {
        assert!(line.contains(&format!("miniatures of: {id};")), "{line}");
    }
}
