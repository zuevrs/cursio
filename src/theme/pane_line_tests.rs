//! `pane_line`, the line round the pane that has the keyboard: as clear on its pane as the ring of a Thread that finished out of sight, where its ink can be, and never
//! fainter than the look asked or than the floor of the eye. Tried on colours of its own, so that no theme's look is pinned.

use super::*;

/// How clear `line` is on `on`, as the web counts it.
fn clear(line: Hsla, on: Hsla) -> f32 {
    contrast(over(line, on), on)
}

#[test]
fn the_line_is_as_clear_as_the_ring_where_the_ink_can_be_and_is_not_all_of_the_ink_then() {
    let (pane, ring) = (white(), hsla(145.0 / 360.0, 0.62, 0.36, 1.0));
    let line = pane_line(black(), pane, ring, 0.05);
    assert!(clear(line, pane) >= contrast(ring, pane), "the line reads {} to 1, the ring {} to 1", clear(line, pane), contrast(ring, pane));
    assert!(line.a < 1.0, "the ring's clearness is reached before all of the ink is used");
}

#[test]
fn a_faint_ring_leaves_the_line_no_fainter_than_the_look_asked_or_the_eye_finds() {
    let pane = white();
    let faint_ring = hsla(0.0, 0.0, 0.93, 1.0);
    assert!(contrast(faint_ring, pane) < 1.5, "the ring of this test is fainter than the floor");
    let line = pane_line(black(), pane, faint_ring, 0.22);
    assert!(line.a >= 0.22, "never fainter than the look asked");
    assert!(clear(line, pane) >= 1.5 - 0.01, "and never fainter than the eye finds on a terminal");
}

#[test]
fn an_ink_that_cannot_be_as_clear_as_the_ring_is_laid_whole() {
    let pane = white();
    let line = pane_line(hsla(0.0, 0.0, 0.6, 1.0), pane, black(), 0.2);
    assert_eq!(line.a, 1.0, "all of the ink is all there is");
}
