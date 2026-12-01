//! The light on the row that a search went to (fix118 s4): it stands on the row that was found and on nothing else, it is put once and goes out
//! by itself after `FLASH`, and the person's own scrolling while it is on is not taken back. The page's way to the row is `row_in_sight.rs`.

use super::row_in_sight::{gone_to, inside};
use super::*;
use std::time::Duration;

/// The wheel over the middle of the page's window: `up` points towards the start of the page.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, up: f32) {
    let body = drawn(cx, handle).at("settings-body");
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(body.x + body.w / 2.0), px(body.y + body.h / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .expect("the window is open");
}

/// How far the page is taken down, in points (not below nothing).
fn gone(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y))
}

/// The window at 900 by 700, the page at its start, and what a search for `show thinking` (the words of the old title) found: the row `What a Thread shows`, pressed and let settle.
fn found_thinking(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Drawn) {
    let (guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/What a Thread shows");
    (guard, handle, view, boxes)
}

#[gpui_kit::test]
fn the_light_is_on_the_found_row_and_goes_out_by_itself_after_the_flash(cx: &mut TestAppContext) {
    let (_guard, handle, view, boxes) = found_thinking(cx);
    let told = said(cx, &view);
    assert!(told.contains("  lit: What a Thread shows on agents\n"), "{told}");
    let (lit, title) = (boxes.at("settings-lit"), boxes.at("settings-row-what-a-thread-shows"));
    assert!(inside(title, lit) && lit.h < 80.0, "the light stands on the row and on nothing taller: {lit:?} over {title:?}");
    let at = gone(cx, &view);

    // Before the flash is over it stays, in every frame, wherever the page is drawn again.
    cx.background_executor.advance_clock(Duration::from_millis(1700));
    cx.run_until_parked();
    assert!(drawn(cx, handle).has("settings-lit"), "still lit at 1700 ms");
    assert!(said(cx, &view).contains("  lit: What a Thread shows on agents\n"));

    // After it, it is gone, and a redraw does not put it back or take the page anywhere.
    cx.background_executor.advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    let after = drawn(cx, handle);
    assert!(!after.has("settings-lit"), "the light is out at 1900 ms: {:?}", after.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("  lit: "), "{}", said(cx, &view));
    for _ in 0..3 {
        drawn(cx, handle);
    }
    assert!(!drawn(cx, handle).has("settings-lit"), "once, and not again by a redraw");
    assert_eq!(gone(cx, &view), at, "the page stays where the search put it");
}

#[gpui_kit::test]
fn the_same_result_pressed_again_is_lit_again_for_its_own_flash(cx: &mut TestAppContext) {
    let (_guard, handle, view, _) = found_thinking(cx);
    cx.background_executor.advance_clock(Duration::from_millis(2000));
    cx.run_until_parked();
    assert!(!drawn(cx, handle).has("settings-lit"), "the first light is out");
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/What a Thread shows");
    assert!(boxes.has("settings-lit"), "pressed again, the row is lit again");
    assert!(inside(boxes.at("select-settings-thread-calls"), boxes.at("settings-body")), "and in sight");
}

#[gpui_kit::test]
fn a_persons_own_scrolling_while_the_light_is_on_is_not_taken_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, boxes) = found_thinking(cx);
    let (lit, at) = (boxes.at("settings-lit"), gone(cx, &view));
    assert!(at > 100.0, "the search took the page well down the group: {at}");

    // The hand turns the wheel towards the start of the page by 120 points while the row is still lit.
    wheel(cx, handle, 120.0);
    let moved = drawn(cx, handle);
    let by = at - gone(cx, &view);
    assert!((by - 120.0).abs() < 1.0, "the page went up by what the hand turned: {by}");
    // Every frame after it leaves the page where the hand put it, as long as the light is on.
    for _ in 0..4 {
        drawn(cx, handle);
        assert!((at - gone(cx, &view) - by).abs() < 0.5, "the page was not taken back to the row");
    }
    let lit_now = drawn(cx, handle).at("settings-lit");
    assert!((lit_now.y - lit.y - 120.0).abs() < 1.0, "the light moved with its row: {lit:?} now {lit_now:?}");
    assert!(moved.has("settings-lit"));
    assert!(said(cx, &view).contains("  lit: What a Thread shows on agents\n"), "and it is still on");

    // And a hand that goes on, down, past the row is not stopped either.
    wheel(cx, handle, -400.0);
    for _ in 0..4 {
        drawn(cx, handle);
    }
    assert!(gone(cx, &view) >= at - 0.5, "the page went down with the hand, to where the search had put it or the end of the page: {} against {at}", gone(cx, &view));
}

#[gpui_kit::test]
fn a_block_inside_a_group_is_lit_alone_too(cx: &mut TestAppContext) {
    // `History file` is a block of the group `More` of the Terminal page, which is closed until the search opens it: its light stands on the block
    // and not on the head of the group, which has a line of its own.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    let boxes = gone_to(cx, handle, &view, "history file", "terminal/History file");
    let (body, lit) = (boxes.at("settings-body"), boxes.at("settings-lit"));
    assert!(said(cx, &view).contains("  lit: History file on terminal\n"), "{}", said(cx, &view));
    assert!(inside(lit, body), "the light is whole and in the window: {lit:?} {body:?}");
    assert!(lit.h < body.h / 2.0, "and it is the block's: {lit:?}");
}
