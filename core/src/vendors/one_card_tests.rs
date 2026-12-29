//! The pin of `build121_one_card_per_agent` (pack C of study research24): one more agent costs ONE card.
//!
//! `tenth.rs` is the card of an agent that takes part in everything a card can, and `with_tenth` puts it among the cards for the length of
//! a closure. Each test below asks one list, with the words that list is read by, whether the tenth is in it. A list that is spelled out agent
//! by agent (a `match` that names the cards, a quoted name, a silent `_ =>`) does not have it, and its test is red; the item of the pack that
//! made the list read the cards turned its test green, and the name of the test says which item that was (`c2_` ... `c8_`).
//!
//! Mended to the new fact (the card of Devin): the test card kept the name of the tenth from the time it was the tenth card; Devin is the thirteenth card that every build has, so the test
//! card is the fourteenth in a build that has it; the counts below are the real cards plus it, and the test card stays last.
//!
//! These tests ask production code and never start a program: the first screen looks at files and at the places programs look for.

use super::*;
use crate::vendors::with_tenth;

/// What the tenth card says of the file its hooks change: a list that is read from the card shows it, a list that is spelled out
/// and falls back to another agent shows that agent's file.
const TENTH_PLACE: &str = "~/.tenth/hooks.json";

// Mended to the new fact (the card of Droid): every build has ten cards now, so the test card makes eleven; the counts below said nine and ten.
// Mended to the new fact: Hermes Agent is the eleventh real card, so every build has eleven, and the card of this test, which keeps its name `Tenth`, is the twelfth while the closure runs.
// Mended to the new fact: Antigravity is the twelfth real card, so every build has twelve and the card of this test is the thirteenth while the closure runs.
// Mended to the new fact (the card of Devin CLI): Devin is the thirteenth real card, so every build has thirteen and the card of this test is the fourteenth while the closure runs.
/// The cards that every build has. Mended to the new fact: Antigravity became a real card, so the card of this file's fixture (`Tenth`, which stays
/// the name of the stand-in that `with_tenth` puts in) is one after the real ones in the lists it is put in. One more real card is a change of this number and of nothing else here.
const REAL_CARDS: usize = 13;

#[test]
fn c1_the_registry_has_the_tenth_card_inside_with_tenth_and_only_there() {
    assert_eq!(VendorId::ALL.len(), REAL_CARDS, "the fixture's card is not one of the cards that every build has");
    assert!(!all().contains(&VendorId::Tenth) && by_key("tenth").is_none(), "outside `with_tenth` a build has the real cards only");
    with_tenth(|| {
        assert_eq!(all().len(), REAL_CARDS + 1);
        assert_eq!(all().last(), Some(&VendorId::Tenth), "a new card goes last");
        assert_eq!(by_key("tenth"), Some(VendorId::Tenth));
        assert_eq!(by_binary("tenth-agent"), Some(VendorId::Tenth));
        assert_eq!(by_name("Tenth Agent"), Some(VendorId::Tenth));
    });
    assert_eq!(all().len(), REAL_CARDS, "the switch is put back when the closure ends");
}

#[test]
fn c2_the_first_screen_shows_the_tenth_card_with_the_place_its_card_names() {
    with_tenth(|| {
        let entries = crate::welcome::look_with(&[]);
        let words: Vec<&str> = entries.iter().map(|entry| entry.agent.word()).collect();
        let tenth = entries.iter().find(|entry| entry.agent.word() == "tenth-agent");
        let tenth = tenth.unwrap_or_else(|| panic!("the first screen has the real agents and not the fixture's: {words:?}"));
        assert_eq!(tenth.place, TENTH_PLACE, "the file of the tenth card's hooks is read from its card, not from another agent's");
        // Mended to the new fact (the card of Droid): the ten cards of every build and the card of the test; the name of the test says tenth.
        assert_eq!(entries.len(), REAL_CARDS + 1);
        assert_eq!(tenth.agent.title(), "Tenth Agent");
    });
}

#[test]
fn c3_sessions_knows_the_tenth_card_as_a_product_to_go_back_to() {
    with_tenth(|| {
        let product = crate::sessions::Product::try_from(VendorId::Tenth);
        assert!(product.is_ok(), "a card that keeps sessions (here: asked of the agent) is a Product");
        let listed = crate::sessions::Product::all().iter().any(|product| VendorId::from(*product) == VendorId::Tenth);
        assert!(listed, "and it is in the list of the products, after the thirteen");
    });
}

#[test]
fn c4_the_library_has_the_tenth_card_for_its_skills_and_its_servers() {
    with_tenth(|| {
        assert!(crate::library::Agent::try_from(VendorId::Tenth).is_ok(), "a card with a skills folder is an agent of the library");
        let listed = crate::library::Agent::all().iter().any(|agent| VendorId::from(*agent) == VendorId::Tenth);
        assert!(listed, "and it is in the list of the library, after the thirteen");
    });
}

#[test]
fn c4_the_library_finds_the_folder_and_the_skills_of_the_tenth_card_in_its_card() {
    with_tenth(|| {
        let tenth = crate::library::Agent::try_from(VendorId::Tenth).expect("the tenth card is an agent of the library");
        let home = std::path::Path::new("/nonexistent/home");
        let folders = crate::library::Folders::under(home);
        assert_eq!(folders.folder(tenth), home.join(".tenth").as_path(), "its folder is read from its card, never from another agent's");
        assert_eq!(folders.skills_dir(tenth), Some(home.join(".tenth").join("skills")));
    });
}

#[test]
fn c4_mcp_setup_has_the_tenth_card_when_its_card_says_how_a_server_is_put_in() {
    with_tenth(|| {
        assert!(crate::mcp_setup::Agent::try_from(VendorId::Tenth).is_ok(), "a card that names its server file is an agent of mcp setup");
        let listed = crate::mcp_setup::Agent::all().iter().any(|agent| VendorId::from(*agent) == VendorId::Tenth);
        assert!(listed, "and it is in the list of mcp setup, after the thirteen");
    });
}

#[test]
fn c5_plugins_has_the_extension_of_the_tenth_card() {
    with_tenth(|| {
        let which = crate::plugins::Which::from_word("tenth");
        assert!(which.is_some(), "a card that has an extension of Cursio's to put in its folder is one of plugins");
        let listed = crate::plugins::Which::all().iter().any(|which| which.word() == "tenth");
        assert!(listed, "and it is in the list of plugins, after pi and OpenCode");
    });
}

#[test]
fn c6_the_words_hooks_use_for_an_agent_are_read_from_its_card() {
    with_tenth(|| {
        let report = serde_json::json!({ "hook_event_name": "TenthStart" });
        assert!(
            crate::hooks::is_session_start_for_hint("tenth", &report),
            "the card says which event of the agent is its session start; a name that no `match` knows is not one"
        );
        // The line that is run is a line of `sh` on a Unix and one of PowerShell on Windows, and each says the object in its own words.
        let object = if cfg!(windows) { "else { Write-Output '{}' }" } else { "else echo '{}'" };
        assert!(
            crate::hooks::run_for("tenth").contains(object),
            "the card says that its agent wants an object on standard output; the line that is run says it: {}",
            crate::hooks::run_for("tenth")
        );
        assert_eq!(crate::hooks::hook_command(&["tenth".to_string(), "{}".to_string()]), 0, "`cursio hook tenth` is a hook of a card, not a usage error");
    });
}

#[test]
fn c7_the_hooks_command_and_the_status_of_hooks_take_the_tenth_card_by_its_key() {
    with_tenth(|| {
        assert_eq!(
            crate::install::hooked("tenth").1,
            TENTH_PLACE,
            "the status of an agent's hooks is asked of its card, and never falls back to Codex's"
        );
        assert_eq!(crate::install::command("status", &["tenth".to_string()]), 0, "`cursio hooks status tenth` is understood");
        let (_, problem) = crate::install::change_in_folder("status", "tenth", std::path::Path::new("/nonexistent/tenth"));
        assert_eq!(problem, None, "a click for one agent reaches its card");
    });
}

#[test]
fn c8_the_agents_the_palette_can_start_include_the_tenth_card() {
    with_tenth(|| {
        let agents = crate::agents::candidates(&crate::config::Config::default());
        let tenth = agents.iter().find(|agent| agent.name == "Tenth Agent");
        let tenth = tenth.unwrap_or_else(|| panic!("the table of names has no Tenth Agent: {} entries", agents.len()));
        assert_eq!(tenth.command, "tenth-agent", "its command is the card's own");
    });
}

#[test]
fn c6_the_line_without_a_server_is_what_the_old_constants_said() {
    use crate::hooks::{RUN_CLAUDE, RUN_CODEX, RUN_CURSOR, RUN_GEMINI, RUN_GROK};
    let said = [("claude", RUN_CLAUDE), ("codex", RUN_CODEX), ("gemini", RUN_GEMINI), ("cursor", RUN_CURSOR), ("grok", RUN_GROK)];
    for (agent, constant) in said {
        assert_eq!(crate::hooks::run_without_server(agent), constant, "{agent}");
    }
}

#[test]
fn c6_the_names_cursio_hook_takes_are_the_ones_it_said_and_a_new_card_follows_them() {
    // Mended to the new fact (the real Droid 1.17.0, 2026-11-21): Droid's hooks run `cursio hook droid` now, so its key follows dsh's, as every card that runs the command after the first seven does, in the order of the registry.
    // Mended to the new fact: Devin runs `cursio hook devin` now (its settings carry the line), and a card that runs the command and is not in the order of the first seven stands after them.
    // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21): Antigravity's hooks run `cursio hook antigravity` now, so its key follows dsh's, as every card that runs the command after the first seven does, in the
    // order of the registry.
    // Mended to the new fact (the real Hermes 0.23.2, 2026-11-21): Hermes's hooks run `cursio hook hermes` now, so its key follows Droid's in the order of the registry.
    assert_eq!(crate::hooks::hook_names(), ["claude", "codex", "gemini", "cursor", "grok", "warp", "dsh", "droid", "hermes", "antigravity", "devin"]);
    with_tenth(|| assert_eq!(crate::hooks::hook_names().last(), Some(&"tenth")));
}
