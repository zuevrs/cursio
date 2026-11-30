//! The corner mark of a tile of the strip (`design58_rail_modern_look`, way A): a disc for each state that has one, a thin ring standing out of it only where a
//! person is wanted, and a box that stays inside the strip's column. One test for the rule, which is a table.

use super::*;
use crate::mark::Status;
use crate::rail::{DOT, PILL_PAD, PILL_WIDTH, TILE};

#[test]
fn a_state_that_wants_the_person_has_a_ring_round_its_disc_and_the_others_have_none() {
    // What each state draws at the corner of its tile: the disc and the ring, or the loader (a hollow ring where it stands still).
    let table = [
        (Status::Needs, true, true, false),
        (Status::Failed, true, true, false),
        (Status::Limit, true, true, false),
        (Status::Unseen, true, false, false),
        (Status::Working, false, false, true),
    ];
    for (status, disc, ring, hollow) in table {
        let drawn = corner::corner_of(status);
        assert_eq!((drawn.disc, drawn.ring, drawn.hollow), (disc, ring, hollow), "{status:?}: the disc, the ring and the still loader it draws");
        assert_eq!(drawn.disc, !drawn.hollow, "{status:?}: a state is a disc or a loader, never both");
        // The ring is for exactly what is more pressing than a finish nobody has seen: the order of `Status` is the order of what a person looks at first.
        assert_eq!(drawn.ring, status < Status::Unseen, "{status:?}: a ring where a person is wanted");
    }
    // The box of the mark is the disc, its halo and the ring, and it stands out of the tile's corner by less than the strip leaves round the tile: at the side
    // the column's inside less the tile, halved, and over the first tile the pad of the strip and the plate round the tile.
    let (plain, ringed) = (corner::Corner { disc: true, ring: false, hollow: false }, corner::Corner { disc: true, ring: true, hollow: false });
    assert!(corner::across(ringed) > corner::across(plain), "the ring takes room outside the halo");
    let side = (PILL_WIDTH as f32 - 2.0 - TILE as f32) / 2.0;
    let top = PILL_PAD as f32 + (DOT as f32 - TILE as f32) / 2.0;
    for corner in [plain, ringed] {
        assert!(corner::reach(corner) > 0.0, "the mark stands out of the corner, it is not inside it: {corner:?}");
        assert!(corner::reach(corner) <= side - 1.0 && corner::reach(corner) <= top - 1.0, "{corner:?} reaches {} of {side} at the side and {top} at the top", corner::reach(corner));
    }
    // The colours are the states' own dots (never the colour of words), and a state that is pressing is not the colour of one that only informs.
    for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(Status::Needs.colour(theme), Status::Limit.colour(theme), "a limit is the amber of waiting, never the red of what is broken");
        assert_ne!(Status::Failed.colour(theme), Status::Needs.colour(theme));
        assert_ne!(Status::Unseen.colour(theme), Status::Needs.colour(theme));
    }
}

#[test]
fn the_corner_draws_the_ring_of_work_for_exactly_the_state_that_the_one_function_says_is_the_ring() {
    for status in [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working] {
        assert_eq!(corner::corner_of(status).hollow, status.is_ring(), "{status:?}: the corner and the head of the card and the Board's foot are one rule");
    }
}
