//! The tripwire of the Thread's list. The list's library picks the way of a move by its direction (`scroll_by`) and aborts on an offset that is below nothing, so every place that is put on the
//! list must carry an inset of nothing or more, whatever sums stand behind it. Where the scrollbar puts the list is a `Spot`, and these are the numbers that a thumb can be given and the
//! heights that a Thread can have drawn; where a jump puts it is a `Landing` (`scroller/wheel.rs`), which the list makes and so a window is needed for: `window_tests/jump_inset.rs`.

use super::hints::{Hints, Spot};

const W: f32 = 800.0;

/// Where a thumb may be put: before the start, at it, among the rows, past the end, and where there is no number.
const OFFSETS: [f32; 14] = [f32::NEG_INFINITY, -1.0e9, -300.0, -30.0, -0.5, -0.0, 0.0, 0.25, 37.3, 480.0, 1.0e6, f32::INFINITY, f32::NAN, f32::MAX];

/// How tall the box of the list may be: not laid out yet, a sliver, a small pane, a window's, and a number that is none.
const VIEWPORTS: [f32; 6] = [-50.0, 0.0, 1.0, 120.0, 500.0, f32::NAN];

/// The shapes of what a Thread can have drawn at one width, each with the rows it has: the first rows, a middle, the last, a lone one, rows that hold nothing, rows taller than the box, and
/// the numbers that a drag of the thumb holds while rows are drawn under it.
fn shapes() -> Vec<(&'static str, usize, Hints)> {
    let mut shapes = Vec::new();
    let mixed = [30.0, 80.0, 25.0, 140.0, 60.0, 35.0];
    let mut hints = Hints::new(200);
    hints.see(W, 200, 0, mixed);
    shapes.push(("the first rows", 200, hints));
    let mut hints = Hints::new(200);
    hints.see(W, 200, 120, mixed);
    shapes.push(("a middle", 200, hints));
    let mut hints = Hints::new(200);
    hints.see(W, 200, 194, [50.0; 6]);
    shapes.push(("the last rows", 200, hints));
    let mut hints = Hints::new(200);
    hints.see(W, 200, 77, [400.0]);
    shapes.push(("a lone row", 200, hints));
    let mut hints = Hints::new(50);
    hints.see(W, 50, 10, [0.0; 4]);
    shapes.push(("rows that hold nothing", 50, hints));
    let mut hints = Hints::new(5);
    hints.see(W, 5, 0, [1.0e6, 1.0e6]);
    shapes.push(("rows taller than any box", 5, hints));
    let mut hints = Hints::new(200);
    hints.see(W, 200, 120, mixed);
    hints.hold(W);
    hints.see(W, 200, 20, [400.0; 3]);
    shapes.push(("a drag that holds the numbers", 200, hints));
    shapes
}

/// However the thumb was put and whatever was drawn, a place on a row is a row of the list and carries an inset of nothing or more that is a number, so that the list is never given
/// an offset to abort on. Rows and ends both come out of the walk, or it proves nothing.
#[test]
fn no_place_of_the_thumb_carries_an_inset_below_nothing_or_one_that_is_no_number() {
    let (mut rows, mut ends) = (0, 0);
    for (name, count, hints) in shapes() {
        for viewport in VIEWPORTS {
            for offset in OFFSETS {
                match hints.spot_at(W, viewport, offset) {
                    Some(Spot::Row { item, inset }) => {
                        rows += 1;
                        assert!(item < count, "{name}: the thumb at {offset} in a box of {viewport} is on row {item} of {count}");
                        assert!(inset >= 0.0 && inset.is_finite(), "{name}: the thumb at {offset} in a box of {viewport} puts the list {inset} points into a row");
                    }
                    Some(Spot::End) => ends += 1,
                    None => {}
                }
            }
        }
    }
    assert!(rows > 100 && ends > 20, "the walk reaches rows ({rows}) and the end ({ends}), or it pins nothing");
}
