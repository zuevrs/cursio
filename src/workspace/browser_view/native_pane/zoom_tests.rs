//! The zoom that a page of the person's own opens at (`browser_zoom`): a new tab is given it, the web view of the tab is told it once, `Actual size` of the page goes back to it, and a step
//! goes on from it. When the file says nothing the web view is told nothing at the opening (a page is not given a zoom that it has), as it always was. A window of the test platform with a
//! stand-in for the system's web view that keeps the zooms it was told.
use super::scene_tests::{with_pages_seen, with_zoom_setting};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_page_opens_at_the_zoom_the_file_says_and_the_web_view_is_told_it_and_actual_size_comes_back_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_zoom_setting(cx, 125);
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 125%", "the first tab opens at the zoom of the file");
    assert_eq!(*went.zoomed.borrow(), [1.25], "the web view of the tab is told the zoom once, when the tab is made");

    // A step goes on from the zoom the page has, and Actual size comes back to the zoom the person chose to open at (and is told to the web view as a step is).
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(1, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 150%");
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(0, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 125%", "Actual size is the zoom the page opens at");
    assert_eq!(*went.zoomed.borrow(), [1.25, 1.5, 1.25]);

    // A tab that is made later opens at it too, and its zoom is its own: the first tab keeps the one it has.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(None, window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 125%");
    assert_eq!(*went.zoomed.borrow(), [1.25, 1.5, 1.25, 1.25], "the second tab is told its zoom as the first was");
}

#[gpui_kit::test]
fn a_zoom_that_is_a_page_as_it_is_tells_the_web_view_nothing_when_the_page_opens_and_actual_size_is_that_size(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 100%");
    assert!(went.zoomed.borrow().is_empty(), "the file says nothing: the web view keeps the zoom it has, as it always did: {:?}", went.zoomed.borrow());
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(-1, cx))).expect("the window is open");
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(0, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 100%");
    assert_eq!(*went.zoomed.borrow(), [0.9, 1.0]);
}

#[gpui_kit::test]
fn a_zoom_of_the_file_outside_the_steps_is_held_to_their_two_ends_when_a_page_opens(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, went) = with_zoom_setting(cx, 4000);
    assert_eq!(cx.update(|cx| ws.read(cx).native_zoom_head()), "Zoom 300%", "the config holds the number to the ends, and so does the page that is given it");
    assert_eq!(*went.zoomed.borrow(), [3.0]);
}
