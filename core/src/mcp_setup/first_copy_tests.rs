//! The file of an agent that has no command for Cursio's tools (OpenCode's JSON, Hermes' YAML) is written by `write_entry`, and the copy beside it is the file as the person had it before
//! Cursio first changed it: it stays through a change of the options and through the removal. A copy made again at each change was, by the second, the file with Cursio's own entry in it,
//! and a JSON file that is written whole has lost its mark, its tabs and its line ends by then (b4622). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;

/// A file of JSON as a Windows editor leaves it: tabs and CRLF, and on Windows the byte-order mark that its editors put in front (a Unix reads the mark as part of the text, and the file as no JSON).
fn theirs_json() -> String {
    let mark = if cfg!(windows) { "\u{feff}" } else { "" };
    format!("{mark}{{\r\n\t\"model\": \"a/b\",\r\n\t\"mcp\": {{\r\n\t\t\"mine\": {{ \"type\": \"local\", \"command\": [\"m\"] }}\r\n\t}}\r\n}}\r\n")
}

/// A file of YAML with comments and a place of the person's own, and no list of tool servers yet (one that has its own is refused, and nothing is written).
const THEIRS_YAML: &str = "# my own settings\nmodel:\n  default: a/b\n\n# and the screen\ndisplay:\n  compact: true\n";

/// What each of the agents does with the copy over a change of options and a removal.
fn the_first_copy_stays(agent: Agent, name: &str, file_name: &str, theirs: &str) {
    let dir = kit::folder(&format!("mcp-first-copy-{name}"));
    let file = dir.join(file_name);
    std::fs::write(&file, theirs).unwrap();
    let exe = Path::new("/w/cursio");
    let first = |serve: &[&str]| agent.entry(exe, &serve.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    let kept = || std::fs::read(install::backup_path(&file)).unwrap();
    // Cursio is put on the list: the copy is made, and is the person's file to the byte.
    let wrote = write_entry(agent, &file, first(&[]));
    assert!(matches!(wrote, Ok(Wrote::Changed { backup: Some(_) })), "{name}: the first change makes the copy: {wrote:?}");
    assert_eq!(kept(), theirs.as_bytes(), "{name}: the file as it was");
    // The options change, and the entry goes: the copy is still the first.
    assert!(matches!(write_entry(agent, &file, first(&["--all"])), Ok(Wrote::Changed { .. })), "{name}: a change of options");
    assert_eq!(kept(), theirs.as_bytes(), "{name}: the first copy stays through a change of options");
    assert!(matches!(write_entry(agent, &file, None), Ok(Wrote::Changed { .. })), "{name}: the removal");
    assert_eq!(kept(), theirs.as_bytes(), "{name}: the first copy stays through the removal");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_json_file_of_an_agent_keeps_the_first_copy_through_a_change_of_options_and_the_removal() {
    the_first_copy_stays(Agent::OpenCode, "json", "opencode.json", &theirs_json());
}

#[test]
fn the_yaml_file_of_an_agent_keeps_the_first_copy_through_a_change_of_options_and_the_removal() {
    let Some(agent) = Agent::all().iter().copied().find(|agent| agent.spec().mcp_shape == Some(McpConfigShape::YamlMcpServers)) else {
        println!("SKIPPED: no agent keeps its tool servers in YAML");
        return;
    };
    the_first_copy_stays(agent, "yaml", "config.yaml", THEIRS_YAML);
}
