//! What the arrows of the head can do: Back and Forward need a page behind and ahead (the web view says so), Reload needs an address, and the agent's pictures leave all three lit.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use gpui_kit::TestAppContext;

fn page(url: &str, loading: bool, back: bool, forward: bool) -> PageState {
    PageState { url: url.to_string(), loading, can_back: back, can_forward: forward, ..PageState::default() }
}

#[test]
fn back_and_forward_follow_what_the_page_has_behind_and_ahead() {
    let first = arrows_for(false, Some(&page("https://a.example/", false, false, false)));
    assert_eq!((first.back, first.forward), (false, false), "the first page of a tab has nothing to go back or forward to");
    let middle = arrows_for(false, Some(&page("https://a.example/two", false, true, true)));
    assert_eq!((middle.back, middle.forward), (true, true));
    let walked_back = arrows_for(false, Some(&page("https://a.example/", false, false, true)));
    assert_eq!((walked_back.back, walked_back.forward), (false, true), "after Back to the first page only Forward is left");
}

#[test]
fn reload_needs_an_address_and_a_load_on_its_way_counts_as_one() {
    assert!(!arrows_for(false, Some(&page("", false, false, false))).reload, "a new tab has nothing to load again");
    assert!(!arrows_for(false, Some(&page("about:blank", false, false, false))).reload, "nor has the blank page");
    assert!(arrows_for(false, Some(&page("https://a.example/", false, false, false))).reload);
    assert!(arrows_for(false, Some(&page("about:blank", true, false, false))).reload, "a load that is on its way is an address the head stops or loads again");
    let mut failed = page("https://gone.example/", false, true, false);
    failed.failed = Some("The connection was refused".to_string());
    assert!(arrows_for(false, Some(&failed)).reload, "a page that did not load is loaded again by Reload");
}

#[test]
fn a_pane_with_no_tab_of_the_persons_has_nothing_to_go_to_and_pictures_keep_the_arrows_lit() {
    assert_eq!(arrows_for(false, None), Arrows { back: false, forward: false, reload: false });
    assert_eq!(arrows_for(true, None), Arrows { back: true, forward: true, reload: true });
    assert_eq!(arrows_for(true, Some(&page("", false, false, false))), Arrows { back: true, forward: true, reload: true }, "the agent's browser says nothing of its history");
}

#[gpui_kit::test]
fn the_arrows_of_the_head_read_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _went) = with_pages_seen(cx, &[]);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("the pane has a tab in front").id);
    let can = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).arrows_can());
    for change in [Change::Url("https://a.example/".to_string()), Change::History { back: false, forward: false }] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    settle(cx, handle);
    let first = can(cx);
    assert_eq!((first.back, first.forward, first.reload), (false, false, true));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, Change::History { back: true, forward: false }, cx)));
    settle(cx, handle);
    let walked = can(cx);
    assert_eq!((walked.back, walked.forward, walked.reload), (true, false, true), "a second page in the history lights Back");
}

#[gpui_kit::test]
fn an_arrow_with_nothing_to_do_is_drawn_apart_from_one_that_can_be_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _went) = with_pages_seen(cx, &[]);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("the pane has a tab in front").id);
    for change in [Change::Url("https://a.example/".to_string()), Change::History { back: false, forward: true }, Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    settle(cx, handle);
    // The address is typed in in this window, so the head draws its arrows.
    controls::forget_pictures();
    settle(cx, handle);
    let (told, theme) = (controls::pictures_drawn(), cx.update(|cx| ws.read(cx).theme));
    let ink = |name: &str| *told.get(name).unwrap_or_else(|| panic!("{name} is drawn while the address is typed in: {:?}", told.keys().collect::<Vec<_>>()));
    let ready = (theme.chrome_rest, Some(theme.text_dim));
    assert_eq!(ink("browser-back"), (annotating::off_ink(&theme), None), "an arrow with no page behind it is in the ink of a tool of the head that is off, which is not the faintest words' ink: that stands as near the ink at rest as to read as ready");
    assert_eq!(ink("browser-forward"), ready, "a page ahead is a Forward that can be pressed");
    assert_eq!(ink("browser-reload"), ready, "so is Reload for a page that has an address");
    assert_ne!(ink("browser-back").0, ready.0);
}
