//! The continuous corner as arithmetic (`continuous.rs`): that its line never jumps in how hard it bends, that it is the same going in as
//! coming out and cuts deeper than a circle of the same radius and never less, that an outline is closed, clockwise and inside its box, that
//! radii that do not fit are made to, and that a ring is as wide as asked all the way round. Points on a plane: no window, no colour.

use super::continuous::{Area, REACH, Radii, bend, outline, plan, stroke};

fn near(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within
}

fn length(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
}

/// How hard each inner vertex of a line bends: the turn of its heading there over the mean length of the two pieces that meet at it.
fn bends(points: &[(f32, f32)]) -> Vec<f32> {
    points
        .windows(3)
        .map(|three| {
            let heading = |a: (f32, f32), b: (f32, f32)| (b.1 - a.1).atan2(b.0 - a.0);
            let turn = (heading(three[1], three[2]) - heading(three[0], three[1])).abs();
            turn / ((length(three[0], three[1]) + length(three[1], three[2])) / 2.0)
        })
        .collect()
}

/// The area a closed line goes round, positive when it goes clockwise on a screen (y grows downward).
fn signed_area(points: &[(f32, f32)]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|ix| {
            let (a, b) = (points[ix], points[(ix + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f32>()
        / 2.0
}

/// How far a point is from a closed line.
fn distance_to(point: (f32, f32), line: &[(f32, f32)]) -> f32 {
    let n = line.len();
    (0..n)
        .map(|ix| {
            let (a, b) = (line[ix], line[(ix + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let along = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            length(point, (a.0 + dx * along, a.1 + dy * along))
        })
        .fold(f32::INFINITY, f32::min)
}

#[test]
fn a_bend_leaves_one_edge_and_meets_the_next_a_reach_from_the_corner() {
    for radius in [0.5_f32, 6.0, 10.0, 16.5, 40.0] {
        let points = bend(radius);
        let (first, last) = (points[0], points[points.len() - 1]);
        let reach = REACH * radius;
        assert!(near(first.0, 0.0, 1e-6) && near(first.1, 0.0, 1e-6), "{radius}: it leaves the first edge at the corner's own start: {first:?}");
        assert!(near(last.0, reach, 3e-6 * radius) && near(last.1, reach, 3e-6 * radius), "{radius}: it meets the second {reach} along it: {last:?}");
        assert!(points[1].1 < 0.01 * points[1].0, "{radius}: it leaves along the first edge: {:?}", points[1]);
        let end = points.len() - 1;
        assert!(points[end].0 - points[end - 1].0 < 0.01 * (points[end].1 - points[end - 1].1), "{radius}: it comes in along the second edge");
        assert!(
            points.windows(2).all(|pair| pair[1].0 >= pair[0].0 - 1e-6 && pair[1].1 >= pair[0].1 - 1e-6),
            "{radius}: it only goes forward, on both axes"
        );
    }
}

#[test]
fn the_line_eases_into_its_bend_and_out_of_it_and_never_bends_harder_than_the_radius() {
    let radius = 10.0_f32;
    let bends = bends(&bend(radius));
    let hardest = bends.iter().copied().fold(0.0, f32::max);
    assert!(hardest <= 1.05 / radius, "no harder than the arc: {hardest} against {}", 1.0 / radius);
    assert!(hardest >= 0.95 / radius, "and the arc is there: {hardest}");
    // A circle bends as hard as it will at its first vertex; this line is at a tenth of it there, and at the other end.
    assert!(bends[0] < 0.15 / radius, "the first vertex hardly bends: {}", bends[0]);
    assert!(bends[bends.len() - 1] < 0.15 / radius, "nor the last: {}", bends[bends.len() - 1]);
    // It bends harder with every vertex of the spiral it comes in on, and less with every one of the spiral it goes out on.
    let spiral = 11;
    assert!(bends[..spiral].windows(2).all(|pair| pair[1] > pair[0]), "harder along the way in: {:?}", &bends[..spiral]);
    assert!(bends[bends.len() - spiral..].windows(2).all(|pair| pair[1] < pair[0]), "softer along the way out");
}

#[test]
fn a_bend_is_the_same_going_in_as_coming_out() {
    for radius in [6.0_f32, 10.0, 16.5] {
        let points = bend(radius);
        let reach = REACH * radius;
        for (ix, &(x, y)) in points.iter().enumerate() {
            let (mirror_x, mirror_y) = points[points.len() - 1 - ix];
            assert!(
                near(mirror_x, reach - y, 1e-3 * radius) && near(mirror_y, reach - x, 1e-3 * radius),
                "{radius}: point {ix} of {} has its mirror at the other end: ({x}, {y}) and ({mirror_x}, {mirror_y})",
                points.len()
            );
        }
    }
}

#[test]
fn at_one_radius_the_bend_cuts_deeper_than_a_circle_and_never_less() {
    for radius in [6.0_f32, 10.0, 16.5] {
        // The box is a top left corner at the origin with the box toward +x and +y, so the circle of this radius is the one centred at (r, r) and
        // a point of the shape's line that is inside the corner's square is inside the circle (nearer its centre than its radius) or the shape
        // holds more of the box than a circle does.
        let mut deepest = 0.0_f32;
        for (x, y) in outline(Area::new(0.0, 0.0, 200.0, 200.0), Radii::all(radius)).into_iter().filter(|&(x, y)| x < radius && y < radius) {
            let from_centre = length((x, y), (radius, radius));
            assert!(from_centre <= radius + 1e-3, "{radius}: ({x}, {y}) is outside the circle: {from_centre}");
            deepest = deepest.max(radius - from_centre);
        }
        assert!(deepest > 0.02 * radius, "{radius}: it cuts deeper than the circle somewhere: {deepest}");
        assert!(deepest < 0.1 * radius, "{radius}: and by a little: {deepest}");
    }
}

#[test]
fn a_box_with_no_radius_is_its_four_corners_and_a_radius_that_is_no_number_is_no_radius() {
    let area = Area::new(10.0, 20.0, 100.0, 50.0);
    let sharp = vec![(10.0, 20.0), (110.0, 20.0), (110.0, 70.0), (10.0, 70.0)];
    for radius in [0.0, -3.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(outline(area, Radii::all(radius)), sharp, "a radius of {radius}");
    }
    assert_eq!(outline(area, Radii::default()), sharp);
}

#[test]
fn an_outline_is_closed_goes_clockwise_and_stays_in_its_box() {
    let area = Area::new(-5.0, 7.0, 240.0, 130.0);
    let uneven = Radii { top_left: 4.0, top_right: 12.0, bottom_right: 0.0, bottom_left: 30.0 };
    let head = Radii { top_left: 10.0, top_right: 10.0, bottom_right: 0.0, bottom_left: 0.0 };
    for radii in [Radii::all(10.0), Radii::all(16.5), head, uneven] {
        let points = outline(area, radii);
        assert!(points.len() >= 4, "{radii:?}");
        assert!(signed_area(&points) > 0.0, "{radii:?}: it goes clockwise on a screen");
        let n = points.len();
        assert!((0..n).all(|ix| length(points[ix], points[(ix + 1) % n]) > 1e-4), "{radii:?}: no two points that follow each other are one, the last and the first included");
        let xs = points.iter().map(|point| point.0);
        let ys = points.iter().map(|point| point.1);
        let (min_x, max_x) = (xs.clone().fold(f32::INFINITY, f32::min), xs.fold(f32::NEG_INFINITY, f32::max));
        let (min_y, max_y) = (ys.clone().fold(f32::INFINITY, f32::min), ys.fold(f32::NEG_INFINITY, f32::max));
        assert!(
            near(min_x, area.left, 1e-3) && near(max_x, area.right, 1e-3) && near(min_y, area.top, 1e-3) && near(max_y, area.bottom, 1e-3),
            "{radii:?}: it touches all four sides of its box and none past them: {min_x} {max_x} {min_y} {max_y}"
        );
        let whole = area.width() * area.height();
        let reach = REACH * radii.top_left.max(radii.top_right).max(radii.bottom_right).max(radii.bottom_left);
        assert!(signed_area(&points) < whole + 1e-2, "{radii:?}: it holds no more than the box");
        assert!(signed_area(&points) > whole - 4.0 * reach * reach, "{radii:?}: and it holds all but four squares of the reach");
        assert!(near(points[0].1, area.top, 1e-3), "{radii:?}: it begins where the top left bend ends, on the top edge: {:?}", points[0]);
    }
}

#[test]
fn between_its_bends_an_outline_goes_straight_along_the_edges() {
    let area = Area::new(0.0, 0.0, 300.0, 200.0);
    let points = outline(area, Radii::all(10.0));
    let n = bend(10.0).len();
    // The outline is the end of the top left bend, the three bends that follow, and the rest of the top left one.
    assert_eq!(points.len(), 4 * n);
    let on = |a: usize, b: usize, same_x: bool, at: f32| {
        let (a, b) = (points[a], points[b]);
        let (a, b) = if same_x { (a.0, b.0) } else { (a.1, b.1) };
        near(a, at, 1e-3) && near(b, at, 1e-3)
    };
    assert!(on(0, 1, false, area.top), "along the top");
    assert!(on(n, n + 1, true, area.right), "down the right side");
    assert!(on(2 * n, 2 * n + 1, false, area.bottom), "along the foot");
    assert!(on(3 * n, 3 * n + 1, true, area.left), "and up the left side");
}

#[test]
fn radii_that_do_not_fit_are_made_to_and_keep_their_proportions() {
    let fitted = Radii::all(1000.0).fitted(40.0, 30.0);
    for (a, b, edge) in [
        (fitted.top_left, fitted.top_right, 40.0),
        (fitted.top_right, fitted.bottom_right, 30.0),
        (fitted.bottom_right, fitted.bottom_left, 40.0),
        (fitted.bottom_left, fitted.top_left, 30.0),
    ] {
        assert!(REACH * (a + b) <= edge + 1e-3, "the bends along an edge of {edge} are {}", REACH * (a + b));
    }
    let points = outline(Area::new(0.0, 0.0, 40.0, 30.0), Radii::all(1000.0));
    assert!(points.len() > 20 && points.iter().all(|&(x, y)| (-1e-3..=40.001).contains(&x) && (-1e-3..=30.001).contains(&y)), "a radius far too big still draws inside its box");
    // Where the bends meet end to end (a capsule has no straight side at its ends, a box that is too small for its radius has none at all) the
    // point where they meet is one point of the line and not two.
    for (area, radii) in [(Area::new(0.0, 0.0, 40.0, 30.0), Radii::all(1000.0)), (Area::new(0.0, 0.0, 100.0, 30.0), Radii::all(15.0))] {
        let points = outline(area, radii);
        let n = points.len();
        assert!((0..n).all(|ix| length(points[ix], points[(ix + 1) % n]) > 1e-4), "{area:?} with {radii:?}: a point that stands twice");
    }
    // The share is one for all four, so a box with a big corner and a small one keeps the proportion of them.
    let uneven = Radii { top_left: 10.0, top_right: 20.0, bottom_right: 0.0, bottom_left: 5.0 }.fitted(30.0, 200.0);
    assert!(near(uneven.top_right / uneven.top_left, 2.0, 1e-4) && near(uneven.bottom_left / uneven.top_left, 0.5, 1e-4), "{uneven:?}");
    assert!(REACH * (uneven.top_left + uneven.top_right) <= 30.0 + 1e-3);
    // A capsule is fitted to the share that leaves its ends no straight side.
    let capsule = Radii::all(15.0).fitted(100.0, 30.0);
    assert!(near(REACH * 2.0 * capsule.top_left, 30.0, 1e-3), "{capsule:?}");
    // What fits is left as it is.
    assert_eq!(Radii::all(10.0).fitted(100.0, 100.0), Radii::all(10.0));
}

#[test]
fn a_ring_is_as_wide_as_asked_all_the_way_round() {
    for (radius, width) in [(10.0_f32, 1.0_f32), (10.0, 2.0), (16.5, 1.0), (6.0, 1.0)] {
        let drawn = plan(Area::new(0.0, 0.0, 200.0, 120.0), Radii::all(radius), width, 1.0);
        let inner = drawn.inner.as_ref().expect("a ring that fits has an inner edge");
        assert!(signed_area(inner) > 0.0 && signed_area(inner) < signed_area(&drawn.outer), "the inner edge goes the same way round, inside");
        // At the middle of a bend the inner edge is up to 6 per cent nearer the outer one than an offset curve would be (the radius less the width
        // is not the offset of the curve), and the pieces of the outer line lie a little inside the curve they stand for.
        for &point in inner {
            let across = distance_to(point, &drawn.outer);
            assert!(across >= 0.9 * width && across <= width + 1e-3, "radius {radius}, ring {width}: {across} across at {point:?}");
        }
    }
}

#[test]
fn a_ring_that_is_not_there_or_fills_the_box_has_no_inner_edge() {
    let area = Area::new(0.0, 0.0, 10.0, 10.0);
    for width in [0.0, -1.0, f32::NAN, 5.0, 6.0, 100.0] {
        assert_eq!(plan(area, Radii::all(3.0), width, 1.0).inner, None, "a ring of {width} in a box of 10");
    }
    assert!(plan(area, Radii::all(3.0), 1.0, 1.0).inner.is_some());
}

#[test]
fn edges_and_rings_land_on_the_pixels_of_the_display() {
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
        let area = Area::new(10.3, 20.6, 100.4, 50.2).snapped(scale);
        for edge in [area.left, area.top, area.right, area.bottom] {
            let pixels = edge * scale;
            assert!((pixels - pixels.round()).abs() < 1e-3, "{scale}: an edge at {pixels} pixels");
        }
        let pixels = stroke(1.0, scale) * scale;
        assert!((pixels - pixels.round()).abs() < 1e-3 && pixels >= 1.0 - 1e-3, "{scale}: a point's line is {pixels} pixels");
        let drawn = plan(Area::new(10.3, 20.6, 100.4, 50.2), Radii::all(10.0), 1.0, scale);
        assert_eq!(drawn.outer, outline(area, Radii::all(10.0)), "{scale}: the plan is made on the box the renderer would place");
    }
    // A tie goes toward nothing, as the renderer's does: a quarter point at two to the point is half a pixel, which is none, and three quarters
    // are a pixel and a half, which is one; four fifths are past the tie and are two.
    assert_eq!(Area::new(0.25, 0.25, 10.0, 10.0).snapped(2.0).left, 0.0);
    assert_eq!(Area::new(0.75, 0.0, 10.0, 10.0).snapped(2.0).left, 0.5);
    assert_eq!(Area::new(0.8, 0.0, 10.0, 10.0).snapped(2.0).left, 1.0);
    // A line that was asked for is never none, and a line that was not is none.
    assert_eq!(stroke(0.2, 2.0), 0.5);
    for width in [0.0, -1.0, f32::NAN, f32::NEG_INFINITY] {
        assert_eq!(stroke(width, 2.0), 0.0, "a line of {width}");
    }
}

#[test]
fn nothing_wild_comes_out_of_a_box_that_is_not_one() {
    let radii = Radii::all(10.0);
    for area in [
        Area::new(0.0, 0.0, 0.0, 10.0),
        Area::new(0.0, 0.0, 10.0, 0.0),
        Area::new(0.0, 0.0, -5.0, 10.0),
        Area::new(f32::NAN, 0.0, 10.0, 10.0),
        Area::new(0.0, 0.0, f32::INFINITY, 10.0),
    ] {
        assert!(outline(area, radii).is_empty(), "{area:?}");
        assert!(plan(area, radii, 1.0, 2.0).outer.is_empty(), "{area:?}");
    }
    for area in [Area::new(0.0, 0.0, 1.0e7, 1.0e7), Area::new(0.0, 0.0, 0.01, 0.01), Area::new(1.0e6, 1.0e6, 3.0, 3.0)] {
        let points = outline(area, radii);
        assert!(points.len() >= 4 && points.iter().all(|(x, y)| x.is_finite() && y.is_finite()), "{area:?}");
    }
}
