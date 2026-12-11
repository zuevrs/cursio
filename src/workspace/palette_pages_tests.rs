//! The pages of the one search keep their place (b5086). A command that opens another list puts the page it was picked on behind the new one; Escape, or a Backspace on an empty line, brings that page
//! back as it was left, with its words and the row that was lit; and a pick that ends the search, a click outside it or the key that opened it lets every page go. Real keys through GPUI's input
//! path with the app's own keys, in a window of three tabs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::testkit::steps::{press_keys as press, settle};
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of three tabs, the first in front, with the app's keys.
pub(super) fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=3_u32 {
            tab_of(&mut ws, &[id], &format!("pages {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// The keys that type `words`: its letters, and `space` for a blank.
fn typing(words: &str) -> String {
    words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect::<Vec<_>>().join(" ")
}

/// Whether the front page is the one search, what is typed in it, the row that is lit there, how many pages stand behind it, and whether there is a page at all.
pub(super) fn standing(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (bool, String, usize, usize, bool) {
    cx.update(|cx| {
        let ws = view.read(cx);
        let front = ws.palette.as_ref().map(|palette| palette.read(cx));
        (front.is_some_and(|palette| palette.is_one()), front.map(|palette| palette.typed(cx)).unwrap_or_default(), front.map_or(0, |palette| palette.lit_of().0), ws.goto.pages.len(), front.is_some())
    })
}

/// A row of the front page is picked, as a click on it does: the page says so, and the window hears it.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, choice: Choice) {
    let palette = cx.update(|cx| view.read(cx).palette.clone().expect("a page is open"));
    cx.update(|cx| palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice, alternate: false, other: false })));
    settle(cx, handle);
}

/// The front page is the picker of looks, which the command `Change theme...` opens.
pub(super) fn is_picker(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.as_ref().is_some_and(|palette| palette.read(cx).is_themes()))
}

/// The search with `words` typed and the row after the first lit, then the command that opens the picker of looks picked in it.
pub(super) fn into_the_picker(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) -> (String, usize) {
    press(cx, handle, "cmd-p");
    press(cx, handle, &typing(words));
    press(cx, handle, "down");
    let (one, typed, lit, pages, _) = standing(cx, view);
    assert!(one && pages == 0, "the one search is open on its own: {one} {pages}");
    pick(cx, handle, view, Choice::Command(Command::ChangeTheme));
    (typed, lit)
}

#[gpui_kit::test]
fn escape_on_a_page_that_a_command_opened_goes_back_to_the_search_as_it_was_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (typed, lit) = into_the_picker(cx, handle, &view, "pages");
    assert!(is_picker(cx, &view), "the picker of looks is in front");
    assert_eq!(standing(cx, &view).3, 1, "and the search stands behind it");
    press(cx, handle, "escape");
    assert_eq!(standing(cx, &view), (true, typed, lit, 0, true), "the search is back with its words and the row that was lit");
    press(cx, handle, "escape");
    assert!(!standing(cx, &view).4, "Escape on the first page puts the search away");
}

#[gpui_kit::test]
fn backspace_on_an_empty_line_goes_back_a_page_as_escape_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (typed, lit) = into_the_picker(cx, handle, &view, "pages");
    press(cx, handle, "backspace");
    assert_eq!(standing(cx, &view), (true, typed, lit, 0, true), "the key with nothing to take goes back a page");
    // On the first page it takes a letter, as it always did, and does not put the search away.
    press(cx, handle, "backspace");
    let (_, typed_now, ..) = standing(cx, &view);
    assert_eq!(typed_now, "page", "with words in the line it takes a letter");
    assert!(standing(cx, &view).4);
}

#[gpui_kit::test]
fn a_pick_that_ends_the_search_lets_the_pages_behind_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    into_the_picker(cx, handle, &view, "pages");
    assert_eq!(standing(cx, &view).3, 1);
    // A look is chosen in the picker: nothing else opens, the search is over.
    press(cx, handle, "enter");
    let (_, _, _, pages, open) = standing(cx, &view);
    assert!(!open, "the pick put the picker away");
    assert_eq!(pages, 0, "and no page is left behind it");
}

#[gpui_kit::test]
fn a_click_outside_and_the_key_that_opened_the_search_let_every_page_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    into_the_picker(cx, handle, &view, "pages");
    let palette = cx.update(|cx| view.read(cx).palette.clone().expect("the picker is open"));
    cx.update(|cx| palette.update(cx, |_, cx| cx.emit(PaletteEvent::Dismiss)));
    settle(cx, handle);
    let (_, _, _, pages, open) = standing(cx, &view);
    assert!(!open && pages == 0, "a click outside the card puts all of it away: {open} {pages}");
    into_the_picker(cx, handle, &view, "pages");
    press(cx, handle, "cmd-p");
    let (_, _, _, pages, open) = standing(cx, &view);
    assert!(!open && pages == 0, "the key that opens the search closes it, with every page: {open} {pages}");
}

#[gpui_kit::test]
fn a_search_that_was_opened_on_its_own_has_no_page_to_go_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    press(cx, handle, &typing("pages"));
    assert_eq!(standing(cx, &view).3, 0);
    press(cx, handle, "escape");
    assert!(!standing(cx, &view).4, "Escape puts it away");
}
