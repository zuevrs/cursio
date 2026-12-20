//! What stands behind a no that macOS says to Screen Recording and what the two places of Settings make of it (`screen_behind`), without a window: how each answer of a new program of the same code
//! is told, what the page of the permissions says of the screen for each of them and what its button is, what the row under `Also the screen` of the Tools page says and asks for, and that nothing is
//! ever read as allowed but the system's own yes to this copy. macOS is never asked: `Standings` is made by hand.

use crate::screen::leave::{Build, Signature};
use crate::screen::{Access, Leave};
use crate::settings_ui::permissions_page::{Permission, Standing, Standings, button_of};
use crate::settings_ui::screen_behind::{Behind, to_allow, tools_said};
use crate::speech;
use crate::widgets::Kind;

const NONE: Access = Access { recording: false, accessibility: false };
const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };
const MOUSE_ONLY: Access = Access { recording: false, accessibility: true };

const EVERY_ANSWER: [Behind; 4] = [Behind::Looking, Behind::Refused, Behind::Reopen, Behind::Unchecked];

/// A look at the Mac that says `screen` and, of a no to the screen, `behind`, as the page makes it: what is allowed in it is kept.
fn looked(screen: Access, behind: Behind) -> Standings {
    let mut look = Standings { screen, behind, voice: speech::Standing::GIVEN, banners: Some(2), was: Vec::new() };
    look.remember();
    look
}

#[test]
fn only_the_new_programs_yes_is_a_leave_that_waits_for_a_reopen_and_only_a_check_that_could_not_be_made_is_unchecked() {
    let copy = Build { trial: true, bundled: true, signature: Signature::AdHoc };
    assert_eq!(Behind::of(&Leave::Restart), Behind::Reopen);
    assert_eq!(Behind::of(&Leave::Unknown), Behind::Unchecked);
    for refused in [Leave::Refused, Leave::OtherCopy(copy), Leave::NoList("no list".to_string()), Leave::Given, Leave::Unasked] {
        assert_eq!(Behind::of(&refused), Behind::Refused, "{refused:?} is a refusal here and nothing else");
    }
}

#[test]
fn the_new_program_is_asked_about_a_no_that_nothing_is_told_of_and_about_nothing_else() {
    assert!(Behind::Looking.is_to_ask(false), "a no with nothing told of why is to be asked about");
    assert!(!Behind::Looking.is_to_ask(true), "where the system says yes to this copy nothing is asked");
    for told in [Behind::Refused, Behind::Reopen, Behind::Unchecked] {
        assert!(!told.is_to_ask(false), "{told:?} is told already, and a look that could not be made is asked again when what was kept of it has run out");
        assert!(!told.is_to_ask(true), "{told:?} with a yes of the system");
    }
}

#[test]
fn a_screen_that_waits_for_a_reopen_is_told_so_and_the_mouse_and_the_keyboard_stand_as_the_system_says() {
    for (access, mouse) in [(NONE, Standing::NotAllowed), (MOUSE_ONLY, Standing::Allowed)] {
        let look = looked(access, Behind::Reopen);
        assert_eq!(look.of(Permission::ScreenRecording), Standing::Reopen, "{access:?}");
        assert_eq!(look.of(Permission::Accessibility), mouse, "the mouse and the keyboard are their own answer, whatever stands behind the screen's: {access:?}");
    }
    assert_eq!(Standing::Reopen.word(), "reopen");
    assert_eq!(Standing::Reopen.shown(), "Reopen Cursio to use Screen Recording", "the words that the list of the screen button of a Thread says");
}

#[test]
fn nothing_is_told_as_allowed_but_the_systems_yes_to_this_copy_and_that_yes_is_never_taken_back() {
    for behind in EVERY_ANSWER {
        let no = looked(NONE, behind);
        assert_ne!(no.of(Permission::ScreenRecording), Standing::Allowed, "a no with {behind:?} behind it is not allowed");
        assert!(!no.was.contains(&Permission::ScreenRecording), "{behind:?}: a leave that waits for a reopen is not noted as one that was allowed");
        let yes = looked(SCREEN_ONLY, behind);
        assert_eq!(yes.of(Permission::ScreenRecording), Standing::Allowed, "the yes of the system to this copy stands whatever was asked behind it: {behind:?}");
    }
}

#[test]
fn a_no_that_nothing_is_told_of_or_that_is_a_refusal_is_the_no_it_always_was_and_a_check_that_could_not_be_made_is_not_told_as_either() {
    for behind in [Behind::Looking, Behind::Refused] {
        assert_eq!(looked(NONE, behind).of(Permission::ScreenRecording), Standing::NotAllowed, "{behind:?}");
    }
    assert_eq!(looked(NONE, Behind::Unchecked).of(Permission::ScreenRecording), Standing::Unknown);
    // Switched off while Cursio ran stays what it was, where a refusal is what stands behind the no.
    let before = looked(Access::ALL, Behind::Looking);
    let after = |behind| looked(NONE, behind).after(&before);
    for behind in [Behind::Looking, Behind::Refused] {
        assert_eq!(after(behind).of(Permission::ScreenRecording), Standing::Revoked, "{behind:?}");
    }
    // A leave that was switched off and on again while Cursio ran waits for a reopen: that is the one step, and the switch in System Settings is on already. A check that could not be made says no more than that.
    assert_eq!(after(Behind::Reopen).of(Permission::ScreenRecording), Standing::Reopen);
    assert_eq!(after(Behind::Unchecked).of(Permission::ScreenRecording), Standing::Unknown);
}

#[test]
fn a_screen_that_waits_for_a_reopen_has_no_button_and_a_check_that_could_not_be_made_has_the_quiet_one() {
    let pane = Some(("Open System Settings", Kind::Quiet));
    assert_eq!(button_of(Permission::ScreenRecording, Standing::Reopen), None, "there is nothing left to switch in System Settings");
    assert_eq!(button_of(Permission::ScreenRecording, Standing::Unknown), pane, "the way to the pane is there, to look");
    assert_eq!(button_of(Permission::Accessibility, Standing::NotAllowed), Some(("Open System Settings", Kind::Secondary)), "the mouse and the keyboard have their own");
}

#[test]
fn the_dump_says_a_screen_that_waits_for_a_reopen_by_a_word_of_its_own() {
    let told = looked(NONE, Behind::Reopen).line();
    assert!(told.contains("screen-recording reopen; accessibility not-allowed;"), "{told}");
}

#[test]
fn the_row_of_the_tools_page_says_what_it_always_said_where_nothing_but_a_refusal_stands_behind_the_no() {
    for behind in [Behind::Looking, Behind::Refused] {
        for access in [NONE, SCREEN_ONLY, MOUSE_ONLY] {
            assert_eq!(tools_said(access, behind).as_deref(), access.sentence(), "{access:?} with {behind:?}");
        }
    }
    for behind in EVERY_ANSWER {
        assert_eq!(tools_said(Access::ALL, behind), None, "nothing is said where both are allowed: {behind:?}");
        assert_eq!(tools_said(SCREEN_ONLY, behind).as_deref(), SCREEN_ONLY.sentence(), "the yes of the system to the screen stands: {behind:?}");
    }
}

#[test]
fn the_row_of_the_tools_page_says_the_words_of_the_list_of_the_screen_button_and_keeps_the_mouse_and_the_keyboard_apart() {
    assert_eq!(tools_said(MOUSE_ONLY, Behind::Reopen).as_deref(), Some("Reopen Cursio to use Screen Recording"));
    assert_eq!(
        tools_said(NONE, Behind::Reopen).as_deref(),
        Some("Reopen Cursio to use Screen Recording. Cursio cannot use the mouse and keyboard until macOS allows Accessibility."),
        "what is missing of the mouse and the keyboard is still said, in its own sentence"
    );
    assert_eq!(tools_said(MOUSE_ONLY, Behind::Unchecked).as_deref(), Some("What macOS allows could not be checked"));
    assert_eq!(
        tools_said(NONE, Behind::Unchecked).as_deref(),
        Some("What macOS allows could not be checked. Cursio cannot use the mouse and keyboard until macOS allows Accessibility.")
    );
}

#[test]
fn the_button_of_the_tools_page_asks_for_nothing_for_a_screen_that_waits_for_a_reopen_and_for_the_rest_as_it_did() {
    assert_eq!(to_allow(MOUSE_ONLY, Behind::Reopen), Access::ALL, "nothing is left to ask: the row has no button");
    assert_eq!(to_allow(NONE, Behind::Reopen), SCREEN_ONLY, "only the mouse and the keyboard are asked for, and the first missing is theirs");
    for behind in [Behind::Looking, Behind::Refused, Behind::Unchecked] {
        for access in [NONE, SCREEN_ONLY, MOUSE_ONLY, Access::ALL] {
            assert_eq!(to_allow(access, behind), access, "{access:?} with {behind:?} asks for what is missing, as it always did");
        }
    }
    assert_eq!(to_allow(SCREEN_ONLY, Behind::Reopen), SCREEN_ONLY, "the yes of the system to the screen stands");
}
