//! What stands on the rows of a pane (a picture, the chips of a command's block, the row that stands for a fold) while the pane's size is dragged (b4010). The pane's own rows are drawn by the element,
//! which works out the offset of the frame (`resize_glide`) from the size that the frame brings; what stands on them is laid out by `render`, which comes before the element, so that it had the
//! offset of the frame before. Each has to stand where the rows of the SAME frame are, or a picture trails the text it is on by a frame for as long as the hand moves the divider.
use super::resize_window_tests::{ANCHORED, FRAME, with_resize_pane};
use super::wheel_window_tests::Pane;
use super::*;
use crate::term_images::PixelFormat;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The number the picture is stored by, and so the name that a script knows it by (`term-image-7`).
const PICTURE: u32 = 7;

/// How far a place that the probe read may be from the one worked out: the probe has the place in device pixels.
const HALF_A_POINT: f32 = 0.5;

/// The window made five points taller a frame after the last one, and ONE frame drawn: the frame in which the element works out the offset of the rows. (`Pane::draw` draws two, and the second
/// of them finds in `render` the offset that the first one worked out, so a layer that follows the frame before is right by then.)
fn grow_and_draw_once(cx: &mut TestAppContext, pane: &Pane) {
    cx.update_window(pane.handle, |_, window, cx| {
        let now = window.viewport_size();
        window.resize(gpui_kit::size(now.width, now.height + px(5.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    pane.wait(cx, FRAME);
    cx.update_window(pane.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// How far the rows of the pane were drawn off their lines in the last frame, and how far the picture stands off the line of the row that it is on.
fn offsets(cx: &mut TestAppContext, pane: &Pane) -> (f32, f32) {
    cx.update(|cx| {
        let view = pane.view.read(cx);
        let (origin, cell_h, lines) = (f32::from(view.geometry.bounds.origin.y), f32::from(view.geometry.cell.height), view.geometry.shift);
        let terminal = pane.terminal.read(cx);
        let (history, scrolled) = {
            let term = terminal.term.lock();
            (term.grid().history_size(), term.grid().display_offset() as i32)
        };
        let row = terminal.images.lock().unwrap().placements()[0].current_line(history) + scrolled;
        let top = crate::probe::drawn_of(&format!("term-image-{PICTURE}")).expect("the picture is drawn").1;
        (lines, top - origin - row as f32 * cell_h)
    })
}

#[gpui_kit::test]
fn a_picture_on_a_row_stands_as_far_off_its_line_as_the_rows_are_in_the_same_frame_of_a_drag_of_the_pane_size(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1180, ANCHORED, |cx, pane| {
        // A picture two cells wide and one high, on the fifth row of the screen.
        cx.update(|cx| {
            let terminal = pane.terminal.read(cx);
            let history = terminal.term.lock().grid().history_size();
            let mut store = terminal.images.lock().unwrap();
            store.insert_image(Some(PICTURE), PixelFormat::Rgba, 4, 4, vec![200; 4 * 4 * 4]).expect("a picture of 4 x 4 is kept");
            store.place_image(PICTURE, None, 5, 0, history, Some(2), Some(1), None, None).expect("the picture is placed");
        });
        pane.draw(cx);
        let (lines, picture) = offsets(cx, pane);
        assert_eq!((lines, picture), (0.0, 0.0), "a pane at rest: the rows are on their lines, and so is the picture");
        let mut moved = false;
        let mut apart = Vec::new();
        for step in 0..14 {
            grow_and_draw_once(cx, pane);
            let (lines, picture) = offsets(cx, pane);
            moved |= lines.abs() > 0.5;
            // The probe writes a place in device pixels (half a point at the scale of the test window), so the picture is read to within that: a picture that follows the rows of the frame before is
            // off by the glide of one frame, which is more than that in the first frames of a drag.
            if (picture - lines).abs() > HALF_A_POINT {
                apart.push((step, lines, picture));
            }
        }
        // A console has no history to pull down (`os_pty::resize_grid`): a taller pane on Windows gains blank rows under the last line and no row is drawn off its line, so there the picture has nothing to follow.
        assert!(moved || cfg!(windows), "the rows were drawn off their lines at some frame of the drag, or there is nothing to follow");
        assert!(apart.is_empty(), "(frame, the rows' offset, the picture's offset) where the picture was not as far off its line as the rows of the same frame: {apart:?}");
    });
}
