//! Item 3, the home, the files and the places: the one folder that is named, and everything that no saved page names left empty.

use super::hermes;
use crate::vendors::customize::Cell;
use std::path::Path;

#[test]
fn its_home_is_dot_hermes_below_a_home_and_hermes_home_is_the_variable_it_reads_for_itself() {
    let spec = hermes();
    assert_eq!(spec.default_home_rel, ".hermes");
    assert_eq!(spec.default_home_in(Path::new("/home/me")), Path::new("/home/me").join(".hermes"));
    assert_eq!(spec.config_env_var, Some("HERMES_HOME"));
    assert_eq!(spec.config_env_vars, &["HERMES_HOME"][..]);
    // A folder an agent reads for itself is never taken out of what its pane is started with, and no card lists it as a trace of an outer session.
    assert!(!crate::vendors::outer_session::is_left_by_an_outer_session("HERMES_HOME"));
    assert!(spec.outer_session_env.is_empty(), "no saved page names a variable that a session of it leaves behind");
}

#[test]
// Mended to the new fact (the real look at 0.23.2): the name said "because no page does". Its servers are the `mcp_servers:` mapping of `config.yaml` and its sessions are rows of `state.db`, so
// a page and a run do name the places; what was missing was a reader of YAML (`McpConfigShape` knew JSON and TOML) and of that database.
// Mended again to the new fact (its servers, 2026-11-22): the card names `config.yaml` and the YAML shape (`yaml_mcp.rs` reads the names of the servers by the lines of the file and writes Cursio's own entry
// as one block of lines), so `cursio mcp install hermes` writes it; the pin said that no file was named. No reader of `state.db` is built, and no file is named for skills, commands or sessions.
fn its_servers_are_the_yaml_file_that_the_card_names_and_no_other_file_is_read_for_skills_commands_or_sessions() {
    let spec = hermes();
    assert_eq!(spec.mcp_config_rel, Some("config.yaml"));
    assert_eq!(spec.mcp_shape, Some(crate::vendors::McpConfigShape::YamlMcpServers));
    assert!(spec.mcp_config_alt_rels.is_empty() && !spec.mcp_config_in_home_root, "the one file is `config.yaml` under its home");
    assert!(spec.mcp_install && spec.mcp_cli_setup.is_none(), "`cursio mcp install` writes a block of that file and runs no command of Hermes's: `hermes mcp add` was never run");
    assert!(spec.mcp_project_discovery_rels.is_empty() && spec.mcp_home_discovery_rels.is_empty() && !spec.mcp_has_embedded_projects_table);
    assert_eq!(spec.mcp_file_under_home(Path::new("/home/me")), Some(Path::new("/home/me/.hermes/config.yaml").to_path_buf()));
    assert!(spec.skills_subdir.is_none(), "linking a skill into a folder that is a guess would write into a person's home");
    assert!(spec.prompt_folders.is_empty() && !spec.can_take_session_start_hint);
    assert!(spec.own_places.is_empty(), "no second place under the home is named");
    assert!(spec.sessions.is_none() && !spec.keeps_local_session_files, "its sessions are rows of `state.db`, and no reader of that file is built");
    // Mended to the new fact (the door of Hermes Agent): `session/list` answers (SEEN: `{sessions: []}` for a fresh folder), and a row goes back to a session by the id of a Thread's session, which is the
    // id that its screen is told (`--resume SESSION`). The pin said that a row could not be opened. No file is read for it, so `sessions` stays `None` above.
    assert!(spec.asked_sessions.is_some(), "it says what it has when it is asked");
    // Mended to the new fact (its hooks, 2026-11-22): the card has hooks now, which are written into its folder when a person sets them up (the block of `config.yaml` and the pairs of its allowlist). The pin said
    // that nothing of Cursio's was written there. It has no extension of Cursio's.
    assert!(spec.hooks.is_some() && spec.extension.is_none(), "its hooks are the block of its `config.yaml` and no extension");
}

#[test]
// Mended to the new fact (its servers and its hooks, 2026-11-22): the servers are listed by name from the lines of `config.yaml` and the hooks show what Cursio's own stand at, so those two cells have a place
// (`Place::FROM_CARD`, read from the card's own slices); the pin said that no kind was read. The other five were not looked up and stay `Unknown`.
// Mended to the new fact again (2026-12-01, its pages read again): its rules are the context files of its page, read from the card, so three kinds are read and four stay `Unknown`, each with the
// reason over its cell in the card. The pin said that five stayed `Unknown`.
// Mended to the new fact again (its skills, 2026-12-06): its skills are read from the folders of its page, with the level of categories (`skills.rs`), so four kinds are read and three stay `Unknown`.
// The pin said that four stayed `Unknown`.
fn the_customize_view_reads_its_skills_servers_hooks_and_rules_and_says_cursio_does_not_read_the_other_three_and_never_that_it_has_none() {
    let c = &hermes().customize;
    for (kind, cell) in [("commands", &c.commands), ("subagents", &c.subagents), ("plugins", &c.plugins)] {
        assert!(matches!(cell, Cell::Unknown), "{kind}: a kind that nobody could read is `Unknown`, which is drawn as a line that says Cursio does not read it");
    }
    assert!(matches!(c.skills, Cell::Has(_)), "skills: read, from the folders of its page");
    for (kind, cell) in [("servers", &c.servers), ("hooks", &c.hooks)] {
        assert_eq!(cell.place(), Some(crate::vendors::customize::Place::FROM_CARD), "{kind}: read through the card's own slice");
    }
    assert!(matches!(c.rules, Cell::Has(_)) && c.rules.place().is_some_and(|place| place.shared), "its rules are files that its page names, and the project's file that other agents read is the shared place");
}

#[test]
fn hermes_reads_the_context_files_its_page_names_and_the_skills_below_its_categories_in_a_stand_in_home() {
    use crate::customize::{World, read};
    use crate::vendors::{VendorId, customize::Kind};
    let dir = crate::vendors::customize_tests::stand_in("hermes");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let put = |path: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let own = hermes().default_home_in(&home);
    put(own.join("SOUL.md"), "Be warm and brief.\n");
    put(project.join(".hermes.md"), "Project instructions.\n");
    put(project.join("HERMES.md"), "The same, in capitals.\n");
    put(project.join("AGENTS.override.md"), "Personal.\n");
    put(project.join("AGENTS.md"), "Shared rules.\n");
    put(project.join("CLAUDE.md"), "A compatible name.\n");
    // Cursor's file that its page reads when none of the others is there is not one of the places of the card.
    put(project.join(".cursorrules"), "Cursor's.\n");
    // Its skills are one level below a category folder (`mlops/axolotl`), and the view reads that level (`Shape::SkillCategories`), whether or not a folder is flat.
    // Mended to the new fact (its skills, 2026-12-06): the cell was `Unknown` and the view listed nothing of them, whether or not a folder was flat; both are listed now.
    put(own.join("skills/mlops/axolotl/SKILL.md"), "---\nname: axolotl\n---\nTrain it.");
    put(own.join("skills/flat/SKILL.md"), "---\nname: flat\n---\nListed too.");

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Hermes), "{:?}", list.here);
    let reads = |kind: Kind| -> Vec<String> {
        let mut names: Vec<String> =
            list.entries[kind.index()].iter().filter(|entry| entry.readers.contains(&VendorId::Hermes)).map(|entry| entry.name.clone()).collect();
        names.sort();
        names
    };
    let mut rules = ["~/.hermes/SOUL.md", ".hermes.md", "HERMES.md", "AGENTS.override.md", "AGENTS.md", "CLAUDE.md"].map(String::from).to_vec();
    rules.sort();
    assert_eq!(reads(Kind::Rules), rules, "its own `SOUL.md`, and the files of its page at the root of the project; not Cursor's `.cursorrules`");
    assert_eq!(reads(Kind::Skills), ["axolotl", "flat"], "read: the skill below a category and the one that lies in the folder itself");
    let _ = std::fs::remove_dir_all(&dir);
}
