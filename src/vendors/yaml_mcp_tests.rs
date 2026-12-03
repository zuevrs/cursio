//! Cursio's entry on a list of servers that is YAML (`yaml_mcp.rs`), and what the rest of Cursio does with Hermes's `mcp_servers:` through it: the names that Customize lists, the entry that
//! `cursio mcp install hermes` writes and `uninstall` takes out, and the words of a file that cannot be read cleanly. The file is a person's, so every write is also taken back and held to the
//! first text byte for byte. Scratch homes only: no Hermes is run, nothing of anyone's own folder is read.

use super::yaml_mcp::{names, put_entry, read_entry, take_entry};
use crate::mcp_setup::{self, Agent, Listed, Standing};
use crate::testkit::scratch::Scratch;
use crate::vendors::{McpConfigShape, VendorId};
use serde_json::json;
use std::path::{Path, PathBuf};

/// A `config.yaml` with servers of a person's: a program with arguments and a variable, a remote one with headers, a quoted name with a space, a comment between two, and keys of other things.
const PERSON: &str = "# Hermes settings\nmodel:\n  default: glm-5.3-flash\n\nmcp_servers:\n  filesystem:\n    command: \"npx\"\n    args: [\"-y\", \"@modelcontextprotocol/server-filesystem\", \"/home/me\"]\n  \"remote one\":\n    url: \"https://mcp.example.com/mcp\"\n    headers:\n      Authorization: \"Bearer not-a-real-key\"\n  # the third\n  github:\n    command: npx\n    env:\n      TOKEN: abc\nagent:\n  hooks:\n    keep: 1\n";

/// A `config.yaml` as a fresh home makes it: comments, one key, and the example of the servers commented out.
const FRESH: &str = "# Hermes Agent config\nmodel:\n  default: glm-5.3-flash\n\n# mcp_servers:\n#   filesystem:\n#     command: \"npx\"\n#     args: [\"-y\", \"@modelcontextprotocol/server-filesystem\", \"/path\"]\nhooks_auto_accept: false\n";

fn entry(exe: &str) -> serde_json::Value {
    json!({ "command": exe, "args": ["mcp", "--tools", "read"] })
}

fn hermes() -> Agent {
    Agent::try_from(VendorId::Hermes).expect("the card says that Cursio's tools can be put on its list")
}

// ---- the names ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_names_are_read_by_the_lines_in_the_order_written_and_what_is_under_a_name_is_not_one() {
    assert_eq!(names(PERSON).unwrap(), ["filesystem", "remote one", "github"]);
    assert_eq!(names(FRESH).unwrap(), Vec::<String>::new(), "a mapping that is only a comment is no list");
    assert_eq!(names("model: x\n").unwrap(), Vec::<String>::new());
    assert_eq!(names("").unwrap(), Vec::<String>::new());
    assert_eq!(names("mcp_servers:\n").unwrap(), Vec::<String>::new(), "a key with nothing under it lists none");
    assert_eq!(names("mcp_servers: {}\n").unwrap(), Vec::<String>::new(), "an empty mapping in braces lists none");
    assert_eq!(names("mcp_servers: null\nother: 1\n").unwrap(), Vec::<String>::new());
    assert_eq!(names("mcp_servers:\n    deep:\n        command: x\n    deeper:\n        command: y\n").unwrap(), ["deep", "deeper"], "any one indent, kept to the end of the mapping");
    assert_eq!(names("mcp_servers:\r\n  one:\r\n    command: x\r\n  two:\r\n    url: y\r\n").unwrap(), ["one", "two"], "CRLF");
    assert_eq!(names("mcp_servers:\n  one:\n    command: x").unwrap(), ["one"], "no final line end");
    assert_eq!(names("# >>> Cursio MCP servers >>> note\nmcp_servers:\n  cursio:\n    command: \"x\"\n    args: [\"mcp\"]\n# <<< Cursio MCP servers <<<\n").unwrap(), ["cursio"], "Cursio's own block is a list like any other");
}

#[test]
fn a_file_that_does_not_read_cleanly_says_so_in_words_and_lists_no_name() {
    for (text, says) in [
        ("mcp_servers: {a: {command: x}}\n", "written on one line"),
        ("mcp_servers: [a, b]\n", "written on one line"),
        ("mcp_servers:\n\ta:\n\t\tcommand: x\n", "a tab"),
        ("mcp_servers:\n  - a\n  - b\n", "cannot read as a name"),
        ("mcp_servers:\n  ? a\n", "cannot read as a name"),
        ("mcp_servers:\n  a: 1\n  : b\n", "cannot read as a name"),
    ] {
        let why = names(text).expect_err(text);
        assert!(why.contains(says), "{text:?}: {why}");
        assert!(!why.to_lowercase().contains("json"), "{why}: never a word of another format");
    }
}

// ---- the entry ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_entry_is_one_block_after_the_last_line_and_comes_out_again_byte_for_byte() {
    for first in [FRESH, "", "a: 1", "a: 1\r\nb: 2\r\n", "# only a comment\n"] {
        let with = put_entry(Some(first), "cursio", &entry("/Applications/Cursio.app/Contents/MacOS/cursio")).unwrap().expect("a change");
        assert!(with.starts_with(first), "what was there is not touched: {with:?}");
        assert!(with.contains("# >>> Cursio MCP servers >>>") && with.contains("# <<< Cursio MCP servers <<<"), "{with}");
        let eol = if first.contains("\r\n") { "\r\n" } else { "\n" };
        assert!(with.contains(&format!("mcp_servers:{eol}  cursio:{eol}    command: \"/Applications/Cursio.app/Contents/MacOS/cursio\"{eol}    args: [\"mcp\", \"--tools\", \"read\"]{eol}")), "{with:?}");
        assert_eq!(put_entry(Some(&with), "cursio", &entry("/Applications/Cursio.app/Contents/MacOS/cursio")).unwrap(), None, "again: nothing to change");
        assert_eq!(take_entry(Some(&with)).unwrap().as_deref(), Some(first), "taking it out gives the first text: {first:?}");
        assert_eq!(names(&with).unwrap(), ["cursio"]);
    }
    assert_eq!(put_entry(None, "cursio", &entry("/x/cursio")).unwrap().map(|text| take_entry(Some(&text)).unwrap()), Some(Some(String::new())), "no file gives a file with only the block, and an empty one back");
    assert_eq!(take_entry(Some(FRESH)).unwrap(), None, "none of Cursio's: nothing to take out");
    assert_eq!(take_entry(None).unwrap(), None);
}

#[test]
fn a_file_with_servers_of_the_persons_own_is_refused_in_words_and_never_touched() {
    let why = put_entry(Some(PERSON), "cursio", &entry("/x/cursio")).expect_err("a mapping of the person's");
    assert!(why.contains("`mcp_servers:` of its own") && why.contains("line 5") && why.contains("nothing was written"), "{why}");
    for flow in ["{\"mcp_servers\": {}}\n", "[1, 2]\n", "- a\n- b\n"] {
        let why = put_entry(Some(flow), "cursio", &entry("/x/cursio")).expect_err(flow);
        assert!(why.contains("nothing was written"), "{flow:?}: {why}");
    }
    let broken = "# >>> Cursio MCP servers >>> x\nmcp_servers:\n  cursio:\n    command: \"x\"\n";
    let why = put_entry(Some(broken), "cursio", &entry("/x/cursio")).expect_err("a mark with no end");
    assert!(why.contains("nothing was written"), "{why}");
    assert!(take_entry(Some(broken)).is_err(), "and the marks that are not in order are not taken out either");
}

#[test]
fn the_hooks_block_and_the_servers_block_live_in_one_file_and_each_comes_out_on_its_own() {
    use super::yaml_block::{Block, put, take};
    let hooks = Block::new("hooks", "hooks");
    let body = vec!["hooks:".to_string(), "  pre_llm_call:".to_string(), "    - command: \"x hook hermes\"".to_string()];
    let with_hooks = put(Some(FRESH), &hooks, &body, "u").unwrap().unwrap();
    let with_both = put_entry(Some(&with_hooks), "cursio", &entry("/x/cursio")).unwrap().unwrap();
    assert_eq!(take_entry(Some(&with_both)).unwrap().as_deref(), Some(with_hooks.as_str()), "the servers go and the hooks stay");
    let without_hooks = take(Some(&with_both), &hooks).unwrap().unwrap();
    assert_eq!(take_entry(Some(&without_hooks)).unwrap().as_deref(), Some(FRESH));
    assert_eq!(names(&with_both).unwrap(), ["cursio"], "the names are read through the other block");
}

#[test]
fn what_the_block_says_is_read_back_exactly_as_it_was_written() {
    for (command, args) in [
        ("/Applications/Cursio.app/Contents/MacOS/cursio", vec!["mcp"]),
        ("/Applications/My Apps/Cursio.app/Contents/MacOS/cursio", vec!["mcp", "--tools", "all"]),
        ("/odd \"quoted\" \\ back/cursio", vec!["mcp", "a \"b\" c", "d\\e", "tab\there", "ünï", "hash # not a comment", "colon: here", "[bracket]", "comma, here"]),
        ("/x/cursio", vec![]),
    ] {
        let written = put_entry(Some(FRESH), "cursio", &json!({ "command": command, "args": args })).unwrap().unwrap();
        let read = read_entry(&written, "cursio").unwrap().expect("the block is there");
        assert_eq!(read, (command.to_string(), args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>()), "{written}");
    }
}

#[test]
fn a_block_that_was_changed_by_hand_or_a_name_that_is_the_persons_is_told_in_words_and_never_guessed() {
    let ours = put_entry(Some(FRESH), "cursio", &entry("/x/cursio")).unwrap().unwrap();
    assert_eq!(read_entry(FRESH, "cursio").unwrap(), None, "no block and no entry of that name: not listed");
    assert_eq!(read_entry(PERSON, "cursio").unwrap(), None, "the person's servers, none of them Cursio's");
    let theirs = format!("{PERSON}# not a block\n").replace("  github:", "  cursio:");
    let why = read_entry(&theirs, "cursio").expect_err("a `cursio` of the person's own");
    assert!(why.contains("of its own") && why.contains("does not read"), "{why}");
    for edit in [("command: \"/x/cursio\"", "command: /x/cursio"), ("command: \"/x/cursio\"", "program: \"/x/cursio\""), ("args: [\"mcp\", \"--tools\", \"read\"]", "args: [mcp]")] {
        let changed = ours.replace(edit.0, edit.1);
        assert_ne!(changed, ours, "the edit must change the text: {edit:?}");
        let why = read_entry(&changed, "cursio").expect_err(edit.1);
        assert!(why.contains("changed so that they cannot be read") && why.contains("cursio mcp install hermes"), "{why}");
    }
    let wrong_name = ours.replace("  cursio:", "  other:");
    assert!(read_entry(&wrong_name, "cursio").is_err(), "a block with no entry of the name is not a list with Cursio on it");
}

// ---- through the installer of tools ---------------------------------------------------------------------------------------------------

fn config_in(home: &Scratch) -> PathBuf {
    let folder = home.create().join(".hermes");
    std::fs::create_dir_all(&folder).unwrap();
    folder.join("config.yaml")
}

#[test]
fn the_card_says_where_the_list_is_and_how_it_is_written() {
    let card = VendorId::Hermes.spec();
    assert_eq!(card.mcp_shape, Some(McpConfigShape::YamlMcpServers));
    assert_eq!(card.mcp_top_key(), "mcp_servers");
    assert!(card.mcp_install);
    let home = Scratch::new("yaml_mcp_card");
    let place = card.mcp_file_under_home(home.create()).unwrap();
    assert_eq!(place, home.path().join(".hermes").join("config.yaml"), "in its own folder, `config.yaml`");
    assert!(Agent::all().contains(&hermes()), "`cursio mcp` names it");
}

#[test]
fn cursios_tools_are_put_on_the_list_and_taken_off_again_through_the_installer_and_the_status_reads_it() {
    let home = Scratch::new("yaml_mcp_install");
    let file = config_in(&home);
    std::fs::write(&file, FRESH).unwrap();
    let agent = hermes();
    // A path that exists nowhere: `Standing::Elsewhere { gone }` asks the disk whether the listed program is still there, so under `/Applications/Cursio.app` this test failed on a Mac that has the app installed.
    let exe = Path::new("/nonexistent-volume/Cursio.app/Contents/MacOS/cursio");
    let serve: Vec<String> = vec!["--tools".into(), "read".into()];
    assert_eq!(mcp_setup::listed_in(agent, &file), Listed::Not);
    assert_eq!(agent.commands(exe, &serve), None, "it has no command of its own for this: the file is written");
    let wrote = mcp_setup::write_entry(agent, &file, agent.entry(exe, &serve)).unwrap();
    assert!(matches!(wrote, crate::install::Wrote::Changed { .. }), "{wrote:?}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(FRESH) && text.contains(&format!("    command: \"{}\"\n", exe.display())), "{text}");
    assert_eq!(mcp_setup::listed_in(agent, &file), Listed::Yes { command: exe.display().to_string(), args: vec!["mcp".into(), "--tools".into(), "read".into()] });
    assert_eq!(mcp_setup::standing(mcp_setup::listed_in(agent, &file), exe), Standing::Current(serve.clone()), "this Cursio's own program is current");
    assert!(
        matches!(mcp_setup::standing(mcp_setup::listed_in(agent, &file), Path::new("/Applications/Moved/cursio")), Standing::Elsewhere { gone: true, .. }),
        "a program that is somewhere else is said so"
    );
    assert!(matches!(mcp_setup::write_entry(agent, &file, agent.entry(exe, &serve)).unwrap(), crate::install::Wrote::Nothing), "a second time changes nothing");
    let off = mcp_setup::write_entry(agent, &file, None).unwrap();
    assert!(matches!(off, crate::install::Wrote::Changed { .. }), "{off:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FRESH, "byte for byte as it was");
    assert!(matches!(mcp_setup::write_entry(agent, &file, None).unwrap(), crate::install::Wrote::Nothing));
    assert_eq!(mcp_setup::listed_in(agent, &file), Listed::Not);
    // The copy beside the file is the FIRST one, the file as the person had it before Cursio's first change (mended to the new fact, b4622: it was made again at every change, so after the removal it held Cursio's own block).
    assert_eq!(std::fs::read_to_string(crate::install::backup_path(&file)).unwrap(), FRESH, "the copy kept at the first change stays through the removal");
}

#[test]
fn servers_of_the_persons_own_are_never_written_into_and_the_status_says_what_it_cannot_read() {
    let home = Scratch::new("yaml_mcp_theirs");
    let file = config_in(&home);
    std::fs::write(&file, PERSON).unwrap();
    let agent = hermes();
    let exe = Path::new("/Applications/Cursio.app/Contents/MacOS/cursio");
    let why = mcp_setup::write_entry(agent, &file, agent.entry(exe, &[])).expect_err("the person's mapping");
    assert!(why.contains("`mcp_servers:` of its own"), "{why}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), PERSON, "not a byte of it moved");
    assert!(!crate::install::backup_path(&file).exists(), "and no copy was made of what did not change");
    assert_eq!(mcp_setup::listed_in(agent, &file), Listed::Not, "none of the servers is Cursio's");
    std::fs::write(&file, "mcp_servers:\n  cursio:\n    command: x\n").unwrap();
    assert!(matches!(mcp_setup::listed_in(agent, &file), Listed::Unreadable(why) if why.contains("of its own")), "a `cursio` that the person wrote is theirs");
    assert!(mcp_setup::write_entry(agent, &file, None).is_ok_and(|wrote| matches!(wrote, crate::install::Wrote::Nothing)), "and taking Cursio's off leaves it");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mcp_servers:\n  cursio:\n    command: x\n");
}

#[test]
fn a_link_at_the_file_stays_a_link_and_its_target_is_the_one_that_is_written() {
    #[cfg(unix)]
    {
        let home = Scratch::new("yaml_mcp_link");
        let folder = home.create().join(".hermes");
        let dotfiles = home.path().join("dotfiles");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&dotfiles).unwrap();
        std::fs::write(dotfiles.join("config.yaml"), FRESH).unwrap();
        std::os::unix::fs::symlink(dotfiles.join("config.yaml"), folder.join("config.yaml")).unwrap();
        let agent = hermes();
        mcp_setup::write_entry(agent, &folder.join("config.yaml"), agent.entry(Path::new("/x/cursio"), &[])).unwrap();
        assert!(std::fs::symlink_metadata(folder.join("config.yaml")).unwrap().file_type().is_symlink(), "still a link");
        assert!(std::fs::read_to_string(dotfiles.join("config.yaml")).unwrap().contains("# >>> Cursio MCP servers >>>"), "the target was written");
        mcp_setup::write_entry(agent, &folder.join("config.yaml"), None).unwrap();
        assert_eq!(std::fs::read_to_string(dotfiles.join("config.yaml")).unwrap(), FRESH);
    }
}

// ---- the library and the readers that knew JSON and TOML --------------------------------------------------------------------------------

#[test]
fn the_library_neither_reads_nor_writes_a_file_of_yaml_and_a_card_with_a_file_and_no_shape_is_never_json() {
    use crate::library::Agent as LibAgent;
    // The library's own agents have a file of JSON or TOML, each with a shape; Hermes is not one of them (it has no skills folder that the library may link into).
    assert!(LibAgent::try_from(VendorId::Hermes).is_err(), "the library does not give things to Hermes");
    assert!(
        LibAgent::all().iter().all(|agent| agent.spec().mcp_config_rel.is_none() || matches!(agent.spec().mcp_shape, Some(shape) if shape != McpConfigShape::YamlMcpServers)),
        "a library agent that has a file has a shape that the library can write"
    );
    assert!(crate::vendors::all().iter().all(|id| id.spec().mcp_config_rel.is_none() || id.spec().mcp_shape.is_some()), "every card that names a file names how it is written");
}
