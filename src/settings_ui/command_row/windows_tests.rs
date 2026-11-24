//! What the Command line row makes of the facts of a Windows (b3095): the words are `command_link::windows_words` (`command_link/windows_words_tests.rs`), and here is what the row does with them.
//! Cursio makes no link on a Windows, so the row has nothing to press, and the facts of a Windows win over what a Mac would say of a copy that is not in Applications.

use super::*;
use std::path::PathBuf;

const EXE: &str = r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe";
const ON_PATH: &str = r"C:\Users\me\.local\bin\cursio.exe";

fn windows(on_path: Option<&str>) -> OnWindows {
    OnWindows { exe: EXE.to_string(), on_path: on_path.map(str::to_string) }
}

/// What a Windows that has these facts makes of the row, whatever the Mac side of the facts says: the state of the disk is the one of a copy that is not in Applications, and the copy is said to
/// stand in a folder with a line to link it by hand, as it was before the row knew a Windows.
fn view(on_path: Option<&str>) -> RowView {
    let facts = Facts {
        outside: Some((Outside::Elsewhere, Some("New-Item -ItemType SymbolicLink -Path 'x' -Target 'y'".to_string()))),
        windows: Some(windows(on_path)),
        ..Facts::default()
    };
    row_view(Some(&State::NotInApplications), None, &PathBuf::from(r"C:\Users\me"), &facts)
}

#[test]
fn on_windows_the_row_says_the_words_of_a_windows_and_has_nothing_to_press() {
    for on_path in [None, Some(ON_PATH)] {
        let said = view(on_path);
        assert_eq!(said.detail, command_link::windows_words(&windows(on_path)), "{said:?}");
        assert!(said.presses.is_empty(), "Cursio makes no link on Windows, so there is nothing to press: {said:?}");
        assert!(!said.wrong && !said.detail.contains('\n'), "{said:?}");
    }
    assert_ne!(view(None).describe, view(Some(ON_PATH)).describe, "a script can tell them apart");
}

#[test]
fn a_row_that_has_not_been_told_the_state_yet_says_it_looks_and_a_mac_has_no_facts_of_a_windows() {
    let facts = Facts { windows: Some(windows(None)), ..Facts::default() };
    assert_eq!(row_view(None, None, &PathBuf::from("/Users/me"), &facts).describe, "checking", "the word of a state that is not known yet is the same everywhere");
    let facts = Facts { outside: Some((Outside::Elsewhere, None)), ..Facts::default() };
    let said = row_view(Some(&State::NotInApplications), None, &PathBuf::from("/Users/me"), &facts);
    assert_eq!(said.detail, command_link::outside_words(Outside::Elsewhere, None));
    assert_eq!(said.describe, "not in applications, in another folder");
}
