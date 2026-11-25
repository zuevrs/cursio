//! The place of the person's page has no fill of its own where no page is drawn: a tab with nothing opened, a load that failed, and the card of the history stand on the pane's own ground, the one
//! the head stands on, and not in a darker well of another colour (his A1085a, 2026-11-24, «браузер некрасиво выглядит»: a black page under a grey head). The system's view is told the colour of the
//! pane's ground, so that what it shows before its page has painted is that and not the system's white.
use super::head_like_thread_tests::{a_well_is_painted, frames, native_browser_with};
use super::native_pane::ground_bytes;
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::{Go, Host};
use crate::workspace::popover_kit as kit;
use gpui_kit::{Bounds, Pixels, TestAppContext};
use std::cell::Cell;

/// A host that does nothing and notes the colour that the window gave it for the ground under its pages.
struct Grounded(Rc<Cell<Option<[u8; 4]>>>);

impl Host for Grounded {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, _to: Go) {}
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, _tab: TabId, _source: &str) {}
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, _on: bool) {}
    fn has_focus(&self) -> bool {
        false
    }
    fn clear_data(&self) {}
    fn ground(&self, rgba: [u8; 4]) {
        self.0.set(Some(rgba));
    }
}

#[test]
fn the_colour_given_to_the_system_s_view_is_the_colours_own_and_whole_even_where_the_colour_lets_the_desktop_through() {
    let see_through = gpui_kit::hsla(0.6, 0.5, 0.5, 0.25);
    let rgb = see_through.to_rgb();
    let bytes = ground_bytes(see_through);
    assert_eq!(bytes[3], 255, "a view is opaque: the card's own colour, not the colour it has over a desktop");
    assert_eq!(bytes[0], (rgb.r * 255.0).round() as u8);
    assert_eq!(bytes[1], (rgb.g * 255.0).round() as u8);
    assert_eq!(bytes[2], (rgb.b * 255.0).round() as u8);
    assert_eq!(ground_bytes(gpui_kit::hsla(0.0, 0.0, 0.0, 1.0)), [0, 0, 0, 255]);
    assert_eq!(ground_bytes(gpui_kit::hsla(0.0, 0.0, 1.0, 1.0)), [255, 255, 255, 255]);
}

#[gpui_kit::test]
fn the_pane_tells_the_view_the_colour_of_its_card_in_every_frame(cx: &mut TestAppContext) {
    let told = Rc::new(Cell::new(None));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Grounded(told.clone())));
    frames(cx, handle);
    let card = cx.update(|cx| ws.read(cx).theme.card);
    assert_eq!(told.get(), Some(ground_bytes(card)), "the view under the page is given the colour the pane's card has");
}

/// The page's place is not a well: no solid fill that is exactly its box is painted (the pane's own card is painted under the head and the page both, and is bigger than the place).
fn the_place_has_no_fill_of_its_own(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, name: &'static str, what: &str) {
    let place = kit::spots(cx, handle, "browser-page")["browser-page"];
    assert!(place[2] > 100.0 && place[3] > 100.0, "{what}: the page's place is a place: {place:?}");
    assert!(!a_well_is_painted(cx, handle, place), "{what}: the page's place is the pane's ground and not a well of its own ({name}): {place:?}");
}

#[gpui_kit::test]
fn a_tab_with_nothing_opened_a_load_that_failed_and_the_history_card_have_the_panes_ground_under_them(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Grounded(Rc::default())));
    let tab: TabId = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    // A page that is there: its place is the view's, with nothing painted by the window under it.
    frames(cx, handle);
    the_place_has_no_fill_of_its_own(cx, handle, "browser-page", "a page");
    // Nothing opened.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::Url(String::new()), cx)));
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "browser-page").contains_key("browser-page"));
    the_place_has_no_fill_of_its_own(cx, handle, "browser-page", "a tab with nothing opened");
    // A load that failed.
    for change in [Change::Loading(true), Change::Url("http://127.0.0.1:8939/".to_string()), Change::Failed("the connection was refused".to_string()), Change::Url(String::new()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    frames(cx, handle);
    assert!(kit::spots(cx, handle, "state-native-failed").contains_key("state-native-failed"), "the failure is said in the place");
    the_place_has_no_fill_of_its_own(cx, handle, "browser-page", "a load that failed");
    // The card of the history.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_history_over_the_page(cx)));
    frames(cx, handle);
    let sheet = kit::spots(cx, handle, "native-sheet")["native-sheet"];
    assert!(!a_well_is_painted(cx, handle, sheet), "the history stands on the pane's ground and not in a well of its own: {sheet:?}");
}
