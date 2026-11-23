//! Select element on the person's own page (`native_pane.rs`, `annotating.rs`), in a window of the test platform with a stand-in for the system's web view. After `Select element` and a
//! click on an element the rest of the window took no press, only the page did (his A1062d, 2026-11-22). What the system's view does with a press is not here, the stand-in has no
//! view (that is a script on a real one, `browser_native_gui.sh`); this is what the window does around it: the picker is over when the page has answered, the page's container stays where
//! the page's card put it, and a control outside the page still takes its press. The card of rows under the address field is put away by Escape and by a press elsewhere (his A1062e); where
//! it hangs is read from the real view by `browser_native_gui.sh`.
use super::scene_tests::{SEEN, press, rows_now, type_in_the_field, with_pages_seen};
use super::*;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;
// What only the tests of a Mac use (they are `cfg(target_os = "macos")`) stands under the same cfg: nothing is left unused where they are not built.
#[cfg(target_os = "macos")]
use super::scene_tests::{Scene, the_field_has_the_keyboard};
#[cfg(target_os = "macos")]
use crate::browser::native::model::TabId;
#[cfg(target_os = "macos")]
use crate::browser::native::pick as picker;
#[cfg(target_os = "macos")]
use crate::workspace::float_window_tests::settle;
#[cfg(target_os = "macos")]
use gpui_kit::AnyWindowHandle;

/// A window with a Browser tab in front, a page open in it and the keyboard with the page: what a person has when they begin to pick.
#[cfg(target_os = "macos")]
fn with_the_page_in_front(cx: &mut TestAppContext) -> Scene {
    let scene = with_pages_seen(cx, &[]);
    // The scene opens the address field; Escape with no words typed gives the keyboard to the page, as it does for a person.
    press(cx, scene.1, "escape");
    assert!(!the_field_has_the_keyboard(cx, scene.1, &scene.2), "the page has the keyboard");
    scene
}

#[cfg(target_os = "macos")]
fn tab_and_nonce(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (TabId, String) {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the pages are native");
        (native.current, native.nonce.clone())
    })
}

/// What the script of the pick says when an element was clicked in the page (`browser::native::pick::decode`).
#[cfg(target_os = "macos")]
fn the_page_says_an_element_was_picked(nonce: &str, shift: bool) -> String {
    serde_json::json!({
        "k": "pick", "nonce": nonce, "x": 40, "y": 60, "shift": shift, "vw": 900, "vh": 600,
        "node": {"nodeType": 1, "nodeName": "BUTTON", "localName": "button", "attributes": ["id", "buy"], "childNodeCount": 1,
                 "children": [{"nodeType": 3, "nodeName": "#text", "nodeValue": "Buy"}]},
        "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": "Buy", "reading": null
    })
    .to_string()
}

#[cfg(target_os = "macos")]
fn the_page_speaks(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, said: &str) {
    let (tab, _) = tab_and_nonce(cx, ws);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_script_said(tab, said, cx)));
    settle(cx, handle);
}

#[cfg(target_os = "macos")]
fn picker_is_on(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).browser.annotate.is_on())
}

#[cfg(target_os = "macos")]
fn foot_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| ws.read(cx).browser.said.as_ref().map(|(said, _)| said.clone()))
}

/// The pick, as far as the window goes: the button, the page's answer, and the state it leaves.
#[cfg(target_os = "macos")]
fn pick_once(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(picker_is_on(cx, ws), "Select element turned the picker on");
    let (_, nonce) = tab_and_nonce(cx, ws);
    the_page_speaks(cx, handle, ws, &the_page_says_an_element_was_picked(&nonce, false));
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn an_element_picked_in_a_tab_with_no_thread_is_copied_and_leaves_no_picker_in_the_window_or_in_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_the_page_in_front(cx);
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(picker_is_on(cx, &ws), "Select element turned the picker on");
    let (_, nonce) = tab_and_nonce(cx, &ws);
    settle(cx, handle);
    assert!(went.scripts.borrow().iter().any(|script| script.contains(&nonce)), "the page was given the script of the pick, with this session's word in it");

    the_page_speaks(cx, handle, &ws, &the_page_says_an_element_was_picked(&nonce, false));
    cx.update(|cx| {
        let annotate = &ws.read(cx).browser.annotate;
        assert!(!annotate.is_on(), "a click that is not Shift-clicked ends the picker");
        assert!(annotate.hover.is_none(), "no outline under the pointer is left in the window");
        assert!(annotate.numbers().is_empty(), "a tab with no Thread keeps no chip and no outline");
    });
    assert_eq!(foot_now(cx, &ws).as_deref(), Some(annotating::COPIED_ALONE), "the foot says that it was copied and that there was no Thread to add it to");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert!(copied.is_some_and(|words| words.contains("<browser_annotations>")), "the element's words are on the clipboard");
    assert_eq!(went.scripts.borrow().last().map(String::as_str), Some(picker::STOP), "and the page was told to take the listeners of the pick off");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_press_on_the_head_is_taken_after_a_pick_as_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_the_page_in_front(cx);
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(picker_is_on(cx, &ws), "Select element is taken before any pick");
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(!picker_is_on(cx, &ws), "and pressed again it lets go");

    pick_once(cx, handle, &ws);
    assert!(!picker_is_on(cx, &ws));
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(picker_is_on(cx, &ws), "Select element is taken again after the pick: a press outside the page is the window's");
    kit::click(cx, handle, "browser-", "browser-annotate");
    assert!(!picker_is_on(cx, &ws), "and pressed once more, it lets go");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_press_on_another_tab_of_the_window_is_taken_after_a_pick(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_the_page_in_front(cx);
    assert_eq!(cx.update(|cx| ws.read(cx).active), 1, "the Browser tab is in front, with the shell's tab behind it");
    pick_once(cx, handle, &ws);
    kit::click(cx, handle, "tab-", "tab-0");
    assert_eq!(cx.update(|cx| ws.read(cx).active), 0, "a press on the other tab, after the pick, brought it to the front");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_container_of_the_page_stays_where_the_card_put_it_before_the_pick_while_it_runs_and_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_the_page_in_front(cx);
    let head = kit::spots(cx, handle, "browser-url")["browser-url"];
    let place = || went.placed.borrow().last().cloned().flatten().expect("the page was put in a place");
    let before = place();
    assert!(f32::from(before.origin.y) >= head[1] + head[3] - 1.0, "the page stands under the head, not over it: {before:?} and the field at {head:?}");

    kit::click(cx, handle, "browser-", "browser-annotate");
    settle(cx, handle);
    assert_eq!(place(), before, "the picker being on does not move the page");

    let (_, nonce) = tab_and_nonce(cx, &ws);
    the_page_speaks(cx, handle, &ws, &the_page_says_an_element_was_picked(&nonce, false));
    kit::spots(cx, handle, "browser-");
    assert_eq!(place(), before, "the words that the foot says after the pick do not move the page or make its container larger");
    let window = cx.update_window(handle, |_, window, _| window.viewport_size()).expect("the window is open");
    assert!(before.size.width <= window.width && before.size.height <= window.height, "and it is smaller than the window: {before:?}");
}

/// The line that the description of a scripted run has for the card of rows, when it has one (a script reads the card there: after a press that changes nothing else the frame lists no controls).
fn the_card_line(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let mut out = String::new();
        ws.read(cx).native_describe(&mut out);
        out.lines().map(str::trim).find(|line| line.starts_with("native card:")).map(str::to_string)
    })
}

#[gpui_kit::test]
fn the_card_of_rows_is_put_away_by_escape_and_by_a_press_elsewhere(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    assert!(rows_now(cx, &ws).is_some(), "the card is up");
    let rows = rows_now(cx, &ws).map_or(0, |(rows, _)| rows.len());
    assert_eq!(the_card_line(cx, &ws), Some(format!("native card: {rows} rows, lit 0")), "and the description says so");
    press(cx, handle, "escape");
    assert_eq!(rows_now(cx, &ws), None, "Escape puts the card away");
    assert_eq!(the_card_line(cx, &ws), None, "and the description has no card");

    // The same words again would change nothing in the field; other ones do.
    type_in_the_field(cx, handle, &ws, "rus");
    assert!(rows_now(cx, &ws).is_some(), "typing brings it back");
    assert!(the_card_line(cx, &ws).is_some(), "and the description says so again");
    // A press on the page's own place, away from the card and from the field.
    kit::click(cx, handle, "browser-", "browser-page");
    assert_eq!(rows_now(cx, &ws), None, "a press elsewhere puts the card away");
    assert_eq!(the_card_line(cx, &ws), None, "and the description has no card");
}
