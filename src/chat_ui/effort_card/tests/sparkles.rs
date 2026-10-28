//! The icons and the dotted rays of a landing (`sparkles`, `build73_effort_signatures`, t1), each curve pinned to what the post's video gives. The
//! numbers are the run folder's `measure2.tsv` (the video counted by the one detector that also counts ours, and by eye on zoomed frames where the
//! detector could not tell an icon from a ray): they are quoted over each pin. A curve is a pure function of a seed and the seconds since the
//! handle came, so a pin here is the whole fact and nothing of a window is needed.

use super::super::sparkles::*;
use crate::vendors::effort_look::Show;

const SEEDS: [u64; 5] = [1, 7, 42, 0x9E37_79B9, 0xcbf2_9ce4_8422_2325];

fn alight(seed: u64, t: f32, landed: bool) -> usize {
    twinklers(seed, t, landed, ULTRATHINK).len()
}

#[test]
fn a_landing_has_the_videos_count_of_icons_at_each_of_its_moments() {
    // MENDED for build86 (e7): the schedule is the one detector's count of the video's window at +0.1, +0.2, +0.3, +0.5, +1.0 and +1.5 s (`measure2.tsv`:
    // Claude's 3.5, 3.2, 2.0, 2.0, 4.0 and, by eye, 3 to 4), and not the first pass's by-eye counts of a wave of seven. The ranges are the video's count and one
    // either way, for every one of five seeds; an icon is "alight" from its birth, a few of them are too faint to be counted by the detector as they come or go.
    for seed in SEEDS {
        for (t, least, most) in [(0.12, 3, 5), (0.20, 3, 5), (0.30, 1, 5), (0.50, 2, 4), (1.00, 3, 6), (1.50, 3, 5)] {
            let n = alight(seed, t, true);
            assert!((least..=most).contains(&n), "seed {seed}: {n} icons at {t} s, the video has {least} to {most}");
        }
    }
}

#[test]
fn after_the_wave_three_or_four_are_alight_for_as_long_as_the_show_runs() {
    // measure2.tsv: from 1.1 s to the handle's leaving at 4.3 s the video shows 3 or 4 at a time (the detector, on 10 frames a second: 2 to 4). The trickle
    // is one icon each half second living 1.5 to 1.9 s, which is 3.4 at a time on the average.
    for seed in SEEDS {
        let (mut total, mut moments) = (0usize, 0usize);
        for k in 0..2400 {
            let t = 1.6 + k as f32 * 0.05;
            let n = alight(seed, t, true);
            assert!((1..=6).contains(&n), "seed {seed}: {n} at {t} s");
            total += n;
            moments += 1;
        }
        let mean = total as f32 / moments as f32;
        assert!((2.9..=3.9).contains(&mean), "seed {seed}: {mean} icons alight on the average in two minutes");
    }
    // An hour into the show it is the same, and the clock that wraps after two hours does not jump by more than one icon.
    for seed in SEEDS {
        for t in [3_600.0_f32, 7_199.9] {
            assert!((1..=6).contains(&alight(seed, t, true)), "seed {seed} at {t} s");
        }
    }
}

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
fn the_icons_are_the_videos_mix_of_asterisks_pluses_crosses_and_dots() {
    // measure2.tsv, "glyph shares", counted by eye over 12 zoomed frames (57 icons): asterisks 37, pluses 11, crosses 9 (65, 19 and 16 in 100) and
    // the lone dots a few more. Over many seeds and moments the shares of ours are within a tenth of those.
    let mut seen = [0usize; 4];
    for seed in 0..60_u64 {
        for k in 0..60 {
            for icon in twinklers(seed, 1.0 + k as f32 * 0.37, false, ULTRATHINK) {
                seen[match icon.glyph {
                    Glyph::Asterisk => 0,
                    Glyph::Plus => 1,
                    Glyph::Cross => 2,
                    Glyph::Dot => 3,
                }] += 1;
            }
        }
    }
    let all = seen.iter().sum::<usize>() as f32;
    let share = |n: usize| n as f32 / all;
    assert!((0.52..=0.68).contains(&share(seen[0])), "asterisks {}", share(seen[0]));
    assert!((0.12..=0.28).contains(&share(seen[1])), "pluses {}", share(seen[1]));
    assert!((0.08..=0.22).contains(&share(seen[2])), "crosses {}", share(seen[2]));
    assert!((0.01..=0.10).contains(&share(seen[3])), "dots {}", share(seen[3]));
}

#[test]
fn an_icon_comes_up_in_a_tenth_of_a_second_holds_for_nearly_half_its_life_and_fades_in_a_straight_line() {
    // measure2.tsv, tracked icons: they appear within 0.1 s, hold their strength for about half of their life and fade out slowly (the right one at
    // 2.5 s went from 121 to 13 in contrast over 0.9 s). A trickle icon lives 1.5 to 1.9 s and a wave icon 0.5 to 1.05 s.
    for life in [0.6_f32, 0.9, 1.5, 1.9] {
        assert_eq!(envelope(-0.01, life), 0.0);
        assert_eq!(envelope(0.0, life), 0.0);
        assert!(envelope(COME, life) > 0.999, "up by {COME} s of a life of {life}");
        assert!(envelope(HOLD * life, life) > 0.999, "held until {HOLD} of its life");
        let half = envelope((HOLD + (1.0 - HOLD) / 2.0) * life, life);
        assert!((half - 0.5).abs() < 1e-3, "half strong half way down: {half}");
        assert_eq!(envelope(life, life), 0.0);
        assert_eq!(envelope(life + 1.0, life), 0.0);
        let mut last = 1.0;
        for k in 0..=100 {
            let now = envelope((HOLD + (1.0 - HOLD) * k as f32 / 100.0) * life, life);
            assert!(now <= last + 1e-6, "it only goes down after the hold");
            last = now;
        }
    }
    // MENDED for build86 (e7): each kind has its own wave (`Flavour::wave`): the first icons of a landing are short flashes (0.2 to 0.8 s) and the later ones live
    // as long as the trickle's (1.5 to 1.9 s, the video's tracked ones).
    for flavour in [ULTRATHINK, COMET, STARFALL, EUREKA] {
        assert!(flavour.wave.iter().all(|&(born, life)| (0.15..=1.75).contains(&life) && (0.0..=1.5).contains(&born)), "{:?}", flavour.wave);
    }
    assert!(ULTRATHINK.trickle.2 .0 >= 1.5 && ULTRATHINK.trickle.2 .1 <= 1.9);
    // The late icons of the wave are born in the look's tint, and from 1.3 s on every icon alight is the tint's, none is cream.
    for seed in SEEDS {
        for k in 0..100 {
            let t = 1.3 + k as f32 * 0.02;
            assert!(twinklers(seed, t, true, ULTRATHINK).iter().all(|icon| icon.warm == 0.0), "seed {seed} at {t} s");
        }
    }
}

#[test]
fn a_new_icon_is_cream_and_settles_to_the_looks_own_tint_in_half_a_second() {
    // measure2.tsv, "icon tint": the video's brightest pixels are (174,135,116) to (253,235,175) at the first frames; the handle's own colour is
    // (214,123,80): the icon is that colour lightened, and cream for its first moments.
    for seed in SEEDS {
        for icon in twinklers(seed, 0.3, true, ULTRATHINK) {
            assert!(icon.warm >= 0.0);
        }
        let fresh = twinklers(seed, 0.04, true, ULTRATHINK);
        assert!(fresh.iter().any(|icon| icon.warm > 0.7), "seed {seed}: the first icon of the wave is cream at 0.04 s: {fresh:?}");
        assert!(twinklers(seed, 0.9, true, ULTRATHINK).iter().filter(|icon| icon.warm > 0.0).all(|icon| icon.warm < 0.3), "seed {seed}: cream is over by {WARM} s");
    }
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

#[test]
fn a_landing_throws_the_dotted_rays_of_its_window_and_they_are_gone_in_a_second_and_a_bit() {
    // measure2.tsv, "dotted rays": 3.0 to 3.1 points between dots; Eureka 5 to 7 from -0.02 to 0.5 s; each a few dots long and gone within about half a second.
    // MENDED for build86 (e7): the rays are counted with the dots of the one detector (Claude's window has 3 to 9 dots at 0.2 to 0.5 s that are rays' and specks',
    // Starfall's has 17 to 24 at 0.2 to 0.5 s, seven rows of seven to nine dots), so Ultrathink throws four short rays (they were two) and Starfall seven (they were five).
    assert!((3.0..=3.1).contains(&RAY_PITCH));
    for seed in SEEDS {
        assert!((3..=4).contains(&dotted_rays(seed, Some(0.58), ULTRATHINK).len()), "Ultrathink at 0.58 s");
        assert!((6..=7).contains(&dotted_rays(seed, Some(0.55), STARFALL).len()), "Starfall at 0.55 s");
        // MENDED for build73 (t1, second look): the detector finds seven rays of Eureka at the most in the video, and ours had two; now seven are born in 0.15 s.
        assert_eq!(dotted_rays(seed, Some(0.35), EUREKA).len(), 7, "Eureka at 0.35 s");
        assert!(dotted_rays(seed, Some(1.3), STARFALL).is_empty() && dotted_rays(seed, Some(1.3), EUREKA).is_empty() && dotted_rays(seed, Some(1.3), ULTRATHINK).is_empty());
        assert!(dotted_rays(seed, None, EUREKA).is_empty(), "no landing, no rays");
        assert!(dotted_rays(seed, Some(0.5), COMET).is_empty(), "Comet has rays of its own and not these");
        // The long rays of Starfall and Eureka (the video's rows of dashes reach 25 points or so) and the short ones of Ultrathink.
        for k in 0..130 {
            for flavour in [EUREKA, STARFALL] {
                for ray in dotted_rays(seed, Some(k as f32 * 0.01), flavour) {
                    assert!((LONG_DOTS.0..=LONG_DOTS.1).contains(&ray.dots) && (0.0..=RAY_PEAK).contains(&ray.alpha), "{ray:?}");
                    assert!((LONG_FROM.0..=LONG_FROM.1).contains(&ray.from) && (ray.pitch - RAY_PITCH).abs() < 1e-6, "{ray:?}");
                    let reach = ray.from + ray.pitch * (ray.dots - 1) as f32;
                    assert!((25.5..=35.0).contains(&reach), "{ray:?}: the last dot stands {reach} points out");
                }
            }
            for ray in dotted_rays(seed, Some(k as f32 * 0.01), ULTRATHINK) {
                assert!((RAY_DOTS.0..=RAY_DOTS.1).contains(&ray.dots) && (RAY_FROM.0..=RAY_FROM.1).contains(&ray.from), "{ray:?}");
            }
        }
    }
}

#[test]
fn the_strokes_of_an_asterisk_are_three_and_one_is_upright_a_plus_has_two_a_cross_two_on_the_diagonals_and_a_dot_none() {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let star = strokes(Glyph::Asterisk, 5.0, 0.0);
    assert_eq!(star.len(), 3);
    assert!(star.iter().any(|(from, to)| near(from.0, 0.0) && near(to.0, 0.0) && near((to.1 - from.1).abs(), 5.0)), "one arm is upright: {star:?}");
    for (from, to) in &star {
        assert!(near((to.0 - from.0).hypot(to.1 - from.1), 5.0), "each stroke is `size` long, tip to tip: {from:?} {to:?}");
    }
    let plus = strokes(Glyph::Plus, 4.0, 0.0);
    assert_eq!(plus.len(), 2);
    assert!(plus.iter().any(|(from, to)| near(from.1, 0.0) && near(to.1, 0.0)) && plus.iter().any(|(from, to)| near(from.0, 0.0) && near(to.0, 0.0)));
    let cross = strokes(Glyph::Cross, 4.0, 0.0);
    assert_eq!(cross.len(), 2);
    assert!(cross.iter().all(|(from, to)| near((to.0 - from.0).abs(), (to.1 - from.1).abs())), "a cross is on the diagonals: {cross:?}");
    assert!(strokes(Glyph::Dot, 4.0, 0.0).is_empty());
}

#[test]
fn comets_eight_dotted_rays_come_in_over_the_first_second_as_the_videos_do_and_are_gone_by_two_and_a_third() {
    // MENDED for build86 (e7): the first pass tied the rays to the breath of the glow (peaks at 0.3125 s and 1.5625 s, `1 + 0.1 sin(TAU 0.8 t)`), and the video's
    // window of Comet (15.65 s, counted by the one detector at ten frames a second) has its dots at none until 0.3 s, 1 at 0.5 s, 4 at 0.6 s, 7 to 9 at 1.0 s,
    // 9 at 1.1 and 1.2 s, 4 from 1.5 to 1.8 s, 2 at 1.9 and 2.0 s and none from 2.3 s: a single hump of its own. The rays are that hump, as a share of its most.
    for (t, share) in [(0.0, 0.0), (0.3, 0.0), (0.5, 0.20), (0.6, 0.44), (0.7, 0.67), (1.0, 0.78), (1.15, 1.0), (1.25, 1.0), (1.5, 0.44), (1.85, 0.44), (2.0, 0.22), (2.3, 0.0), (5.0, 0.0), (3_600.0, 0.0)] {
        assert!((comet_strength(t) - share).abs() < 0.04, "{} at {t} s, the video's count is {share} of its most", comet_strength(t));
    }
    let mut last = 0.0;
    for k in 0..=60 {
        let t = 0.3 + k as f32 * 0.01;
        let now = comet_strength(t);
        assert!((0.0..=1.0).contains(&now) && (now - last).abs() < 0.07, "the hump is smooth: {last} to {now} at {t} s");
        last = now;
    }
    for seed in SEEDS {
        let (peak, quiet) = (comet_dots(seed, 1.2), comet_dots(seed, 0.1));
        assert_eq!(peak.len(), COMET_RAYS);
        assert!(peak.iter().all(|ray| ray.dots == COMET_DOTS && (ray.from - COMET_FROM).abs() < 1e-4));
        let (top, rest) = (peak.iter().map(|ray| ray.alpha).fold(0.0, f32::max), quiet.iter().map(|ray| ray.alpha).fold(0.0, f32::max));
        // MENDED for build73 (t1, second look): the video's Comet rays are below the detector's threshold (it counts 2 to 4 round the handle, ours counted 10 to 12
        // at the first crest), so the peak is 0.28 and not 0.5; build86 (e7) lifts it to 0.37, where the detector counts the video's nine at the top of the hump and
        // four on its long tail (at 0.32 it counted five at 1.0 s and one at 1.5 s, at 0.42 nine and seven: a dot of a ray is a point wide and the detector wants a contrast of nine).
        assert!(top > 0.2 && top <= COMET_PEAK + 1e-4, "seed {seed}: the rays reach {top} at the top of the hump");
        assert!(rest <= COMET_REST + 1e-4 && rest > 0.0, "seed {seed}: the rays are {rest} before it");
        let mut angles: Vec<f32> = peak.iter().map(|ray| ray.angle.rem_euclid(std::f32::consts::TAU)).collect();
        angles.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in angles.windows(2) {
            assert!((pair[1] - pair[0] - std::f32::consts::FRAC_PI_4).abs() < 0.2, "the eight stand about 45 degrees apart: {angles:?}");
        }
    }
}

#[test]
fn the_specks_of_a_landing_are_tiny_dots_that_come_in_a_twentieth_of_a_second_and_go_in_half_of_one() {
    // measure2.tsv: the detector finds as many dots as icons in Ultrathink's window, nine in ten in Starfall's and all but all in Eureka's. A speck is
    // `DOT` (1.2) points wide, 14 to 26 points from the middle of the handle, lives 0.35 to 0.55 s, never more than `SPECK_MOST` at once and only after a landing.
    for seed in SEEDS {
        for flavour in [ULTRATHINK, COMET, STARFALL, EUREKA] {
            let mut most = 0;
            for k in 0..220 {
                let t = k as f32 * 0.01;
                let list = specks_all(seed, t, true, flavour);
                most = most.max(list.len());
                assert!(list.len() <= SPECK_MOST, "seed {seed} at {t} s: {} specks", list.len());
                for one in &list {
                    // MENDED for build86 (e7): a speck is born cream (the video's are white-hot for a moment) and settles in `WARM` seconds.
                    assert!(one.glyph == Glyph::Dot && (one.size - DOT).abs() < 1e-6 && (0.0..=1.0).contains(&one.warm) && (0.0..=1.0).contains(&one.alpha), "{one:?}");
                    let far = one.dx.hypot(one.dy);
                    assert!((FIRST_R.0 - 0.01..=FIRST_R.1 + DRIFT.1 * SPECK_LIFE.1 + 0.01).contains(&far), "{one:?} is {far} points from the handle");
                }
                assert!(specks(seed, t, false, flavour).is_empty(), "no landing, no specks");
            }
            assert!(most >= 1, "seed {seed}: {flavour:?} has specks at some moment");
            assert!(specks(seed, -0.1, true, flavour).is_empty() && specks(seed, 3.0, true, flavour).is_empty(), "none before the landing and none after the second and a half");
        }
        // MENDED for build86 (e7): the detector's dots of Ultrathink's window are 0.5 at 0.1 s, 3 at 0.2, 6.8 at 0.3, 9 at 0.5 and 1 at 1.0, so the specks stand
        // from 0.14 s, one each 0.0125 s (thirteen alive at 0.3 s and twenty or twenty-one at 0.5 s: most are too faint for the detector, which counts the
        // brighter half) and are gone by 0.95 s; Comet's window has one or two at a time from 0.15 s (its nine at 1.0 s are the rays').
        // The counts are `tools/mirror_sparkles.py`'s, the same hash in Python, with one either way for the rounding of a number at the edge of a life.
        for (t, least, most) in [(0.1_f32, 0, 0), (0.3, 12, 14), (0.5, 19, 22), (0.9, 0, 2)] {
            let n = specks(seed, t, true, ULTRATHINK).len();
            assert!((least..=most).contains(&n), "seed {seed}: Ultrathink has {n} specks at {t} s");
        }
        assert!(specks(seed, 0.1, true, COMET).is_empty() && (1..=3).contains(&specks(seed, 1.0, true, COMET).len()), "seed {seed}: Comet's specks come one at a time");
    }
}
