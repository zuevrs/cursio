//! Item 2, the card: where it stands in the registry, the words that find it, how it is started and which lists read it.

use super::hermes;
use crate::config::Config;
use crate::vendors::{VendorId, all, by_binary, by_key, by_logo, by_name};

#[test]
fn the_registry_finds_hermes_agent_by_every_word_for_it_and_has_it_after_the_nine_that_were_there_first() {
    let id = by_key("hermes").expect("a card for Hermes Agent in the registry");
    for word in ["hermes", "Hermes", "Hermes Agent", "hermes agent (ACP)", "hermes-agent", "HERMES-AGENT"] {
        assert_eq!(by_key(word), Some(id), "{word:?}");
    }
    assert_eq!(by_binary("hermes"), Some(id));
    assert_eq!(by_binary("/home/me/.local/bin/hermes"), Some(id));
    // What a Thread of it calls itself is what the program says in `initialize`: its name is `hermes-agent` and a version follows.
    assert_eq!(by_name("hermes-agent 0.23.2"), Some(id));
    assert_eq!(by_name("Hermes Agent"), Some(id));
    assert_eq!(by_logo("cursio/logo-hermes.svg"), Some(id));
    let place = VendorId::ALL.iter().position(|&vendor| vendor == id).expect("it is one of the cards that every build has");
    assert!(place >= 9, "a new card comes after the nine that were there first, at {place}");
    assert_eq!(all().iter().filter(|&&vendor| vendor == id).count(), 1, "once");
    assert_eq!(VendorId::ALL[..9].iter().map(|vendor| vendor.spec().key).collect::<Vec<_>>(), ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh"], "the nine keep their order");
}

#[test]
fn it_is_started_as_its_own_screen_and_as_a_thread_by_the_command_its_page_gives() {
    let spec = hermes();
    assert_eq!((spec.key, spec.display_name, spec.chip_label), ("hermes", "Hermes Agent", "Hermes"));
    assert_eq!((spec.tui_binary, spec.binaries), ("hermes", &["hermes"][..]));
    assert_eq!(spec.aliases, &["hermes-agent"][..], "its `initialize` names it `hermes-agent`");
    assert_eq!(spec.default_acp_command, Some("hermes acp"), "its page: `hermes acp` serves the protocol on stdio");
    assert!(!spec.requires_base_binary_on_path, "`hermes acp` is the program itself and no adapter in front of it");
    assert!(!spec.starts_as_thread, "it has a screen of its own that is worth a pane, so its entry in the palette starts the screen (`agents::starts_as_chat_unless_told` reads the cell)");
    assert_eq!(spec.initial_prompt_flag, None, "no flag in its `--help` takes a first message and leaves the screen open: `-z PROMPT` is a one-shot that prints and ends");
    // Mended to the new fact (the real look at 0.23.2): `hermes --version` prints `Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f`, so the card asks with the flag (`seen.rs` reads the line).
    // The pin said that no saved page tells how its program prints a version.
    assert_eq!(spec.version_args, Some(&["--version"][..]), "its program answers `--version`");
    // A bound with room, not a mean: 5 to 12 s and 5 to 13 s on the first runs (25 s together, which the default of 20 s would tell as silent), 0.8 s and 2.5 s on a warm home.
    assert_eq!(spec.typical_start_secs, 45, "`initialize` took 5 to 12 s and a session 5 to 13 s, so the default wait of 20 s would tell a normal start as silent");
    assert_eq!(spec.first_session_within_secs, Some(300), "the first `session/new` of a new home took over 120 s, which is what every other session is given (b2793)");
    // Mended to the new fact (b3472, a run against the real 0.23.2): the card had no word for the wait for `initialize`, so a start that syncs a new data root (20 to 26 s quiet, 59 to 82 s at a load of 20) was ended at
    // the 30 s of a program on the disk. It says 120 s, the wait that a package runner is given. b5660 (probes of 2026-12-08 against 0.23.2 in a new data root: 151 s after two starts ended at 240 s, and 331 s at a load of 10) did not
    // move it: the sync says that it is getting itself ready, and a start goes on while it says so (`slow_first_start`), where a flat card number of five minutes would have held a silent Hermes, and the Check of it, that long.
    assert_eq!(spec.initialize_within_secs, Some(120), "its launcher syncs a new data root before it answers `initialize`; a start that says so is waited for past this, up to a quarter of an hour");
}

#[test]
fn the_palette_lists_its_screen_and_its_thread_as_one_entry_after_grok() {
    let list = crate::agents::candidates(&Config::default());
    let names: Vec<&str> = list.iter().map(|agent| agent.name.as_str()).collect();
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    let (grok, hermes_at) = (names.iter().position(|&name| name == "Grok Build"), names.iter().position(|&name| name == "Hermes Agent"));
    let (grok, hermes_at) = (grok.expect("Grok is listed"), hermes_at.unwrap_or_else(|| panic!("Hermes Agent is not listed: {names:?}")));
    assert!(hermes_at > grok, "its row is the one after Grok's: {names:?}");
    let entry = &list[hermes_at];
    assert_eq!(entry.command, "hermes", "the screen is the program itself");
    assert_eq!(
        entry.twin.as_deref(),
        Some("\"$CURSIO_BIN\" acp --name \"Hermes Agent\" -- hermes acp"),
        "and its other form is `cursio acp` running the card's command"
    );
    assert_eq!(names.iter().filter(|&&name| name == "Hermes Agent (ACP)").count(), 0, "the two forms are one entry");
    assert!(crate::agents::both_ways().contains(&"Hermes Agent"), "the Settings page offers the choice of its form");
    assert_eq!(crate::agents::chat_command_of("Hermes Agent"), Some("hermes acp"));
}

// Mended to the new fact (the real look of 2026-11-21): the row has the line of its installer (the test was `the_catalogue_has_its_homepage_and_no_line_to_install_it`: its own page gave no line, and a third
// party's `curl | bash` was not written for it). On Windows the line is not shown, for that script refuses Windows, and the note of the row starts with the words that say where the other installer is.
#[test]
fn the_catalogue_has_its_homepage_and_the_line_of_its_installer() {
    let entries = crate::catalogue::builtin();
    let entry = entries.iter().find(|entry| entry.name == "Hermes Agent").unwrap_or_else(|| panic!("no entry of Hermes Agent in {:?}", entries.iter().map(|e| &e.name).collect::<Vec<_>>()));
    assert_eq!(entry.homepage, "https://hermes-agent.nousresearch.com/docs/", "where a person is sent to look");
    assert_eq!(entry.kind, crate::catalogue::Kind::Acp);
    assert_eq!(entry.command, ["hermes", "acp"]);
    assert_eq!(entry.needs, "hermes");
    let shown: Vec<(&str, &str)> = entry.how_to_install.iter().map(|hint| (hint.label.as_str(), hint.command.as_str())).collect();
    let line = ("curl", "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash");
    assert_eq!(shown, if cfg!(windows) { Vec::new() } else { vec![line] }, "the line of its installer, and none on a PC: {shown:?}");
    assert_eq!(entry.id, "hermes-agent");
}

#[test]
fn the_first_screen_and_the_settings_page_list_it_as_a_card_in_the_order_of_the_registry() {
    let word = |agent: &crate::welcome::Agent| agent.word();
    let words: Vec<&str> = crate::welcome::Agent::all().iter().map(word).collect();
    let place = words.iter().position(|&word| word == "hermes").unwrap_or_else(|| panic!("the first screen does not list it: {words:?}"));
    assert!(place >= 9, "a card that the first screen's own order does not name stands after the nine it names: {words:?}");
    let agent = crate::welcome::Agent::all().iter().find(|agent| agent.word() == "hermes").expect("an agent of the first screen");
    assert_eq!(agent.title(), "Hermes Agent");
    // Mended to the new fact (2026-11-22, its hooks): a Thread of it asks exactly over its protocol, but the hooks that Cursio sets up say that it works and that it stopped and none says that it asks, so
    // a pane reads a question off its screen, as it does for Cursor Agent and Antigravity. The pin said that the card tells when it asks.
    assert!(!agent.tells_when_it_asks(), "none of its hook events says that it asks the person");
    assert_eq!(crate::welcome::Agent::of_program("hermes"), Some(*agent));
}
