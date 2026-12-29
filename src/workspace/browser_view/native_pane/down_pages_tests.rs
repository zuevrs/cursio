//! What the layout keeps of the person's pages when the system's web view ends (`Event::Down`, which only Windows' web view tells; `sleep.rs`): the pages that were open stay in it, each with its look, for the
//! next start to open, and nothing the person closed does. The window shows its pictures from then on and makes no other web view, so the pages do not wait for one: the tab does not say that they rest. The
//! window is GPUI's test platform and the web view is the stand-in of `sleep_tests.rs`; the arm that hears the end is Windows' and a test of its source pins the order of what it does.

use super::scene_tests::with_pages_seen;
use super::sleep_tests::{FIRST, SECOND, THIRD, Told, asleep, browser_in_front, held, made_again, with_three_pages};
use super::*;
use crate::browser::native::width::PageWidth;
use crate::config::{BrowserView, PageLook};
use gpui_kit::TestAppContext;

/// The web view ends, as the arm that hears `Event::Down` has it: the pages it held are kept, the web view is let go of, and the window keeps its pictures for the rest of its life.
fn ends(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.native_pages_went_down();
            ws.native_stop(cx);
            ws.browser.native_failed = true;
        })
    });
}

fn layout_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<crate::config::BrowserPages> {
    cx.update(|cx| ws.read(cx).browser_pages_saved())
}

#[gpui_kit::test]
fn a_web_view_that_ends_leaves_the_pages_it_held_in_the_layout_with_their_looks(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    // The first page is zoomed one step and narrowed to a phone's width, and the second is in front.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_select_tab(1, window, cx);
                ws.native_zoom(1, cx);
                assert!(ws.native_set_width(PageWidth::Phone));
                ws.native_select_tab(2, window, cx);
            })
        })
        .expect("the window is open");
    let kept = layout_now(cx, &ws).expect("the pages that are open are in the layout");
    assert_eq!(kept.urls, [FIRST, SECOND, THIRD]);
    assert_eq!(kept.front, 1);
    assert_eq!(kept.looks, vec![PageLook { zoom: Some(110), width: Some(390) }, PageLook::default(), PageLook::default()]);

    ends(cx, &ws);
    assert!(!held(cx, &ws), "the web view is let go of");
    assert_eq!(layout_now(cx, &ws), Some(kept.clone()), "the layout still has the pages that the person had open, in their order, the one in front, and the looks");
    assert_eq!(cx.update(|cx| ws.read(cx).state(cx)).browser_pages, Some(kept), "and it is the key that the layout is written with, so the file keeps it");
    assert_eq!(asleep(cx, &ws), None, "the pages do not wait for a web view: none is made, and the tab does not say that they rest");
    assert!(!cx.update(|cx| ws.read(cx).native_layered()), "the window shows its pictures, as it does for a web view that cannot go on");
}

#[gpui_kit::test]
fn the_pages_that_the_person_closed_before_the_web_view_ended_are_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    // The second page was in front and is closed: the third is in front.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_close_tab(2, window, cx))).expect("the window is open");
    ends(cx, &ws);
    let kept = layout_now(cx, &ws).expect("the pages that were open are in the layout");
    assert_eq!(kept.urls, [FIRST, THIRD], "the page that the person closed is not asked back");
    assert_eq!(kept.front, 1);
}

#[gpui_kit::test]
fn a_web_view_with_no_page_keeps_none_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, _told) = with_pages_seen(cx, &[]);
    // The one tab goes blank: a person who opened a tab and typed nothing.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(1, model::Change::Url(String::new()), cx)));
    ends(cx, &ws);
    assert_eq!(layout_now(cx, &ws), None, "a blank tab is no page");
}

#[gpui_kit::test]
fn a_web_view_whose_pages_were_all_closed_keeps_none_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                for id in [1, 2, 3] {
                    ws.native_close_tab(id, window, cx);
                }
            })
        })
        .expect("the window is open");
    ends(cx, &ws);
    assert_eq!(layout_now(cx, &ws), None, "the person closed them: they are not asked back");
}

#[gpui_kit::test]
fn the_end_of_a_web_view_heard_again_keeps_the_pages_that_were_kept(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let kept = layout_now(cx, &ws).expect("the pages that are open are in the layout");
    ends(cx, &ws);
    ends(cx, &ws);
    assert_eq!(layout_now(cx, &ws), Some(kept), "there is no web view to take the pages from the second time, and what was kept stays");
}

#[gpui_kit::test]
fn a_window_that_goes_back_to_the_pictures_after_the_end_keeps_none_of_the_pages(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    ends(cx, &ws);
    assert!(layout_now(cx, &ws).is_some());
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_view = Some(BrowserView::Mirror)));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_follow(window, cx))).expect("the window is open");
    assert_eq!(layout_now(cx, &ws), None, "the file asks for the pictures: the pages are not the Browser's, as for pages that were let go of");
}

#[gpui_kit::test]
fn a_web_view_that_is_made_after_the_end_of_one_holds_what_it_holds_and_not_the_pages_of_before(cx: &mut TestAppContext) {
    // The window makes no web view after one ended, but if one is made its pages are the layout's: a blank tab is no page.
    let (_guard, handle, ws) = with_three_pages(cx);
    ends(cx, &ws);
    browser_in_front(cx, &ws, true);
    let told = Rc::new(Told::default());
    made_again(cx, handle, &ws, &told);
    assert_eq!(layout_now(cx, &ws), None, "the pages of the web view that ended are not kept beside the pages of the one that is here");
}

#[test]
fn the_arm_that_hears_the_end_keeps_the_pages_before_it_lets_the_web_view_go() {
    let down = crate::testkit::tree::read("src/workspace/browser_view/native_pane.rs").split("web::Event::Down { why } => {\n").nth(1).expect("the end of the web view is heard").split("\n            }\n").next().expect("the arm ends");
    let kept = down.find("self.native_pages_went_down();").expect("the arm keeps the pages that the web view held");
    let stopped = down.find("self.native_stop(cx);").expect("and lets the web view go");
    assert!(kept < stopped, "the pages are kept while the web view still has them: {down}");
}
