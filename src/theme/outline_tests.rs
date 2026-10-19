//! The outline of the field and of the cards of a Thread (`Theme::outline_of`): in a Light look a line that is seen against the paper the box
//! stands on, one line for the field and for every card, and in a Dark look the edge that the design always had (T2-10).

use super::*;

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

/// The fills that a box of a Thread may have on its pane: the writing field, a card of the Thread, a floating card, and the two ends that no
/// scheme reaches.
fn fills(theme: &Theme) -> [(&'static str, Hsla); 5] {
    [("the field", theme.field_ground()), ("a card", theme.card), ("a floating card", theme.overlay), ("white", white()), ("black", black())]
}

fn hex(color: Hsla) -> String {
    let rgb = color.to_rgb();
    let part = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", part(rgb.r), part(rgb.g), part(rgb.b))
}

fn pane_of(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..to_hsla(theme.term.bg) }
}

/// Run it with `-- --nocapture` for the numbers of the report.
#[test]
fn in_a_light_look_the_outline_of_a_box_reads_1_3_to_1_of_the_pane_and_is_darker_than_it_in_every_scheme() {
    let (mut wrong, mut lights) = (Vec::new(), 0);
    for (name, theme) in looks() {
        if theme.appearance != Appearance::Light {
            continue;
        }
        lights += 1;
        let pane = pane_of(&theme);
        for (what, fill) in fills(&theme) {
            let line = theme.outline_of(fill);
            let seen = contrast(line, pane);
            if seen < OUTLINE_LEAST {
                wrong.push(format!("{name}: the outline of {what} reads {seen:.3} to 1 of the pane"));
            }
            if luminance(line) >= luminance(pane) {
                wrong.push(format!("{name}: the outline of {what} is not darker than the pane"));
            }
            if line.a != 1.0 {
                wrong.push(format!("{name}: the outline of {what} lets the pane through ({})", line.a));
            }
        }
        let line = theme.outline_of(theme.field_ground());
        let share = (0..=100).find(|percent| mix(pane, Hsla { a: 1.0, ..theme.text }, *percent as f32 / 100.0) == line);
        let seven = contrast(mix(pane, Hsla { a: 1.0, ..theme.text }, 0.07), pane);
        println!(
            "{name}: pane {}, outline {} reads {:.3} to 1 of it ({} per cent of the text); the design's 7 per cent of the text reads {seven:.3}",
            hex(pane),
            hex(line),
            contrast(line, pane),
            share.map_or("?".into(), |share| share.to_string())
        );
    }
    assert!(lights >= 3, "the Light looks were not walked ({lights})");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_outline_is_no_heavier_than_it_must_be_to_read_and_never_lighter_than_the_designs_seven_per_cent() {
    for (name, theme) in looks() {
        if theme.appearance != Appearance::Light {
            continue;
        }
        let pane = pane_of(&theme);
        let seen = contrast(theme.outline_of(theme.field_ground()), pane);
        assert!(seen < OUTLINE_LEAST + 0.12, "{name}: {seen:.3} to 1 is a frame, the line needs only {OUTLINE_LEAST}");
        let seven = mix(pane, Hsla { a: 1.0, ..theme.text }, 0.07);
        assert!(seen >= contrast(seven, pane), "{name}: the line is fainter than the 7 per cent of the first audit");
    }
}

#[test]
fn in_a_light_look_the_field_and_every_card_have_one_and_the_same_outline_whatever_they_are_filled_with() {
    for (name, theme) in looks() {
        if theme.appearance != Appearance::Light {
            continue;
        }
        let rest = fills(&theme).map(|(what, fill)| (what, theme.outline_of(fill)));
        for (what, line) in rest {
            assert_eq!(line, rest[0].1, "{name}: the outline of {what} is not the outline of the field");
        }
    }
}

#[test]
fn a_dark_look_keeps_the_edge_of_the_design_to_the_last_bit() {
    let mut walked = 0;
    for (name, theme) in looks() {
        if theme.appearance != Appearance::Dark {
            continue;
        }
        walked += 1;
        for (what, fill) in fills(&theme) {
            assert_eq!(theme.outline_of(fill), crate::design::edge_on(&theme, fill), "{name}: the outline of {what} moved in a Dark look");
        }
    }
    assert!(walked >= 3, "the Dark looks were not walked ({walked})");
}
