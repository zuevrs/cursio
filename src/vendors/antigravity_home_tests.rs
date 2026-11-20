//! Where Antigravity keeps its own things, as far as its saved pages say (the CLI commands page of its docs, read on 2026-11-18): one folder, `~/.gemini/antigravity-cli`, which holds its
//! `settings.json`, and nothing else is named. So nothing else is claimed for it: no place for its skills, servers, hooks or sessions and no variable that moves the folder. A place is added
//! with the page that names it, and this file is mended with it.

use super::customize::Cell;
use super::*;

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

#[test]
fn its_folder_is_the_one_that_holds_the_settings_file_its_page_names_and_no_variable_moves_it() {
    let card = card();
    assert_eq!(card.default_home_rel, ".gemini/antigravity-cli", "the page of its settings names `~/.gemini/antigravity-cli/settings.json`");
    assert!(card.config_env_var.is_none() && card.config_env_vars.is_empty(), "no page names a variable that moves its folder");
}

#[test]
fn the_folder_sits_inside_geminis_and_so_its_parent_says_nothing_of_this_agent() {
    let gemini = VendorId::Gemini.spec();
    assert_eq!(gemini.default_home_rel, ".gemini");
    assert_eq!(card().default_home_rel.strip_prefix(&format!("{}/", gemini.default_home_rel)), Some("antigravity-cli"));
    assert!(!card().parent_dir_marks_presence, "`~/.gemini` is there for a person who has only Gemini CLI, and says nothing of this agent");
}

#[test]
fn what_no_page_names_gets_no_place_and_every_kind_of_the_customize_view_says_it_is_not_read() {
    let card = card();
    assert!(
        card.mcp_config_rel.is_none() && card.mcp_config_alt_rels.is_empty() && card.mcp_shape.is_none() && card.mcp_cli_setup.is_none(),
        "no page names where its servers are kept or how one is added"
    );
    assert!(card.mcp_project_discovery_rels.is_empty() && card.mcp_home_discovery_rels.is_empty());
    assert!(card.skills_subdir.is_none() && card.no_skills_reason.is_none(), "it has skills (`/skills`) but no page names their folder");
    assert!(card.prompt_folders.is_empty() && card.own_places.is_empty());
    // Mended to the new fact (the door of Antigravity): it lists what Antigravity says when it is asked (`asked_sessions`, as Gemini CLI's and Droid's are); this line said it had none. Where it keeps its sessions and how its hooks are worded are still on no page.
    assert!(card.sessions.is_none() && card.hooks.is_none() && card.asked_sessions.is_some(), "where it keeps its sessions and how its hooks are worded are on no page");
    let custom = &card.customize;
    for (kind, cell) in [
        ("skills", &custom.skills),
        ("servers", &custom.servers),
        ("rules", &custom.rules),
        ("commands", &custom.commands),
        ("hooks", &custom.hooks),
        ("subagents", &custom.subagents),
        ("plugins", &custom.plugins),
    ] {
        assert!(matches!(cell, Cell::Unknown), "{kind}: a kind that no page places is drawn as one that Cursio does not read, never as none");
    }
}
