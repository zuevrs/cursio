//! What the Command line row says and offers for each way the command can stand (build84, c1). The row's words are data here, so the
//! tests need no window: `row_view` is the whole mapping from the state of `command_link` to the words and the buttons.

use super::*;
use std::collections::HashSet;
use std::path::PathBuf;

fn home() -> PathBuf {
    PathBuf::from("/Users/me")
}

fn view(state: State) -> RowView {
    row_view(Some(&state), None, &home(), &Facts::default())
}

#[test]
fn while_the_shell_is_asked_the_row_says_it_looks_and_has_no_button() {
    let looking = row_view(None, None, &home(), &Facts::default());
    assert_eq!(looking.detail, "Looking at your shell\u{2026}");
    assert!(looking.presses.is_empty(), "nothing can be pressed before the state is known");
    assert!(!looking.wrong);
    assert_eq!(looking.describe, "checking");
}

#[test]
fn a_missing_command_with_a_place_offers_one_button_and_names_the_place_from_home() {
    let missing = view(State::Missing { place: Some(PathBuf::from("/Users/me/.local/bin")) });
    assert_eq!(missing.presses, vec![Press::Install]);
    assert!(missing.detail.contains("~/.local/bin"), "the folder is said as a person says it: {}", missing.detail);
    assert!(!missing.detail.contains("/Users/me"), "the home folder is never spelled out: {}", missing.detail);
    assert_eq!(missing.describe, "missing, place ~/.local/bin");
    assert!(!missing.wrong);
}

#[test]
fn a_missing_command_with_no_place_gives_the_command_to_copy_and_no_install() {
    let missing = view(State::Missing { place: None });
    assert_eq!(missing.presses, vec![Press::Copy], "an install that cannot be done is not offered");
    assert!(missing.detail.contains("without a password"), "{}", missing.detail);
    assert_eq!(missing.describe, "missing, no place");
}

#[test]
fn a_linked_command_says_where_and_offers_only_the_way_back() {
    let linked = view(State::Linked { at: PathBuf::from("/usr/local/bin/cursio") });
    assert_eq!(linked.presses, vec![Press::Remove]);
    assert_eq!(linked.detail, "On your PATH: /usr/local/bin/cursio goes to this app");
    assert_eq!(linked.describe, "linked, /usr/local/bin/cursio");
}

#[test]
fn a_stale_link_names_the_app_it_goes_to_and_offers_repair_before_remove() {
    let stale = view(State::Stale {
        at: PathBuf::from("/Users/me/.local/bin/cursio"),
        to: PathBuf::from("/Applications/Cursio Old.app/Contents/MacOS/cursio"),
    });
    assert_eq!(stale.presses, vec![Press::Repair, Press::Remove], "the way forward comes first");
    assert_eq!(stale.detail, "~/.local/bin/cursio goes to /Applications/Cursio Old.app, which is not this app");
    assert_eq!(stale.describe, "stale, ~/.local/bin/cursio to /Applications/Cursio Old.app/Contents/MacOS/cursio");
}

#[test]
fn a_command_that_is_not_ours_is_left_alone_and_has_no_button() {
    let elsewhere = view(State::Elsewhere { at: PathBuf::from("/opt/homebrew/bin/cursio") });
    assert!(elsewhere.presses.is_empty(), "a file that is not Cursio's own link is never touched, so nothing is offered");
    assert_eq!(elsewhere.detail, "/opt/homebrew/bin/cursio runs when you type cursio: Cursio leaves it as it is");
    assert_eq!(elsewhere.describe, "elsewhere, /opt/homebrew/bin/cursio");
}

#[test]
fn a_cursio_that_is_not_in_applications_says_when_it_will_work() {
    let outside = view(State::NotInApplications);
    assert!(outside.presses.is_empty());
    assert_eq!(outside.detail, "Available when Cursio is in Applications");
    assert_eq!(outside.describe, "not in applications");
}

#[test]
fn a_shell_that_did_not_answer_offers_to_ask_again() {
    let unknown = view(State::Unknown);
    assert_eq!(unknown.presses, vec![Press::Again]);
    assert!(unknown.detail.contains("could not ask your shell"), "{}", unknown.detail);
    assert_eq!(unknown.describe, "unknown");
}

#[test]
fn what_a_press_said_takes_the_place_of_the_words_and_is_kept_in_the_line_a_script_reads() {
    let state = State::Linked { at: PathBuf::from("/Users/me/.local/bin/cursio") };
    let said = ("Linked cursio at ~/.local/bin/cursio: type cursio in a terminal.".to_string(), false);
    let after = row_view(Some(&state), Some(&said), &home(), &Facts::default());
    assert_eq!(after.detail, said.0);
    assert!(!after.wrong);
    assert_eq!(after.presses, vec![Press::Remove], "the buttons still follow how things stand");
    assert_eq!(after.describe, format!("linked, ~/.local/bin/cursio, said \"{}\"", said.0));

    let wrong = ("Cursio could not link it: the folder is not open to it.".to_string(), true);
    let failed = row_view(Some(&State::Missing { place: Some(PathBuf::from("/Users/me/bin")) }), Some(&wrong), &home(), &Facts::default());
    assert!(failed.wrong, "a refusal is drawn in the colour of a fault");
    assert_eq!(failed.presses, vec![Press::Install], "and the person can try again");
}

#[test]
fn the_app_that_a_link_goes_to_is_named_by_its_bundle_not_its_program() {
    assert_eq!(app_of(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio")), Path::new("/Applications/Cursio.app"));
    assert_eq!(app_of(Path::new("/Users/me/Applications/Cursio.app/Contents/MacOS/cursio")), Path::new("/Users/me/Applications/Cursio.app"));
    // A path too short to have three parents is named as it is rather than guessed at.
    assert_eq!(app_of(Path::new("cursio")), Path::new("cursio"));
}

#[test]
fn every_button_has_its_own_words_and_its_own_name_for_a_script() {
    let all = [Press::Install, Press::Repair, Press::Remove, Press::Copy, Press::Again];
    let labels: HashSet<_> = all.iter().map(|press| press.label()).collect();
    let probes: HashSet<_> = all.iter().map(|press| press.probe()).collect();
    assert_eq!(labels.len(), all.len(), "two buttons with the same words cannot be told apart by a person");
    assert_eq!(probes.len(), all.len(), "two buttons with the same name cannot be told apart by a script");
    assert!(probes.iter().all(|probe| probe.starts_with("command-line-")), "{probes:?}");
    assert_eq!(Press::Install.label(), "Install the cursio command", "the words the owner asked for");
}

#[test]
fn only_the_way_forward_is_drawn_as_a_button_and_the_way_back_stays_quiet() {
    assert_eq!(Press::Install.kind(), Kind::Secondary);
    assert_eq!(Press::Repair.kind(), Kind::Secondary);
    for press in [Press::Remove, Press::Copy, Press::Again] {
        assert_eq!(press.kind(), Kind::Quiet, "{press:?}");
    }
}

#[test]
fn the_row_is_found_by_the_words_a_person_would_search_for() {
    for word in ["cursio", "path", "symlink", "homebrew", "install", "remove", "repair", "shell"] {
        assert!(COMMAND_LINE_WORDS.contains(word), "a search for {word} should find the Command line row");
    }
    assert_eq!(COMMAND_LINE_TITLE, "Command line");
}
