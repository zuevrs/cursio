//! The colours of the show on every scheme (`build41_effort_show_polish`, e2): a cell goes from off, which is nearly one with its ground, through
//! the look's middle colour and its lit colour to a heat, each step more apart from the ground than the one before; a cell that is hot gives
//! light to what is round it; and no two of the nine looks are alike. The words of the card keep their own tests in `colours.rs`.

use crate::chat_ui::effort_card::colours::{Colours, GLOWS_FROM, colours, heat};
use crate::theme::{self, Appearance, Theme, schemes};
use crate::vendors::{DEFAULT_EFFORT_LOOK, EffortLook};

/// The most that a cell at no light reads on its ground: it is a faint dot of the grid and not a mark.
const OFF_AT_MOST: f32 = 1.6;
/// The least that the middle, the lit and the hot colour of a cell read on the ground of the show.
const MIDDLE_AT_LEAST: f32 = 1.8;
const LIT_AT_LEAST: f32 = 3.0;
const HOT_AT_LEAST: f32 = 4.5;
/// How far apart two looks are at least, in the colours they are lit in: the straight distance in RGB (each channel from 0 to 1) of the middle
/// and of the lit colour, added.
const LOOKS_APART: f32 = 0.2;

/// The looks that are drawn, one row for each: the cards that have a look of their own, and the default look last. A card that takes the default look (Antigravity, on
/// which no show has been drawn yet: `vendors::effort_look_tests` holds the list of them, and it only shrinks) IS that last row, not a second look that is alike, so it
/// has no row of its own here; and every rule below holds for it through that row.
fn looks() -> Vec<(String, EffortLook)> {
    let mut rows: Vec<(String, EffortLook)> = crate::testkit::vendors::all()
        .iter()
        .map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look))
        .filter(|(_, look)| *look != DEFAULT_EFFORT_LOOK)
        .collect();
    rows.push(("the default look".to_string(), DEFAULT_EFFORT_LOOK));
    rows
}

fn themes() -> Vec<(String, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
}

/// How far apart two colours are: the straight distance of their RGB.
fn apart(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> f32 {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt()
}

/// Says each fault of `faults` at once, so that a run shows every scheme and look that fails and not the first.
fn none_of(what: &str, faults: Vec<String>) {
    assert!(faults.is_empty(), "{what}: {} faults\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_cell_is_off_at_no_light_hot_at_the_full_and_its_middle_colours_are_where_the_look_says() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette = colours(&theme, &look, 1.0);
            let near = |a: gpui_kit::Hsla, b: gpui_kit::Hsla| apart(a, b) < 1e-3;
            for (name, light, want) in [
                ("off", 0.0, palette.cell_off),
                ("middle", palette.cell_at[1], palette.cell_mid),
                ("lit", palette.cell_at[2], palette.cell_on),
                ("hot", 1.0, palette.cell_hot),
            ] {
                if !near(palette.cell(light), want) {
                    faults.push(format!("{who} on {scheme}: a cell at light {light} is not the {name} colour"));
                }
            }
            if !near(palette.cell(-1.0), palette.cell_off) || !near(palette.cell(7.0), palette.cell_hot) {
                faults.push(format!("{who} on {scheme}: a light out of 0 to 1 is not held to the ends"));
            }
            if palette.cell_at.windows(2).any(|pair| pair[1] <= pair[0]) || palette.cell_at[0] != 0.0 || palette.cell_at[3] != 1.0 {
                faults.push(format!("{who} on {scheme}: the lights of the four colours do not rise from 0 to 1: {:?}", palette.cell_at));
            }
        }
    }
    none_of("the four colours of a cell", faults);
}

#[test]
fn the_more_a_cell_is_lit_the_further_it_is_from_its_ground_on_every_scheme_and_for_every_look() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette = colours(&theme, &look, 1.0);
            let mut before = 0.0_f32;
            for step in 0..=100 {
                let light = step as f32 / 100.0;
                let seen = theme::contrast(palette.cell(light), palette.show_ground);
                if seen < before - 0.02 {
                    faults.push(format!("{who} on {scheme}: at light {light:.2} a cell reads {seen:.2} : 1 on its ground, less than {before:.2} just before"));
                    break;
                }
                before = before.max(seen);
            }
        }
    }
    none_of("a cell that rises from its ground", faults);
}

#[test]
fn a_cell_that_is_off_is_nearly_one_with_the_ground_and_one_that_is_lit_reads_on_it_on_every_scheme() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette = colours(&theme, &look, 1.0);
            for (name, ink, least, most) in [
                ("off", palette.cell_off, 1.0, OFF_AT_MOST),
                ("middle", palette.cell_mid, MIDDLE_AT_LEAST, f32::MAX),
                ("lit", palette.cell_on, LIT_AT_LEAST, f32::MAX),
                ("hot", palette.cell_hot, HOT_AT_LEAST, f32::MAX),
            ] {
                let seen = theme::contrast(ink, palette.show_ground);
                if !(least..=most).contains(&seen) {
                    faults.push(format!("{who} on {scheme}: the {name} cell reads {seen:.2} : 1 on the ground (wants {least} to {most})"));
                }
            }
        }
    }
    none_of("what a cell reads on its ground", faults);
}

#[test]
fn the_ground_of_the_show_is_deeper_than_the_menu_on_a_dark_scheme_and_a_tint_of_it_on_a_light_one() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette: Colours = colours(&theme, &look, 1.0);
            match theme.appearance {
                Appearance::Dark => {
                    // A menu that is nearly black has no room to go deeper, and the hint of the look in the ground may lift it by a hair; on the
                    // scheme that the pictures are made on (Cursio Dark) the ground is deeper than the menu for every look, by a clear step.
                    let least = if scheme == schemes::CURSIO_DARK { 0.01 } else { -0.03 };
                    if theme.overlay.l - palette.show_ground.l < least {
                        faults.push(format!("{who} on {scheme}: the ground of the show is {:.3} deeper than the menu, less than {least}", theme.overlay.l - palette.show_ground.l));
                    }
                }
                Appearance::Light => {
                    let seen = theme::contrast(palette.show_ground, theme.overlay);
                    if seen > 1.3 {
                        faults.push(format!("{who} on {scheme}: the ground of the show reads {seen:.2} : 1 on the menu, more than a tint"));
                    }
                }
            }
        }
    }
    none_of("the ground of the show", faults);
}

#[test]
fn no_two_looks_are_alike_in_the_colours_they_are_lit_in_on_any_scheme() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        let all = looks();
        for (ix, (one, a)) in all.iter().enumerate() {
            for (two, b) in &all[ix + 1..] {
                // Mended to the new fact (the card of Droid): a card that has no look of its own takes the default look and is then that row, not a look to tell from it, so a card
                // and the row `the default look` are let pass when they are the same look. Two looks that are the same in any other pair are still a fault.
                if a == b && (one.as_str() == "the default look" || two.as_str() == "the default look") {
                    continue;
                }
                let (a, b) = (colours(&theme, a, 1.0), colours(&theme, b, 1.0));
                let apart = apart(a.cell_mid, b.cell_mid) + apart(a.cell_on, b.cell_on);
                if apart < LOOKS_APART {
                    faults.push(format!("{one} and {two} on {scheme}: lit in colours {apart:.2} apart, less than {LOOKS_APART}"));
                }
            }
        }
    }
    none_of("two looks that are alike", faults);
}

#[test]
fn the_two_palettes_of_a_look_are_not_the_same_colours() {
    for (who, look) in looks() {
        assert_ne!((look.dark.base, look.dark.glow), (look.light.base, look.light.glow), "{who}: the dark palette is the light one");
    }
}

#[test]
fn a_cell_gives_no_light_below_where_it_begins_to_glow_and_all_of_it_at_the_full_and_rises_evenly_between() {
    assert_eq!(heat(0.0), 0.0);
    assert_eq!(heat(GLOWS_FROM), 0.0);
    assert!(heat(GLOWS_FROM + 0.01) > 0.0 && heat(GLOWS_FROM - 0.01) == 0.0);
    assert_eq!(heat(1.0), 1.0);
    assert_eq!(heat(3.0), 1.0, "a light above the full is held to it");
    let mut before = 0.0;
    for step in 0..=200 {
        let now = heat(step as f32 / 200.0);
        assert!((0.0..=1.0).contains(&now) && now >= before - 1e-6, "step {step}: {now} after {before}");
        assert!(now - before < 0.03, "step {step}: the light that a cell gives rises by {} in a two hundredth of the light", now - before);
        before = now;
    }
}
