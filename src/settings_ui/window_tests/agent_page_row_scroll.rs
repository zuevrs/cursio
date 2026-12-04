//! The row of marks over the Agents page in a window that is narrower than its marks (`agent_page_strip`): it stays one line and goes sideways, so that every mark can be reached; the mark that a door
//! of a Thread picks is brought into view, clear of the fade at the end of the row; and a window that holds all of it sees nothing change.

use super::agent_page::the_page;
use super::welcome_settings::narrow;
use super::*;
use crate::welcome::Agent;

/// The probe of the mark of an agent in the row.
fn row_of(agent: &Agent) -> String {
    format!("agent-page-row-{}", agent.spec().key)
}

/// Whether `inner` is whole inside `outer`, to the point that `probe::all` rounds the boxes to (it formats them with `{:.0}`, so two edges can differ by one).
fn within(inner: Spot, outer: Spot) -> bool {
    inner.y >= outer.y - 1.5 && inner.bottom() <= outer.bottom() + 1.5 && inner.x >= outer.x - 1.5 && inner.right() <= outer.right() + 1.5
}

/// The wheel over the middle of the row: `along` points towards the end of it.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, row: Spot, along: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(row.x + row.w / 2.0), px(row.y + row.h / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(-along), px(0.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn in_a_window_narrower_than_its_marks_the_row_stays_one_line_and_goes_sideways_to_the_last_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-row-narrow", &[]);
    let (first, last) = (Agent::all().first().expect("an agent"), Agent::all().last().expect("an agent"));
    // A wide window holds every mark, and a wheel over the row changes nothing.
    let wide = narrow(cx, handle, 1000.0, 800.0);
    let strip = wide.at("agent-page-strip");
    assert!(within(wide.at(&row_of(last)), strip), "the last mark is in the row of a wide window: {:?} {strip:?}", wide.at(&row_of(last)));
    wheel(cx, handle, strip, 400.0);
    let still = drawn(cx, handle);
    assert!(same(still.at(&row_of(last)).x, wide.at(&row_of(last)).x), "a row that holds every mark does not move: {:?} {:?}", wide.at(&row_of(last)), still.at(&row_of(last)));
    // A window narrower than the marks keeps them in one line and the last of them is past the end of the row.
    let boxes = narrow(cx, handle, 420.0, 800.0);
    let strip = boxes.at("agent-page-strip");
    let (one, other) = (boxes.at(&row_of(first)), boxes.at(&row_of(last)));
    assert!(same(one.y, other.y), "the marks are one line, not two: {one:?} {other:?}");
    assert!(other.right() > strip.right() + 0.5, "the last mark is past the end of the row: {other:?} {strip:?}");
    // A wheel along the row takes it to the last mark.
    wheel(cx, handle, strip, 2000.0);
    let end = drawn(cx, handle);
    let (strip, mark) = (end.at("agent-page-strip"), end.at(&row_of(last)));
    assert!(within(mark, strip), "the last mark can be reached: {mark:?} {strip:?}");
    assert!(end.at(&row_of(first)).right() < strip.x + 0.5, "and the first is out of sight at the other end: {:?} {strip:?}", end.at(&row_of(first)));
}

#[gpui_kit::test]
fn the_mark_of_the_agent_that_a_door_picks_is_brought_into_the_row_clear_of_its_end_and_the_first_agent_takes_it_back_to_the_start(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-row-follow", &[]);
    narrow(cx, handle, 420.0, 800.0);
    let (first, last) = (Agent::all().first().expect("an agent"), Agent::all().last().expect("an agent"));
    let door = |cx: &mut TestAppContext, agent: &Agent| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_agent(agent.id(), window, cx))).expect("the window is open");
        drawn(cx, handle);
        drawn(cx, handle)
    };
    let down = door(cx, last);
    let (strip, mark) = (down.at("agent-page-strip"), down.at(&row_of(last)));
    assert!(within(mark, strip), "the mark of the picked agent is in the row: {mark:?} {strip:?}");
    assert!(mark.right() <= strip.right() - 24.0, "and not under the fade at its end (24 points): {mark:?} {strip:?}");
    let up = door(cx, first);
    let (strip, mark, everyone) = (up.at("agent-page-strip"), up.at(&row_of(first)), up.at("agent-page-row-everyone"));
    assert!(within(mark, strip) && within(everyone, strip), "the first agent takes the row back to its start, where the mark for every agent is: {everyone:?} {mark:?} {strip:?}");
}
