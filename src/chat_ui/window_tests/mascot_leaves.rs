//! The corner creature goes out over 150 ms when the room stops wanting it (F06 of the study of the Thread's feel, b2019), where it used to be gone from the screen in the
//! frame that the first message came in. What is pinned is what the window was GIVEN: the quads of the creature's ink inside its box, frame by frame, with the clock stepped
//! by hand; the creature of the room (`painted()`, its name, its task) is gone in the first frame as it was, and the glide of the field itself is not part of this. A run that
//! asks for no motion has the creature gone at once.

use super::mascot::{creature_alone, first_message, inside, key_to_the_field, painted, pass, sized, without_motion};
use super::*;
use crate::chat_ui::mascot::paint::Painted;
use std::time::Duration;

/// How strong the quads of the creature's ink that the window holds in its box are, one number for each quad: the ink is the theme's dim text, and only its strength
/// changes as the creature goes out.
fn ink_in_the_box(window: &Window, stood: &Painted) -> Vec<f32> {
    let scale = window.scale_factor();
    let box_points = (stood.at.x, stood.at.y, stood.at.w, stood.at.h);
    window
        .painted_quads()
        .iter()
        .filter(|quad| inside(quad.bounds, scale, box_points))
        .filter_map(|quad| quad.background.as_solid())
        .filter(|fill| (fill.h, fill.s, fill.l) == (stood.ink.h, stood.ink.s, stood.ink.l))
        .map(|fill| fill.a)
        .collect()
}

/// A frame of the window, as it is, at the clock where it is.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_first_message_takes_the_creature_out_over_150_ms_and_not_in_one_frame(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let stood = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is in the corner before the message");
    assert!(stood.ink.a > 0.0 && stood.quads >= 100, "the creature has a body of {} quads in an ink of strength {}", stood.quads, stood.ink.a);
    cx.update_window(handle, |_, window, _| assert_eq!(ink_in_the_box(window, &stood).len(), stood.quads, "the window holds the quads of the creature that stands")).unwrap();

    // The frame that the message comes in: the room has no creature of its own any more (no name, no task), and the creature goes out in the look that it had, whole.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(painted().is_none(), "the creature of the room is gone in the frame that the message comes in");
        let going = ink_in_the_box(window, &stood);
        assert_eq!(going.len(), stood.quads, "it is not gone from the screen in that frame: the window is given its quads again, to go out");
        assert!(going.iter().all(|alpha| (alpha - stood.ink.a).abs() < 1e-3), "as whole as it stood, at the first moment of its going: {:?} against {}", &going[..going.len().min(3)], stood.ink.a);
    })
    .unwrap();

    // Half of the 150 ms later it is going out: the same quads, in a strength between nothing and what it had (an ease-in: three quarters at the middle).
    pass(cx, Duration::from_millis(75));
    frame(cx, handle, &view);
    cx.update_window(handle, |_, window, _| {
        let going = ink_in_the_box(window, &stood);
        assert_eq!(going.len(), stood.quads, "75 ms in, it is still drawn, all of it");
        let want = stood.ink.a * 0.75;
        assert!(going.iter().all(|alpha| (alpha - want).abs() < 0.03 * stood.ink.a), "75 ms in, it is at three quarters of its strength ({want}): {:?}", &going[..going.len().min(3)]);
        assert!(painted().is_none(), "and it is no creature of the room all the while");
    })
    .unwrap();

    // Past the 150 ms it is gone, and stays gone as the time goes by.
    for by in [100, 30_000] {
        pass(cx, Duration::from_millis(by));
        frame(cx, handle, &view);
        cx.update_window(handle, |_, window, _| assert!(ink_in_the_box(window, &stood).is_empty(), "{by} ms after the 75: nothing of the creature is left in the scene")).unwrap();
    }
}

#[gpui_kit::test]
fn with_motion_off_the_creature_is_gone_in_the_frame_that_the_message_comes_in_as_it_was(cx: &mut TestAppContext) {
    let _clock = creature_alone();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let stood = cx.update_window(handle, |_, window, cx| sized(&view, window, cx, 1440.0, 900.0)).unwrap().expect("it is drawn still, at rest");
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
            assert!(painted().is_none() && ink_in_the_box(window, &stood).is_empty(), "no motion is wanted: no going out, the creature is gone in the frame that the message comes in");
        })
        .unwrap();
    });
}
