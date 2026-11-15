//! The plate as data: where the column and the card are in its window, and the line that goes round it.

use super::plate::{self, ARC_STEPS, Bell, FILLET, PLATE_CORNER, Parts, Rect};
use super::*;
use crate::design::{self, Tone};
use crate::panel::{self, Look};

fn area() -> Frame {
    Frame { x: 0.0, y: 0.0, w: 1440.0, h: 876.0 }
}

/// The two windows as the host lays them out: the pill's, and the card of the tile at `slot`, with no gap between the card and the column.
fn windows(side: Side, tiles: usize, slot: usize, card_height: f64) -> (Frame, Frame) {
    let pill = rail_frame(area(), rail_size(tiles), side, MIDDLE);
    let card = card_frame_with(area(), pill, (CARD_WIDTH, card_height), side, dot_level(pill, slot), 0.0);
    (pill, card)
}

/// A rectangle of the plate's window, in the system's coordinates (which count upwards).
fn on_screen(frame: Frame, rect: Rect) -> Frame {
    Frame { x: frame.x + rect.x, y: frame.y + frame.h - rect.bottom(), w: rect.w, h: rect.h }
}

const BOTH: [Side; 2] = [Side::Left, Side::Right];

#[test]
fn a_plate_with_no_card_is_the_column_of_the_pill_against_the_edge() {
    for side in BOTH {
        for tiles in [1, 3, 7] {
            let pill = rail_frame(area(), rail_size(tiles), side, MIDDLE);
            let made = plate::plate(pill, None, side);
            assert_eq!(made.frame, pill, "{side:?} {tiles}: the window is the pill's");
            let column = on_screen(made.frame, made.parts.column);
            assert_eq!((column.w, column.h), (PILL_WIDTH, pill_height(tiles)), "{side:?} {tiles}");
            // No air at the edge: the column's outer side is the edge of the area.
            match side {
                Side::Left => assert_eq!(column.x, area().x, "{tiles}"),
                Side::Right => assert_eq!(column.x + column.w, area().x + area().w, "{tiles}"),
            }
            // The window keeps a margin above and below it, and on its inner side, for the plate's shadow to fall in; none at the edge.
            assert_eq!(column.y - pill.y, PAD, "{side:?} {tiles}");
            assert_eq!(pill.y + pill.h - (column.y + column.h), PAD, "{side:?} {tiles}");
            assert_eq!(pill.w, PILL_WIDTH + PAD, "{side:?} {tiles}");
            assert_eq!(made.parts.card.w, 0.0, "{side:?} {tiles}: no card, no room for one");
            assert_eq!(made.parts.body(), made.parts.column, "{side:?} {tiles}");
        }
    }
}

#[test]
fn a_card_widens_the_plate_and_the_column_stays_where_it_was_on_the_screen() {
    for side in BOTH {
        for (tiles, slot, card_height) in [(2, 0, 200.0), (2, 1, 520.0), (5, 4, 330.0), (7, 3, 140.0)] {
            let (pill, card) = windows(side, tiles, slot, card_height);
            let closed = plate::plate(pill, None, side);
            let open = plate::plate(pill, Some(card), side);
            let what = format!("{side:?} {tiles} tiles, slot {slot}, card {card_height}");
            assert_eq!(on_screen(open.frame, open.parts.column), on_screen(closed.frame, closed.parts.column), "{what}: the column moved");
            // The card is the column widened: it touches it on the inner side and is a card without its margins.
            let (column, room) = (open.parts.column, open.parts.card);
            match side {
                Side::Left => assert_eq!(room.x, column.right(), "{what}"),
                Side::Right => assert_eq!(room.right(), column.x, "{what}"),
            }
            assert_eq!((room.w, room.h), (CARD_WIDTH - 2.0 * PAD, card_height - 2.0 * PAD), "{what}");
            // ONE plate: a rectangle that holds both, as wide as the two together, as tall as the taller.
            let body = open.parts.body();
            assert_eq!(body.w, column.w + room.w, "{what}");
            assert_eq!((body.y, body.bottom()), (column.y.min(room.y), column.bottom().max(room.bottom())), "{what}");
            // The window is the plate and the margin round it on three sides: none at the edge.
            assert_eq!((body.y, open.frame.h - body.bottom()), (PAD, PAD), "{what}");
            match side {
                Side::Left => {
                    assert_eq!((body.x, open.frame.w - body.right()), (0.0, PAD), "{what}");
                    assert_eq!(open.frame.x, area().x, "{what}");
                }
                Side::Right => {
                    assert_eq!((body.x, open.frame.w - body.right()), (PAD, 0.0), "{what}");
                    assert_eq!(open.frame.x + open.frame.w, area().x + area().w, "{what}");
                }
            }
            assert!(open.frame.y >= area().y && open.frame.y + open.frame.h <= area().y + area().h, "{what}: {:?}", open.frame);
        }
    }
}

#[test]
fn a_card_taller_than_the_screen_is_kept_inside_it_and_the_plate_with_it() {
    for side in BOTH {
        let (pill, card) = windows(side, 3, 1, 4000.0);
        let open = plate::plate(pill, Some(card), side);
        assert!(open.frame.y >= area().y && open.frame.y + open.frame.h <= area().y + area().h, "{side:?}: {:?}", open.frame);
        // The flare that joins the plate to the edge has its room: the window is that much above and below the plate.
        assert!(open.parts.body().y >= FILLET && open.frame.h - open.parts.body().bottom() >= FILLET, "{side:?}");
    }
}

#[test]
fn the_column_stands_still_while_a_card_opens_and_goes() {
    for side in BOTH {
        let (pill, card) = windows(side, 4, 2, 480.0);
        let closed = plate::plate(pill, None, side);
        let open = plate::plate(pill, Some(card), side);
        let look = |made: plate::Plate| Look { frame: made.frame, shapes: Vec::new(), parts: Some(made.parts) };
        let rest = on_screen(closed.frame, closed.parts.column);
        for (from, to) in [(look(closed), look(open)), (look(open), look(closed))] {
            let steps = panel::glide(&from, &to, 9);
            assert_eq!(steps.last(), Some(&to), "{side:?}: it ends on the look it goes to");
            for step in steps {
                let column = on_screen(step.frame, step.parts.expect("a plate that is a plate on the way").column);
                for (got, want) in [(column.x, rest.x), (column.y, rest.y), (column.w, rest.w), (column.h, rest.h)] {
                    assert!((got - want).abs() < 1e-6, "{side:?}: the column moved on the screen: {column:?} for {rest:?}");
                }
            }
        }
    }
}

#[test]
fn the_parts_are_taken_as_they_will_be_where_one_look_has_none() {
    let (pill, _) = windows(Side::Left, 3, 1, 300.0);
    let parts = plate::plate(pill, None, Side::Left).parts;
    let with = Look { frame: pill, shapes: Vec::new(), parts: Some(parts) };
    let without = Look { frame: pill, shapes: Vec::new(), parts: None };
    assert_eq!(without.mix(&with, 0.5).parts, Some(parts));
    assert_eq!(with.mix(&without, 0.5).parts, None);
    assert_eq!(Parts::mix(parts, parts, 0.3), parts);
}

fn body() -> Rect {
    Rect { x: 0.0, y: 40.0, w: 400.0, h: 300.0 }
}

/// Where the edge of the screen is, in a window whose plate is `body`.
fn edge_of(body: Rect, side: Side) -> f64 {
    match side {
        Side::Left => body.x,
        Side::Right => body.right(),
    }
}

/// The same point seen from the other edge.
fn mirrored(body: Rect, (x, y): (f64, f64)) -> (f64, f64) {
    (body.x + body.right() - x, y)
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

#[test]
fn the_outline_leaves_the_edge_above_the_plate_and_comes_back_to_it_below() {
    for side in BOTH {
        let line = plate::outline(body(), side, None);
        let edge = edge_of(body(), side);
        assert!(near(line[0], (edge, body().y - FILLET)), "{side:?}: {:?}", line[0]);
        assert!(near(*line.last().unwrap(), (edge, body().bottom() + FILLET)), "{side:?}: {:?}", line.last());
        // Only these two lie on the edge: along it the line is the closing of the fill, and the ring is not drawn there.
        let on_edge = line.iter().filter(|(x, _)| (x - edge).abs() < 1e-9).count();
        assert_eq!(on_edge, 2, "{side:?}");
    }
}

#[test]
fn the_fillet_is_a_quarter_of_a_circle_that_meets_the_edge_and_the_flat_at_right_angles() {
    let line = plate::outline(body(), Side::Left, None);
    // The centre is the corner of the square the fillet is in, away from the plate: FILLET along the edge from where the line leaves it.
    let centre = (FILLET, body().y - FILLET);
    for point in &line[..=ARC_STEPS] {
        let apart = (point.0 - centre.0).hypot(point.1 - centre.1);
        assert!((apart - FILLET).abs() < 1e-9, "{point:?} is {apart} from the centre");
    }
    assert!(near(line[ARC_STEPS], (FILLET, body().y)), "the fillet ends on the plate's top, FILLET from the edge: {:?}", line[ARC_STEPS]);
    // It bulges toward the corner of the plate and the edge, which is what makes it concave: its middle is nearer that corner than the chord is.
    let middle = line[ARC_STEPS / 2];
    let chord = ((line[0].0 + line[ARC_STEPS].0) / 2.0, (line[0].1 + line[ARC_STEPS].1) / 2.0);
    let corner = (0.0, body().y);
    let (to_middle, to_chord) = ((middle.0 - corner.0).hypot(middle.1 - corner.1), (chord.0 - corner.0).hypot(chord.1 - corner.1));
    assert!(to_middle < to_chord, "{middle:?} is not nearer {corner:?} than the chord's middle {chord:?}");
    // The fillet at the bottom is the same, turned over.
    let last = line.len() - 1;
    for point in &line[last - ARC_STEPS..=last] {
        let apart = (point.0 - FILLET).hypot(point.1 - (body().bottom() + FILLET));
        assert!((apart - FILLET).abs() < 1e-9, "{point:?} is {apart} from the lower centre");
    }
    assert!(near(line[last - ARC_STEPS], (FILLET, body().bottom())));
}

#[test]
fn the_corners_that_face_the_screen_are_the_panels() {
    let line = plate::outline(body(), Side::Left, None);
    let right = body().right();
    // The flat top runs to where the corner begins and the side to where it ends, and the same below.
    for want in [
        (right - PLATE_CORNER, body().y),
        (right, body().y + PLATE_CORNER),
        (right, body().bottom() - PLATE_CORNER),
        (right - PLATE_CORNER, body().bottom()),
    ] {
        assert!(line.iter().any(|point| near(*point, want)), "no point at {want:?}");
    }
    for (centre, from, to) in [
        ((right - PLATE_CORNER, body().y + PLATE_CORNER), (right - PLATE_CORNER, body().y), (right, body().y + PLATE_CORNER)),
        ((right - PLATE_CORNER, body().bottom() - PLATE_CORNER), (right, body().bottom() - PLATE_CORNER), (right - PLATE_CORNER, body().bottom())),
    ] {
        let begin = line.iter().position(|point| near(*point, from)).unwrap();
        let end = line.iter().position(|point| near(*point, to)).unwrap();
        assert_eq!(end - begin, ARC_STEPS, "a corner is {ARC_STEPS} pieces");
        for point in &line[begin..=end] {
            let apart = (point.0 - centre.0).hypot(point.1 - centre.1);
            assert!((apart - PLATE_CORNER).abs() < 1e-9, "{point:?} is {apart} from {centre:?}");
        }
    }
}

#[test]
fn the_outline_stays_between_the_edge_and_the_far_side_and_within_the_fillets_above_and_below() {
    for side in BOTH {
        let line = plate::outline(body(), side, None);
        let (low, high) = (body().x, body().right());
        for (x, y) in &line {
            assert!(*x >= low - 1e-9 && *x <= high + 1e-9, "{side:?}: ({x}, {y}) is past the plate or the edge");
            assert!(*y >= body().y - FILLET - 1e-9 && *y <= body().bottom() + FILLET + 1e-9, "{side:?}: ({x}, {y})");
        }
    }
}

/// The area inside a line of points that is closed from its last point to its first.
fn area_inside(line: &[(f64, f64)]) -> f64 {
    let mut twice = 0.0;
    for (ix, a) in line.iter().enumerate() {
        let b = line[(ix + 1) % line.len()];
        twice += a.0 * b.1 - b.0 * a.1;
    }
    twice.abs() / 2.0
}

#[test]
fn the_area_inside_is_the_rectangle_less_two_corners_and_plus_two_fillets() {
    let square_less_quarter = |r: f64| r * r * (1.0 - std::f64::consts::PI / 4.0);
    let body = body();
    // What the straight pieces of the arcs leave of a true quarter circle is under one part in a hundred of the corner.
    let want = body.w * body.h - 2.0 * square_less_quarter(PLATE_CORNER) + 2.0 * square_less_quarter(FILLET);
    for side in BOTH {
        let got = area_inside(&plate::outline(body, side, None));
        assert!((got - want).abs() < 2.0, "{side:?}: {got} for {want}");
    }
}

#[test]
fn the_outline_at_the_other_edge_is_the_same_turned_over() {
    let (left, right) = (plate::outline(body(), Side::Left, None), plate::outline(body(), Side::Right, None));
    assert_eq!(left.len(), right.len());
    for (a, b) in left.iter().zip(&right) {
        assert!(near(mirrored(body(), *a), *b), "{a:?} turned over is not {b:?}");
    }
}

#[test]
fn a_plate_too_small_for_its_corners_takes_smaller_ones_and_the_line_is_still_a_line() {
    // A rail with no tiles is as tall as its padding.
    let low = Rect { x: 0.0, y: 10.0, w: PILL_WIDTH, h: 12.0 };
    for side in BOTH {
        let line = plate::outline(low, side, None);
        assert!(line.iter().all(|(x, y)| x.is_finite() && y.is_finite()), "{side:?}");
        // The corners on the inner side are no rounder than half the plate's height: the side is not drawn backwards.
        let ys: Vec<f64> = line.iter().map(|point| point.1).collect();
        assert!(ys.iter().all(|y| *y >= low.y - FILLET - 1e-9 && *y <= low.bottom() + FILLET + 1e-9), "{side:?}: {ys:?}");
    }
}

#[test]
fn a_bell_stands_out_of_the_inner_side_with_its_tip_level_with_its_place_and_nothing_else_moves() {
    let bell = Bell { at: 190.0, reach: 40.0, half: 36.0 };
    for side in BOTH {
        let plain = plate::outline(body(), side, None);
        let belled = plate::outline(body(), side, Some(bell));
        // The inner side is where x is `inner`; the bell is what goes beyond it, toward the screen's middle.
        let (inner, out): (f64, f64) = match side {
            Side::Left => (body().right(), 1.0),
            Side::Right => (body().x, -1.0),
        };
        let beyond = |point: &(f64, f64)| (point.0 - inner) * out;
        let tip = belled.iter().max_by(|a, b| beyond(a).total_cmp(&beyond(b))).unwrap();
        assert!((beyond(tip) - bell.reach).abs() < 1e-9, "{side:?}: the tip is {} out", beyond(tip));
        assert!((tip.1 - bell.at).abs() < 1e-9, "{side:?}: the tip is at {}", tip.1);
        // Nothing else of the outline is beyond the side, and the bell's foot is as wide as it was said to be.
        let foot: Vec<&(f64, f64)> = belled.iter().filter(|point| beyond(point) > 1e-9).collect();
        assert!(!foot.is_empty());
        let (top, bottom) = (foot.iter().map(|p| p.1).fold(f64::MAX, f64::min), foot.iter().map(|p| p.1).fold(f64::MIN, f64::max));
        assert!(top >= bell.at - bell.half - 1e-9 && bottom <= bell.at + bell.half + 1e-9, "{side:?}: {top} to {bottom}");
        assert!(plain.iter().all(|point| beyond(point) <= 1e-9), "{side:?}: the plate without a bell has nothing out of its side");
        // The rest of the line is the plate's own: the points that are outside the bell's foot are the same.
        let rest: Vec<&(f64, f64)> = belled.iter().filter(|point| point.1 < bell.at - bell.half - 1e-9 || point.1 > bell.at + bell.half + 1e-9).collect();
        assert!(rest.iter().all(|point| plain.iter().any(|p| near(**point, *p))), "{side:?}");
    }
}

#[test]
fn a_bell_that_does_not_reach_out_is_no_bell_and_one_near_the_corner_is_kept_on_the_straight_part_of_the_side() {
    for side in BOTH {
        let plain = plate::outline(body(), side, None);
        assert_eq!(plate::outline(body(), side, Some(Bell { at: 190.0, reach: 0.0, half: 36.0 })), plain, "{side:?}");
        // At the very top of the side the foot would run into the corner: it is moved down so that it begins where the straight part does.
        let high = plate::outline(body(), side, Some(Bell { at: body().y, reach: 30.0, half: 36.0 }));
        let beyond = |point: &(f64, f64)| match side {
            Side::Left => point.0 - body().right(),
            Side::Right => body().x - point.0,
        };
        let feet: Vec<f64> = high.iter().filter(|point| beyond(point) > 1e-9).map(|point| point.1).collect();
        assert!(feet.iter().all(|y| *y >= body().y + PLATE_CORNER - 1e-9), "{side:?}: {feet:?}");
    }
}

#[test]
fn the_floating_tone_is_solid_in_every_scheme_so_the_plate_needs_no_glass_behind_it() {
    for scheme in crate::theme::schemes::all() {
        let theme = crate::theme::Theme::from_scheme(scheme);
        for theme in [theme, theme.glassy()] {
            assert_eq!(design::fill(&theme, Tone::Floating).a, 1.0, "{}", scheme.name);
        }
    }
}

// ---- a plate that is pulled ----------------------------------------------------------------------------------------------------------

/// What a pull of `travel` points does to the plate of `tiles` tiles, with the hand level with the middle of its window.
fn pulled_plate(side: Side, tiles: usize, card: Option<f64>, travel: f64) -> (plate::Plate, plate::Plate) {
    let pill = rail_frame(area(), rail_size(tiles), side, MIDDLE);
    let card = card.map(|height| card_frame_with(area(), pill, (CARD_WIDTH, height), side, dot_level(pill, 0), 0.0));
    let rest = plate::plate(pill, card, side);
    let pull = pull::Pull { travel, level: rest.frame.y + rest.frame.h / 2.0 };
    (rest, plate::pulled(rest, side, pull.shift(), pull.reach(), pull.level))
}

#[test]
fn a_plate_that_is_pulled_is_stretched_toward_the_screen_by_the_shift_and_stays_against_the_edge() {
    for side in BOTH {
        for (tiles, travel) in [(2, 30.0), (4, 72.0), (7, 120.0)] {
            let (rest, pulled) = pulled_plate(side, tiles, None, travel);
            let what = format!("{side:?} {tiles} tiles, pulled {travel}");
            let (shift, reach) = (travel / 3.0, travel - travel / 3.0);
            // The window grew on its inner side by what the plate follows and what the bell reaches, and by nothing else.
            assert!((pulled.frame.w - (rest.frame.w + shift + reach)).abs() < 1e-9, "{what}: {:?}", pulled.frame);
            assert_eq!((pulled.frame.y, pulled.frame.h), (rest.frame.y, rest.frame.h), "{what}");
            match side {
                Side::Left => assert_eq!(pulled.frame.x, rest.frame.x, "{what}"),
                Side::Right => assert_eq!(pulled.frame.x + pulled.frame.w, rest.frame.x + rest.frame.w, "{what}: the edge side moved"),
            }
            // The tiles did not move on the screen.
            assert_eq!(on_screen(pulled.frame, pulled.parts.column), on_screen(rest.frame, rest.parts.column), "{what}: the column moved");
            // The plate is the column and what it was stretched by, and still touches the edge.
            let body = pulled.parts.body();
            assert!((body.w - (PILL_WIDTH + shift)).abs() < 1e-9, "{what}: {body:?}");
            let on_the_edge = match side {
                Side::Left => body.x == 0.0,
                Side::Right => (body.right() - pulled.frame.w).abs() < 1e-9,
            };
            assert!(on_the_edge, "{what}: the plate came away from the edge: {body:?} in {:?}", pulled.frame);
        }
    }
}

#[test]
fn the_bell_of_a_pull_reaches_the_hand_and_is_inside_the_window_with_the_margin_the_plate_had() {
    for side in BOTH {
        for travel in [12.0, 72.0, 144.0] {
            let (rest, pulled) = pulled_plate(side, 3, None, travel);
            let what = format!("{side:?} pulled {travel}");
            let bell = pulled.parts.bell.expect(&what);
            let pull = pull::Pull { travel, level: 0.0 };
            assert!((bell.reach - pull.reach()).abs() < 1e-9, "{what}");
            // Level with the hand, in the window's own coordinates (counted down from its top).
            assert!((bell.at - rest.frame.h / 2.0).abs() < 1e-9, "{what}: {bell:?}");
            assert!(bell.half <= plate::BELL_HALF + 1e-9 && bell.half > 0.0, "{what}");
            // The tip is where the hand is, relative to where the plate stands: the plate's stretched side plus the reach is the whole way.
            let line = plate::outline(pulled.parts.body(), side, pulled.parts.bell);
            let (low, high) = line.iter().fold((f64::MAX, f64::MIN), |(low, high), (x, _)| (low.min(*x), high.max(*x)));
            let window = pulled.frame.w;
            assert!(low >= -1e-9 && high <= window + 1e-9, "{what}: the line goes out of the window: {low} .. {high} of {window}");
            let margin = match side {
                Side::Left => window - high,
                Side::Right => low,
            };
            assert!((margin - PAD).abs() < 1e-9, "{what}: the margin past the bell's tip is {margin}");
        }
    }
}

#[test]
fn a_pull_of_nothing_is_the_plate_as_it_was() {
    for side in BOTH {
        let (rest, pulled) = pulled_plate(side, 3, None, 0.0);
        assert_eq!(pulled, rest, "{side:?}");
        assert_eq!(plate::pulled(rest, side, -4.0, -2.0, 100.0), rest, "{side:?}: a negative pull is none");
    }
}

#[test]
fn a_pull_with_a_card_open_stretches_the_card_side_and_leaves_the_card_and_the_column_where_they_were() {
    for side in BOTH {
        let (rest, pulled) = pulled_plate(side, 4, Some(300.0), 90.0);
        let what = format!("{side:?}");
        assert_eq!(on_screen(pulled.frame, pulled.parts.column), on_screen(rest.frame, rest.parts.column), "{what}: the column moved");
        let (before, after) = (rest.parts.card, pulled.parts.card);
        assert!((after.w - (before.w + 30.0)).abs() < 1e-9, "{what}: {before:?} then {after:?}");
        // The card keeps its side against the column: only its far side went out.
        match side {
            Side::Left => assert!((after.x - before.x).abs() < 1e-9, "{what}"),
            Side::Right => assert!((after.right() - (before.right() + (pulled.frame.w - rest.frame.w))).abs() < 1e-9, "{what}"),
        }
        assert_eq!((after.y, after.h), (before.y, before.h), "{what}");
    }
}

#[test]
fn a_bell_that_comes_grows_from_nothing_where_it_will_stand_and_one_that_goes_shrinks_into_it_and_both_ends_are_exact() {
    let (rest, pulled) = pulled_plate(Side::Right, 3, None, 90.0);
    let bell = pulled.parts.bell.unwrap();
    let from = Look { frame: rest.frame, shapes: Vec::new(), parts: Some(rest.parts) };
    let to = Look { frame: pulled.frame, shapes: Vec::new(), parts: Some(pulled.parts) };
    // The last step is exactly where it goes, the bell included, whichever way it goes.
    assert_eq!(panel::glide(&from, &to, 9).last(), Some(&to));
    assert_eq!(panel::glide(&to, &from, 9).last(), Some(&from));
    let middle = from.mix(&to, 0.5).parts.unwrap().bell.expect("a bell on the way out");
    assert!((middle.reach - bell.reach / 2.0).abs() < 1e-9 && middle.at == bell.at && middle.half == bell.half, "{middle:?}");
    let going = to.mix(&from, 0.25).parts.unwrap().bell.expect("a bell on the way in");
    assert!((going.reach - bell.reach * 0.75).abs() < 1e-9, "{going:?}");
}
