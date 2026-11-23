//! The setting `diff_colours` (`theme/diff_colours.rs`) over every look, solid and Glass: `standard` is the look as it always was and asks nothing new of anyone, `colour_blind` is a pair that
//! stays two colours for a person who does not see red or green (told by the way such an eye mixes colours, not by a number that is written down), and `high_contrast` reads as far from
//! what is behind it as it says. None of the three moves anything of the theme but the colours of a change.

use super::*;
use crate::config::DiffColours;

/// Every look the window can wear: each scheme, solid and as Glass.
fn looks() -> Vec<(String, Theme)> {
    schemes::all()
        .iter()
        .flat_map(|scheme| {
            let solid = Theme::from_scheme(scheme);
            [(scheme.name.to_string(), solid), (format!("{} (glass)", scheme.name), solid.glassy())]
        })
        .collect()
}

/// A colour as an eye that has lost one of the three kinds of cone sees it (Machado, Oliveira and Fernandes, 2009, the whole of the loss), as red, green and blue from 0 to 1.
fn seen_without(matrix: [[f32; 3]; 3], colour: Hsla) -> [f32; 3] {
    let rgb = colour.to_rgb();
    let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let back = |part: f32| {
        let part = part.clamp(0.0, 1.0);
        if part <= 0.003_130_8 { part * 12.92 } else { 1.055 * part.powf(1.0 / 2.4) - 0.055 }
    };
    let linear = [line(rgb.r), line(rgb.g), line(rgb.b)];
    matrix.map(|row| back(row[0] * linear[0] + row[1] * linear[1] + row[2] * linear[2]))
}

const NO_GREEN: [[f32; 3]; 3] = [[0.367_322, 0.860_646, -0.227_968], [0.280_085, 0.672_501, 0.047_413], [-0.011_820, 0.042_940, 0.968_881]];
const NO_RED: [[f32; 3]; 3] = [[0.152_286, 1.052_583, -0.204_868], [0.114_503, 0.786_281, 0.099_216], [-0.003_882, -0.048_116, 1.051_998]];

/// How far apart two colours look to the eye that has lost green, and to the one that has lost red: the nearer of the two, as the distance between them in red, green and blue.
fn told_apart(one: Hsla, other: Hsla) -> f32 {
    [NO_GREEN, NO_RED]
        .into_iter()
        .map(|matrix| {
            let (a, b) = (seen_without(matrix, one), seen_without(matrix, other));
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

/// What is wrong with the way an ink reads, if anything: on some surface that a change stands on it reads less than is asked of it there (`diff_colours::asked`), and it is not at the end of the scale that the
/// surfaces are far from, which no ink can be read on better than (as `text_contrast_tests` has it).
fn reads_less_than_asked(theme: &Theme, ink: Hsla, least: f32) -> Option<String> {
    let surfaces = theme.changes_stand_on();
    let end = pole_of(&surfaces.iter().map(|stand| stand.0).collect::<Vec<_>>());
    let short: Vec<f32> = surfaces.iter().filter(|stand| contrast(ink, stand.0) < diff_colours::asked(least, **stand) - 0.01).map(|stand| contrast(ink, stand.0)).collect();
    let lowest = short.iter().copied().fold(f32::MAX, f32::min);
    (!short.is_empty() && contrast(ink, end) > 1.05).then(|| format!("ink reads {lowest:.2} to 1 on {} surfaces where more is asked, and is not at the end of the scale", short.len()))
}

#[test]
fn standard_is_the_look_as_it_was_and_every_place_that_draws_a_change_gets_what_it_always_had() {
    for (name, theme) in looks() {
        let standard = theme.with_diff_colours(DiffColours::Standard);
        assert_eq!(standard, theme, "{name}: the look is as it was");
        assert_eq!((standard.diff_add(), standard.diff_del()), (theme.ok, theme.danger), "{name}: the marks of a state, as they were drawn");
        for share in [0.13, 0.16, 0.24] {
            assert_eq!(standard.diff_wash(share), share, "{name}: a fill holds the share it always held");
        }
        // The way back from another choice is the look itself too.
        assert_eq!(theme.with_diff_colours(DiffColours::ColourBlind).with_diff_colours(DiffColours::Standard), theme, "{name}");
    }
}

#[test]
fn colour_blind_is_a_pair_that_an_eye_without_green_or_without_red_still_tells_apart_and_reads_on_every_surface() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let blind = theme.with_diff_colours(DiffColours::ColourBlind);
        let (add, del) = (blind.diff_add(), blind.diff_del());
        let (was, now) = (told_apart(theme.ok, theme.danger), told_apart(add, del));
        if now <= was {
            wrong.push(format!("{name}: the added and the removed are {now} apart to such an eye, no further than green and red are ({was})"));
        }
        for (ink, which) in [(add, "added"), (del, "removed")] {
            if let Some(line) = reads_less_than_asked(&blind, ink, diff_colours::BLIND_LEAST) {
                wrong.push(format!("{name}: the {which} {line}"));
            }
        }
        if blind.diff_wash(0.16) != 0.16 {
            wrong.push(format!("{name}: the fills are not what they were: the pair is the whole of it"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn high_contrast_reads_as_far_as_it_says_and_a_heavier_fill_never_takes_the_words_of_the_line_under_what_they_read() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let high = theme.with_diff_colours(DiffColours::HighContrast);
        let (add, del) = (high.diff_add(), high.diff_del());
        let surfaces = high.changes_stand_on();
        for (ink, which) in [(add, "added"), (del, "removed")] {
            if let Some(line) = reads_less_than_asked(&high, ink, diff_colours::HIGH_LEAST) {
                wrong.push(format!("{name}: the {which} {line}"));
            }
        }
        if add == del {
            wrong.push(format!("{name}: the added and the removed are one colour"));
        }
        let wash = high.diff_wash(0.16) / 0.16;
        if !(1.0 - 1e-4..=diff_colours::HIGH_WASH + 1e-4).contains(&wash) {
            wrong.push(format!("{name}: the fill is not as heavy as it was, or heavier up to the most it may be: {wash}"));
        }
        if wash > 1.0 + 1e-4 {
            for stand in &surfaces {
                for ink in [add, del] {
                    let (reads, least) = (contrast(high.text, mix(stand.0, ink, high.diff_wash(0.16))), diff_colours::asked(7.0, *stand));
                    if reads < least - 0.01 {
                        wrong.push(format!("{name}: the words read {reads:.2} to 1 on the heavier fill, where {least} is asked"));
                    }
                }
            }
        }
        if high.diff_wash(0.24) > 0.6 + 1e-6 {
            wrong.push(format!("{name}: a fill is more than three fifths of its colour"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_choice_moves_nothing_of_the_theme_but_the_colours_of_a_change() {
    for (name, theme) in looks() {
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            let moved = theme.with_diff_colours(choice);
            assert!(moved.diff.is_some(), "{name}: {choice:?} has colours of its own");
            assert_eq!(Theme { diff: None, ..moved }, theme, "{name}: {choice:?} moves nothing else");
        }
    }
}

#[test]
fn the_colours_of_added_and_removed_code_in_a_block_follow_the_choice_too() {
    use crate::highlight::palette_on;
    for (name, theme) in looks() {
        let ground = theme.card;
        let standard = palette_on(&theme, ground);
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            let moved = palette_on(&theme.with_diff_colours(choice), ground);
            assert_ne!(moved.added, standard.added, "{name}: {choice:?}: the added line of a block has the colour of the choice");
            assert_ne!(moved.removed, standard.removed, "{name}: {choice:?}: so has the removed one");
            assert_eq!((moved.keyword, moved.string, moved.number), (standard.keyword, standard.string, standard.number), "{name}: and the rest of the block is as it was");
        }
    }
}

#[test]
fn a_pair_that_a_look_is_given_again_is_the_one_it_was_given_and_a_theme_holds_it_by_a_reference() {
    for (name, theme) in looks() {
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            let (first, again) = (theme.with_diff_colours(choice).diff.expect("colours of its own"), theme.with_diff_colours(choice).diff.expect("colours of its own"));
            assert!(std::ptr::eq(first, again), "{name}: {choice:?}: a pair that is the same is kept once, and every copy of the theme holds that one");
        }
    }
}
