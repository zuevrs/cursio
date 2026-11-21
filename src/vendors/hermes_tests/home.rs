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
// a page and a run do name the places; what is missing is a reader of YAML (`McpConfigShape` knows JSON and TOML) and of that database, and the test says that.
fn it_names_no_file_that_cursio_can_read_for_servers_skills_commands_or_sessions() {
    let spec = hermes();
    assert!(spec.mcp_config_rel.is_none() && spec.mcp_config_alt_rels.is_empty() && spec.mcp_shape.is_none(), "no file for its servers is named: it is YAML and no shape reads that");
    assert!(spec.mcp_cli_setup.is_none() && !spec.mcp_install, "so `cursio mcp install` has nothing to write for it");
    assert!(spec.mcp_project_discovery_rels.is_empty() && spec.mcp_home_discovery_rels.is_empty() && !spec.mcp_has_embedded_projects_table);
    assert_eq!(spec.mcp_file_under_home(Path::new("/home/me")), None);
    assert!(spec.skills_subdir.is_none(), "linking a skill into a folder that is a guess would write into a person's home");
    assert!(spec.prompt_folders.is_empty() && !spec.can_take_session_start_hint);
    assert!(spec.own_places.is_empty(), "no second place under the home is named");
    assert!(spec.sessions.is_none() && !spec.keeps_local_session_files, "its sessions are rows of `state.db`, and no reader of that file is built");
    // Mended to the new fact (the door of Hermes Agent): `session/list` answers (SEEN: `{sessions: []}` for a fresh folder), and a row goes back to a session by the id of a Thread's session, which is the
    // id that its screen is told (`--resume SESSION`). The pin said that a row could not be opened. No file is read for it, so `sessions` stays `None` above.
    assert!(spec.asked_sessions.is_some(), "it says what it has when it is asked");
    assert!(spec.hooks.is_none() && spec.extension.is_none(), "nothing of Cursio's is written into its folder");
}

#[test]
fn the_customize_view_says_cursio_does_not_read_any_kind_of_it_and_never_that_it_has_none() {
    let c = &hermes().customize;
    for (kind, cell) in [("skills", &c.skills), ("servers", &c.servers), ("rules", &c.rules), ("commands", &c.commands), ("hooks", &c.hooks), ("subagents", &c.subagents), ("plugins", &c.plugins)] {
        assert!(matches!(cell, Cell::Unknown), "{kind}: a kind that nobody looked up is `Unknown`, which is drawn as a line that says Cursio does not read it");
    }
}
