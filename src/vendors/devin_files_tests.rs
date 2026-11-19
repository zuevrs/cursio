//! What Devin's card says of the files it keeps. The pages that were read give the commands that put a tool server on its list (`devin mcp add` and `devin mcp
//! remove`, with the scopes `local`, `project` and `user`) and name no file of any scope, no folder in the person's home for its skills, rules or commands
//! (`devin skills paths` and `devin rules paths` PRINT where they are), and no variable that moves its folder. So the card names the commands and no path, and
//! each cell that would name one is empty: a path that nobody read is not put in a card, because Cursio would read from it and write to it.

use super::VendorId;
use super::customize::Cell;

#[test]
fn the_card_names_the_commands_that_put_a_server_on_the_list_of_the_user_and_take_it_off() {
    let card = VendorId::Devin.spec();
    let cli = card.mcp_cli_setup.expect("the card says how a server is added");
    // `devin mcp add -s user NAME -- COMMAND ARGS` and `devin mcp remove NAME -s user`: the scope `user` is the list that is for every folder, as `--scope user` is for Claude Code.
    assert_eq!(cli.add_prefix, ["mcp", "add", "--scope", "user", "cursio", "--"]);
    assert_eq!(cli.remove_args, ["mcp", "remove", "cursio", "--scope", "user"]);
    assert!(!cli.deferred_description);
    // Recorded and not used: `cursio mcp install` is for the agents it was tried on, and these words have not been run against a real Devin.
    assert!(!card.mcp_install);
    assert!(crate::mcp_setup::Agent::all().iter().all(|agent| VendorId::from(*agent) != VendorId::Devin));
}

#[test]
fn no_file_and_no_folder_that_no_page_named_is_in_the_card() {
    let card = VendorId::Devin.spec();
    assert_eq!((card.mcp_config_rel, card.mcp_config_alt_rels, card.mcp_config_in_home_root), (None, &[][..], false));
    assert!(card.mcp_shape.is_none() && !card.mcp_entry_has_type && !card.mcp_has_embedded_projects_table);
    assert!(card.mcp_project_discovery_rels.is_empty() && card.mcp_home_discovery_rels.is_empty());
    assert_eq!((card.skills_subdir, card.no_skills_reason), (None, None), "it has skills, and where they are is not said: it is not offered the skills of the library");
    assert!(card.own_places.is_empty() && card.outer_session_env.is_empty() && card.prompt_folders.is_empty());
    assert_eq!((card.config_env_var, card.config_env_vars), (None, &[][..]), "no variable of Devin's moves its folder");
    assert!(!card.parent_dir_marks_presence);
    // Seven kinds of the Customize view, none of them read: each is drawn as a line that says Cursio does not read it, and never as none.
    let customize = card.customize;
    for (kind, cell) in [
        ("skills", customize.skills),
        ("servers", customize.servers),
        ("rules", customize.rules),
        ("commands", customize.commands),
        ("hooks", customize.hooks),
        ("subagents", customize.subagents),
        ("plugins", customize.plugins),
    ] {
        assert!(matches!(cell, Cell::Unknown), "{kind}");
    }
}

#[test]
fn devin_is_not_offered_a_folder_of_the_library_and_has_no_server_file_to_read() {
    // The library lists the agents that have a skills folder or a reason for none, and the Customize view reads servers from a card that has a file for them.
    assert!(crate::library::Agent::try_from(VendorId::Devin).is_err());
    assert!(crate::library::Agent::all().iter().all(|agent| VendorId::from(*agent) != VendorId::Devin));
}
