//! The named looks of a cursor's trail (`cursor_trail_style`) as a pane's window paints them. The test platform keeps a record of quads and none of paths, so what is read
//! is what `effect::Piece::paint` was handed (`effect::take_painted`). The shapes themselves are `effect.rs` and are pinned there as data; what is held here is that the
//! window paints them for a jump, in the style the jump began in, that they ask for a frame while they live and for none at rest, and that nothing is painted for the cells,
//! while the trail is off or where motion is not wanted.
use crate::cursor_kit::effect::TrailDuration as _;
use super::*;
use crate::config::TrailStyle;
use crate::cursor_kit::effect;

/// A jump far in both ways: the cursor was at row 0, column 3 after the three letters, and goes to row 9, column 19 (the program says it one-based).
const JUMPS_FAR: &str = "\x1b[10;20H";

/// Keys of a cursor that leaves a trail in `style` when it jumps and does not blink.
fn styled(style: TrailStyle) -> Keys {
    Keys { trail: true, style, ..Keys::default() }
}

/// A pane whose cursor leaves a trail in `style`: the window is in front and the pane has the keyboard. The first frame is drawn, so that the cursor has a place that it can
/// jump from.
fn styled_pane(cx: &mut TestAppContext, style: TrailStyle) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, styled(style));
    pane.draw(cx);
    effect::take_painted();
    pane
}

/// The shapes that a frame was handed to paint. `draw` renders two frames at one moment, so the record holds each shape twice: the second half is the last frame's.
fn painted(pane: &Pane, cx: &mut TestAppContext) -> Vec<effect::Piece> {
    effect::take_painted();
    pane.draw(cx);
    let both = effect::take_painted();
    let (first, last) = both.split_at(both.len() / 2);
    assert_eq!(first, last, "the two frames of a draw are one moment and paint the same");
    last.to_vec()
}

/// Whether `at` is inside the convex polygon `corners`, or on its edge to within a hair.
fn inside(corners: &[effect::Pt], at: effect::Pt) -> bool {
    let sides: Vec<f32> = (0..corners.len())
        .map(|index| {
            let (a, b) = (corners[index], corners[(index + 1) % corners.len()]);
            (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0)
        })
        .collect();
    sides.iter().all(|side| *side >= -0.01) || sides.iter().all(|side| *side <= 0.01)
}

/// Time goes by in steps of a millisecond for `span`, and a frame is drawn in each step in which a task of the cursor woke to ask for one. What comes back is the time of each of
/// those frames since the start.
fn frames_asked_in(cx: &mut TestAppContext, pane: &Pane, span: Duration) -> Vec<Duration> {
    let mut at = Duration::ZERO;
    let mut frames = Vec::new();
    while at < span {
        let before = pane.wakes(cx);
        pass(cx, ms(1));
        at += ms(1);
        if pane.wakes(cx) != before {
            frames.push(at);
            pane.draw(cx);
        }
    }
    frames
}

#[gpui_kit::test]
fn a_jump_is_painted_as_the_shape_of_its_style_that_runs_through_both_cells(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = styled_pane(cx, TrailStyle::Comet);
    assert!(painted(&pane, cx).is_empty(), "the cursor has not moved: no shape");
    let old = pane.cell(cx);
    pane.feed(cx, JUMPS_FAR);
    let new = pane.cell(cx);
    assert_ne!((old.0, old.1), (new.0, new.1), "the cursor is on another cell");
    let shapes = painted(&pane, cx);
    assert_eq!(shapes.len(), 1, "a comet is one shape");
    let middle = |cell: (f32, f32, f32, f32)| (cell.0 + cell.2 / 2.0, cell.1 + cell.3 / 2.0);
    assert!(inside(&shapes[0].corners, middle(old)), "the comet runs through the cell the cursor left: {:?}", shapes[0].corners);
    assert!(inside(&shapes[0].corners, middle(new)), "and through the cell it came to: {:?}", shapes[0].corners);
    let now = cx.update(|cx| clock(cx));
    assert!(cx.update(|cx| pane.view.read(cx).cursor.trail_at(now)).is_empty(), "and none of the cells of the old trail is lit");
}

#[gpui_kit::test]
fn the_style_cells_paints_no_shape_and_leaves_its_cells_as_it_always_did(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = styled_pane(cx, TrailStyle::Cells);
    pane.feed(cx, JUMPS_FAR);
    assert!(painted(&pane, cx).is_empty(), "the cells are quads, and no shape");
    let now = cx.update(|cx| clock(cx));
    assert!(!cx.update(|cx| pane.view.read(cx).cursor.trail_at(now)).is_empty(), "the cells that the cursor crossed are lit");
}

#[gpui_kit::test]
fn a_jump_asks_for_a_frame_at_each_step_of_the_life_of_its_style_and_none_after_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = styled_pane(cx, TrailStyle::Warp);
    pane.feed(cx, JUMPS_FAR);
    assert!(!painted(&pane, cx).is_empty());
    assert!(pane.asleep(cx), "a task is asleep until the first step");
    let asked = frames_asked_in(cx, &pane, ms(2_000));
    let life = TrailStyle::Warp.life();
    let mut wanted: Vec<Duration> = (1..).map(|step| ms(step * 16)).take_while(|at| *at < life).collect();
    wanted.push(life);
    assert_eq!(asked, wanted, "a frame at each step of 16 ms and the last at the end of its life, and none in the rest of two seconds");
    assert!(!pane.asleep(cx), "no task sleeps once the trail is gone");
    assert!(painted(&pane, cx).is_empty(), "and nothing is painted");
}

#[gpui_kit::test]
fn a_jump_keeps_the_style_it_began_in_while_it_runs_and_the_next_one_takes_the_new_style(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = styled_pane(cx, TrailStyle::Warp);
    pane.feed(cx, JUMPS_FAR);
    let flat = |shapes: &[effect::Piece]| !shapes.is_empty() && shapes.iter().all(|piece| matches!(piece.fill, effect::Fill::Flat(_)));
    assert!(flat(&painted(&pane, cx)), "a warp is of one colour");
    pane.keys(cx, styled(TrailStyle::Comet));
    pass(cx, ms(50));
    assert!(flat(&painted(&pane, cx)), "the jump that began as a warp goes on as one, whatever the setting says now");
    pass(cx, ms(300));
    assert!(painted(&pane, cx).is_empty(), "it is over");
    pane.feed(cx, "\x1b[1;4H");
    let next = painted(&pane, cx);
    assert!(!next.is_empty() && next.iter().all(|piece| matches!(piece.fill, effect::Fill::Ramp { .. })), "the next jump is a comet, which is a ramp");
}

#[gpui_kit::test]
fn nothing_is_painted_while_the_trail_is_off_or_where_motion_is_not_wanted(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys { trail: false, style: TrailStyle::Comet, ..Keys::default() });
    pane.draw(cx);
    pane.feed(cx, JUMPS_FAR);
    assert!(painted(&pane, cx).is_empty(), "the trail is off: the style alone draws nothing");
    assert!(!pane.asleep(cx), "and no task sleeps");
    without_motion(cx, |cx| {
        let pane = styled_pane(cx, TrailStyle::Blaze);
        pane.feed(cx, JUMPS_FAR);
        assert!(painted(&pane, cx).is_empty(), "the system asked for less motion: no shape is painted");
        assert!(!pane.asleep(cx), "and no task sleeps");
    });
}
