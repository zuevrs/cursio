//! Settings, Appearance: the row `Interface style` is the two words Glass and Classic of one track, and the miniature of the window over the first card is drawn in the style that is worn
//! (`miniature.rs`; `build119` made them two cards with a miniature each). The track stays inside the page at every width and size of the interface; a press picks a style and the arrows
//! go from word to word and pick, with the keyboard staying on the row; where the system takes the Glass away (Reduce transparency) the miniature is Classic and the line under it says why;
//! the search finds the row by the words of the two styles.

// The words are of the Glass and the Classic, and the Glass is where the system lets the desktop through (`theme::glass_supported`, a Mac): where it is not, the row has the one word that is left, and
// the tests of the pair are not there either (all but the search, which finds the row by its words on any system).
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

/// The two words, the miniature and the line under it, as the eye sees them.
#[cfg(unix)]
fn row(boxes: &Drawn) -> (Spot, Spot, Spot) {
    (boxes.at("style-card-glass"), boxes.at("style-card-classic"), boxes.at("miniature"))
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

/// What the window's owner does with a pick (it writes it to the config and tells the window), done by hand: the pick is only heard here.
#[cfg(unix)]
fn owner_sets(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, style: InterfaceStyle) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config.interface_style = style;
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_two_words_stand_in_the_page_under_the_miniature_at_every_width_and_size(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        for (width, percent) in [(900.0, crate::config::UiScale::WHOLE), (410.0, crate::config::UiScale::WHOLE), (350.0, crate::config::UiScale::WHOLE), (300.0, crate::config::UiScale::WHOLE), (410.0, crate::config::UiScale::MOST), (900.0, crate::config::UiScale::MOST)] {
            let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
            dressed(cx, handle, &view, percent, appearance);
            let boxes = narrow(cx, handle, width, 800.0);
            let (glass, classic, picture) = row(&boxes);
            let body = boxes.at("settings-body");
            let at = format!("{appearance:?} at {width} points, {percent} per cent");
            assert!(!meet(glass, classic), "{at}: the words do not meet: {glass:?} {classic:?}");
            assert!(glass.right() <= classic.x + 1.0 || glass.bottom() <= classic.y + 1.0, "{at}: Glass is the first word, before Classic: {glass:?} {classic:?}");
            for (name, spot) in [("Glass", glass), ("Classic", classic), ("the miniature", picture)] {
                assert!(spot.x >= body.x - 1.0 && spot.right() <= body.right() + 1.0, "{at}: {name} {spot:?} is inside the page {body:?}");
            }
            assert!(glass.y >= picture.bottom() - 1.0 && classic.y >= picture.bottom() - 1.0, "{at}: the words are under the miniature: {picture:?} {glass:?} {classic:?}");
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
fn the_arrows_go_from_word_to_word_and_pick_while_the_keyboard_stays_on_the_row(cx: &mut TestAppContext) {
    let wear_glass = Config { interface_style: InterfaceStyle::Glass, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &wear_glass);
    let (picked, _listening) = listen(cx, &view);
    let (glass, classic) = (Pick::InterfaceStyle(InterfaceStyle::Glass), Pick::InterfaceStyle(InterfaceStyle::Classic));
    assert!(tab_to(cx, handle, &view, "style-card", 250), "Tab comes to the row of the style, once");
    // Each key picks the word it goes to, and the owner of the window then writes it, so that the next key goes on from there (the rule of every row of choices: `keys::choice_key`).
    for (key, pick, now) in [
        ("right", &classic, InterfaceStyle::Classic),
        ("right", &glass, InterfaceStyle::Glass),
        ("left", &classic, InterfaceStyle::Classic),
        ("home", &glass, InterfaceStyle::Glass),
        ("end", &classic, InterfaceStyle::Classic),
    ] {
        tap(cx, handle, key);
        assert_eq!(picked.borrow().last(), Some(pick), "{key} picks {pick:?}");
        assert_eq!(keyboard_is(cx, &view).0, "style-card", "{key}: the keyboard stays on the row");
        owner_sets(cx, handle, &view, now);
    }
    assert_eq!(picked.borrow().len(), 5, "one pick for each key: {:?}", picked.borrow());
}

#[cfg(unix)]
#[gpui_kit::test]
fn under_reduce_transparency_the_miniature_is_classic_and_the_line_under_it_says_classic_is_used(cx: &mut TestAppContext) {
    let wear_glass = Config { interface_style: InterfaceStyle::Glass, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &wear_glass);
    // Without the setting the miniature is glass, nothing is said under it and no word is taken away.
    let said_now = said(cx, &view);
    assert!(said_now.contains("interface style: glass; choices: glass, classic; miniature: "), "{said_now}");
    assert!(said_now.contains(", glass, tabs "), "the window is glass and so is the picture of it: {said_now}");
    assert!(!drawn(cx, handle).has("style-note"), "nothing to explain while the window is what the person asked for");
    // (Declared after the window's guard, so that it is put back before another window test can start.)
    let _pretend = Pretend::reduce_transparency();
    let said_now = said(cx, &view);
    assert!(said_now.contains("interface style: glass; choices: glass (not used), classic; miniature: "), "{said_now}");
    assert!(said_now.contains(", classic, tabs "), "the window is Classic and so is the picture of it: {said_now}");
    assert!(said_now.contains("note: Reduce transparency is on in System Settings: Classic is used"), "{said_now}");
    let boxes = drawn(cx, handle);
    let (picture, note) = (boxes.at("miniature"), boxes.at("style-note"));
    assert!(note.y >= picture.bottom() - 1.0, "the line is under the picture: {note:?} {picture:?}");
    // Glass is not taken away: it can still be chosen, for the day the setting of the system is off.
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
fn a_scheme_that_is_put_on_while_the_settings_are_open_is_the_one_the_miniature_is_drawn_in_from_the_same_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut seen = Vec::new();
    for id in ["dark", "nord", "light", "solarized-light", "dark"] {
        let scheme = crate::theme::schemes::find(id).expect("a scheme of the catalogue");
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::from_scheme(scheme), cx))).expect("the window is open");
        // No frame is drawn between the change and the question: the miniature is made of the theme the window wears, not of a copy.
        seen.push(said(cx, &view).lines().find(|line| line.contains("miniature: ")).expect("the row says it").trim().to_string());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("style-card-glass") && boxes.has("style-card-classic") && boxes.has("miniature"), "{id}: both words and the picture are drawn");
    }
    for (line, id) in seen.iter().zip(["dark", "nord", "light", "solarized-light", "dark"]) {
        assert!(line.contains(&format!("miniature: {id} (")), "{line}");
    }
}
