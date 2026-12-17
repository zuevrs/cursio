//! The line that starts a help Thread: never a folder of the person's, never a tool of Cursio's, and never an agent that could change a file without asking.
//!
//! The agents here are the cards' own names and binaries and a made-up one; no program is run and no folder is read.

use super::*;
use crate::vendors::VendorId;

fn entry(name: &str, kind: Kind, command: &[&str]) -> Entry {
    Entry {
        id: crate::catalogue::slug(name),
        name: name.to_string(),
        kind,
        command: command.iter().map(|word| word.to_string()).collect(),
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: String::new(),
        own: false,
    }
}

fn of_card(vendor: VendorId) -> Entry {
    let card = vendor.spec();
    entry(card.display_name, Kind::Acp, &[card.binaries[0]])
}

fn key_of(vendor: VendorId) -> &'static str {
    vendor.spec().key
}

#[test]
fn an_agent_with_only_its_own_screen_has_no_thread_to_ask_in() {
    assert_eq!(private_line(&entry("Zq9 Screen", Kind::TerminalOnly, &["zq9-screen"])), Err(Unavailable::Terminal));
}

#[test]
fn an_agent_whose_card_says_nothing_of_what_its_start_may_do_is_not_asked() {
    assert_eq!(private_line(&entry("Zq9 Own Agent", Kind::Acp, &["zq9-own-agent"])), Err(Unavailable::Unreadable));
    let unread = VendorId::ALL.into_iter().find(|vendor| key_of(*vendor) == "dsh").expect("a card of an agent whose power is not known");
    assert_eq!(private_line(&of_card(unread)), Err(Unavailable::Unreadable));
}

#[test]
fn an_agent_that_starts_at_the_floor_is_asked_with_no_tools_and_every_request_put_to_the_person() {
    let codex = VendorId::ALL.into_iter().find(|vendor| key_of(*vendor) == "codex").expect("the card of Codex");
    let line = private_line(&of_card(codex)).expect("a plain start of Codex asks for nothing");
    assert_eq!(power::asked_by(&line), Level::Safe, "{line}");
    assert!(line.contains(" --tools none"), "{line}");
    assert!(line.contains(" --approve ask"), "{line}");
    assert!(!line.contains("--mode"), "an agent that begins at the floor needs no mode: {line}");
    // Cursio's own words come before the agent's, which are what they were.
    let at = line.find(" -- ").expect("the agent's words follow ` -- `");
    assert!(line[..at].contains("--tools none") && line[..at].contains("--approve ask"), "{line}");
}

#[test]
fn a_folder_that_the_person_gave_an_agent_is_not_the_folder_of_the_help_thread() {
    let mut codex = of_card(VendorId::ALL.into_iter().find(|vendor| key_of(*vendor) == "codex").expect("the card of Codex"));
    codex.cwd = Some("/zq9/the-persons-own-folder".to_string());
    let line = private_line(&codex).expect("a plain start of Codex asks for nothing");
    assert!(!line.contains("--cwd"), "{line}");
    assert!(!line.contains("zq9"), "{line}");
}

#[test]
fn every_line_that_is_offered_is_read_as_the_floor_and_every_refusal_says_why() {
    let mut offered = 0;
    for vendor in VendorId::ALL {
        let mut entry = of_card(vendor);
        entry.cwd = Some("/zq9/the-persons-own-folder".to_string());
        match private_line(&entry) {
            Ok(line) => {
                offered += 1;
                assert_eq!(power::asked_by(&line), Level::Safe, "{}: {line}", key_of(vendor));
                assert!(line.contains(" --tools none") && line.contains(" --approve ask"), "{}: {line}", key_of(vendor));
                assert!(!line.contains("--cwd") && !line.contains("zq9"), "{}: {line}", key_of(vendor));
                assert!(!line.contains("--approve all"), "{}: {line}", key_of(vendor));
            }
            Err(Unavailable::Power(level)) => {
                assert!(level != Level::Safe && level != Level::Unknown, "{}: a refusal for power names a level above the floor", key_of(vendor));
            }
            Err(Unavailable::Unreadable) => {}
            Err(other) => panic!("{}: {other:?} is not a reason that an agent of a card has", key_of(vendor)),
        }
    }
    assert!(offered > 0, "no agent of any card could be asked");
}

#[test]
fn an_agent_that_begins_in_a_mode_that_changes_files_is_started_in_the_mode_that_asks_first_or_not_at_all() {
    let claude = VendorId::ALL.into_iter().find(|vendor| key_of(*vendor) == "claude").expect("the card of Claude Code");
    match private_line(&of_card(claude)) {
        Ok(line) => {
            assert!(line.contains(" --mode "), "a plain start of Claude Code changes files, so the line names a mode: {line}");
            assert_eq!(power::asked_by(&line), Level::Safe, "{line}");
        }
        Err(Unavailable::Power(level)) => assert!(level.above(Level::Safe)),
        Err(other) => panic!("{other:?}"),
    }
}
