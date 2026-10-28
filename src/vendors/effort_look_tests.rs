//! The looks of the effort card (`effort_look`, one row on each agent's card): nine agents, two palettes each, and no two looks that a person
//! could take for each other. The card that draws them is `chat_ui::effort_card`, whose own tests say how a look is painted.

use super::effort_look::{EffortLook, Hue, Show};
use super::*;
use std::collections::HashSet;

/// How light a colour `0xRRGGBB` is, as the web counts luminance (WCAG 2.x), 0 black to 1 white.
fn luminance(rgb: u32) -> f32 {
    let channel = |shift: u32| {
        let c = ((rgb >> shift) & 0xFF) as f32 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

/// How far two colours are from each other, as the length of the difference of their channels (0 to 441).
fn distance(a: u32, b: u32) -> f32 {
    let channel = |rgb: u32, shift: u32| ((rgb >> shift) & 0xFF) as f32;
    [16, 8, 0].iter().map(|&shift| (channel(a, shift) - channel(b, shift)).powi(2)).sum::<f32>().sqrt()
}

fn looks() -> Vec<(VendorId, EffortLook)> {
    all().iter().map(|&vendor| (vendor, vendor.spec().effort_look)).collect()
}

#[test]
fn every_one_of_the_nine_agents_has_a_look_and_each_plays_a_show_of_its_own() {
    let looks = looks();
    assert_eq!(looks.len(), 9, "the nine agents of the table");
    let shows: HashSet<Show> = looks.iter().map(|(_, look)| look.show).collect();
    assert_eq!(shows.len(), 9, "no two agents play the same show: {looks:?}");
    assert_eq!(shows, Show::ALL.iter().copied().collect::<HashSet<_>>(), "and every kind that the engine knows is somebody's");
}

#[test]
fn no_two_looks_are_alike_in_their_colours_on_either_ground_and_none_is_the_default_look() {
    let looks = looks();
    for (ix, (vendor, look)) in looks.iter().enumerate() {
        assert_ne!(*look, DEFAULT_EFFORT_LOOK, "{vendor:?} has a look of its own, not the one that an agent with no card takes");
        for (other, other_look) in &looks[ix + 1..] {
            assert_ne!(look, other_look, "{vendor:?} and {other:?}");
            for (ground, pick) in [("dark", (look.dark, other_look.dark)), ("light", (look.light, other_look.light))] {
                let apart = distance(pick.0.base, pick.1.base);
                assert!(apart >= 50.0, "{vendor:?} and {other:?} on a {ground} ground have bases {apart:.0} apart, too near to be told by eye");
            }
        }
    }
    assert!(distance(DEFAULT_EFFORT_LOOK.dark.base, DEFAULT_EFFORT_LOOK.dark.glow) > 100.0, "the default look has a glow that is a glow");
}

#[test]
fn a_light_palette_is_its_own_and_is_deeper_than_the_dark_one_it_is_not_the_dark_one_turned_over() {
    let mut rows: Vec<(String, EffortLook)> = looks().into_iter().map(|(vendor, look)| (format!("{vendor:?}"), look)).collect();
    rows.push(("the default".to_string(), DEFAULT_EFFORT_LOOK));
    for (who, look) in rows {
        let Hue { base: dark_base, glow: dark_glow } = look.dark;
        let Hue { base: light_base, glow: light_glow } = look.light;
        assert!(light_base != dark_base && light_glow != dark_glow, "{who}: the two palettes are two");
        assert!(luminance(light_base) < luminance(dark_base), "{who}: the base drawn for paper is deeper than the one drawn for a dark ground");
        assert!(luminance(light_glow) < luminance(dark_glow), "{who}: and so is the glow");
        assert!(luminance(dark_glow) > luminance(dark_base) && luminance(light_glow) > luminance(light_base), "{who}: a glow is lighter than its base on both grounds");
    }
}

#[test]
fn only_an_agent_that_has_a_word_of_its_own_for_its_top_level_names_it_and_the_word_is_short() {
    for (vendor, look) in looks() {
        if let Some(word) = look.word {
            assert_eq!(vendor, VendorId::Claude, "Claude Code's `ultrathink` is the one word of an agent's own that the cards know");
            assert_eq!(word, "Ultrathink");
            assert!(word.chars().count() <= 12, "a word that names a stop fits the head of the card");
        }
    }
}

#[test]
fn every_agent_has_a_handle_and_a_picture_for_a_handle_is_whole_and_only_claudes_is_the_creature() {
    use super::effort_look::{CREATURE, Handle};
    let mut pictures = Vec::new();
    for (vendor, look) in looks() {
        match look.handle {
            Handle::Disc | Handle::Square => {}
            Handle::Sprite(figure) => {
                pictures.push(vendor);
                assert!((1..=16).contains(&figure.cols), "{vendor:?}: a picture is one to sixteen cells wide");
                assert!(!figure.body.is_empty() && figure.body.len() == figure.eyes.len(), "{vendor:?}: a row of eyes for each row of body");
                let past = (!0u16).checked_shr(u32::from(figure.cols)).unwrap_or(0);
                for (row, (body, eyes)) in figure.body.iter().zip(figure.eyes).enumerate() {
                    assert_eq!(eyes & !body, 0, "{vendor:?}: an eye outside the body in row {row}");
                    assert_eq!((body | eyes) & past, 0, "{vendor:?}: a cell past the last column in row {row}");
                }
                assert!(figure.body.iter().any(|&row| row != 0) && figure.eyes.iter().any(|&row| row != 0), "{vendor:?}: a picture with a body and eyes");
            }
        }
    }
    // The creature of the post's video is Claude's and nobody else's: every other agent keeps its own mark on a knob or a square.
    assert_eq!(pictures, [VendorId::Claude], "{pictures:?}");
    assert_eq!(VendorId::Claude.spec().effort_look.handle, Handle::Sprite(&CREATURE));
    assert_eq!(DEFAULT_EFFORT_LOOK.handle, Handle::Disc, "an agent with no card takes a plain knob");
}
