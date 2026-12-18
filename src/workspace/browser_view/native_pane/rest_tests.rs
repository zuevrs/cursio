//! The person's pages let go of on the window's own clock (`rest.rs`): after how long, what it leaves alone, and that the pages come back the way `sleep.rs` brings them. The window is GPUI's
//! test platform, the web view is the stand-in of `sleep_tests.rs`, and the time is the test's own: nothing waits.

use super::rest::REST_AFTER;
use super::sleep_tests::{FIRST, SECOND, THIRD, Told, asleep, browser_in_front, held, made_again, secs, tabs, with_three_pages};
use super::*;
use crate::config::BrowserView;
use crate::workspace::memory_notice::SleepingPages;
use gpui_kit::TestAppContext;

/// The window's look at its Browser at `now`, as it makes it every second (`tune_history`): whether the web view was let go of.
fn looks(cx: &mut TestAppContext, ws: &Entity<Workspace>, now: Instant) -> bool {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.memory_tick(now);
            ws.native_rest_look(now, cx)
        })
    })
}

fn layered(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    cx.update(|cx| ws.read(cx).native_layered())
}

#[test]
fn the_wait_is_ten_minutes() {
    assert_eq!(REST_AFTER, Duration::from_secs(600));
}

#[gpui_kit::test]
fn a_browser_out_of_sight_for_ten_minutes_lets_its_web_view_go_and_the_next_draw_brings_its_tabs_back(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    browser_in_front(cx, &ws, false);
    assert!(!looks(cx, &ws, start), "the look that sees the Browser go out of view begins the count");
    assert!(!looks(cx, &ws, start + REST_AFTER - secs(1)), "a second short of ten minutes");
    assert!(held(cx, &ws), "the web view is still there");
    assert!(looks(cx, &ws, start + REST_AFTER), "ten minutes");
    assert!(!held(cx, &ws), "the web view is gone, and the programs that the system started for it with it");
    assert_eq!(
        asleep(cx, &ws),
        Some(SleepingPages { urls: vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], front: 1, ..Default::default() }),
        "the pages are kept as addresses, in the order of the tabs, and the place of the one that was in front"
    );
    assert!(layered(cx, &ws), "the window is still laid out for the pages");

    browser_in_front(cx, &ws, true);
    made_again(cx, handle, &ws, &Rc::new(Told::default()));
    assert_eq!(
        tabs(cx, &ws),
        (vec![FIRST.to_string(), SECOND.to_string(), THIRD.to_string()], Some(SECOND.to_string())),
        "the Browser is drawn: its tabs are back in their order, and the one that was in front is in front"
    );
    assert_eq!(asleep(cx, &ws), None, "nothing is kept once they are back");
    assert!(held(cx, &ws) && layered(cx, &ws));
}

#[gpui_kit::test]
fn a_browser_that_is_in_front_keeps_its_web_view_however_long(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    for half_hours in 0..4 {
        assert!(!looks(cx, &ws, start + secs(half_hours * 1800)), "a Browser that is looked at is never let go of");
    }
    assert!(held(cx, &ws), "two hours at the Browser: the web view is there");
    assert_eq!(asleep(cx, &ws), None);
}

#[gpui_kit::test]
fn the_wait_counts_again_from_the_next_time_the_browser_is_out_of_sight(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    browser_in_front(cx, &ws, false);
    looks(cx, &ws, start);
    looks(cx, &ws, start + secs(9 * 60));
    // The person is back at the Browser for a moment, and leaves it again.
    browser_in_front(cx, &ws, true);
    looks(cx, &ws, start + secs(9 * 60 + 1));
    browser_in_front(cx, &ws, false);
    looks(cx, &ws, start + secs(9 * 60 + 2));
    assert!(!looks(cx, &ws, start + secs(18 * 60 + 2)), "nine minutes out of sight since it was last seen: the nine before are not counted");
    assert!(held(cx, &ws));
    assert!(looks(cx, &ws, start + secs(19 * 60 + 2)), "ten minutes out of sight since it was last seen");
}

#[gpui_kit::test]
fn a_pick_that_is_on_keeps_the_pages_and_the_count_begins_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    browser_in_front(cx, &ws, false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.native.as_mut().expect("the pages are made").picking = true));
    looks(cx, &ws, start);
    assert!(!looks(cx, &ws, start + secs(11 * 60)), "an element is being picked: the page stays, in sight or not");
    assert!(held(cx, &ws));
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser.native.as_mut().expect("the pages are made").picking = false));
    assert!(!looks(cx, &ws, start + secs(11 * 60 + 1)), "the pick has just ended: the count begins");
    assert!(looks(cx, &ws, start + secs(21 * 60 + 1)), "ten minutes after it ended");
}

#[gpui_kit::test]
fn a_browser_that_shows_the_agents_browser_keeps_its_web_view_however_long(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = with_three_pages(cx);
    // An agent opened a page while the person was elsewhere: the pane shows the agent's browser, with the person's pages kept behind it.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_agent_opened(cx)));
    browser_in_front(cx, &ws, false);
    let start = Instant::now();
    looks(cx, &ws, start);
    assert!(!looks(cx, &ws, start + secs(3 * 3600)), "what would come back is the person's pages, and the pane was on the agent's");
    assert!(held(cx, &ws));
    assert_eq!(asleep(cx, &ws), None);
}

#[gpui_kit::test]
fn the_window_is_laid_out_for_the_pages_while_they_are_away_and_not_once_the_file_asks_for_the_pictures(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = with_three_pages(cx);
    let start = Instant::now();
    browser_in_front(cx, &ws, false);
    looks(cx, &ws, start);
    assert!(looks(cx, &ws, start + REST_AFTER));
    assert!(layered(cx, &ws) && !cx.update(|cx| ws.read(cx).native_active()), "the pages are away and the window is laid out as it was");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_view = Some(BrowserView::Mirror)));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_follow(window, cx))).expect("the window is open");
    assert!(!layered(cx, &ws), "the file asks for the pictures: nothing is kept to bring pages back, and the window is laid out without");
    assert_eq!(asleep(cx, &ws), None);
}
