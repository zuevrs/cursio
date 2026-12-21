//! What the Command line row says on a Windows (b3095). Cursio makes no link there, so the row says what `cursio doctor` says of the same two facts (`doctor::windows`): where the `cursio` of the
//! PATH is, or that the PATH finds none and where this program is. It said what a Mac says of a copy that is not in Applications, with the line of PowerShell that makes a symbolic link.

use super::world::{Made, World};
use super::*;

const EXE: &str = r"%LOCALAPPDATA%\Programs\Cursio\cursio.exe";
const ON_PATH: &str = r"~\.local\bin\cursio.exe";

/// What the words of a Mac are made of: where its copy stands, the line that links it, and the rights that a Mac asks for.
const MAC: [&str; 5] = ["Applications", "disk image", "macOS", "sudo", "ln -s"];
/// The line that makes a link by hand on a Windows, which a Windows is not given: Cursio makes none.
const LINE: [&str; 2] = ["New-Item", "SymbolicLink"];

fn on(on_path: Option<&str>) -> OnWindows {
    OnWindows { exe: EXE.to_string(), on_path: on_path.map(str::to_string) }
}

#[test]
fn the_words_of_a_windows_have_none_of_the_words_of_a_mac_and_no_line_to_run() {
    for facts in [on(None), on(Some(ON_PATH))] {
        let words = windows_words(&facts);
        for word in MAC.iter().chain(&LINE) {
            assert!(!words.contains(word), "{words:?} says {word:?}, which is for a Mac, or a line to run that makes a link");
        }
    }
}

#[test]
fn they_say_where_the_cursio_of_the_path_is_and_where_this_program_is_when_the_path_finds_none() {
    let found = windows_words(&on(Some(ON_PATH)));
    assert!(found.contains(ON_PATH), "the place of the cursio that the PATH finds is said: {found:?}");
    assert!(!found.contains(EXE), "this program is not named when the PATH has a cursio: {found:?}");
    let none = windows_words(&on(None));
    assert!(none.contains(EXE), "where this program is, when the PATH has no cursio: {none:?}");
    assert!(!none.contains(ON_PATH), "no place of a cursio is named when the PATH has none: {none:?}");
    assert_ne!(found, none);
}

#[test]
fn a_windows_is_told_what_it_is_made_of_and_a_mac_has_none_of_it() {
    for (made, finds) in [(Made::Windows, false), (Made::WindowsOnPath, true)] {
        let world = World::made_up(made);
        let facts = world.windows().expect("a Windows has what a Windows has to say");
        assert_eq!(facts.on_path.is_some(), finds, "{made:?}");
        assert!(!facts.exe.is_empty(), "{made:?}: where this program is");
        // No Applications to be outside of: what a Mac says of a copy that stands elsewhere is not said.
        assert_eq!(world.outside(), None, "{made:?}");
    }
    for made in [Made::Missing, Made::NoPlace, Made::Linked, Made::Stale, Made::Another, Made::Elsewhere, Made::Unknown, Made::Outside] {
        assert_eq!(World::made_up(made).windows(), None, "{made:?}: a Mac has no facts of a Windows");
    }
    assert!(World::made_up(Made::Outside).outside().is_some(), "a Mac outside Applications is still told so");
}

#[test]
fn the_words_that_name_the_made_up_windows_are_read_and_the_others_are_the_default_still() {
    assert_eq!(Made::from_word("windows"), Made::Windows);
    assert_eq!(Made::from_word("windows_on_path"), Made::WindowsOnPath);
    assert_eq!(Made::from_word("outside"), Made::Outside);
    assert_eq!(Made::from_word("another"), Made::Another);
    assert_eq!(Made::from_word("anything else"), Made::Missing);
}

#[test]
fn this_computer_is_a_windows_only_where_it_is_one() {
    assert_eq!(OnWindows::here().is_some(), cfg!(windows));
}
