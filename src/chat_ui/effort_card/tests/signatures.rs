//! The small things that each kind of show throws of its own (`signatures`, `build73_effort_signatures`, t2): what each kind throws is pinned as
//! the table of the run folder's `signatures.md`, each piece's path as arithmetic of a seed and a time, and the count and the room as bounds. A
//! piece is a pure function of the seed and the seconds since the handle came, so nothing of a window is needed.

use super::super::engine::ROWS;
use super::super::paint::{PAD, PITCH};
use super::super::signatures::*;
use crate::vendors::effort_look::Show;

const SEEDS: [u64; 4] = [1, 7, 42, 0x9E37_79B9];
const ALL: [Show; 9] = [Show::Comet, Show::Critters, Show::Starfall, Show::Wave, Show::Orbit, Show::Glyphs, Show::Pulse, Show::Scan, Show::Bars];
/// A track as the menu's block makes it (288 wide in a panel of 296, less the card's padding) and the columns it has.
const WIDTH: f32 = 264.0;
const COLS: usize = 48;

fn of(show: Show, seed: u64, t: f32, landed: bool) -> Vec<Thing> {
    things(show, seed, t, landed, WIDTH, COLS)
}

fn pieces(list: &[Thing], piece: Piece) -> Vec<Thing> {
    list.iter().filter(|one| one.piece == piece).copied().collect()
}

#[test]
fn each_kind_throws_its_own_pieces_in_the_first_second_of_a_landing_and_then_calmly() {
    // signatures.md: the pieces that tell one kind from another. The first list must be alight at some moment of the first 1.5 s after a landing, the
    // second at some moment of the first 8 s (they come with the calm trickle, a slot of it at its own time), for every seed.
    let table: [(Show, &[Piece], &[Piece]); 9] = [
        (Show::Critters, &[Piece::Mark], &[]),
        (Show::Wave, &[Piece::Square], &[Piece::Star]),
        (Show::Orbit, &[Piece::Square, Piece::Ellipse, Piece::Dot], &[]),
        (Show::Pulse, &[Piece::Bubble], &[]),
        (Show::Scan, &[Piece::Square], &[]),
        (Show::Bars, &[Piece::Square], &[]),
        (Show::Glyphs, &[Piece::Pi], &[Piece::Stroke]),
        (Show::Starfall, &[Piece::Hair], &[Piece::Plus, Piece::Stroke]),
        (Show::Comet, &[], &[Piece::Dot]),
    ];
    for (show, at_once, later) in table {
        for seed in SEEDS {
            for (piece, until) in at_once.iter().map(|piece| (piece, 150)).chain(later.iter().map(|piece| (piece, 800))) {
                let seen = (0..until).any(|k| of(show, seed, k as f32 * 0.01, true).iter().any(|one| one.piece == *piece));
                assert!(seen, "{show:?} seed {seed}: no {piece:?} in the first {} s", until as f32 / 100.0);
            }
        }
    }
}

#[test]
fn every_kind_has_its_own_set_and_the_sets_differ() {
    // signatures.md: no two kinds throw the same set of pieces.
    let set = |show: Show| {
        let mut kinds: Vec<Piece> = (0..400).flat_map(|k| of(show, 7, k as f32 * 0.025, true)).map(|one| one.piece).collect();
        kinds.sort_by_key(|piece| *piece as u8);
        kinds.dedup();
        kinds
    };
    for (i, a) in ALL.iter().enumerate() {
        for b in &ALL[i + 1..] {
            assert!(set(*a) != set(*b) || matches!((a, b), (Show::Scan, Show::Bars)), "{a:?} and {b:?} throw the same pieces");
        }
    }
}

#[test]
fn nothing_is_thrown_before_the_show_and_nothing_is_more_than_bounded() {
    for show in ALL {
        assert!(of(show, 7, -0.01, true).is_empty() && of(show, 7, -3.0, false).is_empty(), "{show:?} throws before it began");
        for seed in SEEDS {
            for landed in [true, false] {
                for k in 0..1200 {
                    let t = k as f32 * 0.01;
                    let list = things_all(show, seed, t, landed, WIDTH, COLS);
                    assert!(list.len() <= MOST, "{show:?} seed {seed} at {t} s: {} pieces, at most {MOST}", list.len());
                    for one in &list {
                        assert!(one.x.is_finite() && one.y.is_finite() && one.size > 0.0, "{show:?} {one:?}");
                        assert!((0.0..=1.0).contains(&one.alpha) && one.alpha > 0.0, "{show:?} at {t} s: alpha {}", one.alpha);
                        // The painter's canvas reaches 72 points past the track: the right of the handle has PAD and 72, above and under 16 and 72.
                        assert!(one.x <= PAD + 72.0 && one.x >= -(WIDTH - PAD) - 72.0, "{show:?} at {t} s: x {} is off the canvas", one.x);
                        assert!(one.y.abs() <= 16.0 + 72.0, "{show:?} at {t} s: y {} is off the canvas", one.y);
                    }
                }
            }
        }
    }
}

#[test]
fn a_piece_that_stays_alight_moves_smoothly() {
    // A piece (the same index in the list, so the same slot) never jumps: in 10 ms it moves less than 2.5 points, which at the fastest here
    // (the first hop of a critter, about 200 points a second) is more than it should. A slot's piece is matched by its kind and nearest place.
    for show in ALL {
        for seed in SEEDS {
            for k in 0..600 {
                let t = 0.4 + k as f32 * 0.01;
                let (a, b) = (of(show, seed, t, true), of(show, seed, t + 0.01, true));
                for one in a.iter().filter(|one| one.alpha > 0.1) {
                    let near = b.iter().filter(|other| other.piece == one.piece).map(|other| ((other.x - one.x).powi(2) + (other.y - one.y).powi(2)).sqrt()).fold(f32::MAX, f32::min);
                    assert!(near < 2.5, "{show:?} seed {seed} at {t} s: a {:?} had no piece within 2.5 points 10 ms later (nearest {near})", one.piece);
                }
            }
        }
    }
}

#[test]
fn the_show_goes_on_calmly_after_the_first_second() {
    // The kinds that throw something at every moment (a hairline cross, the tilted ring of an orbit, the rings of a wave) always have a piece;
    // the others have one at most moments and never more than a few: calm, not a burst.
    let always = [Show::Starfall, Show::Orbit, Show::Wave];
    for show in ALL {
        for seed in SEEDS {
            let (mut with, mut total, mut most) = (0, 0, 0);
            for k in 0..800 {
                let n = of(show, seed, 2.0 + k as f32 * 0.01, true).len();
                with += usize::from(n > 0);
                total += n;
                most = most.max(n);
            }
            let share = with as f32 / 800.0;
            if always.contains(&show) {
                assert!(share > 0.99, "{show:?} seed {seed}: pieces at {share:.2} of the moments");
            } else {
                // A scan throws sparks only at the two ends of its sweep (each spray lives 0.55 s of the 2.6 s between ends): about a fifth of the time.
                let least = if show == Show::Scan { 0.15 } else { 0.55 };
                assert!(share > least, "{show:?} seed {seed}: pieces at only {share:.2} of the moments");
            }
            assert!(total as f32 / 800.0 < 26.0, "{show:?} seed {seed}: {} pieces at a time on average", total as f32 / 800.0);
            assert!(most <= MOST);
        }
    }
}

#[test]
fn a_landing_has_things_of_its_own_and_a_reopened_menu_does_not_replay_them() {
    // A card that opens with its handle at the top has only the steady pieces, already under way. What a seen landing adds, by the table: critters 4
    // hop (the first at 0.10 s, a new one each 0.14 s), pulse a column of 7 bubbles, bars 6 squares (a new one each 0.07 s from 0.05 s), scan a spray
    // of 6 from the handle, glyphs the pi (at 0.15 s), starfall flares its hairline cross.
    for seed in SEEDS {
        let at = |show: Show, t: f32, landed: bool| of(show, seed, t, landed);
        let marks = |landed: bool| pieces(&at(Show::Critters, 0.55, landed), Piece::Mark).len();
        assert!(marks(true) >= 4 && marks(false) <= 2, "critters: {} and {}", marks(true), marks(false));
        let bubbles = |landed: bool| pieces(&at(Show::Pulse, 0.30, landed), Piece::Bubble).len();
        assert!(bubbles(true) >= 7 && bubbles(false) <= 4, "pulse: {} and {}", bubbles(true), bubbles(false));
        let squares = |landed: bool| pieces(&at(Show::Bars, 0.30, landed), Piece::Square).len();
        assert!(squares(true) >= 4 && squares(false) <= 5, "bars: {} and {}", squares(true), squares(false));
        assert!(pieces(&at(Show::Scan, 0.30, true), Piece::Square).len() >= 6);
        let pis = |landed: bool| pieces(&at(Show::Glyphs, 0.30, landed), Piece::Pi).len();
        assert!(pis(true) == 1 && pis(false) <= 1, "glyphs: {} and {}", pis(true), pis(false));
        let flare = |landed: bool| pieces(&at(Show::Starfall, 0.30, landed), Piece::Hair)[0].alpha;
        assert!(flare(true) > 1.5 * flare(false), "the hairline cross flares at a landing: {} against {}", flare(true), flare(false));
    }
    // Every kind but Comet (whose stars and dotted rays are the steady ones: the video's window has no more) shows a landing in its first moments.
    for show in ALL.into_iter().filter(|show| *show != Show::Comet) {
        assert_ne!(of(show, 7, 0.20, true), of(show, 7, 0.20, false), "{show:?}: a landing throws nothing of its own");
    }
}

#[test]
fn it_is_a_pure_function_of_the_seed_and_the_time() {
    for show in ALL {
        for landed in [true, false] {
            assert_eq!(of(show, 7, 1.234, landed), of(show, 7, 1.234, landed), "{show:?}");
        }
        assert_ne!(of(show, 1, 0.9, true), of(show, 2, 0.9, true), "{show:?}: two panes with two seeds throw the same things");
    }
}

#[test]
fn critters_are_copies_of_the_agents_own_mark_that_hop_land_and_crawl_back() {
    // signatures.md: the video's creatures hop out and crawl back. Ours are the agent's own mark, 6 to 8 points high; the first hops out at 0.10 s
    // for 0.38 s, over an arc 9 points high, lands on a row 24 to 32 points out and then crawls back to the handle at 8 points a second.
    let list = of(Show::Critters, 7, 0.29, true);
    let marks = pieces(&list, Piece::Mark);
    assert!(!marks.is_empty() && marks.iter().all(|one| (6.0..=8.0).contains(&one.size)), "{marks:?}");
    // The list is in the order of the hops, so the first mark is the first creature for as long as it lives (1.8 s from 0.10 s).
    let first = |t: f32| of(Show::Critters, 7, t, true)[0];
    // In the air at the middle of the hop the mark is higher than the straight line from the handle to where it lands (the arc is up: y is down).
    let (mid, landed) = (first(0.10 + 0.19), first(0.10 + 0.45));
    assert!(mid.y < 0.5 * landed.y - 6.0 && mid.x < 0.0 && mid.x > landed.x, "mid hop {mid:?}, landed {landed:?}");
    assert!((23.0..=32.0).contains(&-landed.x), "{landed:?}");
    // Landed, it crawls back: its x grows toward the handle at 8 points a second, on one row.
    let (early, late) = (first(0.10 + 0.50), first(0.10 + 1.30));
    assert!((late.x - early.x - 6.4).abs() < 0.8 && (late.y - early.y).abs() < 0.01, "{early:?} then {late:?}");
}

#[test]
fn wave_is_rings_of_twelve_cells_and_small_stars_and_no_creature() {
    for k in 0..300 {
        let list = of(Show::Wave, 7, k as f32 * 0.02, true);
        assert!(pieces(&list, Piece::Mark).is_empty());
        let cells = pieces(&list, Piece::Square).len();
        assert!(cells % 12 == 0 && cells <= 24, "{cells} cells at {} s", k as f32 * 0.02);
    }
    // A ring spreads: the one that is born at 0.12 s is 13 points out at the start and 9.5 points farther each second.
    let radius = |t: f32| {
        let list = pieces(&of(Show::Wave, 7, t, true), Piece::Square);
        let mean = list.iter().map(|one| (one.x * one.x + one.y * one.y).sqrt()).sum::<f32>() / list.len() as f32;
        mean
    };
    assert!((radius(0.12 + 0.01) - 13.1).abs() < 0.5 && (radius(0.12 + 1.0) - 22.5).abs() < 0.5, "{} {}", radius(0.13), radius(1.12));
}

#[test]
fn orbit_has_a_tilted_ring_with_a_small_body_on_it_and_cells_pulled_in() {
    for seed in SEEDS {
        for k in 0..400 {
            let t = 0.3 + k as f32 * 0.02;
            let list = of(Show::Orbit, seed, t, true);
            let ring = pieces(&list, Piece::Ellipse);
            let body = pieces(&list, Piece::Dot);
            assert!(ring.len() == 1 && body.len() == 1);
            // The body stands on the ring: the ellipse's equation in the ring's own turned frame.
            let (sin, cos) = ring[0].turn.sin_cos();
            let (u, v) = (body[0].x * cos + body[0].y * sin, -body[0].x * sin + body[0].y * cos);
            let (long, short) = (ring[0].size, ring[0].size * 0.32);
            assert!(((u / long).powi(2) + (v / short).powi(2) - 1.0).abs() < 0.01, "the body is off its ring at {t} s");
        }
    }
    // A cell is pulled in: while it lives its distance from the handle only shrinks.
    let near = |t: f32| {
        pieces(&of(Show::Orbit, 7, t, true), Piece::Square).iter().map(|one| (one.x * one.x + one.y * one.y).sqrt()).fold(f32::MAX, f32::min)
    };
    assert!(near(0.9) < 25.0 && near(0.5) > 13.0);
}

#[test]
fn pulse_lets_a_column_of_bubbles_rise_from_the_top_of_the_handle_at_a_landing_and_then_bubbles_rise() {
    let column = pieces(&of(Show::Pulse, 7, 0.30, true), Piece::Bubble);
    assert!(column.len() >= 7);
    // The column stands over the handle (in a stack of 12 points across or so, the video's flask lets its bubbles out upwards) and its head rises
    // by 90 points a second at first, slower as it goes.
    assert!(column.iter().all(|one| one.x.abs() < 9.0 && one.y < -9.0), "the bubbles stand in a stack over the handle");
    let top = |t: f32| pieces(&of(Show::Pulse, 7, t, true), Piece::Bubble).iter().map(|one| one.y).fold(f32::MAX, f32::min);
    assert!(top(0.6) < top(0.3) - 15.0 && top(0.9) < top(0.6) - 8.0, "the head rises: {} {} {}", top(0.3), top(0.6), top(0.9));
    assert!(top(0.9) > -75.0, "and stays inside the room the painter gives the show");
    // The bubbles that go on: they rise (y falls), one after another, and they are above the handle's own top.
    for seed in SEEDS {
        let seen: Vec<Thing> = (0..200).flat_map(|k| pieces(&of(Show::Pulse, seed, 2.0 + k as f32 * 0.02, true), Piece::Bubble)).collect();
        assert!(!seen.is_empty() && seen.iter().all(|one| one.y < -9.0), "bubbles that rise start above the handle");
    }
}

#[test]
fn scan_sprays_sparks_at_each_end_of_the_sweep_and_none_between() {
    // engine::scan sweeps every 5.2 s: the left end at 0.65 s, the right end 2.6 s later. A spray leaves each end and is gone 0.55 s later.
    let (left, right) = (cell_x(WIDTH, COLS, 1.0), cell_x(WIDTH, COLS, COLS as f32 - 5.0));
    for seed in SEEDS {
        for n in 0..3 {
            let base = 0.65 + 5.2 * n as f32;
            let at_left = of(Show::Scan, seed, base + 0.15, true);
            assert!(at_left.len() >= 6 && at_left.iter().all(|one| (one.x - left).abs() < 20.0), "left end {n}: {at_left:?}");
            let at_right = of(Show::Scan, seed, base + 2.6 + 0.15, true);
            assert!(at_right.len() >= 6 && at_right.iter().all(|one| (one.x - right).abs() < 20.0), "right end {n}: {at_right:?}");
            assert!(of(Show::Scan, seed, base + 1.3, true).is_empty(), "sparks in the middle of a sweep, seed {seed}, sweep {n}");
        }
    }
}

#[test]
fn bars_throw_squares_up_from_the_columns_just_left_of_the_handle_and_they_fall_back() {
    let top = -(ROWS as f32) * PITCH / 2.0 + 1.0;
    // The eight columns from the fifth to the twelfth from the last: the ones under the handle are hidden by it.
    let (first, last) = (cell_x(WIDTH, COLS, COLS as f32 - 12.0), cell_x(WIDTH, COLS, COLS as f32 - 5.0));
    for seed in SEEDS {
        let mut highest = f32::MAX;
        for k in 0..600 {
            for one in pieces(&of(Show::Bars, seed, 0.2 + k as f32 * 0.02, true), Piece::Square) {
                assert!(one.x > first - 4.0 && one.x < last + 4.0, "a square is thrown from a column that is not one of the eight: {one:?}");
                assert!(one.y <= top + 0.5, "a square under the top of the bars: {one:?}");
                highest = highest.min(one.y);
            }
        }
        assert!(highest < top - 7.0 && highest > top - 11.0, "the squares rise {} points", top - highest);
    }
}

#[test]
fn glyphs_fly_strokes_and_the_pi_out_along_the_rows() {
    for seed in SEEDS {
        let (mut strokes, mut pis) = (0, 0);
        for k in 0..400 {
            let list = of(Show::Glyphs, seed, 0.3 + k as f32 * 0.02, true);
            strokes += pieces(&list, Piece::Stroke).len();
            pis += pieces(&list, Piece::Pi).len();
            assert!(pieces(&list, Piece::Stroke).iter().all(|one| one.x < -12.0 && one.x > -62.0 && one.size < 4.0));
            assert!(pieces(&list, Piece::Pi).iter().all(|one| one.x < -14.0 && (6.0..=7.0).contains(&one.size)));
        }
        assert!(strokes > 400 && pis > 40, "seed {seed}: {strokes} strokes and {pis} pis in 8 s");
    }
    // The pi has four strokes in its own box: the bar and two legs, one with a hook.
    assert_eq!(pi_strokes(6.5).len(), 4);
}

#[test]
fn starfall_stands_a_hairline_cross_through_the_handle_and_a_line_falls_above_the_grid() {
    for k in 0..300 {
        let list = of(Show::Starfall, 7, k as f32 * 0.03, true);
        let hairs = pieces(&list, Piece::Hair);
        assert!(hairs.len() == 2 && hairs[0].turn == 0.0 && hairs[1].turn != 0.0, "{hairs:?}");
    }
    // The falling line (the video's, at 25.3 to 25.6 s: from the label's row to the grid's top in 0.3 s, down and to the left along its own axis):
    // 15 points long, leaning up to the right, above the grid (the grid's top is 11 points above the middle of the track), the first at 0.95 s of a landing (the video's is at 1.0 to 1.5 s) and then every 3 s.
    let mut seen = Vec::new();
    for k in 0..1200 {
        for one in pieces(&of(Show::Starfall, 7, 0.5 + k as f32 * 0.01, true), Piece::Stroke) {
            assert!(one.y < -10.0 && (one.size - 15.0).abs() < 0.01 && one.turn < 0.0, "{one:?}");
            seen.push((k, one));
        }
    }
    assert!(seen.len() > 60, "{} frames with a falling line in 12 s", seen.len());
    let ((_, first), (_, later)) = (seen[0], seen[10]);
    assert!(later.x < first.x - 5.0 && later.y > first.y + 2.0, "it falls down and to the left: {first:?} then {later:?}");
}

#[test]
fn comet_has_a_few_lone_white_stars_and_no_more() {
    for seed in SEEDS {
        let mut most = 0;
        for k in 0..800 {
            let list = of(Show::Comet, seed, 0.5 + k as f32 * 0.02, true);
            assert!(list.iter().all(|one| one.piece == Piece::Dot && one.tone == Tone::White), "{list:?}");
            most = most.max(list.len());
        }
        assert!((2..=4).contains(&most), "seed {seed}: at most {most} lone stars at once");
    }
}

#[test]
fn the_envelope_comes_up_holds_and_goes_down_in_a_straight_line() {
    assert_eq!(env(-0.1, 1.0, 0.1, 0.5), 0.0);
    assert_eq!(env(1.0, 1.0, 0.1, 0.5), 0.0);
    assert!(env(0.05, 1.0, 0.1, 0.5) < env(0.1, 1.0, 0.1, 0.5));
    assert_eq!(env(0.3, 1.0, 0.1, 0.5), 1.0);
    assert!((env(0.75, 1.0, 0.1, 0.5) - 0.5).abs() < 1e-4);
}

#[test]
fn the_cells_are_where_the_painter_puts_them() {
    // The painter's own arithmetic, `(width - cols * pitch) / 2 + (col + 0.5) * pitch` from the left end of the track, with the handle at `width - PAD`.
    let from_left = (WIDTH - COLS as f32 * PITCH) / 2.0 + 20.5 * PITCH;
    assert!((cell_x(WIDTH, COLS, 20.0) - (from_left - (WIDTH - PAD))).abs() < 1e-3);
    assert!((row_y(0) + 1.5 * PITCH).abs() < 1e-3 && (row_y(3) - 1.5 * PITCH).abs() < 1e-3);
}
