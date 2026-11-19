//! What the card of Droid says of its folder, its files and its places (`droid.rs`). Its pages name a settings file under `~/.factory`, and the folder where its
//! program is put by its installers; they name no file for its MCP servers, no folder of skills and no variable that moves its home, so none of those is written:
//! a cell that no page settles is empty here and `unknown` in the survey, never a guess.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn droid_names_its_home_and_nothing_inside_it_that_no_saved_page_names() {
    let spec = droid();
    assert_eq!(spec.default_home_rel, ".factory", "its settings are `~/.factory/settings.json`");
    assert!(spec.config_env_var.is_none() && spec.config_env_vars.is_empty(), "no page names a variable that moves its folder");
    assert!(spec.own_places.is_empty() && spec.outer_session_env.is_empty());
    assert!(!spec.parent_dir_marks_presence && !spec.keeps_local_session_files, "where its session files are is not on any page");
}

#[test]
fn it_names_no_file_for_its_mcp_servers_and_no_folder_of_skills() {
    let spec = droid();
    assert!(spec.mcp_config_rel.is_none() && spec.mcp_config_alt_rels.is_empty() && !spec.mcp_config_in_home_root);
    assert!(spec.mcp_shape.is_none() && spec.mcp_cli_setup.is_none() && !spec.mcp_install, "nothing is written to its list of servers");
    assert!(spec.mcp_project_discovery_rels.is_empty() && spec.mcp_home_discovery_rels.is_empty() && !spec.mcp_has_embedded_projects_table);
    assert!(spec.skills_subdir.is_none() && spec.no_skills_reason.is_none() && spec.prompt_folders.is_empty() && !spec.can_take_session_start_hint);
    // So the Library lists neither its skills nor its servers, and Cursio's own tools reach it through `session/new`.
    assert!(crate::library::Agent::try_from(by_key("droid").unwrap()).is_err(), "a card that says nothing of skills is no agent of the library");
    assert!(crate::mcp_setup::Agent::try_from(by_key("droid").unwrap()).is_err(), "a card that names no server file is no agent of mcp setup");
}
