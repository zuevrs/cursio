//! The mark that every row of the Tools page starts with has the corner that every mark of an agent has (`Form::of_side`): a rounded
//! square, and at the 28 points of this page a control's corner (10), not the 6 of a small chip. The rail, the tab chip and the marks of the
//! Thread, Settings and the palette became rounded squares of that one rule (`build8_rail_shape`); this page kept 6 on all three of its ways
//! to draw one (the tile of an agent that is here, the quiet tile of one that is not, and the tile of the Threads), and
//! `fix15_rail_leftovers` finished them. What is read is what the window painted: the corner of each quad of the mark's size in each row.

use super::tools_calm::tools_window;
use super::*;
use crate::design::Form;

/// The corner of a mark of this side, by the rule of the family (`Form::of_side`).
fn tile_corner(side: f32) -> f32 {
    Form::of_side(side).corner().points()
}

/// The page taken down to a control, as a script would scroll (a row under the fold of the body is not painted at all), and the controls
/// it drew.
fn scrolled_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let now = f32::from(view.scroll.offset().y);
            let longest = f32::from(view.scroll.max_offset().y);
            let to = (now - (at.y - body.y - 150.0)).clamp(-longest, 0.0);
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(to)));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// The corners, in points, of the quads of the last frame that are `size` across both ways and lie inside `row`: a mark is a square of
/// its size, and whatever is drawn at that size in the row is the mark (or what is under it, which has the same corner).
fn corners_of_squares_in(cx: &mut TestAppContext, handle: AnyWindowHandle, row: Spot, size: f32) -> Vec<f32> {
    let (scale, quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
    quads
        .iter()
        .filter(|quad| {
            let (x, y) = (points(quad.bounds.origin.x, scale), points(quad.bounds.origin.y, scale));
            let (w, h) = (points(quad.bounds.size.width, scale), points(quad.bounds.size.height, scale));
            (w - size).abs() < 0.75
                && (h - size).abs() < 0.75
                && x >= row.x - 1.0
                && y >= row.y - 1.0
                && x + w <= row.right() + 1.0
                && y + h <= row.bottom() + 1.0
        })
        .map(|quad| points(quad.corner_radii.top_left, scale))
        .collect()
}

#[test]
fn the_corner_of_a_mark_is_a_chips_up_to_24_points_and_a_controls_above() {
    for size in [14.0, 18.0, 20.0, 24.0] {
        assert_eq!(tile_corner(size), Form::Mark.corner().points(), "{size} points");
    }
    // The page's mark is 28: above the last rung of the small corner.
    for size in [24.5, 28.0, 36.0] {
        assert_eq!(tile_corner(size), Form::Tile.corner().points(), "{size} points");
    }
    assert_eq!(tile_corner(tools_page::MARK), Form::Tile.corner().points(), "the Tools page's mark");
}

#[gpui_kit::test]
fn every_mark_of_the_tools_page_has_the_corner_of_every_mark_of_an_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    // The Threads (a glyph on a tile), then six agents as `tools_window` has them stand: some that are here, with the dot of how each stands
    // at its corner (a ring that is not part of the square), and `pi`, which is not on this Mac and so is a quiet tile of its own.
    let rows = [
        "tools-row-threads",
        "tools-row-claude-code",
        "tools-row-codex",
        "tools-row-cursor-agent",
        "tools-row-omp",
        "tools-row-pi",
        "tools-row-opencode",
    ];
    for row in rows {
        let boxes = scrolled_to(cx, handle, &view, row);
        let corners = corners_of_squares_in(cx, handle, boxes.at(row), tools_page::MARK);
        assert!(!corners.is_empty(), "{row}: no square of {} points is drawn in the row; what is: {:?}", tools_page::MARK, boxes.at(row));
        for corner in corners {
            assert_eq!(corner, tile_corner(tools_page::MARK), "{row}: the mark has a corner of {corner} points, and every mark of an agent has the rule's");
        }
    }
}
