//! The setting `diff_colours` (`theme/diff_colours.rs`) over every look, solid and Glass: `standard` is the look as it always was and asks nothing new of anyone, `colour_blind` is a pair that
//! stays two colours for a person who does not see red or green (told by the way such an eye mixes colours, not by a number that is written down), and `high_contrast` reads as far from
//! what is behind it as it says. None of the three moves anything of the theme but the colours of a change.

use super::diff_colours::{APART, DiffInks, Kept, MOST_KEPT, lab_apart};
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

/// Whether the choice gives the look a pair of its own: the blue and the orange always, the high-contrast pair unless no ink on the look tells the added from the removed (`high_pair`: a look of the
/// middle, or a Glass one that is read over a light desktop and a dark one, has none), and such a look keeps the marks it has.
fn makes_a_pair(theme: &Theme, choice: DiffColours) -> bool {
    choice != DiffColours::HighContrast || theme.high_pair(&theme.changes_stand_on()).is_some()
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
            // Mended to the new fact (b4905): a look on which no two inks read apart at the least that words are asked keeps the marks it has (it was given a pair that was one colour), so the choice
            // has colours of its own for every look but those.
            assert_eq!(moved.diff.is_some(), makes_a_pair(&theme, choice), "{name}: {choice:?} has colours of its own unless the look has no two that tell apart");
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
            // Mended to the new fact (b4905): a look that keeps its own marks (see `makes_a_pair`) keeps the colours of its blocks too.
            if makes_a_pair(&theme, choice) {
                assert_ne!(moved.added, standard.added, "{name}: {choice:?}: the added line of a block has the colour of the choice");
                assert_ne!(moved.removed, standard.removed, "{name}: {choice:?}: so has the removed one");
            } else {
                assert_eq!((moved.added, moved.removed), (standard.added, standard.removed), "{name}: {choice:?}: a look with no pair of its own leaves the colours of its blocks as they were");
            }
            assert_eq!((moved.keyword, moved.string, moved.number), (standard.keyword, standard.string, standard.number), "{name}: and the rest of the block is as it was");
        }
    }
}

#[test]
fn a_pair_that_a_look_is_given_again_is_the_one_it_was_given_and_a_theme_holds_it_by_a_reference() {
    for (name, theme) in looks() {
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            // Mended to the new fact (b4905): a look with no pair of its own (see `makes_a_pair`) is given none, twice.
            match (theme.with_diff_colours(choice).diff, theme.with_diff_colours(choice).diff) {
                (Some(first), Some(again)) => assert!(std::ptr::eq(first, again), "{name}: {choice:?}: a pair that is the same is kept once, and every copy of the theme holds that one"),
                (None, None) => assert!(!makes_a_pair(&theme, choice), "{name}: {choice:?}: no pair for a look that has one"),
                other => panic!("{name}: {choice:?}: asked twice, the look is given {other:?}"),
            }
        }
    }
}

#[test]
fn only_so_many_pairs_are_kept_and_a_pair_that_is_asked_for_again_is_the_one_that_was_kept() {
    let pair = |at: u32| DiffInks { add: rgb(0x100000 + at).into(), del: rgb(0x0000ff).into(), wash: 1.0 };
    let mut kept = Kept::new(3);
    let first = kept.pair(pair(1)).expect("room for the first");
    kept.pair(pair(2)).expect("room for the second");
    kept.pair(pair(3)).expect("room for the third");
    assert!(kept.pair(pair(4)).is_none(), "the fourth is none of the kept and there is no room: the look is left with the marks of a state, and nothing is leaked");
    assert!(std::ptr::eq(kept.pair(pair(1)).expect("kept already"), first), "a pair that is asked for again is the one that was kept, whatever else has been refused since");
    assert_eq!(kept.pairs.len(), 3, "a refusal keeps nothing");
}

#[test]
fn the_pairs_of_the_program_are_kept_up_to_a_bound_that_every_look_that_ships_stays_far_under() {
    // The most that the looks themselves ask: each look (solid and Glass, which `looks` has) in the two choices that make a pair. A test program has the pairs of many tests in it, and none of
    // them may be refused for the bound: when the looks come near half of it, the bound is raised.
    let asked = looks().len() * 2;
    assert!(asked < MOST_KEPT / 2, "{} looks make up to {asked} pairs: the bound of {MOST_KEPT} is no longer far over them", looks().len());
}

#[test]
fn a_look_that_ships_has_two_marks_that_tell_apart_at_high_contrast_or_keeps_the_marks_it_has() {
    let mut keeping = Vec::new();
    for (name, theme) in looks() {
        let high = theme.with_diff_colours(DiffColours::HighContrast);
        match high.diff {
            Some(inks) => assert!(lab_apart(inks.add, inks.del) >= APART, "{name}: the added and the removed are one colour to an eye"),
            None => {
                assert_eq!((high.diff_add(), high.diff_del()), (theme.ok, theme.danger), "{name}: a look with no pair has the marks it has");
                keeping.push(name);
            }
        }
    }
    eprintln!("{} of {} looks that ship keep their own marks at high contrast: {}", keeping.len(), looks().len(), keeping.join(", "));
}

/// A small dice that throws the same numbers every run, so that the looks of chance are the same ones every time.
struct Dice(u64);

impl Dice {
    fn byte(&mut self) -> u8 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u8
    }
}

/// A look with a ground and a text drawn at random: a look that a person wrote by hand or brought from another terminal can have any colours at all, the middle of the scale included.
fn a_look_of_chance(dice: &mut Dice) -> Theme {
    let mut colour = || Rgb { r: dice.byte(), g: dice.byte(), b: dice.byte() };
    let (bg, fg) = (colour(), colour());
    let mut scheme = *schemes::default_for(Appearance::Light);
    scheme.term.bg = bg;
    scheme.term.fg = fg;
    scheme.family = if (u32::from(bg.r) * 299 + u32::from(bg.g) * 587 + u32::from(bg.b) * 114) / 1000 < 128 { Appearance::Dark } else { Appearance::Light };
    scheme.chrome = Chrome::Derived { accent: Rgb { r: 128, g: 128, b: 128 } };
    Theme::from_scheme(&scheme)
}

#[test]
fn high_contrast_keeps_the_added_and_the_removed_two_colours_on_a_look_of_any_ground_or_leaves_the_look_its_own_marks() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let (mut crowded, mut asked_less, mut left_alone, mut blind_crowded) = (0, 0, 0, 0);
    let mut wrong = Vec::new();
    for at in 0..600 {
        let theme = a_look_of_chance(&mut dice);
        let surfaces = theme.changes_stand_on();
        // What it came to when the pair was only ever taken at `HIGH_LEAST`: on a look of the middle, where nothing but the end of the scale reads so on every surface, both marks at that end.
        let at_seven = theme.high_marks(&surfaces, diff_colours::HIGH_LEAST);
        let was_one_colour = lab_apart(at_seven.0, at_seven.1) < APART;
        crowded += usize::from(was_one_colour);
        // The pair itself, which is what the choice makes: a pair that goes through the theme is kept for as long as the program runs, and six hundred of them are no business of a test (the bound of
        // the kept ones is the looks that ship, and a test program has the pairs of every test in it), so only the first few take that way, below.
        let pair = theme.high_pair(&surfaces);
        match pair {
            Some((add, del)) => {
                let apart = lab_apart(add, del);
                if apart < APART {
                    wrong.push(format!("look {at}: the added and the removed are {apart:.1} apart, one colour to an eye"));
                }
                asked_less += usize::from(was_one_colour);
            }
            None => {
                left_alone += 1;
                if !was_one_colour {
                    wrong.push(format!("look {at}: the marks of the look are left as they were, though the pair at 7 to 1 was two colours"));
                }
            }
        }
        if at < 12 {
            let high = theme.with_diff_colours(DiffColours::HighContrast);
            match (high.diff, pair) {
                (Some(inks), Some((add, del))) => assert_eq!((inks.add, inks.del), (add, del), "look {at}: the theme has the pair that was worked out"),
                (None, None) => assert_eq!((high.diff_add(), high.diff_del()), (theme.ok, theme.danger), "look {at}: a look left alone has not its own marks"),
                other => panic!("look {at}: the theme and the pair disagree: {:?} and {pair:?}", other.0.map(|inks| (inks.add, inks.del))),
            }
            let blind = theme.with_diff_colours(DiffColours::ColourBlind);
            blind_crowded += usize::from(lab_apart(blind.diff_add(), blind.diff_del()) < APART);
        }
    }
    eprintln!("600 looks of chance: {crowded} were one colour at 7 to 1, {asked_less} are two colours when asked less, {left_alone} keep their own marks; of the first 12, colour_blind is one colour on {blind_crowded}");
    assert!(crowded > 20, "the dice made {crowded} looks that the old way crowded into one colour: too few to say that the test sees the fault");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A look with the ground and the text that a person typed into the sheet of the scheme editor, in the family it said.
fn a_look_of(bg: Rgb, fg: Rgb, family: Appearance) -> Theme {
    let mut scheme = *schemes::default_for(family);
    scheme.term.bg = bg;
    scheme.term.fg = fg;
    scheme.chrome = Chrome::Derived { accent: Rgb { r: 0x8f, g: 0xbf, b: 0xff } };
    Theme::from_scheme(&scheme)
}

/// How far to the red (positive) or the green (negative) a colour lies, in CIELAB's a*.
fn redness(colour: Hsla) -> f32 {
    let (_, chroma, hue) = diff_colours::lch_of(colour);
    chroma * hue.to_radians().cos()
}

#[test]
fn on_a_ground_of_the_middle_the_rows_of_a_patch_are_a_green_and_a_red_though_the_marks_are_neither() {
    // A middle grey with a dark text, as a person can type it: no ink reads 4.5 to 1 on every surface of it but the end of the scale, so on some of these grounds both marks come to the same white
    // (or black) and have no hue left. The rows of a patch are what is asked of every one of them, and the sweep must have such a ground in it, or it does not see the fault.
    let mut without_hue = 0;
    for family in [Appearance::Dark, Appearance::Light] {
        for grey in [0x78u8, 0x80, 0x88] {
            let theme = a_look_of(Rgb { r: grey, g: grey, b: grey }, Rgb { r: 0x10, g: 0x10, b: 0x10 }, family);
            let (add, del) = (theme.diff_add(), theme.diff_del());
            without_hue += usize::from(diff_colours::lch_of(add).1 < 4.0 && diff_colours::lch_of(del).1 < 4.0);
            let ground = to_hsla(theme.term.bg);
            let (added, removed) = (theme.diff_fill(ground, true, 0.12), theme.diff_fill(ground, false, 0.12));
            assert!(lab_apart(added, removed) > 6.0, "{family:?} on #{grey:02x}{grey:02x}{grey:02x}: the row that was added and the row that was taken away are two colours, {:.1} apart", lab_apart(added, removed));
            assert!(
                redness(removed) > redness(ground) && redness(added) < redness(ground),
                "{family:?} on #{grey:02x}{grey:02x}{grey:02x}: the removed row leans to the red and the added one to the green"
            );
        }
    }
    assert!(without_hue > 0, "no ground of the sweep has marks without a hue: the test does not see the fault");
}

#[test]
fn where_the_marks_have_a_hue_the_fill_is_made_of_them_as_it_was() {
    // A look that the catalogue has (the marks are lifted a little to read, and are still a green and a red): the fill is the mark's own colour in a dark look, and nothing of the middle is used.
    let theme = Theme::from_scheme(schemes::default_for(Appearance::Dark));
    assert_eq!((theme.diff_tint(true), theme.diff_tint(false)), (theme.diff_add(), theme.diff_del()));
}
