//! What a program says of how far it has got, as a mark of its pane in a tab of the strip (`progress.rs`; Rex Beta writes the percent onto the card of the
//! pane that reports it): a small ring at the foot of the card's right edge, lit from the top and clockwise as far as the number says, in the colour of how
//! the program stands (`progress_bar::tone`: going on, failed, held up). A program that works and cannot say how far has no ring: the tab says that with its
//! working dots, as an agent at work does (`workspace/tab_stack.rs`). The pane's head draws the same number as a bar (`progress_bar.rs`) and the rows of the
//! lists say it in words; this is the one on the marks of the strip. Its switch is the working mark of the notification grid, which the caller asks.
//!
//! This file is the geometry of the ring, as short straight pieces so that a test reads the same numbers a picture is drawn from, and the element that draws it.

use crate::progress::Shown;
use crate::scale::px;
use crate::theme::Theme;
use crate::{probe, progress_bar};
use gpui_kit::{Bounds, Div, Hsla, ParentElement as _, PathBuilder, Pixels, Styled as _, Window, canvas, div, point};
use std::f32::consts::{FRAC_PI_2, TAU};

/// How wide the ring stands across and how thick its line is, in points: a little more than the dot that says how a tab stands, which is at the other corner of the card.
const SIZE: f32 = 10.0;
const LINE: f32 = 1.6;

/// How many straight pieces a whole turn is cut into: no corner of a ring this small can be seen at this many. The pie of `progress_bar::pie` is cut by the same `arc`.
pub(crate) const TURN: usize = 48;

/// What the ring is called to a script and to the tests: one for each pane.
pub fn name(pane: u32) -> String {
    format!("tab-progress-{pane}")
}

/// How much of a turn the ring is lit for what a program shows, 0 to 1: its number's share. None for the program that goes round and says no number: it has no ring.
pub fn fraction(shown: Shown) -> Option<f32> {
    shown.number().map(|percent| f32::from(percent.min(100)) / 100.0)
}

/// The points of a line about `centre` at `radius`, from the top and clockwise as the screen shows it (its y grows downward), `fraction` of a turn long: none for none of a
/// turn, and for a whole turn the line ends where it began. A number that is no number is none of a turn, and no radius is no line.
pub fn arc(centre: (f32, f32), radius: f32, fraction: f32) -> Vec<(f32, f32)> {
    let fraction = if fraction.is_nan() { 0.0 } else { fraction.clamp(0.0, 1.0) };
    if fraction <= 0.0 || radius <= 0.0 {
        return Vec::new();
    }
    let pieces = ((fraction * TURN as f32).ceil() as usize).max(1);
    (0..=pieces)
        .map(|step| {
            let angle = -FRAC_PI_2 + TAU * fraction * step as f32 / pieces as f32;
            (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
        })
        .collect()
}

/// The ring of a program that is `shown`, to stand at the corner of the card of `pane`: the quiet track all the way round and the lit part over it. None for a program
/// that says no number.
pub fn ring(shown: Shown, pane: u32, theme: &Theme) -> Option<Div> {
    let lit = fraction(shown)?;
    let tone = progress_bar::tone(shown.state, theme);
    let track = Hsla { a: 0.45, ..theme.text_faint };
    let corner = px(-SIZE / 4.0);
    Some(probe::named(
        div()
            .absolute()
            .bottom(corner)
            .right(corner)
            .size(px(SIZE))
            .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, lit, tone, track, window)).absolute().size_full()),
        move || name(pane),
    ))
}

/// Draws the track and the lit part inside `bounds`, the ring's box.
fn paint(bounds: Bounds<Pixels>, lit: f32, tone: Hsla, track: Hsla, window: &mut Window) {
    let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
    let line = f32::from(px(LINE));
    let centre = (f32::from(bounds.origin.x) + side / 2.0, f32::from(bounds.origin.y) + side / 2.0);
    let radius = (side - line) / 2.0;
    if radius <= 0.0 {
        return;
    }
    stroke(window, arc(centre, radius, 1.0), line, track);
    stroke(window, arc(centre, radius, lit), line, tone);
}

/// One line of `points` in `colour`; a whole turn is closed, so that it has no loose end where it began.
fn stroke(window: &mut Window, mut points: Vec<(f32, f32)>, width: f32, colour: Hsla) {
    let whole = points.len() > 2 && points.first() == points.last();
    if whole {
        points.pop();
    }
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(Pixels::from(width));
    for (ix, (x, y)) in points.iter().enumerate() {
        let at = point(Pixels::from(*x), Pixels::from(*y));
        if ix == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if whole {
        path.close();
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::State;

    fn shown(state: State, percent: u8) -> Shown {
        Shown { state, percent }
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    #[test]
    fn the_ring_is_lit_as_far_as_the_number_says_and_the_program_that_goes_round_has_none() {
        for (percent, lit) in [(0, 0.0), (1, 0.01), (40, 0.4), (100, 1.0)] {
            for state in [State::Normal, State::Error, State::Paused] {
                assert_eq!(fraction(shown(state, percent)), Some(lit), "{state:?} {percent}");
            }
        }
        assert_eq!(fraction(shown(State::Indeterminate, 0)), None, "a program that cannot say how far has the working dots, not a ring");
        assert_eq!(fraction(shown(State::Normal, 250)), Some(1.0), "a number that was never kept is not drawn past the end");
    }

    #[test]
    fn the_lit_part_begins_at_the_top_and_goes_clockwise() {
        let (centre, radius) = ((20.0, 30.0), 5.0);
        let quarter = arc(centre, radius, 0.25);
        assert!(near(quarter[0], (20.0, 25.0)), "it begins at twelve o'clock: {:?}", quarter[0]);
        assert!(near(*quarter.last().unwrap(), (25.0, 30.0)), "a quarter on it is at three o'clock: {:?}", quarter.last());
        assert!(near(*arc(centre, radius, 0.5).last().unwrap(), (20.0, 35.0)), "half way it is at six o'clock");
        assert!(near(*arc(centre, radius, 0.75).last().unwrap(), (15.0, 30.0)), "three quarters on it is at nine o'clock");
    }

    #[test]
    fn a_whole_turn_ends_where_it_began_and_every_point_is_on_the_ring() {
        let (centre, radius) = ((3.0, -2.0), 4.0);
        let whole = arc(centre, radius, 1.0);
        assert!(near(whole[0], *whole.last().unwrap()), "a whole turn is closed");
        for fraction in [0.01, 0.3, 0.5, 0.99, 1.0] {
            for at in arc(centre, radius, fraction) {
                let away = ((at.0 - centre.0).powi(2) + (at.1 - centre.1).powi(2)).sqrt();
                assert!((away - radius).abs() < 1e-4, "{fraction}: {at:?} is {away} from the middle");
            }
        }
        assert!(arc(centre, radius, 0.5).len() > arc(centre, radius, 0.1).len(), "more of a turn is more pieces");
    }

    #[test]
    fn none_of_a_turn_and_a_number_that_is_no_number_are_no_line() {
        for fraction in [0.0, -0.5, f32::NAN, f32::NEG_INFINITY] {
            assert!(arc((0.0, 0.0), 5.0, fraction).is_empty(), "{fraction}");
        }
        assert_eq!(arc((0.0, 0.0), 5.0, f32::INFINITY).len(), arc((0.0, 0.0), 5.0, 1.0).len(), "past the end is the end");
        assert!(arc((0.0, 0.0), 5.0, 0.001).len() >= 2, "the least that is lit is still a line");
        assert!(arc((0.0, 0.0), 0.0, 0.5).is_empty() && arc((0.0, 0.0), -1.0, 0.5).is_empty(), "no radius, no line (the pie of `progress_bar::pie` is cut by this arc too)");
    }
}
