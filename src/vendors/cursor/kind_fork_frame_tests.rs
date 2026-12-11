//! What the unified program has on its own screen that Cursor's older one had not: a fork of a session (`--resume ID --fork-session`, which its help lists beside `--resume`) and the box that it draws around the
//! words that a person has typed and not sent (the frame of `draft_frame`). Both belong to the program and not to the card, so the card of Cursor Agent says them only where the program on this computer is the
//! unified one (`fork_here`, `draft_frame_here`); a computer that has the older program, or has not said which it has, is given what the card ever said. No program is started: `forced` says what a test's
//! computer has.

use super::*;
use crate::handoff::{Capabilities, Route, fork_route};
use crate::sessions::Product;
use crate::vendors::draft_frame::read_at;
use crate::vendors::real_screens_tests::screens_of;

const ID: &str = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";

#[test]
fn the_unified_program_forks_on_its_own_screen_by_the_flag_beside_resume_and_the_older_one_has_no_way() {
    let command = |product: Product| fork_route(product, None, ID).and_then(|route| route.command(product, ID));
    {
        let _is = forced(ProgramKind::Unified);
        assert_eq!(fork_route(Product::Cursor, None, ID), Some(Route::ResumeFlag(vec!["--resume".into(), ID.into(), "--fork-session".into()])));
        assert_eq!(command(Product::Cursor).as_deref(), Some("cursor-agent --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 --fork-session"));
        // A Thread of it forks over its protocol only where its handshake says it can, and the unified program's says it cannot (the real run of 2026-12-11), so the flag is for its own screen and
        // for the row of a session that is over, and a Thread that is told no fork has none.
        assert_eq!(fork_route(Product::Cursor, Some(Capabilities { fork: false }), ID), None);
        assert_eq!(fork_route(Product::Cursor, Some(Capabilities { fork: true }), ID), Some(Route::AcpFork));
    }
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert_eq!(fork_route(Product::Cursor, None, ID), None, "{kind:?}: Cursor's own program has no such word");
        assert_eq!(command(Product::Cursor), None, "{kind:?}");
    }
    // Hostile: an id that could not be one is no session to fork, whichever program it is.
    let _is = forced(ProgramKind::Unified);
    for id in ["--dangerously-skip-permissions", "a b", ""] {
        assert_eq!(fork_route(Product::Cursor, None, id), None, "{id:?}");
    }
}

#[test]
fn what_the_card_says_of_a_fork_is_cursors_alone_and_follows_the_program_only_for_cursor() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unified, ProgramKind::Unknown] {
        let _is = forced(kind);
        for id in VendorId::ALL {
            let card = id.spec();
            if id != VendorId::Cursor {
                assert_eq!(card.fork_here(), card.session.fork, "{id:?} with {kind:?}: the program that Cursor Agent is changes no other card");
            }
        }
    }
    // The card's own field is the older program's, which is what `here` is read against.
    assert_eq!(VendorId::Cursor.spec().session.fork, LEGACY.fork);
    assert_ne!(UNIFIED.fork, LEGACY.fork);
}

#[test]
fn the_unified_program_has_the_box_that_grok_draws_and_the_older_one_has_none() {
    {
        let _is = forced(ProgramKind::Unified);
        let frame = VendorId::Cursor.spec().draft_frame_here().expect("a frame for the unified program");
        assert_eq!(frame, &crate::vendors::grok::DRAFT_FRAME);
        // The reader finds on the recorded screens of the program that the Grok card has what is typed in the box, and nothing where nothing is typed: the table's own words, row by row. The unified
        // program's own screen is owed a capture of its own (`owed_runs`); until then this is what a recorded box of the same program is read as.
        let (mut count, mut wrong) = (0, Vec::new());
        for screen in screens_of("grok") {
            count += 1;
            let got = read_at(frame, screen.text, screen.columns, screen.cursor());
            if got.as_deref() != screen.words {
                wrong.push(format!("{}: found {:?}, the table says {:?}", screen.label(), got, screen.words));
            }
        }
        assert!(count > 0, "the table has rows of grok");
        assert!(wrong.is_empty(), "{} of {count} screens read wrong:\n{}", wrong.len(), wrong.join("\n"));
    }
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert_eq!(VendorId::Cursor.spec().draft_frame_here(), None, "{kind:?}: Cursor's own program draws no box");
    }
}

#[test]
fn the_box_of_the_unified_program_finds_no_words_on_the_screens_of_the_older_one_and_no_other_card_follows_the_program() {
    // A computer whose answer is out of date (the program was changed under the memo of a minute) must not be given words that are not there: the older program draws an arrow and the words after it, and
    // no rounded box, so a reader of the box finds nothing on any of its recorded screens, typed or empty.
    let frame = &crate::vendors::grok::DRAFT_FRAME;
    let mut count = 0;
    for screen in screens_of("cursor") {
        count += 1;
        assert_eq!(read_at(frame, screen.text, screen.columns, screen.cursor()), None, "{}", screen.label());
    }
    assert!(count > 0, "the table has rows of cursor");
    for kind in [ProgramKind::Legacy, ProgramKind::Unified, ProgramKind::Unknown] {
        let _is = forced(kind);
        for id in VendorId::ALL {
            let card = id.spec();
            if id != VendorId::Cursor {
                assert_eq!(card.draft_frame_here(), card.draft_frame, "{id:?} with {kind:?}");
            }
        }
    }
}
