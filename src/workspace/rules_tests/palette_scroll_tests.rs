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

/// The rows of tabs that are drawn: the number in the name of each, and where its top edge is.
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(usize, f32)> {
    let mut found: Vec<(usize, f32)> = spots(cx, handle, "palette-tab-")
        .into_iter()
        .filter_map(|(name, at)| Some((name.strip_prefix("palette-tab-")?.parse().ok()?, at[1])))
        .collect();
    found.sort_by_key(|(number, _)| *number);
    found
}

#[gpui_kit::test]
fn the_palettes_list_scrolls_to_its_end_and_a_finger_that_holds_the_end_does_not_pull_the_rows(cx: &mut TestAppContext) {
    // Eighty tabs, asked for by their prefix: with nothing typed the palette lists four of them and says how many more there are.
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let entries: Vec<Entry> = (0..80).map(|n| Entry::tab(n, &format!("tab {n}"), None)).collect();
        Palette::new(Go { entries, sources: Sources::default(), recent: Vec::new(), query: "#".into(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    // The palette arrives: it fades in and rises four points over 100 ms of the motion clock (`controls::arrive`), and a probe writes where a box stands in whole points, so two reads
    // that catch it on its way differ by a point or two (a run of the whole suite read row 71 at 186 and then at 185, while the rows had not been pulled). It is drawn once, which
    // starts its arrival, and drawn again once the clock has gone past the end of it: every read below is of a palette that has arrived.
    spots(cx, handle, "palette-");
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    let list = spots(cx, handle, "palette-")["palette-list"];
    let spot = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0);
    let first = rows(cx, handle);
    assert_eq!(first.first().map(|row| row.0), Some(0), "the first row is in view before anything is scrolled: {first:?}");
    assert!(first.len() >= 5 && first.last().is_some_and(|row| row.0 < 20), "a few rows of eighty are in view: {first:?}");
    // To the end of the rows, as the kit's own tests do it: a gesture that begins with a long pull, and ends.
    packet(cx, handle, spot, -100_000.0, TouchPhase::Started);
    packet(cx, handle, spot, 0.0, TouchPhase::Ended);
    let at_the_end = rows(cx, handle);
    assert_eq!(at_the_end.last().map(|row| row.0), Some(79), "the list went to its last row (list {list:?}, spot {spot:?}): {at_the_end:?}");
    assert!(at_the_end.first().is_some_and(|row| row.0 > 0), "and the first row is out of view: {at_the_end:?}");
    // A finger touches, moves towards the end, which is where the rows are already, and holds them there.
    packet(cx, handle, spot, 0.0, TouchPhase::Started);
    packet(cx, handle, spot, -60.0, TouchPhase::Moved);
    let held = rows(cx, handle);
    assert_eq!(held.len(), at_the_end.len(), "the same rows are in view: {held:?} was {at_the_end:?}");
    for ((number, was), (same, now)) in at_the_end.iter().zip(&held) {
        assert_eq!(number, same);
        assert!((now - was).abs() < 0.5, "row {number} stood at {was} and is pulled to {now}: the palette's list does not stretch");
    }
    packet(cx, handle, spot, 0.0, TouchPhase::Ended);
}
