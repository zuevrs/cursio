//! Droid (Factory's coding agent) is ONE card (`droid.rs`), and the places that name agents read it from there: what finds it, the line that starts its Thread, and
//! the first screen's list. The tests find the card by its key at run time, so that a card that is missing is a red test and not a program that does not build.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn droid_is_one_card_that_its_key_its_alias_its_program_and_its_name_all_find() {
    let card = by_key("droid").expect("Droid has a card");
    for word in ["Droid", "DROID", "factory-droid", "Droid (ACP)"] {
        assert_eq!(by_key(word), Some(card), "{word}");
    }
    for program in ["droid", "/Users/me/.local/bin/droid", "/Users/me/.factory/bin/droid", "droid.exe", "\"droid\"", "droid@1.14.0"] {
        assert_eq!(by_binary(program), Some(card), "{program}");
    }
    assert_eq!(by_name("Droid"), Some(card));
    let spec = card.spec();
    assert_eq!((spec.key, spec.display_name, spec.chip_label, spec.tui_binary), ("droid", "Droid", "Droid", "droid"));
    assert_eq!(spec.binaries, ["droid"]);
    assert!(all().contains(&card) && VendorId::ALL.contains(&card), "it is one of the cards of every build");
    // A program that only has the word in its name is another program.
    for other in ["droidcam", "my-droid", "factory", "droid-acp"] {
        assert_ne!(by_binary(other), Some(card), "{other}");
    }
}

#[test]
fn its_chat_is_the_line_of_the_registry_run_by_the_installed_program_and_no_npm_adapter() {
    let spec = droid();
    assert_eq!(spec.default_acp_command, Some("droid exec --output-format acp-daemon"));
    // The registry's own words begin with `npx droid@1.14.0`. A line that begins with `npx` makes an agent an npm adapter, which Cursio installs and starts as a
    // script (`adapters::known`), and Droid is a program that is installed by itself and run as itself.
    assert!(spec.default_acp_command.is_some_and(|line| !line.starts_with("npx") && !line.contains('@')), "{:?}", spec.default_acp_command);
    assert!(crate::adapters::known().iter().all(|adapter| adapter.name != "droid"), "Droid is no npm adapter");
    assert!(!spec.requires_base_binary_on_path, "the line runs the program itself");
    // Nothing real has been seen of a turn of it, so a new tab of it is its own screen.
    assert!(!spec.starts_as_thread);
}

#[test]
fn the_first_screen_knows_droid_by_its_program_and_its_title() {
    let agent = crate::welcome::Agent::of_program("droid").expect("the first screen has Droid");
    assert_eq!((agent.title(), agent.word()), ("Droid", "droid"));
    assert!(crate::welcome::Agent::all().contains(&agent));
}
