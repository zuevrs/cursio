//! The small things that each kind of show throws of its own (`signatures`, `build73_effort_signatures`, t2): what each kind throws is pinned as
//! the table of the run folder's `signatures.md`, each piece's path as arithmetic of a seed and a time, and the count and the room as bounds. A
//! piece is a pure function of the seed and the seconds since the handle came, so nothing of a window is needed.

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
