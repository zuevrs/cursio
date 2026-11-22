//! What Devin's card says of the files it keeps. The real program was run (3000.14.30821, 2026-11-21, through a router of ours and with no account) and showed where it keeps them:
//! its settings in `<home>/.config/devin/config.json`, the list of its tool servers in `mcp_config.json` beside it, and `devin mcp add -s user NAME -- COMMAND ARGS` writes that list as
//! `{"mcpServers": {NAME: {"command", "args", "transport": "stdio"}}}`. `HOME` moves all of it; no other variable was found (`--config PATH` moves the settings file alone, and the XDG
//! variables were not tried). What no run showed is `Unknown` in the card with the reason over its line: a path that nobody saw is not put in a card, because Cursio would read from it and
//! write to it. The commands that put a server on the list are tested on a stand-in program in `devin_mcp_tests`.

use super::VendorId;
use super::customize::Cell;
use super::{McpConfigShape, VendorSpec};

fn devin() -> &'static VendorSpec {
    VendorId::Devin.spec()
}

/// Where its folder is below a home, as this test says it: the folder that the real program was SEEN to use on a Mac, and on a PC the one its docs name (`%APPDATA%\devin`, the roaming app data below the
/// profile; no PC has run it). Typed here and not read from the card, so that a card that moves to another folder is a red test (`devin_windows_tests` has the same folder from the slice of the card).
const HOME_REL: &str = if cfg!(windows) { "AppData/Roaming/devin" } else { ".config/devin" };

#[test]
fn the_card_names_the_commands_that_put_a_server_on_the_list_of_the_user_and_take_it_off() {
    let card = devin();
    let cli = card.mcp_cli_setup.expect("the card says how a server is added");
    // Mended to the new fact: `devin mcp add -s user NAME -- COMMAND ARGS` was RUN and wrote the entry, so the card types the short flag that was typed (it said `--scope`, the long word of
    // the page), and `devin mcp remove NAME -s user` was RUN too (the real files of 2026-11-21 show it; it was `--scope user` here, the word of the page, until they were read) and took the
    // entry off. The scope `user` is the list that is for every folder, as it is for Claude Code.
    assert_eq!(cli.add_prefix, ["mcp", "add", "-s", "user", "cursio", "--"]);
    assert_eq!(cli.remove_args, ["mcp", "remove", "cursio", "-s", "user"]);
    assert!(!cli.deferred_description);
    // Mended to the new fact: `cursio mcp install` puts Cursio's tools on Devin's list now, through the command above (`devin_mcp_tests` runs it against a stand-in that writes what the real
    // program wrote), so Devin is one of the agents it names.
    assert!(card.mcp_install);
    assert!(crate::mcp_setup::Agent::all().iter().any(|agent| VendorId::from(*agent) == VendorId::Devin), "Devin is an agent that `cursio mcp install` knows");
}

#[test]
fn the_files_that_were_seen_are_in_the_card_and_no_other_is() {
    let card = devin();
    // Mended to the new fact: the list of servers is a file that was SEEN, in the folder that holds the settings (`default_home_rel`), and it holds the standard `mcpServers` object.
    assert_eq!((card.mcp_config_rel, card.mcp_config_alt_rels, card.mcp_config_in_home_root), (Some("mcp_config.json"), &[][..], false));
    assert_eq!(card.mcp_shape, Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }));
    assert!(!card.mcp_entry_has_type, "the key of the kind of an entry is `transport`, not `type`: Cursio writes no entry of its own for Devin, its program does");
    assert!(!card.mcp_has_embedded_projects_table);
    // The two files of the project scopes (`devin mcp add -s project` and `-s local`) are read for the Customize view, and the one of the user scope is read from the home.
    assert_eq!(card.mcp_project_discovery_rels, [".devin/mcp_config.json", ".devin/mcp_config.local.json"]);
    // Mended to the new fact (the folder is a PC's own on a PC): the file of the user scope is read from the home, in the folder that holds the settings.
    assert_eq!(card.mcp_home_discovery_rels, [format!("{HOME_REL}/mcp_config.json")]);
    assert_eq!(card.mcp_remote_url_key, "url", "a remote server is `devin mcp add NAME URL`, and its docs give the entry as {{\"url\", \"transport\": \"http\"}}: no run made one");
    // Where its skills, rules and commands are is still on no page that was read (`devin skills paths` and `devin rules paths` PRINT where they are).
    assert_eq!((card.skills_subdir, card.no_skills_reason), (None, None), "it has skills, and where they are is not said: it is not offered the skills of the library");
    assert!(card.own_places.is_empty() && card.outer_session_env.is_empty() && card.prompt_folders.is_empty());
    assert!(!card.parent_dir_marks_presence);
}

#[test]
fn the_home_of_devin_is_the_folder_that_was_seen_and_no_variable_moves_it() {
    let card = devin();
    // Mended to the new fact: the folder was `.devin`, a guess from the name of the PROJECT folder of its hooks and servers; the run showed `<home>/.config/devin`. Mended again (a PC's folder is where
    // its docs put it): on a PC it is `<home>\AppData\Roaming\devin`, and the folder of a Mac is what it was.
    assert_eq!(card.default_home_rel, HOME_REL);
    let home = std::path::Path::new(if cfg!(windows) { r"C:\Users\ann" } else { "/Users/ann" });
    assert_eq!(card.default_home_in(home), crate::os_paths::below(home, HOME_REL), "a home of the test's own: the same folder for the card and for what reads it");
    assert_eq!(super::devin::devin_folder().file_name().and_then(|name| name.to_str()), Some("devin"));
    assert!(super::devin::devin_folder().ends_with(crate::os_paths::below(std::path::Path::new(""), HOME_REL)), "{:?}", super::devin::devin_folder());
    assert_eq!(card.current_home(), super::devin::devin_folder(), "the card's home is where its hooks look");
    // `HOME` moves everything (a private home was SEEN to), `--config PATH` moves the settings file only, and no variable of Devin's was found. The XDG variables were NOT tried, so
    // nothing here says that they do or do not move it.
    assert_eq!((card.config_env_var, card.config_env_vars), (None, &[][..]), "no variable of Devin's moves its folder");
}

#[test]
fn what_the_customize_view_reads_of_devin_is_its_servers_and_its_hooks_and_the_rest_says_it_is_not_read() {
    let customize = devin().customize;
    // Mended to the new fact: two of the seven kinds are files that were seen (`mcp_config.json` and the `hooks` key of `config.json`); the other five are drawn as a line that says
    // Cursio does not read it, and never as none.
    assert!(matches!(customize.servers, Cell::Has(_)), "servers");
    assert!(matches!(customize.hooks, Cell::Has(_)), "hooks");
    for (kind, cell) in [("skills", customize.skills), ("rules", customize.rules), ("commands", customize.commands), ("subagents", customize.subagents), ("plugins", customize.plugins)] {
        assert!(matches!(cell, Cell::Unknown), "{kind}");
    }
}

#[test]
fn devin_is_not_offered_a_folder_of_the_library_and_has_a_server_file_to_read() {
    // The library lists the agents that have a skills folder or a reason for none; Devin has neither, so it is not one of them, though it has a file of servers now.
    assert!(crate::library::Agent::try_from(VendorId::Devin).is_err());
    assert!(crate::library::Agent::all().iter().all(|agent| VendorId::from(*agent) != VendorId::Devin));
    assert!(devin().current_mcp_file().is_some_and(|file| file.ends_with(crate::os_paths::below(std::path::Path::new(""), &format!("{HOME_REL}/mcp_config.json")))));
}
