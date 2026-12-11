//! The colours of the show on every scheme (`build41_effort_show_polish`, e2): a cell goes from off, which is nearly one with its ground, through
//! the look's middle colour and its lit colour to a heat, each step more apart from the ground than the one before; a cell that is hot gives
//! light to what is round it; and no two of the nine looks are alike. The words of the card keep their own tests in `colours.rs`.

use crate::chat_ui::effort_card::colours::{GLOWS_FROM, colours, heat};
use crate::theme::{self, Theme, schemes};
use crate::vendors::{DEFAULT_EFFORT_LOOK, EffortLook};

/// The most that a cell at no light reads on its ground: it is a faint dot of the grid and not a mark.
const OFF_AT_MOST: f32 = 1.6;
/// The least that the middle, the lit and the hot colour of a cell read on the ground of the show.
const MIDDLE_AT_LEAST: f32 = 1.8;
const LIT_AT_LEAST: f32 = 3.0;
const HOT_AT_LEAST: f32 = 4.5;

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

/// Says each fault of `faults` at once, so that a run shows every scheme and look that fails and not the first.
fn none_of(what: &str, faults: Vec<String>) {
    assert!(faults.is_empty(), "{what}: {} faults\n{}", faults.len(), faults.join("\n"));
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
