//! The words of the screens that the real Devin CLI drew (3000.14.30821, 2026-11-21, with no account of anybody's), and what the card and the screen reader of Cursio make of them.
//!
//! These are WORDS, not drawings: the lines are what each screen said, in the order it said them, and where a mark stood (a cursor, a number, a box) was in a capture that is not part of
//! this repository, so nothing below depends on a mark. A test that needs the SHAPE of the trust question (whether the typing guard holds a first prompt back while it is up) cannot be
//! written from these, and is owed to the capture.

use super::VendorId;
use crate::agent_sense::{self, Seen};

/// What it draws until it is signed in (the WALL): a choice of three ways to log in, and the key that leaves.
const WALL: &str = "\
How would you like to log in?
Log in with browser
Paste a token manually
Log in with Windsurf for Enterprise
esc cancel
";

/// What it draws first once it is signed in and the folder is one it has not met: the sign-in is told done, and the trust of the folder is asked.
const TRUST: &str = "\
Logged in.
Do you trust the authors of this directory?
Yes, trust
No, exit
";

/// What it draws when it is READY: its title and version, the line where a message is typed, and the foot with the model's name and the keys. The model's name is the one that the run happened to
/// have (`SWE-1.6 Fast`), a setting of that account and not a fact of the program.
const READY: &str = "\
Devin CLI
v3000.14.30821
Ask Devin to build features, fix bugs, or work on your code
SWE-1.6 Fast
Use Shift+Tab to cycle permission modes, and /plan and /ask to switch profiles
";

fn card() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

#[test]
fn the_wall_is_what_the_card_tells_a_person_to_sign_in_past_and_it_names_the_same_login() {
    // The line that the card gives for signing in is the program's own command, and the wall offers that login in its first way (a browser opens).
    assert_eq!(card().sign_in, "devin auth login");
    assert!(WALL.contains("log in") && WALL.contains("browser"), "the wall offers the browser way first");
    // Its other way over ssh, where no browser can open, is on its page (`--force-manual-token-flow`), and the wall offers it as pasting a token.
    assert!(WALL.contains("Paste a token manually"));
    assert!(card().first_screen.signed_in.vars.contains(&"WINDSURF_API_KEY"), "the one thing that says it is signed in is a key in the environment");
}

#[test]
fn what_setting_it_up_gives_is_what_every_agent_with_hooks_gives_and_its_program_must_be_here() {
    let first = card().first_screen;
    assert_eq!(first.gives, "Shows when it works, waits for you or asks");
    assert!(!first.tells_by_itself, "a pane of its own screen is told by its hooks, and not by itself");
    assert!(first.needs_its_program, "the folder `~/.config/devin` stays when the program is gone");
    // `PermissionRequest` is the event that says it asks, and no run made one: the card says it on its page's word, and this is the one place that says it was not seen.
    assert!(first.tells_when_it_asks, "STANDARD's true, resting on the page and not on a run");
    assert!(super::devin::DEVIN_EVENTS.contains(&"PermissionRequest"));
}

#[test]
fn a_pane_at_the_wall_at_the_trust_question_or_at_the_ready_screen_is_not_guessed_to_be_at_work_or_asking() {
    // `agent_sense::seen` is what Cursio goes by for an agent that says nothing (its hooks are not set up yet): none of the three says "esc to interrupt" or one of the words of a permission,
    // so none is read as work or as an ask. The trust question IS a question for the person; that the guess does not see it is a gap that was found by writing this and is not mended here, for
    // what it would read is the capture's marks (see the header).
    for (name, screen) in [("the wall", WALL), ("the trust question", TRUST), ("the ready screen", READY)] {
        assert_eq!(agent_sense::seen(screen), None::<Seen>, "{name}");
    }
}
