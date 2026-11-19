//! The card of Devin CLI, the coding agent of Cognition (the program `devin`): one card of the registry, and its two rows of the catalogue (`devin`, and
//! `devin acp`, the server that the program carries in itself) are read from it, so that every list that reads the cards has the agent and no list has a
//! line of its own for it. What no page that was read says is `Unknown`, `None` or empty in the card with the reason over its line; the cells that
//! are filled are tested beside their slice (`devin_files_tests`, `devin_first_hour_tests`, `devin_power_tests`, `devin_look_tests`).
//!
//! These tests ask production code and never start a program: the first screen looks at files and at the places programs are looked for.

use super::{VendorId, by_binary, by_key, by_name};

#[test]
fn devin_is_one_card_that_its_names_and_its_program_find() {
    let card = VendorId::Devin.spec();
    assert_eq!((card.key, card.display_name, card.chip_label, card.tui_binary), ("devin", "Devin", "Devin", "devin"));
    assert_eq!(card.binaries, ["devin"]);
    assert_eq!(card.default_acp_command, Some("devin acp"), "the server is the program itself with a word, and no adapter stands between it and Cursio");
    assert!(!card.starts_as_thread && !card.requires_base_binary_on_path);
    for word in ["devin", "Devin", "DEVIN", "devin-cli", "Devin (ACP)", "  devin  "] {
        assert_eq!(by_key(word), Some(VendorId::Devin), "{word:?}");
    }
    for program in ["devin", "/Users/me/.local/bin/devin", "\"/opt/agents/devin\"", "devin.exe", "devin.cmd"] {
        assert_eq!(by_binary(program), Some(VendorId::Devin), "{program}");
    }
    assert_eq!(by_name("Devin CLI"), Some(VendorId::Devin), "the first word of a name is its key");
    assert_eq!(VendorId::ALL.last(), Some(&VendorId::Devin), "a new card goes last");
}

#[test]
fn the_two_catalogue_rows_of_devin_are_the_card_and_say_what_the_rows_of_their_own_said() {
    // The screen row and the Thread row of a card are made from it (`agents.rs`): the names and the commands are those that stood in the two plain rows.
    assert!(crate::agents::both_ways().contains(&"Devin"), "it is started in its own screen or as a Thread");
    assert_eq!(crate::agents::chat_command_of("Devin"), Some("devin acp"));
    assert_eq!(crate::agents::needs_over_acp("Devin"), Some("devin"));
    assert!(!crate::agents::starts_as_chat_unless_told("Devin"), "its own screen first, as it was: no turn of its Thread has been read yet");
    let agents = crate::agents::candidates(&crate::config::Config::default());
    let devin = agents.iter().find(|agent| agent.name == "Devin");
    let devin = devin.unwrap_or_else(|| panic!("the table of names has no Devin: {} entries", agents.len()));
    assert_eq!(devin.command, "devin", "its command is the card's own program");
    assert_eq!(devin.twin.as_deref(), Some("\"$CURSIO_BIN\" acp --name \"Devin\" -- devin acp"), "and its other form is the Thread that Cursio draws, as the row of `Devin (ACP)` said");
    assert_eq!(agents.iter().filter(|agent| agent.name == "Devin").count(), 1, "one entry, whatever the number of its rows");
}

#[test]
fn the_first_screen_has_devin_after_the_others_under_its_own_name() {
    let entries = crate::welcome::look_with(&[]);
    let words: Vec<&str> = entries.iter().map(|entry| entry.agent.word()).collect();
    assert_eq!(words.last(), Some(&"devin"), "a card that no list names stands after those that it names: {words:?}");
    assert_eq!(entries.last().map(|entry| entry.agent.title()), Some("Devin"));
}
