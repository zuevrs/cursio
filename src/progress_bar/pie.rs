//! The pie of a program that says how far it has got (`progress.rs`, with `bar` beside it; b3330, his A1065a, Rex Beta's picture of a tab at work): a thin ring round a small
//! disc whose sector grows clockwise from the top as far as the number says, in the colour of how the program stands (`tone`), and a whole disc at 100. A program that goes round
//! and cannot say how far has no pie: it has the sign of three dots (`work_motion::mark`), which the caller draws. Two places draw it, each its own way: the head of a tab's hover
//! card (the pie and the number beside it), and the mark of a tab at work in the list, where the sign of the work stands. The strip says the same number with the ring on the card
//! of the pane that says it (`progress_ring`, b3328), so its sign stays the sign of the work.
//!
//! This file is the geometry, in short straight pieces, so that a test reads the very points a picture is drawn from, and the element that draws them. The two shares of the box
//! are Rex Beta's, read from its code: the ring's line is 0.11 of the box and the sector's radius 0.30 of it. The arc and the share of a turn that a number is are the one of
//! `progress_ring` (the ring on the card of a pane in the strip, b3328), not a second copy: a fact has one geometry, whichever mark draws it.

use super::tone;
use crate::controls::card_kit::tabular;
use crate::probe;
use crate::progress::Shown;
use crate::scale;
use crate::theme::Theme;
use gpui_kit::{Bounds, Div, FontWeight, Hsla, ParentElement as _, PathBuilder, Pixels, Styled as _, Window, canvas, div, point};

pub use crate::progress_ring::{arc, fraction};

/// How wide and tall the box of the pie is, in points: as high as a line of the hover card's second row.
pub const BOX: f32 = 14.0;
/// The ring's line, as a share of the box.
const RING: f32 = 0.11;
/// The sector's radius, as a share of the box.
const SECTOR: f32 = 0.30;
/// How clear the ring is next to the sector: it is the track, and the sector is what has been done.
const TRACK: f32 = 0.55;

/// What the pie is called to a script and to the tests; `which` says whose it is (a tab's id for its mark, `card` for the head of the hover card).
pub fn name(which: &str) -> String {
    format!("tab-pie-{which}")
}

/// The number as a person reads it beside the pie: `42%`. None where the program says none.
pub fn number_words(shown: Shown) -> Option<String> {
    shown.number().map(|percent| format!("{}%", percent.min(100)))
}

/// The outline of the sector: the middle, then the arc. A whole turn is the whole disc, which has no spoke to the middle: its arc, less the point that closes it, is the outline.
pub fn sector(centre: (f32, f32), radius: f32, fraction: f32) -> Vec<(f32, f32)> {
    let mut points = arc(centre, radius, fraction);
    if points.is_empty() {
        return points;
    }
    if fraction >= 1.0 {
        points.pop();
    } else {
        points.insert(0, centre);
    }
    points
}

/// A closed line through the points, `width` real pixels thick.
fn trace(window: &mut Window, points: &[(f32, f32)], width: f32, colour: Hsla) {
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(scale::raw(width));
    for (ix, (x, y)) in points.iter().enumerate() {
        let at = point(scale::raw(*x), scale::raw(*y));
        if ix == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// A closed shape through the points, filled.
fn fill(window: &mut Window, points: &[(f32, f32)], colour: Hsla) {
    if points.len() < 3 {
        return;
    }
    let mut path = PathBuilder::fill();
    for (ix, (x, y)) in points.iter().enumerate() {
        let at = point(scale::raw(*x), scale::raw(*y));
        if ix == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// The ring and the sector, drawn in the box the canvas was given, `lit` of a turn of it in `ink`.
fn paint(bounds: Bounds<Pixels>, lit: f32, ink: Hsla, window: &mut Window) {
    let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
    let centre = (f32::from(bounds.origin.x) + side / 2.0, f32::from(bounds.origin.y) + side / 2.0);
    let line = RING * side;
    // The middle of the ring's line lies half a line inside the box, so that the whole line is inside it.
    let mut ring = arc(centre, (side - line) / 2.0, 1.0);
    ring.pop();
    trace(window, &ring, line, ink.opacity(TRACK));
    fill(window, &sector(centre, SECTOR * side, lit), ink);
}

/// The pie of a program that is `shown`, in a box `side` points across, in the colour of how the program stands. A program that says no number has the ring alone: the caller draws the dots for it.
pub fn view(shown: Shown, theme: &Theme, which: &str, side: f32) -> Div {
    let lit = fraction(shown).unwrap_or(0.0);
    let ink = tone(shown.state, theme);
    let name = name(which);
    probe::named(
        div()
            .relative()
            .flex_none()
            .size(scale::px(side))
            .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, lit, ink, window)).absolute().size_full()),
        move || name,
    )
}

/// The pie with its number beside it, for the head of a tab's hover card: the number in the face of the window's figures, medium, in the quiet ink.
pub fn sign(shown: Shown, theme: &Theme, which: &str) -> Div {
    div().flex().items_center().gap(scale::px(4.0)).child(view(shown, theme, which, BOX)).children(number_words(shown).map(|words| {
        div()
            .flex_none()
            .text_size(scale::px(11.0))
            .line_height(scale::px(BOX))
            .font_weight(FontWeight::MEDIUM)
            .font_features(tabular())
            .text_color(theme.text_dim)
            .child(words)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::State;
    use crate::progress_ring::TURN;

    fn shown(state: State, percent: u8) -> Shown {
        Shown { state, percent }
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    // The arc and the share of a turn that a number is belong to `progress_ring` and are tested there: the pie is cut by the same ones, so only what is the pie's own is tested here.

    #[test]
    fn a_sector_is_the_middle_and_the_arc_and_a_whole_turn_is_a_disc_with_no_spoke() {
        let centre = (10.0, 10.0);
        let half = sector(centre, 5.0, 0.5);
        assert_eq!(half[0], centre, "the spoke begins in the middle");
        assert!(half.len() > 3);
        let whole = sector(centre, 5.0, 1.0);
        assert!(!whole.contains(&centre), "a disc has no spoke to the middle");
        assert_eq!(whole.len(), TURN, "the arc less the point that closes it");
        assert!(!near(whole[0], *whole.last().unwrap()), "the outline is closed by the path and not by a point said twice");
    }

    #[test]
    fn nothing_is_drawn_for_none_of_a_turn_and_more_than_a_whole_one_is_a_whole_one() {
        for none in [0.0, -0.3, f32::NAN] {
            assert!(sector((0.0, 0.0), 5.0, none).is_empty(), "{none}");
        }
        assert!(sector((0.0, 0.0), 0.0, 0.5).is_empty(), "no radius, no sector");
        assert_eq!(sector((0.0, 0.0), 5.0, 3.0), sector((0.0, 0.0), 5.0, 1.0));
    }

    #[test]
    fn the_sector_follows_the_number_a_program_says_and_a_failed_program_is_drawn_as_far_as_it_got() {
        assert_eq!(fraction(shown(State::Normal, 40)), Some(0.4));
        assert_eq!(fraction(shown(State::Error, 30)), Some(0.3));
        assert_eq!(fraction(shown(State::Normal, 250)), Some(1.0));
    }

    #[test]
    fn a_program_that_cannot_say_how_far_has_no_number_and_no_sector() {
        let round = shown(State::Indeterminate, 0);
        assert_eq!(fraction(round), None);
        assert_eq!(number_words(round), None);
    }

    #[test]
    fn the_number_is_read_as_a_percent_and_never_past_a_hundred() {
        assert_eq!(number_words(shown(State::Normal, 42)).as_deref(), Some("42%"));
        assert_eq!(number_words(shown(State::Paused, 0)).as_deref(), Some("0%"));
        assert_eq!(number_words(shown(State::Normal, 250)).as_deref(), Some("100%"));
    }
}
