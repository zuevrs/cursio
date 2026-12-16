//! The looks of the effort card (`effort_look`, one row on each agent's card): eleven agents with a look of their own (the nine that the table began with, Hermes Agent and Devin), a
//! show and a handle each. The colour is the theme's one accent and no agent's. The card that draws them is `chat_ui::effort_card`, whose own tests say how a look is painted.
//! Droid and Antigravity, the tenth and the twelfth cards, have no show of their own and take the look of an agent with no card (`ON_THE_DEFAULT_LOOK` says why for each;
//! a new kind of show is a new drawing).

use super::effort_look::{EffortLook, Show};
use super::*;
use std::collections::HashSet;

/// The cards that take the default look, the look of an agent with no card, because no show of their own was drawn for them. The list only shrinks: a card that is given a
/// look of its own leaves it, and every rule below holds for that card from then on. Mended to the new fact (the cards of Droid and Antigravity), which are the two so far:
/// Droid, because the names of its effort levels are the account's (its `-r` takes the levels of its model, and `droid exec --help` lists them for each model of a signed-in account; none was seen,
/// mended to the new fact on 2026-11-21); Antigravity, because every kind of show that the card draws is already some agent's. The table of what the cards say (`parity_tests`) reads its
/// empty effort cells from this list, since a look that equals the default no longer tells a card with no show of its own from one that names the calm comet itself (dsh and Devin).
pub(super) const ON_THE_DEFAULT_LOOK: &[VendorId] = &[VendorId::Droid, VendorId::Antigravity];

fn looks() -> Vec<(VendorId, EffortLook)> {
    all().iter().map(|&vendor| (vendor, vendor.spec().effort_look)).collect()
}

// Mended to the new fact (b2795): the engine knows ten shows (`Show::ALL`): the nine that the table began with, and the courier, which Hermes Agent plays and no other card does. The ten
// first cards with a look of their own play ten different shows; Devin, the last of the eleven, plays a show that an agent before it plays (Comet, dsh's) and is told from that agent by its
// mark, which stands on its handle. A card after them has no show left to be its own, and a new kind is the drawing of the effort card and no work of a card.
/// The looks of the cards that have one of their own, which is every card but those on `ON_THE_DEFAULT_LOOK`: the show and the handle that a person tells one agent by.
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

#[test]
fn a_card_whose_pages_list_no_levels_takes_the_default_look_and_it_takes_all_of_it() {
    // MENDED to the new fact, over its lines: it said that a look is the default look if and only if the card is on the list. The agents' colours told dsh and Devin from the default look,
    // and the colours are one accent now, so those two play the same comet on a knob and are the default look too; what holds is that every card on the list takes all of it.
    for vendor in ON_THE_DEFAULT_LOOK {
        assert_eq!(vendor.spec().effort_look, DEFAULT_EFFORT_LOOK, "{vendor:?} is on the list of the cards that take the default look");
    }
    // The agent that takes it has no word for a top stop and nothing that forces a level: the card has nothing that says one.
    for vendor in ON_THE_DEFAULT_LOOK {
        assert!(vendor.spec().effort_look.word.is_none() && vendor.spec().forced_effort.is_none(), "{vendor:?}");
    }
    for (vendor, look) in looks() {
        if look == DEFAULT_EFFORT_LOOK && !ON_THE_DEFAULT_LOOK.contains(&vendor) {
            assert!(matches!(vendor, VendorId::Dsh | VendorId::Devin), "{vendor:?} plays the default comet on a knob of its own accord: only dsh and Devin do");
        }
    }
}
