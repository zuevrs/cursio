//! The sentences of the window that say that something is missing or has failed, each with the way on after it (`build262`, the words of a no with a next
//! step). They are plain functions of data: the window's own tests of where each is shown stand beside the places that show them, and
//! `words_test.rs` reads the source for the rule that a new one says its way on too.

use super::agent_switch::agent_missing_words;
use super::handoff::{hand_off_failed_words, session_file_missing_words};
use super::update_window::{ANOTHER_WINDOW_WORDS, UNCHECKED_AGAIN_WORDS, update_failed_words};
use crate::chat_ui::side::{Why, folder_missing_words};
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;

#[test]
fn an_agent_that_is_not_installed_says_the_line_to_paste_or_where_to_look() {
    assert_eq!(
        agent_missing_words("Goose", Some("brew install block-goose-cli")),
        "Goose is not installed. The line that installs it is copied; paste it in a Terminal, then choose Goose again: brew install block-goose-cli"
    );
    assert_eq!(
        agent_missing_words("Delta", None),
        "Delta is not installed, and Cursio does not know a line that installs it. Install it the way its own page says, then choose it again; Settings, Agents lists the agents that Cursio can find"
    );
}

#[test]
fn an_update_that_stopped_says_that_retry_tries_again_unless_the_reason_says_it() {
    // MENDED to the new fact: after a stop the card's one button is `Retry` (`Choice::Retry`), and the sentence names it instead of `Update`, which the card does not show then.
    assert_eq!(update_failed_words("the download could not be started"), "The update stopped: the download could not be started. Press Retry to try again.");
    assert_eq!(update_failed_words("Bad checksum, so the file was removed."), "The update stopped: Bad checksum, so the file was removed. Press Retry to try again.", "one full stop, the reason's own taken off");
    assert_eq!(update_failed_words("the download did not come, so try again in a minute"), "The update stopped: the download did not come, so try again in a minute.", "a reason with its own step is not told twice");
    assert_eq!(update_failed_words("Cursio.exe is not beside the builds, so run the setup again"), "The update stopped: Cursio.exe is not beside the builds, so run the setup again.");
}

/// The reason is in the language of the window when the card is made, so the words that tell a reason with a step of its own from one without were the English ones of a sentence that was in Russian: the card
/// said to run the setup again and then to press `Retry`, which does not mend what the setup does, and told "try again in a minute" twice.
#[test]
fn a_reason_that_names_its_own_step_is_not_told_the_step_of_the_button_in_a_russian_window_either() {
    let _speaking = speak(Lang::Ru);
    let retry = tr!("Press Retry to try again");
    assert_ne!(retry, "Press Retry to try again", "the words of the button are in Russian");
    let with_a_step = [
        tr!(ANOTHER_WINDOW_WORDS).to_string(),
        tr!(UNCHECKED_AGAIN_WORDS).to_string(),
        tr!("the download did not come, so try again in a minute").to_string(),
        tr_f!("{stub} is not beside the builds, so run the setup again", stub = "cursio-launch.exe"),
    ];
    for why in with_a_step {
        let card = update_failed_words(&why);
        assert!(!card.contains(retry), "the button's step comes after a reason that says its own: {card}");
    }
    let card = update_failed_words(tr!("the download could not be started"));
    assert!(card.ends_with(&format!(". {retry}.")), "a reason with no step of its own still gets the button's: {card}");
}

#[test]
fn an_update_that_stopped_on_a_certificate_sends_a_mac_to_its_clock_and_any_other_road_failure_to_retry() {
    // MENDED to the new fact: the card is given the reason of a failure of the road without its own "The download did not finish:" (`download::stopped_shown`), which the stop says already.
    let road = |why: &str| update_failed_words(why);
    let step = if cfg!(target_os = "macos") { "Check the date and time of this Mac" } else { "Press Retry to try again" };
    assert_eq!(road("the certificate was not accepted (direct)"), format!("The update stopped: the certificate was not accepted (direct). {step}."));
    assert_eq!(road("no answer in time (direct)"), "The update stopped: no answer in time (direct). Press Retry to try again.");
    assert_eq!(road("the secure connection failed (direct)"), "The update stopped: the secure connection failed (direct). Press Retry to try again.");
}

#[test]
fn a_thread_whose_folder_is_gone_says_what_to_do_for_a_side_and_for_a_review() {
    assert_eq!(folder_missing_words(), "the folder this Thread works in is not there. Start a new Thread in the project to go on");
    assert_eq!(Why::NoFolder.words("Codex"), folder_missing_words(), "the side's refusal says it as the review does");
}

#[test]
fn a_session_that_cannot_be_read_for_a_hand_off_says_to_open_it_in_a_tab() {
    assert_eq!(
        session_file_missing_words(),
        "The file of that session is not on this computer: it cannot be read for a brief. Open the session in a tab, then hand it off from there"
    );
    assert_eq!(hand_off_failed_words(), "That session could not be read: nothing was handed off. Open the session in a tab, then hand it off from there");
}
