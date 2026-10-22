//! A settings sheet over the empty Thread's room (`newroom`): nothing of the room stands out at the sheet's sides. The room's field is as
//! wide as the conversation's column (780 points) and a sheet is narrower (omp's 760, the other agents' 600), so with the room painted behind
//! a sheet the field's side edges, the row's first glyph and the first starter showed at both sides of the card, a faint `(` and `)`
//! (`fix20_sheet_over_room`, found in the golden pictures of r54). A sheet is modal, so the room is laid out where it was and not painted
//! while one is up, and it is there again, in the same place, when the sheet is put away.
//!
//! What is read is what the window painted (`Window::painted_quads`), laid over one another the way the screen does it: a test of boxes
//! would pass with the room drawn behind the sheet, which is the fault.

use super::agent_sheet::{open as open_agent_sheet, resize, thread_of};
use super::menus_and_slash::slash_window;
use super::omp_sheet_kit::{as_omp, close_sheet, open_sheet, StandInOmp};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use std::time::Duration;

/// The window of these tests: 120 points wider than the room's column, so that the column is wider than both sheets.
const WINDOW: (f32, f32) = (900.0, 700.0);

/// What the room draws that a point of its old box can belong to, by the names that a script knows them by. The starters are there only for
/// an agent that has not told its own commands, so a name that is not drawn is left out.
const ROOM: [&str; 6] = [
    "chat-state-room",
    "chat-field",
    "chat-new-agent",
    "chat-state-starter-explain",
    "chat-state-starter-review",
    "chat-state-starter-tests",
];

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// What the last frame painted, as the screen shows it: the colour at a point (red, green, blue, each times the alpha, and the alpha) from
/// the solid quads laid one over another in the order they were painted. A quad counts where its box and the mask it was clipped to both
/// hold the point, and its border is the band along the box's edge. A corner is taken as square: the points that are read are never in one.
struct Frame {
    scale: f32,
    quads: Vec<gpui_kit::Quad>,
}

impl Frame {
    fn of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Frame {
        let (scale, mut quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
        quads.sort_by_key(|quad| quad.order);
        Frame { scale, quads }
    }

    /// The box `(left, top, width, height)` in points.
    fn within(&self, bounds: gpui_kit::Bounds<gpui_kit::ScaledPixels>) -> (f32, f32, f32, f32) {
        let scale = self.scale;
        (points(bounds.origin.x, scale), points(bounds.origin.y, scale), points(bounds.size.width, scale), points(bounds.size.height, scale))
    }

    fn colour_at(&self, x: f32, y: f32) -> [f32; 4] {
        let mut under = [0.0f32; 4];
        let mut lay = |paint: gpui_kit::Hsla| {
            let gpui_kit::Rgba { r, g, b, a } = paint.to_rgb();
            for (below, now) in under.iter_mut().zip([r * a, g * a, b * a, a]) {
                *below = now + *below * (1.0 - a);
            }
        };
        for quad in &self.quads {
            let holds = |(left, top, width, height): (f32, f32, f32, f32)| x >= left && x < left + width && y >= top && y < top + height;
            if !holds(self.within(quad.content_mask.bounds)) || !holds(self.within(quad.bounds)) {
                continue;
            }
            if let Some(fill) = quad.background.as_solid() {
                lay(fill);
            }
            let (left, top, width, height) = self.within(quad.bounds);
            let edges = quad.border_widths;
            let in_the_band = x < left + points(edges.left, self.scale)
                || x >= left + width - points(edges.right, self.scale)
                || y < top + points(edges.top, self.scale)
                || y >= top + height - points(edges.bottom, self.scale);
            if in_the_band {
                lay(quad.border_color);
            }
        }
        under
    }
}

/// Whether two colours of `Frame::colour_at` are one colour (to a thousandth of a level, which no theme's two greys come within).
fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004)
}

/// The window drawn again after a moment of the widgets' own clock (the card of a sheet fades in and rises) and a few frames more.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    let moment = Duration::from_millis(600);
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

/// The last drawn box `(x, y, width, height)` of a control, to the hundredth of a point, or none.
fn exact(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<(f32, f32, f32, f32)> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
    })
    .unwrap()
}

/// The box `(left, top, right, bottom)` of the room: its column, which is the field's width (the block of the row and the field runs the
/// pane's width, with the column in the middle of it), from the top of the row over the field to the bottom of the starters under it.
fn room_box(cx: &mut TestAppContext, handle: AnyWindowHandle, what: &str) -> [f32; 4] {
    let mut room = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for name in ROOM {
        let Some((_, y, _, h)) = exact(cx, handle, name) else {
            assert!(!matches!(name, "chat-state-room" | "chat-field"), "{what}: {name} is drawn over the empty Thread:\n{}", crate::probe::all());
            continue;
        };
        room[1] = room[1].min(y);
        room[3] = room[3].max(y + h);
    }
    let (x, _, w, _) = exact(cx, handle, "chat-field").unwrap_or_else(|| panic!("{what}: the field is drawn:\n{}", crate::probe::all()));
    room[0] = x;
    room[2] = x + w;
    room
}

/// One sheet over the room, in both themes at `WINDOW`: `open` puts the sheet up and `close` puts it away, `foot` is the name of the control
/// at the card's foot (it runs the card's width and ends where the card does), and `what` says whose sheet it is.
fn nothing_of_the_room_stands_out_at_the_sides_of(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ChatView>,
    what: &str,
    foot: &str,
    open: &dyn Fn(&mut TestAppContext),
    close: &dyn Fn(&mut TestAppContext),
) {
    // What stands out, for each look: said together at the end, so that a run without the mend names both.
    let mut standing_out = Vec::new();
    for (look, appearance) in [("Dark", Appearance::Dark), ("Light", Appearance::Light)] {
        let what = format!("{what}, {look}");
        cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx)));
        resize(cx, handle, WINDOW.0, WINDOW.1);
        settle(cx, handle, view);
        let (room, field) = (room_box(cx, handle, &what), exact(cx, handle, "chat-field").expect("the field"));
        let shut = Frame::of(cx, handle);

        open(cx);
        settle(cx, handle, view);
        let card = exact(cx, handle, foot).unwrap_or_else(|| panic!("{what}: the sheet is open, and {foot} is drawn:\n{}", crate::probe::all()));
        assert!(card.0 > room[0] + 4.0 && card.0 + card.2 < room[2] - 4.0, "{what}: the card {card:?} is narrower than the room {room:?}: the strips at its sides are what is looked at");
        // The points of the room's old box that the card does not cover: the strips at its two sides, from the top of the room to its foot.
        let (left, right) = (card.0, card.0 + card.2);
        let mut strips = Vec::new();
        let mut y = room[1] + 1.0;
        while y < room[3] {
            let mut x = room[0] + 0.5;
            while x < left - 1.0 {
                strips.push((x, y));
                x += 1.0;
            }
            let mut x = right + 1.0;
            while x < room[2] - 0.5 {
                strips.push((x, y));
                x += 1.0;
            }
            y += 2.0;
        }
        assert!(strips.len() > 200, "{what}: the strips at the sides of the card hold points to read: {} of them, the card {card:?}, the room {room:?}", strips.len());

        // A point has the room's paint on it when it is not the colour of the pane's ground at the window's edge, on the same line (the ground
        // is under the same scrim there).
        let painted = |frame: &Frame| strips.iter().filter(|&&(x, y)| !same(frame.colour_at(x, y), frame.colour_at(3.0, y))).count();
        // The test can see the room when it is there: with the sheet shut the same points are the field's, at the least its two edges on every
        // line through it. In Light the field's fill is the ground's colour, and its edges are all that shows of it, the faint bracket at each side.
        let before = painted(&shut);
        let lines = (field.3 / 2.0) as usize;
        assert!(before >= 2 * lines, "{what}: with the sheet shut the room paints those points ({before} of {}, and {lines} lines go through the field), or the test reads nothing", strips.len());
        // And with the sheet up it is not painted at its sides.
        let open_frame = Frame::of(cx, handle);
        let standing: Vec<(f32, f32)> = strips.iter().copied().filter(|&(x, y)| !same(open_frame.colour_at(x, y), open_frame.colour_at(3.0, y))).collect();
        if !standing.is_empty() {
            standing_out.push(format!(
                "{what}: the room stands out at the sides of the sheet at {} of {} points, the first at {:?} (the card is {card:?}, the room {room:?}, the field {field:?})",
                standing.len(),
                strips.len(),
                standing.first()
            ));
        }

        // The sheet put away: the room is where it was and is drawn again.
        close(cx);
        settle(cx, handle, view);
        assert_eq!(room_box(cx, handle, &what), room, "{what}: the room is where it was when the sheet is put away");
        assert_eq!(exact(cx, handle, "chat-field"), Some(field), "{what}: so is its field");
        let after = painted(&Frame::of(cx, handle));
        assert!(after * 10 >= before * 9, "{what}: the room is painted again when the sheet is put away ({after} points of {}, {before} before the sheet)", strips.len());
    }
    assert!(standing_out.is_empty(), "{}", standing_out.join("\n"));
}

#[gpui_kit::test]
fn an_omp_sheet_over_the_empty_thread_leaves_nothing_of_the_room_at_its_sides(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    as_omp(cx, handle, &terminal);
    let omp = StandInOmp::new();
    nothing_of_the_room_stands_out_at_the_sides_of(
        cx,
        handle,
        &view,
        "omp's sheet",
        "omp-foot",
        &|cx| open_sheet(cx, handle, &view, omp.runner()),
        &|cx| close_sheet(cx, handle, &view),
    );
}

#[gpui_kit::test]
fn the_sheet_of_another_agent_over_the_empty_thread_leaves_nothing_of_the_room_at_its_sides(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let home = TestHome::new("room-under-the-sheet");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    nothing_of_the_room_stands_out_at_the_sides_of(
        cx,
        handle,
        &view,
        "the sheet of Codex",
        "agent-foot",
        &|cx| open_agent_sheet(cx, handle, &view),
        &|cx| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.close_settings(window, cx));
                window.render_frame(cx);
            })
            .unwrap();
        },
    );
}
