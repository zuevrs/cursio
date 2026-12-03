//! The `higher` step of `text_contrast` (b2025), in every scheme there is, as the look is, as the Glass and on Mica: `normal` hands the theme back as it is; `higher` takes the main
//! words, the quiet words and the faintest further from every surface they are drawn on than the look had them, to the floors of `text_contrast.rs` or as far as the end of the
//! family goes; the three steps keep their order; and the colours of the look, the marks of a state, the ring and the terminal's own colours are not touched.

use super::text_contrast::{HIGHER_DIM_LEAST, HIGHER_FAINT_LEAST, HIGHER_TEXT_LEAST};
use super::*;

/// Every look there is, each scheme in the three ways a window can wear it: solid, as the Glass and on Mica.
fn looks() -> Vec<(String, Theme)> {
    schemes::all()
        .iter()
        .flat_map(|scheme| {
            let solid = Theme::from_scheme(scheme);
            [
                (scheme.name.to_string(), solid),
                (format!("{} (glass)", scheme.name), solid.glassy()),
                (format!("{} (mica)", scheme.name), solid.on(Backdrop::Mica)),
            ]
        })
        .collect()
}

/// How far a word is from a surface, as the web counts it, the word being laid over the surface with its own alpha.
fn reads(ink: Hsla, on: Hsla) -> f32 {
    contrast(over(ink, on), on)
}

/// The least that a word reads on any of the surfaces.
fn reads_least(ink: Hsla, on: &[Hsla]) -> f32 {
    on.iter().map(|surface| reads(ink, *surface)).fold(f32::MAX, f32::min)
}

#[test]
fn normal_is_every_look_exactly_as_it_was() {
    for (name, theme) in looks() {
        assert_eq!(theme.with_text_contrast(crate::config::TextContrast::Normal), theme, "{name}");
    }
}

#[test]
fn higher_reads_its_floors_on_every_surface_or_goes_all_the_way_to_the_end_of_the_family() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let higher = theme.with_text_contrast(crate::config::TextContrast::Higher);
        let (held, pressed) = higher.words_stand_on();
        let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
        // The main words: 12 to 1 on every surface, or the end of the family itself, which no surface of a look that is neither dark nor light can be read on better than.
        let end = pole_of(&every);
        let text = reads_least(higher.text, &every);
        if text < HIGHER_TEXT_LEAST - 0.05 && contrast(higher.text, end) > 1.05 {
            wrong.push(format!("{name}: the main words read {text:.2} to 1 on their worst surface, under {HIGHER_TEXT_LEAST}, and are not at the end of the family"));
        }
        // The quiet words and the faintest: the floor, or all of their colour (an alpha of 1 can go no further). The faintest are held less while a surface is pressed.
        let dim = reads_least(higher.text_dim, &every);
        if dim < HIGHER_DIM_LEAST - 0.05 && higher.text_dim.a < 0.999 {
            wrong.push(format!("{name}: the quiet words read {dim:.2} to 1 on their worst surface, under {HIGHER_DIM_LEAST}, with {:.2} of their ink", higher.text_dim.a));
        }
        let faint = reads_least(higher.text_faint, &held);
        if faint < HIGHER_FAINT_LEAST - 0.05 && higher.text_faint.a < 0.999 {
            wrong.push(format!("{name}: the faintest words read {faint:.2} to 1 on their worst surface, under {HIGHER_FAINT_LEAST}, with {:.2} of their ink", higher.text_faint.a));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn higher_is_never_nearer_to_a_surface_than_normal_was_and_the_three_steps_keep_their_order() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let higher = theme.with_text_contrast(crate::config::TextContrast::Higher);
        let (held, _) = theme.words_stand_on();
        for (what, before, after) in [
            ("main words", theme.text, higher.text),
            ("quiet words", theme.text_dim, higher.text_dim),
            ("faintest words", theme.text_faint, higher.text_faint),
        ] {
            let (was, is) = (reads_least(before, &held), reads_least(after, &held));
            if is < was - 1e-3 {
                wrong.push(format!("{name}: the {what} read {is:.2} to 1 at the higher contrast and {was:.2} at the normal one"));
            }
        }
        let ground = held[0];
        let (text, dim, faint) = (reads(higher.text, ground), reads(higher.text_dim, ground), reads(higher.text_faint, ground));
        if !(text >= dim - 1e-3 && dim >= faint - 1e-3) {
            wrong.push(format!("{name}: on the ground the three steps read {text:.2}, {dim:.2} and {faint:.2}: they are not text over quiet over faint"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn higher_touches_the_words_and_nothing_a_look_chooses() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let higher = theme.with_text_contrast(crate::config::TextContrast::Higher);
        let same = [
            ("the terminal's colours", higher.term == theme.term),
            ("the ring of the keyboard", higher.focus == theme.focus),
            ("the red of an error", higher.danger == theme.danger),
            ("the amber of a warning", higher.warn == theme.warn),
            ("the green of what is well", higher.ok == theme.ok),
            ("the dot of an agent that waits", higher.waiting == theme.waiting),
            ("the dot of an agent that is done", higher.done == theme.done),
            ("the colours of the Projects", higher.project == theme.project),
            ("the accent", higher.accent == theme.accent),
            ("the fills", higher.card == theme.card && higher.sidebar == theme.sidebar && higher.ground == theme.ground),
            ("the look it wears", higher.scheme == theme.scheme && higher.appearance == theme.appearance && higher.glass == theme.glass),
        ];
        wrong.extend(same.iter().filter(|(_, same)| !same).map(|(what, _)| format!("{name}: {what} moved")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_picture_of_a_button_at_rest_is_still_under_the_quiet_ink_and_reads_3_to_1() {
    let mut wrong = Vec::new();
    for (name, theme) in looks() {
        let higher = theme.with_text_contrast(crate::config::TextContrast::Higher);
        if higher.chrome_rest.a > higher.text_dim.a + 1e-6 {
            wrong.push(format!("{name}: the picture at rest has more ink than the quiet words"));
        }
        let seen = reads_least(higher.chrome_rest, &higher.chrome_grounds());
        if seen < CHROME_REST_LEAST - 0.01 {
            wrong.push(format!("{name}: the picture at rest reads {seen:.2} to 1"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The two looks that Cursio began with, in numbers: what a person reads on the ground of each, at the normal contrast and at the higher one. A look whose numbers move says so here.
#[test]
fn on_the_two_looks_cursio_began_with_the_higher_contrast_reads_at_least_12_9_and_7_to_1_on_the_ground() {
    for scheme in [schemes::default_for(Appearance::Dark), schemes::default_for(Appearance::Light)] {
        let normal = Theme::from_scheme(scheme);
        let higher = normal.with_text_contrast(crate::config::TextContrast::Higher);
        let ground = to_hsla(higher.term.bg);
        assert!(reads(higher.text, ground) >= HIGHER_TEXT_LEAST, "{}: the main words read {:.2}", scheme.name, reads(higher.text, ground));
        assert!(reads(higher.text_dim, ground) >= HIGHER_DIM_LEAST, "{}: the quiet words read {:.2}", scheme.name, reads(higher.text_dim, ground));
        assert!(reads(higher.text_faint, ground) >= HIGHER_FAINT_LEAST, "{}: the faintest words read {:.2}", scheme.name, reads(higher.text_faint, ground));
        assert!(reads(higher.text, ground) > reads(normal.text, ground), "{}: it is a step further than the look was", scheme.name);
    }
}

/// A look of the middle has no end of the scale that is far from every surface it is read on: a pink ground, a mustard one, a grey one under the Glass. The end that `higher` picks
/// for such a look is not always the better one, and the look is then left as it was, so that `higher` is never nearer to a surface than `normal` was (a look that a person wrote
/// by hand or brought from another terminal can be one of these: the looks that Cursio ships are not, and `higher_is_never_nearer_to_a_surface_than_normal_was...` reads them).
#[test]
fn higher_never_reads_less_than_normal_did_on_a_look_of_the_middle() {
    use crate::glass_style::{Platform, Strength};
    let look = |bg: [u8; 3], fg: [u8; 3]| {
        let rgb = |at: [u8; 3]| Rgb { r: at[0], g: at[1], b: at[2] };
        let mut scheme = *schemes::default_for(Appearance::Light);
        scheme.term.bg = rgb(bg);
        scheme.term.fg = rgb(fg);
        scheme.chrome = Chrome::Derived { accent: rgb([128, 128, 128]) };
        Theme::from_scheme(&scheme)
    };
    let mut looks: Vec<(String, Theme)> = Vec::new();
    for (name, bg) in [("pink", [239, 127, 219]), ("mustard", [218, 159, 0]), ("sky", [127, 200, 255]), ("rose", [255, 160, 160])] {
        for fg in [[0, 182, 240], [90, 60, 20], [201, 236, 127]] {
            let solid = look(bg, fg);
            looks.push((format!("{name} with text {fg:?}"), solid));
            looks.push((format!("{name} with text {fg:?}, on Mica"), solid.on(Backdrop::Mica)));
        }
    }
    for level in [170u8, 190, 200, 210] {
        for fg in [[0, 37, 236], [0, 126, 127], [40, 40, 40]] {
            let solid = look([level; 3], fg);
            looks.push((format!("grey {level} with text {fg:?}, on the Glass"), solid.glassy_on(Platform::Mac, Strength::Calm)));
            looks.push((format!("grey {level} with text {fg:?}, on the tinted Glass"), solid.glassy_on(Platform::MacTinted, Strength::Clear)));
        }
    }
    let mut wrong = Vec::new();
    for (name, theme) in looks {
        let higher = theme.with_text_contrast(crate::config::TextContrast::Higher);
        let (held, _) = theme.words_stand_on();
        for (what, before, after) in [("main words", theme.text, higher.text), ("quiet words", theme.text_dim, higher.text_dim), ("faintest words", theme.text_faint, higher.text_faint)] {
            let (was, is) = (reads_least(before, &held), reads_least(after, &held));
            if is < was - 1e-3 {
                wrong.push(format!("{name}: the {what} read {is:.2} to 1 at the higher contrast and {was:.2} at the normal one"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} readings of looks of the middle are less at the higher contrast:\n{}", wrong.len(), wrong.join("\n"));
}

/// A look with this ground and this text, in the family that its ground is (a person's own look can have any).
fn look_of(bg: [u8; 3], fg: [u8; 3]) -> Theme {
    let rgb = |at: [u8; 3]| Rgb { r: at[0], g: at[1], b: at[2] };
    let mut scheme = *schemes::default_for(Appearance::Light);
    scheme.term.bg = rgb(bg);
    scheme.term.fg = rgb(fg);
    scheme.family = if (u32::from(bg[0]) * 299 + u32::from(bg[1]) * 587 + u32::from(bg[2]) * 114) / 1000 < 128 { Appearance::Dark } else { Appearance::Light };
    scheme.chrome = Chrome::Derived { accent: rgb([128, 128, 128]) };
    Theme::from_scheme(&scheme)
}

#[test]
fn higher_reads_its_floor_on_a_ground_of_pure_black_or_pure_white_and_near_them_or_is_at_the_end_of_the_family() {
    let mut wrong = Vec::new();
    for bg in [[0, 0, 0], [255, 255, 255], [6, 6, 6], [250, 250, 250], [0, 0, 40], [20, 0, 0], [30, 30, 30], [225, 225, 225]] {
        for fg in [bg, [128, 128, 128], [255, 0, 0], [0, 255, 0], [201, 209, 217]] {
            let higher = look_of(bg, fg).with_text_contrast(crate::config::TextContrast::Higher);
            let (held, pressed) = higher.words_stand_on();
            let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
            let (text, end) = (reads_least(higher.text, &every), pole_of(&every));
            if text < HIGHER_TEXT_LEAST - 0.01 && contrast(higher.text, end) > 1.001 {
                wrong.push(format!("ground {bg:?}, text {fg:?}: the main words read {text:.2} to 1 on their worst surface, under {HIGHER_TEXT_LEAST}, and are not at the end of the family"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
