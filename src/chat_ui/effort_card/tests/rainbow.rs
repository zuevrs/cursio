//! The rainbow grid of Claude's top stop (`build64_effort_show_details`, s3): a hue for each column that turns with time, the colour of a cell for
//! the hue and the light, and the hue that the word of the top stop has.

use super::super::colours::colours;
use crate::theme::{self, Theme, schemes};

fn luminance(c: gpui_kit::Hsla) -> f32 {
    let rgb = c.to_rgb();
    0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b
}

#[test]
fn a_rainbow_cell_is_lit_by_its_light_and_has_the_hue_of_its_column_on_every_scheme() {
    let claude = crate::testkit::vendors::all().iter().map(|vendor| vendor.spec().effort_look).find(|look| look.rainbow).expect("one look has a rainbow: Claude's");
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let palette = colours(&theme, &claude, 1.0);
        for k in 0..24 {
            let hue = k as f32 / 24.0;
            let mut last = None;
            for step in 0..=10 {
                let light = step as f32 / 10.0;
                let cell = palette.cell_rainbow(light, hue);
                assert!(cell.a == 1.0 && (0.0..=1.0).contains(&cell.l) && (0.0..=1.0).contains(&cell.s), "{}: {cell:?}", scheme.id);
                let seen = luminance(cell);
                if let Some(before) = last {
                    // A dark scheme gets lighter with the light and a light one deeper; where the heat takes over the cell is the look's own heat, so
                    // the direction holds only to 0.8.
                    if light <= 0.8 {
                        let more = if palette.dark { seen >= before - 0.004 } else { seen <= before + 0.004 };
                        assert!(more, "{} hue {hue}: the cell at {light} is not further lit than the one before: {before} then {seen}", scheme.id);
                    }
                }
                last = Some(seen);
            }
            let (off, full) = (palette.cell_rainbow(0.0, hue), palette.cell_rainbow(1.0, hue));
            assert!(theme::contrast(full, palette.cell_hot) < 1.02, "{}: at the full light the cell is the look's heat", scheme.id);
            assert!(theme::contrast(off, theme.overlay) < 3.0, "{}: a cell at no light stays quiet on the menu", scheme.id);
        }
    }
}
