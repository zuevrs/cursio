//! A note of an element picked on the person's own page tells the size of the window that the page has: the page reads it from its own view when the element is picked (`pick.rs`), and its view is as
//! wide as the width of the tab, which a preset, a typed width, a reload and a try again leave as it was chosen. A window of the test platform with a stand-in for the system's web view that keeps
//! the rectangle it was put in; the stand-in page says its window as that rectangle over its zoom, as the system's view does, and no page runs. What the note says is read from the clipboard, where a pick
//! in a tab with no Thread leaves it. On the Mac, where the pick is made.
use super::scene_tests::{Went, press};
use super::width_tests::{choose, put, roomy};
use super::*;
use crate::browser::native::model::Change;
use crate::browser::native::width::PageWidth;
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const ADDRESS: &str = "http://127.0.0.1:3000/";

fn tab_and_nonce(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (TabId, String) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the pages are native");
        (native.current, native.nonce.clone())
    })
}

fn say(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, change: Change) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
}

/// The size of the window that the page has in the stand-in's view: the rectangle that the view was last put in (a page that is hidden keeps the one it had), over the zoom it was told.
fn its_window(went: &Went) -> (u32, u32) {
    let (_, _, wide, tall) = put(went);
    let zoom = went.zoomed.borrow().last().copied().unwrap_or(1.0);
    ((f64::from(wide) / zoom).round() as u32, (f64::from(tall) / zoom).round() as u32)
}

/// What the script of the pick says when an element is clicked, with the window that the page reads for itself (`innerWidth` and `innerHeight`).
fn the_page_says_an_element_was_picked(nonce: &str, window: (u32, u32)) -> String {
    serde_json::json!({
        "k": "pick", "nonce": nonce, "x": 40, "y": 60, "shift": false, "vw": window.0, "vh": window.1,
        "node": {"nodeType": 1, "nodeName": "BUTTON", "localName": "button", "attributes": ["id", "buy"], "childNodeCount": 1,
                 "children": [{"nodeType": 3, "nodeName": "#text", "nodeValue": "Buy"}]},
        "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": "Buy", "reading": null
    })
    .to_string()
}

/// The size of the viewport that the note says the element was in, as numbers.
fn viewport_in(note: &str) -> (u32, u32) {
    let line = note.lines().find(|line| line.contains("viewport")).unwrap_or_else(|| panic!("the note tells the viewport: {note}"));
    let after = line.split(" in a ").nth(1).unwrap_or_else(|| panic!("the line says what the box is in: {line}"));
    let numbers: Vec<u32> = after.split(|letter: char| !letter.is_ascii_digit()).filter_map(|digits| digits.parse().ok()).collect();
    assert!(numbers.len() >= 2, "a width and a height: {line}");
    (numbers[0], numbers[1])
}

/// The person presses Select element and clicks in the page, and the page answers with the window it reads for itself now. The window that the page had and the viewport that the note says come back.
fn picks(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, went: &Went) -> ((u32, u32), (u32, u32)) {
    // What is on the clipboard from the pick before is put away, so that a pick that came to nothing is not read as this one.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    kit::click(cx, handle, "browser-", "browser-annotate");
    let (tab, nonce) = tab_and_nonce(cx, ws);
    let window = its_window(went);
    let said = the_page_says_an_element_was_picked(&nonce, window);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_script_said(tab, &said, cx)));
    settle(cx, handle);
    let note = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the note is on the clipboard");
    (window, viewport_in(&note))
}

/// The page's width as the window knows it: the tab's width and the width the page has now in CSS pixels.
fn width_known(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (PageWidth, Option<(u32, bool)>) {
    cx.update(|cx| (ws.read(cx).browser_width(), ws.read(cx).browser_width_now()))
}

#[gpui_kit::test]
fn the_note_of_a_picked_element_has_the_width_that_was_chosen_through_a_preset_a_typed_width_a_reload_and_a_try_again(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    press(cx, handle, "escape");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate(ADDRESS.to_string(), window, cx))).expect("the window is open");
    let (tab, _) = tab_and_nonce(cx, &ws);
    say(cx, &ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    settle(cx, handle);

    // A phone's width: the page's window is that wide, and so is the viewport that the note gives.
    choose(cx, handle, &ws, PageWidth::Phone);
    let (window, told) = picks(cx, handle, &ws, &went);
    assert_eq!((window.0, told), (390, window), "the note's viewport is the window the page had");
    assert_eq!(width_known(cx, &ws), (PageWidth::Phone, Some((390, true))));

    // A reload begins, and while it is on its way the width is changed from the preset to a typed one. The callbacks of that reload come after the change, late: they say what a page says of itself, and
    // none of them is a size, so the width that was chosen last is the width the page has.
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, _| ws.browser_send(Cmd::Reload))).expect("the window is open");
    assert_eq!(went.moves.borrow().last(), Some(&Go::Reload));
    say(cx, &ws, tab, Change::Loading(true));
    choose(cx, handle, &ws, PageWidth::chosen(500));
    say(cx, &ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, &ws, tab, Change::Title("App".to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    settle(cx, handle);
    let (window, told) = picks(cx, handle, &ws, &went);
    assert_eq!((window.0, told), (500, window), "after the change and the late callbacks of the reload before it, the note's viewport is the typed width");
    assert_eq!(width_known(cx, &ws), (PageWidth::chosen(500), Some((500, true))));

    // The page does not load, and the person tries again: the same address is asked for, the load begins and the page is put in its place again at the width it had.
    say(cx, &ws, tab, Change::Loading(true));
    say(cx, &ws, tab, Change::Failed("the connection was refused".to_string()));
    settle(cx, handle);
    kit::click(cx, handle, "native-", "native-try-again");
    assert_eq!(went.moves.borrow().last(), Some(&Go::Url(ADDRESS.to_string())), "a page that did not load is asked for by its address");
    say(cx, &ws, tab, Change::Loading(true));
    say(cx, &ws, tab, Change::Url(ADDRESS.to_string()));
    say(cx, &ws, tab, Change::Loading(false));
    settle(cx, handle);
    assert!(went.placed.borrow().last().is_some_and(Option::is_some), "the page is in its place again");
    let (window, told) = picks(cx, handle, &ws, &went);
    assert_eq!((window.0, told), (500, window), "after the try again the note's viewport is still the typed width");
    assert_eq!(width_known(cx, &ws), (PageWidth::chosen(500), Some((500, true))));

    // Back to the panel's width: the page has the whole place, and the note says that window, with nothing narrowed.
    choose(cx, handle, &ws, PageWidth::Panel);
    let card = cx.update(|cx| ws.read(cx).browser.area.get());
    let (window, told) = picks(cx, handle, &ws, &went);
    assert_eq!((window.0, told), (card.2.round() as u32, window), "the panel's width is the width of the place");
    assert_eq!(width_known(cx, &ws), (PageWidth::Panel, Some((window.0, true))));
}
