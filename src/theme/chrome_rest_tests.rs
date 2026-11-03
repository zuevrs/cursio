//! The ink of an icon button of the window's frame at rest (`Theme::chrome_rest`; build128, b674): in every scheme, as it is and as the glass,
//! it reads at least 3 to 1 on the bar's ground, on the head of a pane and on the list of tabs at the side, it is the quiet ink at 70 per cent of
//! its alpha, or the least that reaches 3 to 1 where 70 per cent does not, and it is never more than the quiet ink whole (what a hover brings back).
//! Run it with `-- --nocapture` for the table of the report.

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

/// The looks where the 3 to 1 needed more than 70 per cent of the quiet ink, and so the picture at rest is not 70 per cent of it. A look
/// that joins or leaves this list changes what its buttons look like at rest: say so over the line. One Light as glass: the quiet ink is the
/// whole text colour there, 70 per cent of it reads under 3 to 1 on the sidebar over one of the two desktops, and 72 per cent reads 3.05.
const FLOOR_RAISES: &[&str] = &["One Light (glass)"];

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
        let (rest, full) = (theme.chrome_rest, theme.text_dim);
        let seventy = full.a * CHROME_REST_SHARE;
        if (rest.a - seventy).abs() < 1e-5 {
            continue;
        }
        if rest.a < seventy {
            wrong.push(format!("{name}: {:.3} of the ink is less than the 70 per cent, {seventy:.3}", rest.a));
            continue;
        }
        if floor_decides(&theme) {
            equal.push(name.clone());
        } else {
            raised.push(name.clone());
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
        assert_eq!(theme.chrome_rest, chrome_rest_of(theme.text_dim, &theme.chrome_grounds()), "{}", scheme.name);
        assert!(theme.chrome_rest.a > 0.0 && theme.chrome_rest.a <= 1.0, "{}", scheme.name);
    }
}

/// Run it with `-- --nocapture`: one row for each look, the worst reading on each place, the quiet ink pointed at against the picture at rest.
#[test]
fn the_table_of_the_picture_at_rest_for_the_report() {
    println!("{:<34} {:>6} {:>6}   {:>13} {:>13} {:>13}", "look", "dim a", "rest a", "bar old>new", "head old>new", "side old>new");
    for (name, theme) in looks() {
        let cells: Vec<String> = grounds(&theme)
            .iter()
            .map(|(_, on)| format!("{:5.2}>{:5.2}", reads(theme.text_dim, on), reads(theme.chrome_rest, on)))
            .collect();
        let note = if floor_decides(&theme) {
            "  FLOOR = FULL"
        } else if (theme.chrome_rest.a - theme.text_dim.a * CHROME_REST_SHARE).abs() > 1e-5 {
            "  FLOOR RAISES"
        } else {
            ""
        };
        println!("{:<34} {:>6.2} {:>6.2}   {:>13} {:>13} {:>13}{note}", name, theme.text_dim.a, theme.chrome_rest.a, cells[0], cells[1], cells[2]);
    }
}
