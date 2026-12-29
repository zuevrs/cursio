//! A row that says what is wrong with a thing before a person opens it: a server of the library whose program cannot be found, and a skill whose header opens and never closes.
//! What a row says is asked of the function that makes the words, so that a change of the words changes no test; what is checked is which things say it.

use super::*;
use crate::vendors::customize::Kind;
use std::fs;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-broken-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn named<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    let all: Vec<&str> = list.entries[kind.index()].iter().map(|entry| entry.name.as_str()).collect();
    list.entries[kind.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}"))
}

#[test]
fn a_library_server_says_so_when_its_program_is_not_to_be_found_and_says_nothing_when_it_is() {
    let dir = folder("server");
    let home = dir.join("home");
    let world = World::under(&home, None);
    let _here = crate::testkit::programs_first::with(&["server-program-here"]);
    let lost = dir.join("no-such-way");
    for (name, program) in [("found", "server-program-here"), ("gone", "server-program-gone"), ("way", lost.to_str().unwrap())] {
        world.library.add_server(crate::library::Server::stdio(name, program, &[]), false).unwrap();
    }
    world.library.add_server(crate::library::Server::remote("far", "https://example.com/mcp"), false).unwrap();
    let list = read(&world);
    assert_eq!(named(&list, Kind::Servers, "found").about, "server-program-here", "a program that is found is told by its name, as it was");
    assert_eq!(named(&list, Kind::Servers, "gone").about, missing_words("server-program-gone"));
    assert_eq!(named(&list, Kind::Servers, "way").about, missing_words("no-such-way"), "a way from the root that leads to no program");
    assert_eq!(named(&list, Kind::Servers, "far").about, host_of("https://example.com/mcp"), "a server that is reached at an address has no program to miss");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_places_a_program_may_be_asked_for_are_asked_and_a_way_from_a_folder_is_not() {
    let _here = crate::testkit::programs_first::with(&["asked-program"]);
    assert!(!program_is_missing("asked-program"));
    assert!(program_is_missing("program-that-no-mac-has"));
    assert!(!program_is_missing(""), "nothing is said of what is not named");
    assert!(!program_is_missing("./tools/server") && !program_is_missing("~/tools/server"), "a way from a folder or from the home is not asked: nothing is known of where it starts");
}

#[test]
fn a_skill_whose_header_is_opened_and_never_closed_says_so_and_is_not_described_by_its_dashes() {
    let dir = folder("header");
    let home = dir.join("home");
    let world = World::under(&home, None);
    let skills = world.library.skills_dir();
    let long = format!("---\nname: long\ndescription: {}\n---\nThe steps.\n", "x".repeat(5000));
    for (name, text) in [
        ("open", "---\nname: open\ndescription: Never closed\nThe steps.\n"),
        ("crlf", "---\r\nname: crlf\r\ndescription: Never closed\r\nThe steps.\r\n"),
        ("shut", "---\nname: shut\ndescription: Closed\n---\nThe steps.\n"),
        ("rule", "---\nA line of dashes at the top, then a note that is no header.\n"),
        ("plain", "Just the steps.\n"),
        // A header that is closed past the part of the file that is read is not one left open.
        ("long", long.as_str()),
    ] {
        fs::create_dir_all(skills.join(name)).unwrap();
        fs::write(skills.join(name).join("SKILL.md"), text).unwrap();
    }
    let list = read(&world);
    for name in ["open", "crlf"] {
        assert_eq!(named(&list, Kind::Skills, name).about, open_header_words(), "{name}");
    }
    assert_eq!(named(&list, Kind::Skills, "shut").about, "Closed");
    for name in ["rule", "plain", "long"] {
        assert_ne!(named(&list, Kind::Skills, name).about, open_header_words(), "{name} has no header that was left open");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_is_not_found_is_not_found_on_this_mac_or_this_pc_as_the_window_says() {
    assert_eq!(missing_words("server-program-gone"), "server-program-gone is not found on this Mac", "the window of a test is a Mac's on every system");
    let said = crate::testkit::pc_keys::as_a_pc(|| missing_words("server-program-gone"));
    assert_eq!(said, "server-program-gone is not found on this PC");
}