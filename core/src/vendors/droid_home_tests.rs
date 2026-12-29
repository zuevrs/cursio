//! What the card of Droid says of its folder, its files and its places (`droid.rs`). Its pages name a settings file under `~/.factory`, and the folder where its
//! program is put by its installers; the real Droid 1.17.0 (2026-11-21) added the variable that moves its home (`FACTORY_HOME_OVERRIDE`, which names the HOME that holds the
//! folder: `droid_seen_tests`) and the file of its MCP servers (`mcp.json`). Its documentation names the folders of its skills (read again on 2026-12-01), and the Customize cell reads them
//! (`droid_slices_tests`); the card still has no `skills_subdir`, because no page says that Droid follows a link that leaves its `skills/` folder, and a cell that nothing settles is
//! empty here and `unknown` in the survey, never a guess.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn droid_names_its_home_and_nothing_inside_it_that_no_saved_page_names() {
    let spec = droid();
    assert_eq!(spec.default_home_rel, ".factory", "its settings are `~/.factory/settings.json`");
    // Mended to the new fact (the real Droid 1.17.0): a variable moves its home, `FACTORY_HOME_OVERRIDE`; the pin said that no page names one. It is no variable that Cursio sets for an isolated
    // account profile (`config_env_var`), and it names the HOME and not the folder (`droid_seen_tests`).
    assert!(spec.config_env_var.is_none() && spec.config_env_vars == ["FACTORY_HOME_OVERRIDE"], "seen: it moves the HOME of Droid");
    assert!(spec.own_places.is_empty() && spec.outer_session_env.is_empty());
    assert!(!spec.parent_dir_marks_presence && !spec.keeps_local_session_files, "where its session files are is not on any page");
}

#[test]
fn it_names_its_file_for_mcp_servers_and_no_folder_of_skills() {
    let spec = droid();
    // Mended to the new fact (the real Droid 1.17.0, `droid mcp add` and its `--help`): its servers are in `.factory/mcp.json`, in the standard shape with a type on each entry, and the commands that add and
    // take off a server are on the card (as Devin's are); the pin said that no file was named. Mended again (A1061b item 2, 2026-11-22): the commands were run, so `mcp_install` is true and Droid's own command writes the list.
    assert!(spec.mcp_config_rel == Some("mcp.json") && spec.mcp_config_alt_rels.is_empty() && !spec.mcp_config_in_home_root);
    assert!(spec.mcp_shape == Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }) && spec.mcp_entry_has_type, "seen: the standard `mcpServers` shape with a `type` on each entry");
    assert!(spec.mcp_cli_setup.is_some() && spec.mcp_install, "the commands are on the card and were run, so they put Cursio's tools on its list of servers");
    assert!(spec.mcp_project_discovery_rels.is_empty() && spec.mcp_home_discovery_rels.is_empty() && !spec.mcp_has_embedded_projects_table);
    // Mended to the new fact (2026-12-01): the card READS the folders of its skills now (`droid_slices_tests`), and this line still holds because reading is not linking: `skills_subdir` is what the
    // Library and the setup screen put a skill into, and that Droid follows a link out of `skills/` is on no page.
    assert!(spec.skills_subdir.is_none() && spec.no_skills_reason.is_none() && spec.prompt_folders.is_empty() && !spec.can_take_session_start_hint);
    // So the Library lists neither its skills nor its servers (it is no agent of the library), and Cursio's own tools reach it through `session/new`.
    assert!(crate::library::Agent::try_from(by_key("droid").unwrap()).is_err(), "a card that gives no skill and names no reason is no agent of the library");
    assert!(crate::mcp_setup::Agent::try_from(by_key("droid").unwrap()).is_ok(), "a card whose commands were run against a real Droid (`mcp_install` true) is an agent of mcp setup");
}
