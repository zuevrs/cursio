//! Antigravity is a card (`antigravity.rs`): the twelfth of the registry, found by every name it goes by, started as its own pages say, and in the
//! catalogue as a screen and a chat (its screen was a plain row, with no facts, before it was a card).

use super::{VendorId, by_binary, by_key, by_name};

#[test]
fn it_is_the_last_card_of_the_registry_and_the_one_of_its_own_key() {
    // Mended to the new fact: the cards of Droid and Hermes Agent come before it, so there are twelve.
    // Mended to the new fact (the card of Devin CLI): Devin comes after it, so there are thirteen and Antigravity is the last but one; the name of the test says the last.
    assert_eq!(VendorId::ALL.len(), 13);
    assert_eq!(VendorId::ALL.iter().rev().nth(1), Some(&VendorId::Antigravity));
    assert_eq!(VendorId::Antigravity.spec().key, "antigravity");
    assert_eq!(super::all().iter().filter(|id| id.spec().key == "antigravity").count(), 1);
}

#[test]
fn every_name_it_goes_by_finds_it_and_the_ide_launcher_is_not_one_of_them() {
    for word in ["antigravity", "Antigravity", "agy", "Antigravity (ACP)", "antigravity-cli", "Antigravity CLI", "Google Antigravity"] {
        assert_eq!(by_key(word), Some(VendorId::Antigravity), "{word}");
    }
    // The program on the three systems, the registry's server program, and the name that the real server gave itself in `initialize`.
    for bin in ["agy", "/home/me/.local/bin/agy", "agy.exe", "agy_acp_server", "agy_acp_server.par", "./agy_acp_server.exe"] {
        assert_eq!(by_binary(bin), Some(VendorId::Antigravity), "{bin}");
    }
    assert_eq!(by_name("Antigravity ACP Server 1.5.11"), Some(VendorId::Antigravity));
    // The editor has its own launcher (`editor`): this card is the command line program and takes nothing that is the editor's.
    assert_eq!(by_binary("antigravity-ide"), None);
    assert_eq!(by_key("antigravity-ide"), None);
}

#[test]
fn it_is_started_as_its_own_pages_say() {
    let spec = VendorId::Antigravity.spec();
    assert_eq!(spec.tui_binary, "agy");
    assert_eq!(spec.default_acp_command, Some("agy acp"), "a real `agy acp` answered `initialize`; no page of the agent names ACP");
    assert!(!spec.requires_base_binary_on_path, "`agy acp` is a subcommand of the program itself");
    assert_eq!(spec.initial_prompt_flag, Some("-i "), "`-i, --prompt-interactive` continues the session; `-p` runs once and exits");
    assert_eq!(spec.terminal_model_flag, Some("--model"));
    assert_eq!(spec.version_args, None, "no page shows what it prints for a version flag, so nothing asks for its version");
    assert!(!spec.starts_as_thread);
    assert_eq!(spec.typical_start_secs, super::DEFAULT_TYPICAL_START_SECS, "only `initialize` was timed, not a first screen");
    assert!(!spec.client_terminal, "false in every card until a real turn has been looked at");
}

#[test]
fn it_stands_in_the_catalogue_once_as_a_chat_that_has_a_screen_with_its_homepage() {
    let entries = crate::catalogue::builtin();
    let found: Vec<_> = entries.iter().filter(|entry| entry.name.starts_with("Antigravity")).collect();
    assert_eq!(found.len(), 1, "its screen and its chat are one agent, and the old plain row is gone: {found:?}");
    let entry = found[0];
    assert_eq!(entry.name, "Antigravity");
    assert_eq!(entry.kind, crate::catalogue::Kind::Acp, "it speaks ACP, so the Agents page draws it as a chat");
    assert_eq!(entry.homepage, "https://antigravity.google");
    assert_eq!(entry.command, ["agy", "acp"], "the chat runs `agy acp` as the card says");
}

#[test]
fn its_mark_is_its_own_and_is_drawn_in_one_colour() {
    let spec = VendorId::Antigravity.spec();
    assert_eq!(super::by_logo(spec.logo), Some(VendorId::Antigravity));
    assert_eq!(spec.mark.ink, super::MarkInk::Mono);
    assert!(spec.mark.source.len() >= 40, "it says why no colour was sampled");
}
