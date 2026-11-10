//! The palette's list is a kit list, and since gpui-kit 0.8 a kit list stretches past its ends for a precise swipe on a Mac. Cursio did not choose that
//! bounce, so the palette keeps the plain stop it had (`scroll_bounce(false)`, build110 t2): a finger that holds the end of the rows does not pull them.

use crate::palette::{Entry, Go, Palette, Sources};
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase};

/// A packet of a trackpad over a point of the window: `dy` points (negative towards the end of the rows), in the phase of a gesture.
fn packet(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), dy: f32, phase: TouchPhase) {
    cx.update_window(handle, |_, window, cx| {
        let wheel = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_palettes_list_scrolls_to_its_end_and_a_finger_that_holds_the_end_does_not_pull_the_rows(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let entries: Vec<Entry> = (0..80).map(|n| Entry::tab(n, &format!("tab {n}"), None)).collect();
        Palette::new(Go { entries, sources: Sources::default(), recent: Vec::new(), query: String::new(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    let list = spots(cx, handle, "palette-")["palette-list"];
    let spot = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0);
    assert!(spots(cx, handle, "palette-tab-").contains_key("palette-tab-0"), "the first row is in view before anything is scrolled");
    // To the end of the rows, by a wheel that sends pixels and no phases.
    for _ in 0..4 {
        packet(cx, handle, spot, -3000.0, TouchPhase::Moved);
        spots(cx, handle, "palette-tab-");
    }
    let at_the_end = spots(cx, handle, "palette-tab-");
    assert!(at_the_end.contains_key("palette-tab-79") && !at_the_end.contains_key("palette-tab-0"), "the list went to its last row: {:?}", at_the_end.keys().collect::<Vec<_>>());
    // A finger touches, moves towards the end, which is where the rows are already, and holds them there.
    packet(cx, handle, spot, 0.0, TouchPhase::Started);
    packet(cx, handle, spot, -60.0, TouchPhase::Moved);
    let held = spots(cx, handle, "palette-tab-");
    for (name, at) in &at_the_end {
        let now = held.get(name).unwrap_or_else(|| panic!("{name} is still in view: {:?}", held.keys().collect::<Vec<_>>()));
        assert!((now[1] - at[1]).abs() < 0.5, "{name} stood at {at:?} and is pulled to {now:?}: the palette's list does not stretch");
    }
    packet(cx, handle, spot, 0.0, TouchPhase::Ended);
}
