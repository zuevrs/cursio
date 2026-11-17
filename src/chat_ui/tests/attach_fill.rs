//! The `+` of the field's bar is a round button that has a fill at rest, as Cursor's is (his A810, «плюсик в чате бы как у курсора»): a tone of the ladder, so that what was a bare
//! sign is seen as a button. The test builds the button as the composer does (`plus_base`, which the list of the `+` hangs from since the owner's A959, P3: the button was `attach_button`, a round button that could not open a list) and reads the fill that it was given, in every scheme, on the Glass and off it,
//! against the fill of the field it stands in. The mic beside it stays bare, as every other round button of the window.
//!
//! How far the disc reads from the field is printed for each scheme (`--nocapture`), beside what the plain quiet fill would read and the figure that the outline of the field is held
//! to: how strong the disc is, is a call of the design, and a step of the ladder is what it is given.

use super::*;
use crate::theme::{contrast, mix, over, schemes};
use gpui_kit::{Fill, Hsla};

/// The figure that the outline of the field is held to in a Light look (`OUTLINE_LEAST`): printed beside each reading of the disc.
const READS: f32 = crate::theme::OUTLINE_LEAST;

#[test]
fn the_plus_of_the_field_is_a_disc_that_is_filled_at_rest_and_is_not_the_fill_of_the_field_in_every_scheme_and_on_the_glass() {
    let mut faults = Vec::new();
    for scheme in schemes::all() {
        let flat = Theme::from_scheme(scheme);
        for (look, theme) in [("flat", flat), ("glass", flat.glassy())] {
            let fills = attach_fills(&theme);
            let field = field_ground(theme);
            let on_field = |fill: Hsla| contrast(over(fill, field), field);
            // What it would take to read `READS` to 1: the least share of the text over the pane's own tone.
            let raised = Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) };
            let needs = (10..=60).map(|step| step as f32 / 100.0).find(|step| on_field(mix(raised, theme.text, *step)) >= READS);
            // The picture of the button on each of its three fills: the least of them.
            let glyph = [fills.fill, fills.hover, fills.pressed]
                .map(|fill| contrast(over(theme.text_dim, over(fill, field)), over(fill, field)))
                .into_iter()
                .fold(f32::MAX, f32::min);
            println!(
                "{:<18} {look:<5} rest {:.3}  pointed at {:.3}  pressed {:.3}  | the plain quiet fill {:.3} | the picture {glyph:.2} | {READS} to 1 takes {needs:?} of the text",
                scheme.name,
                on_field(fills.fill),
                on_field(fills.hover),
                on_field(fills.pressed),
                on_field(design::quiet(&theme).fill)
            );
            let at_rest = plus_base(theme).style().background.clone();
            if at_rest != Some(Fill::from(fills.fill)) {
                faults.push(format!("{} {look}: the `+` is not filled with its fill at rest: {at_rest:?}", scheme.name));
            }
            if fills.fill.a <= 0.0 {
                faults.push(format!("{} {look}: its fill is transparent", scheme.name));
            }
            if over(fills.fill, field) == field {
                faults.push(format!("{} {look}: the disc is the very fill of the field", scheme.name));
            }
            // The mic and every other round button stay bare: no fill at rest, the tone only when it is pointed at.
            let bare = widgets::round_button("bare", assets::MIC, theme, slots::HEIGHT).style().background.clone();
            if bare.is_some() {
                faults.push(format!("{} {look}: a round button that is not the `+` has a fill at rest: {bare:?}", scheme.name));
            }
        }
    }
    assert!(faults.is_empty(), "the `+` of the field is not a disc with a fill at rest (scheme, look, what):\n{}", faults.join("\n"));
}
