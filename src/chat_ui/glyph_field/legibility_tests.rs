//! The legibility table of the glyph field: in every scheme, over twenty seeds and twelve instants of the show (the calm rings at their brightest and, at
//! every third instant, the rings of four clicks as well), the strongest ink the field ever puts under the Thread's words (the neutral layer at the top of its
//! breath, and the most lit cell) leaves them what the look asks of them, and under the plain look nothing that the field draws has a hue. The greeting and the
//! field's text are all the text's colours (`text`, `text_dim`, `text_faint`) over the pane, so the table asks it of the
//! words by colour and of the whole pane: the place of the room's words changes with the window, the ink under them cannot be stronger than the field's strongest.
//! Since design63 the letters stand on the room's ground (the lift of `surface`; the glow behind the composer that it had for a day is out, the owner's A998b, so the
//! words that stood nearest the composer stand under the lift alone), and the table lays the most of it that the words ever stand under beneath the strongest ink:
//! `Inks::under_words`, which the tests of `surface` hold the plan to. The bar is the one it was: the same contrast of the same words, over a ground with less in it.

use super::engine::{BREATH, Cell, Field, Moment, Ring, Wake, grid, seconds_of, static_of};
use super::paint::{Inks, ink};
use crate::chat_ui::pane;
use crate::theme::{FAINT_LEAST, Theme, contrast, over, schemes};
use gpui_kit::Hsla;

const SIZE: (f32, f32) = (1024.0, 700.0);
const SEEDS: u64 = 20;
const INSTANTS: u32 = 12;

/// The ratios of the neutral alpha's faintest to its strongest that the schemes have (a dark look 0.6, a light one 0.67): the cell that is the strongest for a
/// ratio is kept for each of these, and a scheme is asked with the ratio of its own ink.
const RATIOS: [f32; 11] = [0.50, 0.53, 0.56, 0.59, 0.62, 0.65, 0.68, 0.71, 0.74, 0.77, 0.80];

/// What a cell of a frame is, as far as its ink goes.
#[derive(Clone, Copy, Default)]
struct Seen {
    weight: f32,
    gain: f32,
    presence: f32,
}

/// The strongest neutral cell of a frame for each of `RATIOS`, and the most lit cell (its light, and the cell).
struct Frame {
    strongest: [Seen; RATIOS.len()],
    lit: Option<(f32, Seen)>,
}

fn frame(seed: u64, statics: &[super::engine::Static], tick: u32, wake: &Wake) -> Frame {
    let (cols, rows) = grid(SIZE.0, SIZE.1);
    let field = Field::new(seed, Moment { tick, lit: 1.0 }, SIZE).with_wake(wake);
    let mut best = [(0.0f32, Seen::default()); RATIOS.len()];
    let mut lit: Option<(f32, Seen)> = None;
    for row in 0..rows {
        field.row(row, &statics[(row * cols) as usize..((row + 1) * cols) as usize], |_, cell: Cell| {
            assert!(cell.gain <= 1.0 + BREATH + 1e-4 && cell.gain > 0.0, "seed {seed} tick {tick}: a gain of {}", cell.gain);
            assert!((0.0..=1.0).contains(&cell.presence) && (0.0..=1.0).contains(&cell.weight) && (0.0..=1.0).contains(&cell.fresh));
            let seen = Seen { weight: cell.weight, gain: cell.gain, presence: cell.presence };
            for (slot, ratio) in RATIOS.iter().enumerate() {
                let alpha = cell.gain * cell.presence * (ratio + (1.0 - ratio) * cell.weight);
                if alpha > best[slot].0 {
                    best[slot] = (alpha, seen);
                }
            }
            if cell.light > 0.0 && lit.is_none_or(|(light, _)| cell.light > light) {
                lit = Some((cell.light, seen));
            }
        });
    }
    Frame { strongest: best.map(|(_, seen)| seen), lit }
}

/// The frames of the show: twenty seeds, twelve instants a little over eight seconds apart (which walk the nine seconds of the breath and the thirteen and
/// seventeen of the waves through all their phases), a wake of four clicks at every third.
fn frames() -> Vec<Frame> {
    let (cols, rows) = grid(SIZE.0, SIZE.1);
    let mut out = Vec::new();
    for seed in 0..SEEDS {
        let statics: Vec<_> = (0..rows).flat_map(|row| (0..cols).map(move |col| static_of(seed, col, row))).collect();
        for instant in 0..INSTANTS {
            let tick = 40 + 97 * instant + 13 * seed as u32;
            let now = seconds_of(tick);
            let wake = if instant % 3 == 2 {
                let s = seed as f32;
                Wake::new(
                    now + 0.05,
                    &[
                        Ring::click(200.0 + 30.0 * s, 300.0, now - 0.35),
                        Ring::click(700.0, 450.0 - 8.0 * s, now - 0.8),
                        Ring::click(480.0, 250.0, now - 1.3),
                        Ring::click(900.0 - 20.0 * s, 600.0, now - 0.1),
                    ],
                )
            } else {
                Wake::NONE
            };
            out.push(frame(seed, &statics, tick, &wake));
        }
    }
    out
}

fn themes() -> Vec<(String, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
}

#[test]
fn the_strongest_ink_of_the_whole_show_leaves_the_words_what_the_look_asks_of_them_in_every_scheme() {
    let frames = frames();
    assert_eq!(frames.len(), (SEEDS * u64::from(INSTANTS)) as usize);
    // The table must have met the top of the breath and a bright ring, or it measures nothing.
    let most_light = frames.iter().filter_map(|frame| frame.lit.map(|(light, _)| light)).fold(0.0f32, f32::max);
    assert!(most_light > 0.45, "no frame of the show was bright: {most_light}");
    let top_of_breath = frames.iter().flat_map(|frame| frame.strongest.iter()).map(|seen| seen.gain).fold(0.0f32, f32::max);
    assert!(top_of_breath > 1.2, "no cell of the show reached the top of the breath: {top_of_breath}");
    let all = themes();
    assert!(all.len() >= 16, "{} schemes", all.len());
    for (name, theme) in &all {
        let ground = pane(*theme);
        for agent in [None, Some(0xD97757u32)] {
            let inks = Inks::of(theme, agent);
            // The pane as it is at the worst of the words' places: lifted as much as the words ever stand under (the lift's stronger end). The glow is out (A998b), so
            // what the words nearest the composer stood under, a share of it over the lift, is not asked any more; nothing else of the bar is touched.
            let lifted_ground = over(Hsla { a: inks.under_words(), ..inks.neutral }, ground);
            let (mut worst_neutral, mut worst_lit) = (0.0f32, 0.0f32);
            for frame in &frames {
                // The strongest neutral ink of the frame, with the scheme's own ratio: the candidates are asked and the strongest kept.
                let strongest = frame.strongest.iter().map(|seen| ink(&inks, seen.weight, seen.gain, 0.0, seen.presence)).max_by(|a, b| a.a.total_cmp(&b.a)).expect("a frame has candidates");
                worst_neutral = worst_neutral.max(strongest.a);
                let neutral_under = over(strongest, lifted_ground);
                for (what, word) in [("dim", theme.text_dim), ("faint", theme.text_faint)] {
                    let word = Hsla { a: 1.0, ..word };
                    let least = contrast(word, ground).min(FAINT_LEAST);
                    assert!(
                        contrast(word, neutral_under) + 0.01 >= least,
                        "{name} ({agent:?}): the {what} words read {:.2} over the strongest neutral ink of the show, least {least:.2}",
                        contrast(word, neutral_under)
                    );
                }
                if let Some((light, seen)) = frame.lit {
                    let lit = ink(&inks, seen.weight, seen.gain, light, seen.presence);
                    worst_lit = worst_lit.max(lit.a);
                    let text = Hsla { a: 1.0, ..theme.text };
                    let reads = contrast(text, over(lit, lifted_ground));
                    assert!(reads >= 3.0, "{name} ({agent:?}): the text reads {reads:.2} over the most lit cell of the show (light {light:.2})");
                }
                if agent.is_none() {
                    // Plain: the light is a brighter neutral, no hue, whatever the cell.
                    for colour in [Some(strongest), frame.lit.map(|(light, seen)| ink(&inks, seen.weight, seen.gain, light, seen.presence))].into_iter().flatten() {
                        let neutral = inks.neutral;
                        assert!(
                            (colour.h - neutral.h).abs() < 1e-3 && (colour.s - neutral.s).abs() < 1e-3 && (colour.l - neutral.l).abs() < 1e-3,
                            "{name}: a plain cell has a hue: {colour:?} against {neutral:?}"
                        );
                    }
                }
            }
            assert!(worst_neutral > 0.0 && worst_lit > worst_neutral, "{name}: the show has no neutral ink or no brighter light: {worst_neutral} and {worst_lit}");
        }
    }
}
