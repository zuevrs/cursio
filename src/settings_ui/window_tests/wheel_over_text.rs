//! A wheel over a text area that is fuller than its box, in a page that scrolls (the row `Custom instructions` of the tab Workers & access of the Agents page): while the text can still move the way the wheel turns, the
//! wheel moves the text and the page stays; where the text is at its end, the wheel goes on to the page, as it does over any other box that is at its end (`nested_scroll`). A text area
//! that held the wheel at its ends made a page that could not be scrolled with the pointer over that area. What is read is the page's own offset, which is what a person sees move.

use super::*;
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase};

/// A text of forty lines, which is more than the twelve that the area grows to before it scrolls.
fn long_text() -> String {
    (1..=40).map(|n| format!("line {n} of the instructions")).collect::<Vec<_>>().join("\n")
}

/// A packet of the wheel over a point of the window, in pixels (`dy` is negative towards the end of the page).
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), dy: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(px(x), px(y)),
            delta: ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// How far the page is taken down, in points.
fn gone(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y))
}

/// How far the text of the area is taken, in points (0 at its start).
fn text_gone(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| -f32::from(view.read(cx).instructions.read(cx).scroll_offset().y))
}

/// The window at 900 by 700 with the long text and the caret at the start of it, the page taken down until the field is at the top of it or as far as the page goes, with the whole field
/// in sight; and the middle of the field.
fn page_taken_down(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, (f32, f32)) {
    let config = Config { custom_instructions: long_text(), ..Config::default() };
    let (guard, handle, view) = settings_window(cx, Page::Agents, &config);
    // The block is on the tab Workers & access (the tabs of the Agents page), which is shown as a person shows it.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    let boxes = super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    // Where the field stands is where it is at the top of the page: the page is taken down by no more than brings its top to the top of the body.
    let (field, body) = (boxes.at("custom-instructions-field"), boxes.at("settings-body"));
    let down = (field.y - body.y - 8.0).max(0.0);
    cx.update(|cx| {
        let scroll = view.read(cx).scroll.clone();
        scroll.set_offset(gpui_kit::point(px(0.0), px(-down)));
    });
    let boxes = drawn(cx, handle);
    let field = boxes.at("custom-instructions-field");
    assert!(field.y >= body.y && field.bottom() <= body.bottom(), "the whole field is in sight after the page was taken down by {down}: {field:?} in {body:?}");
    cx.update(|cx| view.update(cx, |view, cx| view.instructions.update(cx, |state, cx| state.set_selected_range(0..0, cx))));
    drawn(cx, handle);
    (guard, handle, view, (field.x + field.w / 2.0, field.y + field.h / 2.0))
}

#[gpui_kit::test]
fn a_wheel_up_over_a_text_area_that_is_at_its_start_goes_on_to_the_page_behind_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, middle) = page_taken_down(cx);
    let before = gone(cx, &view);
    assert!(before >= 40.0, "the page is taken down for the test to have somewhere to go: {before}");
    assert!(text_gone(cx, &view) < 0.5, "the text is at its start");
    for _ in 0..3 {
        wheel(cx, handle, middle, 60.0);
    }
    assert!(text_gone(cx, &view) < 0.5, "the text has nowhere to go up");
    assert!(gone(cx, &view) < before - 10.0, "the text is at its start and the page stayed at {before} (now {}) while the wheel turned up over the text", gone(cx, &view));
}

#[gpui_kit::test]
fn a_wheel_down_over_a_text_area_that_can_still_move_that_way_moves_the_text_and_not_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, middle) = page_taken_down(cx);
    let (before, text_before) = (gone(cx, &view), text_gone(cx, &view));
    wheel(cx, handle, middle, -60.0);
    assert!(text_gone(cx, &view) > text_before + 10.0, "the text has room to move down and stayed at {text_before} (now {})", text_gone(cx, &view));
    assert!((gone(cx, &view) - before).abs() < 0.5, "the text moved and the page moved from {before} to {} as well", gone(cx, &view));
}
