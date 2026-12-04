//! The agent's mark at the first stop (b316, `fix95_small_polish`): the handle stands on the bare well there, `paint` draws no fill under it, and the
//! tone that is picked against the fill (the deep one on a dark scheme) read 1.0 to 1.3 : 1 on a dark well, so the mark was all but gone. Each look
//! on each scheme has a tone for that ground (`Colours::mark_on_well`) that reads 3 : 1, with the handle's own light over the well and without it
//! (the same in reduced motion: the light does not move), and a mark that already read is kept as it was, so the marks on the fill do not change.

use crate::chat_ui::effort_card::colours::{FILLED_FROM, colours, hex};
use crate::theme::{self, Appearance, Theme, schemes};
use crate::vendors::{self, DEFAULT_EFFORT_LOOK, EffortLook};
use gpui_kit::Hsla;

/// The least that a mark of the track reads on what it lies on (WCAG 1.4.11).
const SEEN: f32 = 3.0;

fn looks() -> Vec<(String, EffortLook)> {
    let mut rows: Vec<(String, EffortLook)> = crate::testkit::vendors::all().iter().map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look)).collect();
    rows.push(("the default look".to_string(), DEFAULT_EFFORT_LOOK));
    rows
}

fn themes() -> Vec<(String, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
}

/// The well at the first stop with the handle's light over it, as `paint` lays it for a handle below the top stop: two lights of 0.66 and 0.44 of
/// a gain of 0.18, one over the other, in the look's `bloom`. The shadow of a box is softer than this at its middle, so this is the hard case.
fn lit_well(palette: &crate::chat_ui::effort_card::colours::Colours) -> Hsla {
    let alpha = 1.0 - (1.0 - 0.66 * 0.18) * (1.0 - 0.44 * 0.18);
    theme::over(Hsla { a: palette.bloom.a * alpha, ..palette.bloom }, palette.well)
}

/// Says each fault of `faults` at once, so that a run shows every scheme and look that fails and not the first.
fn none_of(what: &str, faults: Vec<String>) {
    assert!(faults.is_empty(), "{what}: {} faults\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn the_mark_at_the_first_stop_reads_three_to_one_on_the_well_with_the_light_and_without_it_on_every_scheme_for_every_look() {
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette = colours(&theme, &look, 0.0);
            let mark = palette.mark_at(0.0);
            for (ground, what) in [(palette.well, "the bare well"), (lit_well(&palette), "the well with the handle's light")] {
                let seen = theme::contrast(mark, ground);
                if seen < SEEN {
                    faults.push(format!("{who} on {scheme}: the mark reads {seen:.2} : 1 on {what}"));
                }
            }
        }
    }
    none_of("the agent's mark at the first stop", faults);
}

#[test]
fn a_mark_that_already_read_on_the_well_is_kept_and_one_that_did_not_is_the_agents_own_colour_lightened_and_nothing_else() {
    let (mut lifted_on_dark, mut lifted_on_light) = (Vec::new(), Vec::new());
    let mut faults = Vec::new();
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            let palette = colours(&theme, &look, 0.0);
            let reads = |ground: Hsla| theme::contrast(palette.mark_on_fill, ground) >= SEEN + 0.05;
            let kept = reads(palette.well) && reads(lit_well(&palette));
            if kept {
                if palette.mark_on_well != palette.mark_on_fill {
                    faults.push(format!("{who} on {scheme}: a tone that reads on the well was changed"));
                }
                continue;
            }
            let dark = theme.appearance == Appearance::Dark;
            let hue = if dark { look.dark } else { look.light };
            let base = hex(hue.base);
            // Only the lightness moves: the hue and the saturation of the agent's colour stay, and on a dark ground the mark is lighter than the one that did not read.
            if (palette.mark_on_well.h, palette.mark_on_well.s) != (base.h, base.s) {
                faults.push(format!("{who} on {scheme}: the lifted mark is not the agent's own hue"));
            }
            if dark != (theme::luminance(palette.mark_on_well) > theme::luminance(palette.mark_on_fill)) {
                faults.push(format!("{who} on {scheme}: the mark was moved the wrong way"));
            }
            if scheme == schemes::CURSIO_DARK {
                lifted_on_dark.push(who);
            } else if scheme == schemes::CURSIO_LIGHT {
                lifted_on_light.push(who);
            }
        }
    }
    none_of("a lifted mark", faults);
    // MENDED for build86 e1, over its line: Cursio Dark lifts EIGHT of the ten looks and not nine. Dsh's tone is the pale one, which read 9 : 1 on the well
    // already, and Claude's is now the creature's own orange (it has no tone picked for the fill), which reads 3.5 : 1 on the well with the handle's light
    // over it. Cursio Light lifts none: its deep tone reads 12 to 14 : 1 on its pale well.
    // Mended to the new fact (the card of Droid): there are eleven looks now and Cursio Dark lifts NINE of them. Droid has no look of its own and takes the default look, which is
    // lifted (the list has it as its own row, `the default look`), so Droid is lifted with it.
    // Mended to the new fact: Hermes Agent's rose (the eleventh card) does not read on the well either, and is lifted like the others, so Cursio Dark lifts TEN of the twelve looks
    // (the eleven cards and the default one); the lift is still the agent's own hue with its lightness moved, which the loop above checks for each.
    // MENDED again for the Antigravity card, over its line: Antigravity, the twelfth card, has no show of its own and takes the default look, which is lifted on Cursio Dark, so it is lifted
    // with it, and Cursio Dark lifts ELEVEN of the thirteen looks (the twelve cards and the default one).
    // Mended to the new fact (the card of Devin CLI): the thirteenth card adds a look that reads on the well and is not lifted (the Devin pack's own tree kept its count of lifted looks),
    // so the count stays ELEVEN, and it is now of the fourteen looks (the thirteen cards and the default one).
    assert_eq!(lifted_on_dark.len(), 11, "{lifted_on_dark:?}");
    assert!(!lifted_on_dark.iter().any(|who| who == "Dsh" || who == "Claude"), "{lifted_on_dark:?}");
    assert!(lifted_on_light.is_empty(), "{lifted_on_light:?}");
}

#[test]
fn the_mark_on_the_fill_is_the_one_it_was_and_the_well_tone_is_for_the_first_stop_only() {
    let black = gpui_kit::hsla(0.0, 0.0, 0.0, 1.0);
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            // Every place along the track but the first: the tone picked for the fill, whatever the first stop's is.
            for place in [0.002_f32, 0.1, 0.25, 0.5, 0.75, 1.0] {
                let palette = colours(&theme, &look, place);
                assert_eq!(palette.mark_at(place), palette.mark_on_fill, "{who} on {scheme} at {place}");
            }
            let first = colours(&theme, &look, 0.0);
            assert_eq!(first.mark_at(0.0), first.mark_on_well, "{who} on {scheme}");
            assert_eq!(first.mark_at(FILLED_FROM), first.mark_on_well, "{who} on {scheme}: `paint` draws a fill from just above this and not at it");
            assert_eq!(first.mark_at(FILLED_FROM + 1e-4), first.mark_on_fill, "{who} on {scheme}");
        }
    }
    // On the fill, Cursio Dark's mark at the middle of the track is still the deep tone of the look, for each of the looks (it reads 3.8 to 6.3 : 1 there).
    let dark = Theme::from_scheme(schemes::find(schemes::CURSIO_DARK).expect("Cursio Dark"));
    for (who, look) in looks() {
        let palette = colours(&dark, &look, 0.5);
        // MENDED for build86 e1, over its line: the creature (a picture of cells for a handle) is the look's own colour on the fill, not a deep tone of it.
        let wanted = if matches!(look.handle, vendors::effort_look::Handle::Sprite(_)) { hex(look.dark.base) } else { theme::mix(hex(look.dark.base), black, 0.72) };
        assert_eq!(palette.mark_on_fill, wanted, "{who}: the deep tone (the creature's own colour)");
    }
}
