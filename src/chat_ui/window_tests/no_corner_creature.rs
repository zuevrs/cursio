//! The room of an empty Thread has no creature in its lower right corner. His word of 2026-11-17 (A949h, «иконку курсио я думаю лучше убрать из треда»): the creature that stood there since
//! 2026-10-24 (79 by 96 points, its way M) is out, and what the room keeps is the field of glyphs behind it, the chips and the words. The field is the engine's own picture of the whole pane,
//! with no place left bare for anything: it used to keep a distance from the corner, and it keeps none now. If he asks for the creature back it is a new row of his, and nothing here is a switch.

use super::glyph_field::{box_of, key_to_the_field, sized};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::glyph_field::engine::{Field, Moment, Wake, grid, static_of};
use crate::chat_ui::glyph_field::paint::MARK;
use crate::layout::Rect;
use crate::widgets;

/// The name that a script knew the creature's box by while it stood in the corner.
const CREATURE: &str = "chat-mascot";

/// How many cells of a pane of `size` points the engine says stand at `moment`, asked of the engine one cell at a time and from nothing that the layer keeps: what the layer counts when it
/// paints the whole pane.
fn standing(seed: u64, moment: Moment, size: (f32, f32), wake: &Wake) -> usize {
    let (cols, rows) = grid(size.0, size.1);
    let field = Field::new(seed, moment, size).with_wake(wake);
    (0..rows).flat_map(|row| (0..cols).map(move |col| (col, row))).filter(|&(col, row)| field.cell(col, row, &static_of(seed, col, row)).glyph.is_some()).count()
}

#[gpui_kit::test]
fn an_empty_thread_has_no_creature_in_its_corner_and_its_field_of_glyphs_is_the_engines_whole_picture_of_the_pane(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let k = crate::scale::factor();
    // The two sizes of his picture: the room ends well over the corner's box at both of them, so the creature used to stand there at each.
    for (width, height) in [(900.0_f32, 700.0_f32), (410.0, 500.0)] {
        cx.update_window(handle, |_, window, cx| {
            let field = sized(&view, window, cx, width, height).unwrap_or_else(|| panic!("{width} by {height}: the room has its field of glyphs"));
            // His word of 2026-11-17 (A949h): no box is known by the creature's name, and nothing that is drawn has a name that begins with it.
            assert!(box_of(CREATURE).is_none(), "{width} by {height}: no creature is drawn in the corner");
            let drawn = boxes_drawn();
            assert!(drawn.keys().all(|name| !name.starts_with(CREATURE)), "{width} by {height}: nothing is named for the creature: {:?}", drawn.keys().collect::<Vec<_>>());
            // The field is the one it was: the whole pane, at its first moment with no light yet, known by its own name with the pane's box, and the cells that stand are all of those that
            // the engine says stand over the whole pane, the corner's among them.
            assert_eq!(field.pane, Rect::new(0.0, 0.0, width, height), "{width} by {height}: the field is the whole pane");
            assert_eq!(field.moment, Moment { tick: 0, lit: 0.0 }, "{width} by {height}: it comes at its first tick with no light yet");
            let (_, _, w, h) = box_of(MARK).unwrap_or_else(|| panic!("{width} by {height}: the field is known by its name"));
            assert!((w - width * k).abs() < 0.01 && (h - height * k).abs() < 0.01, "{width} by {height}: its box is the pane's: {w} by {h}");
            let wanted = standing(field.seed, field.moment, (width, height), &field.wake);
            assert!(wanted > 100, "{width} by {height}: the engine has {wanted} cells standing, a field and not a bare pane");
            assert_eq!(field.glyphs, wanted, "{width} by {height}: the layer counts the cells that the engine says stand, with no corner left out for anything");
        })
        .unwrap();
    }
}
