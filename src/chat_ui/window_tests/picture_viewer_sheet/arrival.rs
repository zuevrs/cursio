//! The sheet comes up instead of standing there in one frame (b3410): its backdrop fades in over 200 ms and its frame, the bar and the picture, over 300 ms, and the bar has a fade of its own on
//! top of that over 150 ms. What is read is the opacity that the window recorded for each of them (`probe::drawn_of`), with the motion clock stepped by hand. A window that asked for less motion keeps
//! the fades, which are not a move (b3406).

use super::glide::later;
use super::*;

/// How clear the part of the sheet of this name is drawn: the opacity that the window recorded for it in its last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn")).4
}

#[gpui_kit::test]
fn the_sheet_comes_up_its_backdrop_in_200_ms_its_frame_in_300_and_its_bar_with_a_fade_of_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("arrival.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    assert!(clear("viewer-backdrop") < 0.05 && clear("viewer-frame") < 0.05, "just opened, none of it is clear yet: {} {}", clear("viewer-backdrop"), clear("viewer-frame"));

    later(cx, handle, &view, 50);
    let (backdrop, frame, bar) = (clear("viewer-backdrop"), clear("viewer-frame"), clear("viewer-bar"));
    assert!(backdrop > 0.5 && backdrop < 0.99, "50 ms in the backdrop is on its way: {backdrop}");
    assert!(frame > 0.3 && frame < 0.99, "and so is the frame: {frame}");
    assert!(backdrop > frame, "the backdrop is the quicker of the two, 200 ms against 300: {backdrop} {frame}");
    assert!(bar < frame, "the bar is fainter than the frame it stands in, for it has a fade of its own: {bar} {frame}");

    later(cx, handle, &view, 160);
    assert!((clear("viewer-backdrop") - 1.0).abs() < 1e-3, "210 ms in the backdrop is whole: {}", clear("viewer-backdrop"));
    assert!(clear("viewer-frame") < 0.99, "and the frame is not yet: {}", clear("viewer-frame"));

    later(cx, handle, &view, 100);
    assert!((clear("viewer-frame") - 1.0).abs() < 1e-3, "310 ms in the frame is whole: {}", clear("viewer-frame"));
    assert!((clear("viewer-bar") - 1.0).abs() < 1e-3, "and so is the bar, whose own fade was over at 150 ms: {}", clear("viewer-bar"));
}

#[gpui_kit::test]
fn a_window_that_asked_for_less_motion_keeps_the_fades_of_the_sheet(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("arrival_calm.png", 1600, 1000);
    let guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    super::super::effort_card::without_motion(cx, |cx| {
        let (handle, view) = open_in(cx, picture_of(&path), (800.0, 500.0));
        assert!(clear("viewer-backdrop") < 0.05 && clear("viewer-frame") < 0.05, "a fade is not a move, so it is there for someone who asked for less: {} {}", clear("viewer-backdrop"), clear("viewer-frame"));
        later(cx, handle, &view, 400);
        assert!((clear("viewer-backdrop") - 1.0).abs() < 1e-3 && (clear("viewer-frame") - 1.0).abs() < 1e-3, "and it ends whole: {} {}", clear("viewer-backdrop"), clear("viewer-frame"));
    });
    drop(guard);
}
