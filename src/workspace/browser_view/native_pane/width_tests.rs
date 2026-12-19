//! The width that a page of the person's own is laid out at (`page_width.rs`): the system's view is given a narrower rectangle in the middle of the page's place, the width is the tab's and not the
//! page's (a reload, a new address, a zoom and another tab leave it), a width that does not fit gives the page all of its place, and the card takes a typed width. A window of the test platform with a
//! stand-in for the system's web view that keeps the rectangles it was given (`scene_tests.rs`).
use super::scene_tests::{Went, with_pages_seen};
use crate::browser::native::width::PageWidth;
use crate::browser::Cmd;
use crate::workspace::float_window_tests::settle;
use crate::workspace::menus::LineDo;
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use super::*;

/// The rectangle that the web view was last put in, as (left, top, wide, tall) in points.
pub(super) fn put(went: &Went) -> (f32, f32, f32, f32) {
    let bounds: Bounds<Pixels> = went.placed.borrow().iter().rev().find_map(|bounds| *bounds).expect("the page was put in its place");
    (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height))
}

/// The page's place as the window drew it last: the whole of the card that the page stands in.
fn place(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (f32, f32, f32, f32) {
    cx.update(|cx| ws.read(cx).browser.area.get())
}

/// The scene with a window wide enough for a tablet's width and narrower than the widest that can be asked for.
pub(super) fn roomy(cx: &mut TestAppContext) -> super::scene_tests::Scene {
    let scene = with_pages_seen(cx, &[]);
    cx.update_window(scene.1, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(2000.0), gpui_kit::px(900.0)))).expect("the window is open");
    settle(cx, scene.1);
    scene
}

pub(super) fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, width: PageWidth) {
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.browser_choose_width(width, cx))).expect("the window is open");
    settle(cx, handle);
}

/// The lines of the `...` that choose the width: (key, checked, pressable).
fn width_lines(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<(String, bool, bool)> {
    cx.update(|cx| {
        ws.read(cx).page_menu_groups().into_iter().flatten().filter(|line| line.key.starts_with("page-width-")).map(|line| (line.key, line.checked, line.enabled)).collect()
    })
}

#[gpui_kit::test]
fn a_chosen_width_puts_the_web_view_in_a_narrower_rectangle_in_the_middle_of_the_place_and_the_panel_gives_the_place_back(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    let card = place(cx, &ws);
    assert!(card.2 > 800.0, "the scene has room for a tablet: {card:?}");
    assert_eq!(put(&went), card, "the panel's width is the whole place, as it always was");

    choose(cx, handle, &ws, PageWidth::Phone);
    let (card, phone) = (place(cx, &ws), put(&went));
    assert_eq!(phone.2, 390.0);
    assert_eq!(phone.0, card.0 + ((card.2 - 390.0) / 2.0).floor(), "the page stands in the middle of its place");
    assert_eq!((phone.1, phone.3), (card.1, card.3), "only the width of the page changes, not where its top is or how tall it is");

    choose(cx, handle, &ws, PageWidth::Tablet);
    assert_eq!(put(&went).2, 768.0);

    choose(cx, handle, &ws, PageWidth::chosen(500));
    assert_eq!(put(&went).2, 500.0);

    choose(cx, handle, &ws, PageWidth::Panel);
    assert_eq!(put(&went), place(cx, &ws), "the place is given back whole");
}

#[gpui_kit::test]
fn the_window_asks_where_the_page_is_by_the_rectangle_the_web_view_has(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    choose(cx, handle, &ws, PageWidth::Phone);
    let page = cx.update(|cx| ws.read(cx).native_page_place());
    assert_eq!(page, put(&went), "a press in the ground at the side of a narrow page is not a press on the page (a pick ends there), and one on the page is");
    let (left, top, wide, tall) = page;
    let card = place(cx, &ws);
    assert!(left > card.0 && left + wide < card.0 + card.2, "there is ground at both sides of the page");
    assert_eq!((top, tall), (card.1, card.3));

    choose(cx, handle, &ws, PageWidth::Panel);
    assert_eq!(cx.update(|cx| ws.read(cx).native_page_place()), place(cx, &ws));
}

#[gpui_kit::test]
fn the_width_is_the_tabs_own_and_a_reload_a_new_address_and_a_zoom_leave_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    choose(cx, handle, &ws, PageWidth::Phone);

    handle.update(cx, |_, _, cx| ws.update(cx, |ws, _| ws.browser_send(Cmd::Reload))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(put(&went).2, 390.0, "a reload is the same page in the same window");

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate("https://example.org/".to_string(), window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::Phone, "a new address in the tab is a new page in the same width");
    assert_eq!(put(&went).2, 390.0);

    // A page that is zoomed has the same width in its own pixels, so its frame is as many points wider as it is zoomed.
    handle.update(cx, |_, _, cx| ws.update(cx, |ws, cx| ws.native_zoom(1, cx))).expect("the window is open");
    settle(cx, handle);
    let zoom = cx.update(|cx| ws.read(cx).native_tab().map(|tab| tab.page.zoom)).expect("a tab is in front");
    assert!(zoom > 1.0);
    assert_eq!(put(&went).2, (390.0 * zoom).round() as f32);
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width_now()), Some((390, true)), "the page still reads 390 of its own pixels");
}

#[gpui_kit::test]
fn another_tab_has_the_panels_width_and_the_first_keeps_the_one_it_was_given(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    let first = cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.current)).expect("the pages are made");
    choose(cx, handle, &ws, PageWidth::Tablet);

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(None, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::Panel, "a tab that is new has all its place");

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_select_tab(first, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::Tablet);
    assert_eq!(put(&went).2, 768.0, "the page comes back to the front in the width it was left in");
}

#[gpui_kit::test]
fn a_width_that_the_place_has_not_room_for_gives_the_page_all_of_it_and_the_window_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    choose(cx, handle, &ws, PageWidth::chosen(3000));
    let card = place(cx, &ws);
    assert_eq!(put(&went), card, "no room is made up: the page has what the place has");
    let (css, fits) = cx.update(|cx| ws.read(cx).browser_width_now()).expect("the page has a size");
    assert!(!fits);
    assert_eq!(css, card.2.round() as u32, "the page reads the width that it has, not the one that was asked");
    let mut said = String::new();
    cx.update(|cx| ws.read(cx).width_describe(&mut said));
    assert!(said.contains("fits false"), "a scripted run is told: {said}");
}

#[gpui_kit::test]
fn the_menu_checks_the_one_line_that_is_chosen_and_has_a_heading_that_is_no_line_to_press(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _went) = roomy(cx);
    let checked = |lines: &[(String, bool, bool)]| lines.iter().filter(|(_, on, _)| *on).map(|(key, _, _)| key.clone()).collect::<Vec<_>>();
    let lines = width_lines(cx, &ws);
    assert_eq!(lines.iter().map(|(key, _, _)| key.as_str()).collect::<Vec<_>>(), ["page-width-head", "page-width-panel", "page-width-phone", "page-width-tablet", "page-width-custom"]);
    assert_eq!(checked(&lines), ["page-width-panel"]);
    assert!(!lines[0].2, "the heading says what the page has and is no line to press");
    assert!(lines[1..].iter().all(|(_, _, pressable)| *pressable));

    choose(cx, handle, &ws, PageWidth::Tablet);
    assert_eq!(checked(&width_lines(cx, &ws)), ["page-width-tablet"]);
    choose(cx, handle, &ws, PageWidth::chosen(500));
    assert_eq!(checked(&width_lines(cx, &ws)), ["page-width-custom"], "a width that is none of the presets is the custom one");
    choose(cx, handle, &ws, PageWidth::chosen(390));
    assert_eq!(checked(&width_lines(cx, &ws)), ["page-width-phone"], "a typed width that is a preset's is the preset");

    // Every line does what its key says, through the one way a menu line is done.
    let did: Vec<_> = cx.update(|cx| {
        ws.read(cx).page_menu_groups().into_iter().flatten().filter(|line| line.key.starts_with("page-width-")).map(|line| (line.key, matches!(line.what, LineDo::Page(PageDo::Width(_) | PageDo::WidthCustom)))).collect()
    });
    assert!(did.iter().all(|(_, width)| *width), "{did:?}");
}

#[gpui_kit::test]
fn a_typed_width_is_taken_by_the_card_and_one_that_cannot_be_asked_for_leaves_the_card_open_and_the_page_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = roomy(cx);
    let type_into_the_card = |cx: &mut TestAppContext, text: &str| {
        handle
            .update(cx, |_, window, cx| {
                ws.update(cx, |ws, cx| {
                    let field = ws.browser.sizing.field.clone().expect("the card has its field");
                    field.update(cx, |field, cx| {
                        field.select_all(window, cx);
                        field.type_text(text, window, cx);
                    });
                    ws.width_apply(window, cx);
                })
            })
            .expect("the window is open");
        settle(cx, handle);
    };
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.page_menu_do(PageDo::WidthCustom, window, cx))).expect("the window is open");
    assert!(cx.update(|cx| ws.read(cx).browser.sizing.open));

    type_into_the_card(cx, "99999");
    assert!(cx.update(|cx| ws.read(cx).browser.sizing.open), "a width that is a wall is told in the foot and the card stays for the person to mend it");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::Panel);
    assert_eq!(put(&went).2, place(cx, &ws).2, "the page was not moved by it");

    type_into_the_card(cx, "412 px");
    assert!(!cx.update(|cx| ws.read(cx).browser.sizing.open), "a width that is taken closes the card");
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::chosen(412));
    assert_eq!(put(&went).2, 412.0);
}

#[gpui_kit::test]
fn the_card_opens_with_the_width_the_page_has_so_that_typing_replaces_it_and_escape_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _went) = roomy(cx);
    choose(cx, handle, &ws, PageWidth::Phone);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.width_open_card(window, cx))).expect("the window is open");
    let typed = cx.update(|cx| ws.read(cx).browser.sizing.field.clone().map(|field| field.read(cx).text().to_string()));
    assert_eq!(typed.as_deref(), Some("390"));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.width_close_card(window, cx))).expect("the window is open");
    assert!(!cx.update(|cx| ws.read(cx).browser.sizing.open));
    assert_eq!(cx.update(|cx| ws.read(cx).browser_width()), PageWidth::Phone, "closing the card leaves the width as it was");
}
