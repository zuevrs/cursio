//! The ink of an icon button of the window's frame at rest (`Theme::chrome_rest`; build128, b674): in every scheme, as it is and as the glass,
//! it reads at least 3 to 1 on the bar's ground, on the head of a pane and on the list of tabs at the side, it is the quiet ink at 70 per cent of
//! its alpha, or the least that reaches 3 to 1 where 70 per cent does not, and it is never more than the quiet ink whole (what a hover brings back).

use super::*;
use crate::design::{self, Tone};

/// Every look there is: each scheme as it is and in a window that is see-through.
fn looks() -> Vec<(String, Theme)> {
    schemes::all()
        .iter()
        .flat_map(|scheme| {
            let theme = Theme::from_scheme(scheme);
            [(scheme.name.to_string(), theme), (format!("{} (glass)", scheme.name), theme.glassy())]
        })
        .collect()
}

/// The three places a button of the frame stands on, each as the solid colours it comes to: the bar (the window's own tone: a look that is
/// not the glass has no fill of the bar's, so nothing is laid on it; on the glass the strip at the top is), the head of a pane (its card laid
/// on the window and on the terminal's colour) and the list of tabs at the side. A look that is see-through takes each over the two worst
/// desktops, a white one and a black one.
fn grounds(theme: &Theme) -> [(&'static str, Vec<Hsla>); 3] {
    let window = Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) };
    let terminal = to_hsla(theme.term.bg);
    if theme.glass {
        let both = |colour: Hsla| [white(), black()].map(|desktop| over(colour, desktop)).to_vec();
        let on_window = |colour: Hsla| [white(), black()].map(|desktop| over(colour, over(theme.ground, desktop))).to_vec();
        return [
            ("the bar", [both(theme.bar), both(theme.ground)].concat()),
            ("the head", [both(theme.card), on_window(theme.card)].concat()),
            ("the sidebar", both(theme.glass_fills.side)),
        ];
    }
    [
        ("the bar", vec![window]),
        ("the head", vec![over(theme.card, window), over(theme.card, terminal)]),
        ("the sidebar", vec![theme.sidebar]),
    ]
}

/// How far the picture reads on the faintest of the grounds.
fn reads(ink: Hsla, on: &[Hsla]) -> f32 {
    on.iter().map(|ground| contrast(over(ink, *ground), *ground)).fold(f32::MAX, f32::min)
}

/// Whether the 3 to 1 asked the whole quiet ink of this look (the picture at rest is as strong as the one that is pointed at).
fn floor_decides(theme: &Theme) -> bool {
    theme.chrome_rest.a >= theme.text_dim.a - 1e-6
}

/// The looks that are not the Glass where the 3 to 1 needed more than 70 per cent of the quiet ink, and so the picture at rest is not 70 per cent of it. A look
/// that joins or leaves this list changes what its buttons look like at rest: say so over the line. MENDED TO THE NEW FACT (b2898, the owner's A1024, W1): "One Light (glass)" left it,
/// and the Glass looks are not listed any more. On the Glass the quiet ink is held to a mark's 3 to 1 over the worst two desktops and no more (`QUIET_WORST_LEAST`), which is the very floor that the picture at rest is held
/// to on the frame's grounds, so there 70 per cent of the quiet ink reads under it in nearly every look and the picture is the least that reads it: that is the rule of the Glass now and not a fact of a look. A Glass look is held to
/// the rule below (never fewer than 70 per cent, never more than it takes) and to being fainter than the quiet ink where the quiet ink has room (`Theme::glassy_held` makes it so).
const FLOOR_RAISES: &[&str] = &[];

/// The looks where the 3 to 1 needed ALL of the quiet ink: the picture at rest is the picture that is pointed at.
const FLOOR_EQUALS_FULL: &[&str] = &[];

#[test]
fn the_picture_at_rest_reads_3_to_1_on_the_bar_the_head_and_the_sidebar_in_every_scheme_solid_and_glass() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        for (place, on) in grounds(&theme) {
            let seen = reads(theme.chrome_rest, &on);
            if seen < CHROME_REST_LEAST {
                wrong.push(format!("{name}: {place} reads {seen:.2} to 1"));
            }
        }
    }
    assert!(wrong.is_empty(), "the picture of a button of the frame at rest is under 3 to 1:\n{}", wrong.join("\n"));
}

#[test]
fn the_picture_at_rest_is_the_quiet_ink_in_a_fainter_alpha_and_never_a_stronger_one() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let (rest, full) = (theme.chrome_rest, theme.text_dim);
        if (rest.h, rest.s, rest.l) != (full.h, full.s, full.l) {
            wrong.push(format!("{name}: the colour of the picture at rest is not the quiet ink's"));
        }
        if rest.a > full.a + 1e-6 {
            wrong.push(format!("{name}: the picture at rest has {:.2} of its ink, more than the quiet ink's {:.2}", rest.a, full.a));
        }
        for (place, on) in grounds(&theme) {
            let (before, after) = (reads(full, &on), reads(rest, &on));
            if after > before + 1e-4 {
                wrong.push(format!("{name}: {place} reads {after:.2} at rest and only {before:.2} pointed at"));
            }
            if !floor_decides(&theme) && after >= before - 1e-4 {
                wrong.push(format!("{name}: {place} reads {after:.2} at rest and {before:.2} pointed at: nothing is fainter"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_picture_at_rest_is_70_per_cent_of_the_quiet_ink_or_the_least_that_reads_3_to_1() {
    let mut wrong = Vec::new();
    let (mut raised, mut equal) = (Vec::new(), Vec::new());
    for (name, theme) in looks() {
        // A LIGHT look's picture is lifted further (the Light look pack, `light_inks::rest_of`): what it is and that it never is more than the quiet ink are read in `light_inks_tests`, which also keeps its 70 per cent.
        if theme.appearance == Appearance::Light {
            continue;
        }
        let (rest, full) = (theme.chrome_rest, theme.text_dim);
        let seventy = full.a * CHROME_REST_SHARE;
        if (rest.a - seventy).abs() < 1e-5 {
            continue;
        }
        if rest.a < seventy {
            wrong.push(format!("{name}: {:.3} of the ink is less than the 70 per cent, {seventy:.3}", rest.a));
            continue;
        }
        if !theme.glass {
            if floor_decides(&theme) {
                equal.push(name.clone());
            } else {
                raised.push(name.clone());
            }
        }
        // No more than it takes: one step less (the step of `firm`, 0.02) would be under 3 to 1 on some ground.
        let one_less = Hsla { a: rest.a - 0.02, ..rest };
        if grounds(&theme).iter().all(|(_, on)| reads(one_less, on) >= CHROME_REST_LEAST) && rest.a - 0.02 >= seventy {
            wrong.push(format!("{name}: {:.2} of the ink is more than the 3 to 1 takes", rest.a));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(raised, FLOOR_RAISES, "the looks where the 3 to 1 raised the picture above 70 per cent of the quiet ink changed");
    assert_eq!(equal, FLOOR_EQUALS_FULL, "the looks where the 3 to 1 needs the whole quiet ink changed");
}

#[test]
fn a_look_that_is_not_the_glass_wears_the_same_rest_ink_from_its_surfaces_alone() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(theme.chrome_rest, theme.rest_of(theme.text_dim), "{}", scheme.name);
        assert!(theme.chrome_rest.a > 0.0 && theme.chrome_rest.a <= 1.0, "{}", scheme.name);
    }
}
