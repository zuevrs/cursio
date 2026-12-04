//! The servers of an agent that keeps them in a TOML file (`[mcp_servers.NAME]`, as the file of Grok Build says them, written by `grok mcp add`): the Customize
//! view read every such file as JSON, so a person's `config.toml` was told as a file that is not valid JSON and none of its servers was listed. It reads a file by the shape that the
//! card says (`mcp_shape`), the program or the host of each server is all that is shown, and a value is never shown. Grok Build's card had no settings sheet when these cases were written and has one now, so
//! the reader of its sheet (`agent_sheet`) is what they hold to these facts. Stand-in homes, nothing of the real home, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::{McpConfigShape, VendorId};

/// Grok's card as these cases first read it, with its file, its shape and the project's file written out, so that the reader is held on its own facts and not on the card's. Since b3781 the card says all
/// three itself (`grok_servers_tests.rs` reads through the card as it is).
fn toml_card() -> VendorSpec {
    VendorSpec {
        mcp_config_rel: Some("config.toml"),
        mcp_shape: Some(McpConfigShape::CodexToml),
        mcp_project_discovery_rels: &[".grok/config.toml"],
        ..*VendorId::Grok.spec()
    }
}

/// What `grok mcp add` writes, with a program, its arguments and its environment, and a server that is reached by an address and has a header.
const HOME_FILE: &str = "[cli]\ninstaller = \"npm\"\n\n[mcp_servers.docs]\ncommand = \"/opt/bin/docs-server\"\nargs = [\"--token\", \"sk-args-not-shown\"]\nenabled = true\n\n\
    [mcp_servers.docs.env]\nAPI_KEY = \"sk-env-not-shown\"\n\n[mcp_servers.wiki]\nurl = \"https://wiki.example.com/mcp?key=sk-query-not-shown\"\nenabled = true\n\n\
    [mcp_servers.wiki.headers]\nAuthorization = \"Bearer sk-header-not-shown\"\n";

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read_servers(home: &Path, project: Option<&Path>) -> (Vec<Entry>, Vec<Note>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    servers_of(&World::under(home, project), &toml_card(), &[VendorId::Grok], &mut out, &mut notes);
    (out, notes)
}

#[test]
fn the_servers_of_a_toml_file_are_listed_by_name_and_start_and_nothing_of_their_values_is_shown() {
    let place = Scratch::new("customize-toml-listed");
    let (home, project) = (place.create().join("home"), place.create().join("project"));
    let file = home.join(".grok/config.toml");
    put(&file, HOME_FILE);
    put(&project.join(".grok/config.toml"), "[mcp_servers.local]\ncommand = \"local-server\"\n");

    let (out, notes) = read_servers(&home, Some(&project));
    assert!(notes.is_empty(), "a valid file makes no note: {notes:?}");
    let listed: Vec<(&str, &str, Scope)> = out.iter().map(|entry| (entry.name.as_str(), entry.about.as_str(), entry.scope)).collect();
    assert_eq!(
        listed,
        [("docs", "docs-server", Scope::User), ("wiki", "wiki.example.com", Scope::User), ("local", "local-server", Scope::Project)],
        "the person's file first, each server by its name and by the program or the host that starts it, then the project's"
    );
    assert!(out.iter().all(|entry| entry.agent == Some(VendorId::Grok) && !entry.about.contains("not-shown")), "no argument, variable, query or header is read out: {out:?}");
    assert_eq!(out[0].file.as_deref(), Some(file.as_path()), "the entry knows the file it was read from");
}

#[test]
fn a_toml_file_that_is_not_valid_is_told_as_that_and_none_of_its_words_are_said() {
    let place = Scratch::new("customize-toml-damaged");
    let (home, project) = (place.create().join("home"), place.create().join("project"));
    // Mended to the new fact (the settings sheet of Grok): the person's `config.toml` is Grok's settings file now, and a settings file that does not read is told once, on its own page (`agent_sheet`), so this view
    // says nothing of it and lists none of its servers. The project's own file is a list of servers and no more, so a damaged one is still told here, with its line and nothing of what it held.
    put(&home.join(".grok/config.toml"), "[mcp_servers.docs\ncommand = \"sk-damaged-not-shown\n");
    let (out, notes) = read_servers(&home, None);
    assert!(out.is_empty() && notes.is_empty(), "{out:?} {notes:?}");
    put(&project.join(".grok/config.toml"), "[mcp_servers.docs\ncommand = \"sk-damaged-not-shown\n");
    let (out, notes) = read_servers(&home, Some(&project));
    assert!(out.is_empty(), "{out:?}");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].text.starts_with(".grok/config.toml: Not valid TOML") && notes[0].kind == Kind::Servers && notes[0].agent == Some(VendorId::Grok), "{notes:?}");
    assert!(!notes[0].text.contains("not-shown"), "the note does not carry what the file said: {notes:?}");
}

#[test]
fn a_file_that_is_not_there_or_has_no_servers_makes_neither_a_row_nor_a_note_and_a_servers_key_that_is_no_table_lists_none() {
    let place = Scratch::new("customize-toml-none");
    let home = place.create().join("home");
    let (out, notes) = read_servers(&home, None);
    assert!(out.is_empty() && notes.is_empty(), "no file: {out:?} {notes:?}");
    put(&home.join(".grok/config.toml"), "[cli]\ninstaller = \"npm\"\n");
    let (out, notes) = read_servers(&home, None);
    assert!(out.is_empty() && notes.is_empty(), "a file with no servers: {out:?} {notes:?}");
    put(&home.join(".grok/config.toml"), "mcp_servers = \"docs\"\n");
    let (out, notes) = read_servers(&home, None);
    // Mended to the new fact (the settings sheet of Grok): the reader of a sheet takes the servers where `mcp_servers` is a table and passes it by where it is not, as it does for every card that has a sheet,
    // so a key that is no table lists none and is not told here any more.
    assert!(out.is_empty() && notes.is_empty(), "{out:?} {notes:?}");
}

#[test]
fn a_card_that_keeps_its_servers_in_json_is_read_as_json_still() {
    let place = Scratch::new("customize-toml-json-still");
    let home = place.create().join("home");
    put(&home.join(".omp/agent/mcp.json"), "{\"mcpServers\":{\"files\":{\"command\":\"files-server\"}}}");
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    servers_of(&World::under(&home, None), VendorId::Omp.spec(), &[VendorId::Omp], &mut out, &mut notes);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(out.iter().map(|entry| (entry.name.as_str(), entry.about.as_str())).collect::<Vec<_>>(), [("files", "files-server")]);
}
