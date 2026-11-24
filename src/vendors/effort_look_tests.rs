//! The looks of the effort card (`effort_look`, one row on each agent's card): eleven agents with a look of their own (the nine that the table began with, Hermes Agent and Devin), two
//! palettes each, and no two looks that a person could take for each other. The card that draws them is `chat_ui::effort_card`, whose own tests say how a look is painted.
//! Droid and Antigravity, the tenth and the twelfth cards, have no show of their own and take the look of an agent with no card (`ON_THE_DEFAULT_LOOK` says why for each;
//! a new kind of show is a new drawing).

use super::effort_look::{EffortLook, Hue, Ramp, Show};
use super::*;
use std::collections::HashSet;

/// The cards that take the default look, the look of an agent with no card, because no show of their own was drawn for them. The list only shrinks: a card that is given a
/// look of its own leaves it, and every rule below holds for that card from then on. Mended to the new fact (the cards of Droid and Antigravity), which are the two so far:
/// Droid, because the names of its effort levels are the account's (its `-r` takes the levels of its model, and `droid exec --help` lists them for each model of a signed-in account; none was seen,
/// mended to the new fact on 2026-11-21); Antigravity, because every kind of show that the card draws is already some agent's.
const ON_THE_DEFAULT_LOOK: &[VendorId] = &[VendorId::Droid, VendorId::Antigravity];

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

// Mended to the new fact (b2795): the engine knows ten shows (`Show::ALL`): the nine that the table began with, and the courier, which Hermes Agent plays and no other card does. The ten
// first cards with a look of their own play ten different shows; Devin, the last of the eleven, plays a show that an agent before it plays (Comet, dsh's) and is told from that agent by its
// colours (the pin below), its knob and its ramp. A card after them has no show left to be its own, and a new kind is the drawing of the effort card and no work of a card.
/// The looks of the cards that have one of their own, which is every card but those on `ON_THE_DEFAULT_LOOK`: the show, the colours and the ramp that a person tells one agent by.
fn own_looks() -> Vec<(VendorId, EffortLook)> {
    looks().into_iter().filter(|(vendor, _)| !ON_THE_DEFAULT_LOOK.contains(vendor)).collect()
}

#[test]
fn every_one_of_the_nine_agents_has_a_look_and_each_plays_a_show_of_its_own() {
    let looks = looks();
    assert_eq!(looks.len(), all().len(), "a look for each card of the table");
    let own = own_looks();
    assert_eq!(own.len() + ON_THE_DEFAULT_LOOK.len(), VendorId::ALL.len(), "every card of the table has a look of its own, except the ones that take the default look");
    // MENDED to the new fact (b2795), over its lines: it said the first nine of them (one for each of the nine kinds) and now says the first ten, as the engine has a tenth kind and Hermes Agent plays it.
    let first_ten: HashSet<Show> = own.iter().take(Show::ALL.len()).map(|(_, look)| look.show).collect();
    assert_eq!(first_ten.len(), Show::ALL.len(), "no two of the first ten agents play the same show: {own:?}");
    let shows: HashSet<Show> = own.iter().map(|(_, look)| look.show).collect();
    // MENDED for the card of Devin, over its line, and again for the courier: the engine has ten kinds of show and the cards with a look of their own are eleven, so one of them plays a show that an
    // agent before it plays. It is the calm comet, which dsh and Devin play and the look of an agent with no card plays: Devin names no effort control whose stops a show would be drawn for, and
    // a new kind of show with nobody to play it would be a show for nothing. The other ten each keep one of their own.
    assert_eq!(shows.len(), 10, "the eleven cards with a look of their own play ten kinds, no more: {own:?}");
    assert_eq!(shows, Show::ALL.iter().copied().collect::<HashSet<_>>(), "and every kind that the engine knows is somebody's");
    for vendor in ON_THE_DEFAULT_LOOK {
        assert_eq!(vendor.spec().effort_look, DEFAULT_EFFORT_LOOK, "{vendor:?} is on the list of the cards that take the default look, so its card says that look");
    }
    let comets: Vec<VendorId> = looks.iter().filter(|(_, look)| look.show == Show::Comet).map(|(vendor, _)| *vendor).collect();
    // Mended to the new fact (b2795): Hermes Agent plays the courier, so the calm comet is played by four: dsh and Devin of their own, and Droid and Antigravity on the default look,
    // which is the comet. The courier is Hermes Agent's alone.
    assert_eq!(comets, [VendorId::Dsh, VendorId::Droid, VendorId::Antigravity, VendorId::Devin], "the one show that four cards play");
    let couriers: Vec<VendorId> = looks.iter().filter(|(_, look)| look.show == Show::Courier).map(|(vendor, _)| *vendor).collect();
    assert_eq!(couriers, [VendorId::Hermes], "and the show that one card plays");
}

#[test]
fn no_two_looks_are_alike_in_their_colours_on_either_ground_and_none_is_the_default_look() {
    let looks = own_looks();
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

/// The characters of the ramps from the lightest to the heaviest as a monospace font inks them, the rough order that a person would put them in:
/// the characters of a ramp must go through it from left to right.
const INK_ORDER: &str = ".:-~=+*xX#@";

#[test]
fn the_ramps_are_plain_ascii_one_cell_wide_and_each_goes_from_the_lightest_to_the_heaviest() {
    for ramp in Ramp::ALL {
        let chars = ramp.chars();
        assert!((4..=7).contains(&chars.len()), "{ramp:?}: {} characters; fewer than four make a poor gradient and the wave of a level change is timed for seven at most (`glyph_fill::MOST_LEVELS`)", chars.len());
        let mut last = None;
        for &ch in chars {
            assert!(ch.is_ascii_graphic(), "{ramp:?}: `{ch}` is not printable ASCII, or is a space");
            let at = INK_ORDER.find(ch).unwrap_or_else(|| panic!("{ramp:?}: `{ch}` is not a character whose weight is known; add it to INK_ORDER in its place"));
            assert!(last.is_none_or(|before| before < at), "{ramp:?}: `{ch}` is not heavier than the one before it");
            last = Some(at);
        }
    }
    assert_eq!(Ramp::ALL.iter().collect::<HashSet<_>>().len(), Ramp::ALL.len(), "no ramp is listed twice");
    assert_eq!(Ramp::ALL.iter().map(|ramp| ramp.chars()).collect::<HashSet<_>>().len(), Ramp::ALL.len(), "and no two ramps are the same characters");
}

#[test]
fn every_ramp_is_somebodys_two_or_three_ramps_serve_the_nine_agents_and_the_card_that_is_not_one_takes_the_calm_one() {
    let used: HashSet<Ramp> = looks().iter().map(|(_, look)| look.ramp).collect();
    assert_eq!(used, Ramp::ALL.iter().copied().collect::<HashSet<_>>(), "every ramp that the field knows is some agent's");
    assert!((2..=3).contains(&used.len()), "two or three looks of the field in all, so that an agent's field is its own and the nine are not nine different scales");
    assert_eq!(DEFAULT_EFFORT_LOOK.ramp, Ramp::Dots, "an agent with no card takes the calm specks");
    assert!(DEFAULT_EFFORT_LOOK.ramp.chars().len() >= 4);
}

/// Which agent has which ramp, as a fact of the table: a change here is a deliberate one.
#[test]
fn each_agent_has_the_ramp_that_goes_with_its_show() {
    let table: Vec<(VendorId, Ramp)> = looks().into_iter().map(|(vendor, look)| (vendor, look.ramp)).collect();
    let expected = [
        (VendorId::Claude, Ramp::Blocks),
        (VendorId::Codex, Ramp::Strokes),
        (VendorId::Omp, Ramp::Dots),
        (VendorId::Pi, Ramp::Strokes),
        (VendorId::Cursor, Ramp::Dots),
        (VendorId::OpenCode, Ramp::Blocks),
        (VendorId::Gemini, Ramp::Dots),
        (VendorId::Grok, Ramp::Blocks),
        (VendorId::Dsh, Ramp::Dots),
        // Droid takes the calm specks of an agent with no card (mended to the new fact).
        (VendorId::Droid, Ramp::Dots),
        // Mended to the new fact: Hermes Agent is the eleventh card; its strokes are Codex's and pi's, the second of the three looks of the field.
        (VendorId::Hermes, Ramp::Strokes),
        // On the default look: its calm specks.
        (VendorId::Antigravity, Ramp::Dots),
        (VendorId::Devin, Ramp::Dots),
    ];
    for (vendor, ramp) in expected {
        assert!(table.contains(&(vendor, ramp)), "{vendor:?} has the ramp {ramp:?}: {table:?}");
    }
    assert_eq!(table.len(), expected.len());
}

#[test]
fn only_a_card_whose_pages_list_no_levels_takes_the_default_look_and_it_takes_all_of_it() {
    for (vendor, look) in looks() {
        assert_eq!(look == DEFAULT_EFFORT_LOOK, ON_THE_DEFAULT_LOOK.contains(&vendor), "{vendor:?}: a look of its own, or the default and a place in the list above");
    }
    // The agent that takes it has no word for a top stop and nothing that forces a level: the card has nothing that says one.
    for vendor in ON_THE_DEFAULT_LOOK {
        assert!(vendor.spec().effort_look.word.is_none() && vendor.spec().forced_effort.is_none(), "{vendor:?}");
    }
}
