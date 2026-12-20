//! What a pane says of a press that it reads by itself (`Reads`) and how that changes the answer: a recipient takes the place of the one a pane has at rest only where no command has the press and no listener of the
//! window took it first, a command of the pane's own is the last that has the press and is named once, and each recipient has a line of its own that names the key. Pure logic: nothing here is a window.

use super::{Holder, Place, Reads, Said, Starts, Where};
use std::collections::HashSet;

const RECIPIENTS: [Where; 7] = [Where::CopyMode, Where::Completion, Where::AltKey, Where::OptionText, Where::Question, Where::Replay, Where::Composing];

fn said(goes_to: Option<Where>) -> Said {
    Said { received: "Ctrl-Q".to_string(), holders: Vec::new(), starts: None, goes_to, cost: None }
}

fn clear_screen() -> Holder {
    Holder { title: "Clear screen".to_string(), place: Some(Place::Terminal), bound: None }
}

#[test]
fn a_recipient_takes_the_place_of_the_one_a_pane_has_at_rest_only_where_nothing_else_has_the_press() {
    for recipient in RECIPIENTS {
        let at_rest = said(Some(Where::Terminal));
        let told = at_rest.clone().read_by(Reads::GivenTo(recipient));
        assert_eq!(told.goes_to, Some(recipient), "{recipient:?}: no command has the press, so the pane's own reading says who gets it");
        assert!(told.holders.is_empty() && told.starts.is_none(), "{recipient:?}: and nothing else is said of it");

        // A command has the press: it runs first, and the pane is given nothing whatever the pane says of it.
        let held = Said { holders: vec![clear_screen()], goes_to: None, ..at_rest.clone() };
        assert_eq!(held.clone().read_by(Reads::GivenTo(recipient)), held, "{recipient:?}: a command that has the press is told as it was");

        // The window's own listener took it before the keymap did: the pane never gets it.
        let taken = Said { starts: Some(Starts::Prefix), goes_to: None, ..at_rest };
        assert_eq!(taken.clone().read_by(Reads::GivenTo(recipient)), taken, "{recipient:?}: a prefix is the window's, and the pane is told nothing of it");
    }
}

#[test]
fn a_command_of_the_panes_own_is_the_last_that_has_the_press_and_is_named_once() {
    let command = || Reads::Command("Scroll the history up a page".to_string(), Place::Terminal);
    let at_rest = said(Some(Where::Terminal));

    let told = at_rest.clone().read_by(command());
    assert_eq!(told.goes_to, None, "a command has the press: the program is given nothing");
    assert_eq!(told.holders.len(), 1);
    assert_eq!(told.clone().read_by(command()), told, "asked again, it is not named twice");

    let behind = Said { holders: vec![clear_screen()], goes_to: None, ..at_rest }.read_by(command());
    let titles: Vec<&str> = behind.holders.iter().map(|held| held.title.as_str()).collect();
    assert_eq!(titles, ["Clear screen", "Scroll the history up a page"], "the commands of the keymap have the press first and the pane's own is behind them");
}

#[test]
fn every_recipient_a_pane_can_have_has_a_line_that_names_the_key_and_no_two_lines_are_alike() {
    let all = [Where::Terminal, Where::Thread, Where::Other].into_iter().chain(RECIPIENTS);
    let lines: Vec<String> = all.map(|who| said(Some(who)).words()).collect();
    for line in &lines {
        assert!(line.contains("Ctrl-Q"), "the line names the key as it arrived: {line}");
    }
    let alike: HashSet<&String> = lines.iter().collect();
    assert_eq!(alike.len(), lines.len(), "two recipients have the same line, and the person cannot tell them apart: {lines:?}");
}

#[test]
fn a_pane_that_shows_an_earlier_time_and_a_pane_that_composes_say_that_the_program_is_given_nothing_and_how_it_ends() {
    let back = said(Some(Where::Replay)).words();
    for part in ["Ctrl-Q is no key of a command here", "earlier time", "the program is not given it", "typing is off", "Escape goes back to Now"] {
        assert!(back.contains(part), "`{part}` is not in `{back}`");
    }
    let composing = said(Some(Where::Composing)).words();
    for part in ["Ctrl-Q is no key of a command here", "input method", "text is being composed", "the program is not given it", "Escape ends the composition"] {
        assert!(composing.contains(part), "`{part}` is not in `{composing}`");
    }
}
