//! The icons and the dotted rays of a landing (`sparkles`, `build73_effort_signatures`, t1), each curve pinned to what the post's video gives. The
//! numbers are the run folder's `measure2.tsv` (the video counted by the one detector that also counts ours, and by eye on zoomed frames where the
//! detector could not tell an icon from a ray): they are quoted over each pin. A curve is a pure function of a seed and the seconds since the
//! handle came, so a pin here is the whole fact and nothing of a window is needed.

use super::super::sparkles::*;
use crate::vendors::effort_look::Show;

const SEEDS: [u64; 5] = [1, 7, 42, 0x9E37_79B9, 0xcbf2_9ce4_8422_2325];

#[test]
fn no_more_than_the_most_are_ever_alight_and_each_is_small_near_the_handle_and_drifting_out() {
    // measure2.tsv: 4.4 to 5.6 points tip to tip (the detector's box, through the video's blur), born 15.5 to 21.5 points from the middle of the handle
    // (the tracked ones: 16 to 24, a median of 18) and drifting 3.5 to 7 points a second (5 to 7).
    // MENDED for build86 (e7): the trickle's life is the kind's own now (`Flavour::trickle`), the longest an icon of Ultrathink lives is 1.9 s.
    let furthest = FIRST_R.1 + DRIFT.1 * ULTRATHINK.trickle.2.1;
    for seed in SEEDS {
        for landed in [true, false] {
            for k in 0..3000 {
                let t = k as f32 * 0.01;
                let all = twinklers_all(seed, t, landed, ULTRATHINK);
                assert!(all.len() <= MOST, "seed {seed} at {t} s: {} at once", all.len());
                for icon in &all {
                    let far = icon.dx.hypot(icon.dy);
                    assert!((FIRST_R.0 - 0.01..=furthest + 0.01).contains(&far), "{icon:?} at {t} s is {far} points from the handle");
                    assert!((0.0..=1.0).contains(&icon.alpha) && (0.0..=1.0).contains(&icon.warm), "{icon:?}");
                    assert!((ULTRATHINK.size.0..=ULTRATHINK.size.1).contains(&icon.size), "{icon:?}");
                }
            }
        }
    }
    assert!(twinklers(1, -0.1, true, ULTRATHINK).is_empty(), "nothing before the show began");
}

#[test]
fn the_wave_belongs_to_a_landing_that_was_seen_and_never_replays() {
    // A card opened at the top stop, or a menu closed and opened again there, has no landing: it has the trickle, already under way at its first
    // frame (three icons part of the way through their lives), and at no moment more than the trickle holds.
    for seed in SEEDS {
        let at_open = twinklers(seed, 0.0, false, ULTRATHINK);
        assert!((2..=4).contains(&at_open.len()), "seed {seed}: {} icons at the first frame of a card that opens at the top", at_open.len());
        assert!(at_open.iter().all(|icon| icon.warm == 0.0), "no icon of a card that opens at the top is a landing's cream one");
        for k in 0..600 {
            let t = k as f32 * 0.01;
            assert!(twinklers(seed, t, false, ULTRATHINK).len() <= 6, "seed {seed} at {t} s");
        }
        // MENDED for build86 (e7): the trickle alone is as many (3 or 4) as the wave is at its busiest, so the wave is told by its cream, not its count.
        assert!(twinklers(seed, 0.04, true, ULTRATHINK).iter().any(|icon| icon.warm > 0.7), "seed {seed}: a landing's first icon is cream");
        assert!(twinklers(seed, 0.04, false, ULTRATHINK).iter().all(|icon| icon.warm == 0.0), "seed {seed}: a card opened at the top has no cream icon");
    }
}

#[test]
fn the_same_seed_at_the_same_time_is_the_same_icons_and_two_panes_do_not_twinkle_alike() {
    for seed in SEEDS {
        for t in [0.0_f32, 0.2, 0.7, 5.0] {
            assert_eq!(twinklers(seed, t, true, ULTRATHINK), twinklers(seed, t, true, ULTRATHINK));
        }
    }
    assert_ne!(twinklers(3, 0.5, true, ULTRATHINK), twinklers(4, 0.5, true, ULTRATHINK));
}

#[test]
fn every_kind_has_the_grammar_of_the_window_of_the_video_that_it_has_and_ultrathinks_where_it_has_none() {
    // measure2.tsv: Comet's window has no icon but lone specks (0 to 1 glyphs at any moment), Starfall's has a few pluses and four or five dotted
    // rays, Eureka's a few icons and five to seven dotted rays, Ultrathink's the wave and one or two rays; the five kinds with no window take
    // Ultrathink's.
    assert_eq!(flavour(Show::Critters), ULTRATHINK);
    for show in [Show::Wave, Show::Orbit, Show::Glyphs, Show::Scan, Show::Bars] {
        assert_eq!(flavour(show), ULTRATHINK, "{show:?}");
    }
    assert_eq!((flavour(Show::Comet), flavour(Show::Starfall), flavour(Show::Pulse)), (COMET, STARFALL, EUREKA));
    for seed in SEEDS {
        for k in 0..100 {
            let t = 0.3 + k as f32 * 0.01;
            assert!(twinklers(seed, t, true, COMET).len() <= 4, "seed {seed}: Comet has {} at {t} s", twinklers(seed, t, true, COMET).len());
        }
    }
    let pluses = |flavour: Flavour| {
        let (mut plus, mut all) = (0, 0);
        for seed in 0..40_u64 {
            for icon in twinklers(seed, 0.12, true, flavour) {
                all += 1;
                plus += usize::from(icon.glyph == Glyph::Plus);
            }
        }
        plus as f32 / all.max(1) as f32
    };
    assert!(pluses(STARFALL) > 0.5, "Starfall's icons are mostly pluses: {}", pluses(STARFALL));
    assert!(pluses(ULTRATHINK) < 0.3, "Ultrathink's are mostly asterisks: {}", pluses(ULTRATHINK));
}
