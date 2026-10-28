//! Claude's handle in a window (`build86_effort_like_the_video`, e1; the owner's "давай зверьком"): the creature is what the real painter draws at the
//! handle, at every stop, as rectangles whose edges are whole pixels of the screen in its own two colours. The tests read the quads that the window
//! painted last (`painted_quads`), so that what is pinned is what reaches the screen and not the arithmetic that sits beside it.

use super::effort_card_frames::{bring_to_front, card_open, pass};
use super::menus_and_slash::drawn_again;
use super::*;
use crate::chat_ui::effort_card::{cell_pixels, colours, look_of};
use crate::theme::{Appearance, Theme};
use crate::vendors::effort_look::Handle;
use std::time::Duration;

/// The five levels of the stand-in agent's menu, from the first stop to the last.
const LEVELS: [&str; 5] = ["default", "low", "medium", "high", "max"];

/// A box that a quad of the creature may lie in: the handle's own box and room for a figure that is wider than it.
const ROOM: f32 = 16.0;

/// The quads of the window painted in `colour`, as `(left, top, width, height)` in device pixels, kept to those inside `room` (points).
fn quads_of(window: &Window, colour: gpui_kit::Hsla, room: (f32, f32, f32, f32)) -> Vec<(f64, f64, f64, f64)> {
    let scale = f64::from(window.scale_factor());
    let (left, top, right, bottom) = (f64::from(room.0 - ROOM) * scale, f64::from(room.1 - ROOM) * scale, f64::from(room.0 + room.2 + ROOM) * scale, f64::from(room.1 + room.3 + ROOM) * scale);
    window
        .painted_quads()
        .iter()
        .filter(|quad| quad.background.as_solid() == Some(colour))
        .map(|quad| (f64::from(quad.bounds.origin.x), f64::from(quad.bounds.origin.y), f64::from(quad.bounds.size.width), f64::from(quad.bounds.size.height)))
        .filter(|&(x, y, w, h)| x >= left && y >= top && x + w <= right && y + h <= bottom)
        .collect()
}

/// The box that holds all of `boxes`: `(left, top, right, bottom)`.
fn hull(boxes: &[(f64, f64, f64, f64)]) -> (f64, f64, f64, f64) {
    let mut at = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y, w, h) in boxes {
        at = (at.0.min(x), at.1.min(y), at.2.max(x + w), at.3.max(y + h));
    }
    at
}

#[gpui_kit::test]
fn the_creature_is_the_handle_at_every_stop_whole_pixels_in_its_body_and_its_two_eyes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| view.update(cx, |view, cx| view.set_theme(theme.clone(), cx)));
    let look = look_of("Claude");
    assert!(matches!(look.handle, Handle::Sprite(_)), "Claude's handle is the picture of cells");
    for (index, level) in LEVELS.iter().enumerate() {
        card_open(cx, handle, &terminal, &view, level);
        pass(cx, handle, Duration::from_millis(700));
        let place = index as f32 / (LEVELS.len() - 1) as f32;
        let palette = colours(&theme, &look, place);
        let top = index == LEVELS.len() - 1;
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_again(window, cx);
            let at = *boxes.get("chat-effort-handle").unwrap_or_else(|| panic!("{level}: no handle in {boxes:?}"));
            let scale = f64::from(window.scale_factor());
            let cell = f64::from(cell_pixels(1.0, scale as f32));
            let eyes = quads_of(window, palette.eye, at);
            assert!(eyes.len() == 2 || (top && eyes.len() >= 2), "{level}: the creature has two eyes, there are {}: {eyes:?}", eyes.len());
            for &(_, _, width, height) in &eyes {
                assert_eq!((width, height), (cell, 2.0 * cell), "{level}: an eye is one cell wide and two high");
            }
            let body = quads_of(window, if top { palette.mark_on_ground } else { palette.mark_at(place) }, at);
            assert!(body.len() >= 5, "{level}: the body is a few rectangles of cells, there are {}: {body:?}", body.len());
            for &(left, top_edge, width, height) in body.iter().chain(eyes.iter()) {
                for edge in [left, top_edge, left + width, top_edge + height] {
                    assert!((edge - edge.round()).abs() < 1e-3, "{level}: an edge at {edge} device pixels is inside a pixel and the creature would be blurred");
                }
                assert!(((width / cell) - (width / cell).round()).abs() < 1e-3 && ((height / cell) - (height / cell).round()).abs() < 1e-3, "{level}: a rectangle of {width} by {height} is not whole cells of {cell} pixels");
            }
            if !top {
                // The body and the eyes together are the sixteen cells by ten of the figure, and the figure stands on the handle's own middle.
                let all: Vec<_> = body.iter().chain(eyes.iter()).copied().collect();
                let (left, upper, right, lower) = hull(&all);
                assert_eq!((right - left, lower - upper), (16.0 * cell, 10.0 * cell), "{level}: the figure is sixteen cells across and ten high: {all:?}");
                let middle = ((left + right) / 2.0 / scale, (upper + lower) / 2.0 / scale);
                let wanted = (f64::from(at.0 + at.2 / 2.0), f64::from(at.1 + at.3 / 2.0));
                assert!((middle.0 - wanted.0).abs() <= 1.0 && (middle.1 - wanted.1).abs() <= 1.0, "{level}: the figure's middle is {middle:?} and the handle's is {wanted:?}");
            }
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}
