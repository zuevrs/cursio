//! A Library MCP server goes to the agent by the whole path of its program (`McpServerSpec::command` is "the program, by its whole path: the agent does not look for it"): a bare name is the file that
//! the PATH that the program was found by has (on Windows `npx` is the file `npx.cmd`, which an agent that starts `npx` by that name does not find), a way that is whole stays as it was written, and a
//! program that is not there is left out with the words that said so before. The arguments and the environment of the server are what they were.

use super::*;

/// A program that can be run, called `name`, in `dir`: where programs are run by their ending (Windows) it is the file with the ending `.cmd`. Its path.
fn stand_in(dir: &Path, name: &str) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        crate::testkit::stage::executable(&dir.join(name), "#!/bin/sh\nexit 0\n")
    }
    #[cfg(windows)]
    {
        let path = dir.join(format!("{name}.cmd"));
        std::fs::write(&path, "@echo off\r\n").unwrap();
        path
    }
}

#[test]
fn a_library_server_goes_to_the_agent_by_the_whole_path_of_its_program() {
    let dir = crate::testkit::scratch::fresh("acp-lib-paths");
    let (bin, library_dir) = (dir.join("bin"), dir.join("library"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&library_dir).unwrap();
    let npx = stand_in(&bin, "npx");
    let whole = stand_in(&dir, "whole");
    // The file that the bare name `npx` is on this system: `npx` where a program is its name, `npx.cmd` where it needs an ending.
    assert_eq!(npx.file_name().and_then(|name| name.to_str()), Some(if cfg!(windows) { "npx.cmd" } else { "npx" }));

    let library = crate::library::Library::at(&library_dir);
    let server = |name: &str, command: &str, args: &[&str]| crate::library::Server {
        name: name.into(),
        command: command.into(),
        args: args.iter().map(|word| word.to_string()).collect(),
        env: std::collections::BTreeMap::from([("DOCS_TOKEN".to_string(), "kept".to_string())]),
        enabled: true,
        ..Default::default()
    };
    let missing = dir.join("no-such-mcp-program").to_string_lossy().into_owned();
    for added in [
        server("docs", "npx", &["-y", "docs-mcp"]),
        // A way that is whole is the agent's to start as it was written: no ending is made for it and none is taken away.
        server("whole", &whole.to_string_lossy(), &["--stdio"]),
        server("ghost", "no-such-mcp-program", &[]),
        server("lost", &missing, &[]),
    ] {
        library.add_server(added, false).unwrap();
    }

    let path = std::env::join_paths([&bin]).unwrap().into_string().unwrap();
    let env = |name: &str| (name == "PATH").then(|| path.clone());
    let scope = ToolScope::from_chat_tools(crate::config::ChatTools::Panes);
    let (servers, notes) = servers_for_session(&scope, Path::new("/opt/cursio/bin/cursio"), &library, env);

    // What the request carries of each server (`to_json`): its program is a whole path, and its arguments and its variables are the ones that were put in the Library.
    let sent = |name: &str| servers.iter().find(|server| server.name == name).map(McpServerSpec::to_json).unwrap_or_else(|| panic!("{name} is in the servers: {servers:?}"));
    let docs = sent("docs");
    assert_eq!(docs["command"], json!(npx.to_string_lossy()), "`npx` goes as the file that the PATH has by that name");
    assert_eq!(docs["args"], json!(["-y", "docs-mcp"]));
    assert_eq!(docs["env"], json!([{"name": "DOCS_TOKEN", "value": "kept"}]));
    let whole_sent = sent("whole");
    assert_eq!(whole_sent["command"], json!(whole.to_string_lossy()), "a whole path is not touched");
    assert_eq!(whole_sent["args"], json!(["--stdio"]));
    // The program of Cursio's own server is its own (`exe`), as it was.
    assert_eq!(sent(crate::mcp_setup::NAME)["command"], json!("/opt/cursio/bin/cursio"));

    // A program that is not there is left out, in the words that said so before: a bare name and a way alike.
    assert!(!servers.iter().any(|server| server.name == "ghost" || server.name == "lost"), "{servers:?}");
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes.contains(&"MCP server ghost could not start (no-such-mcp-program was not found) and was left out.".to_string()), "{notes:?}");
    assert!(notes.contains(&format!("MCP server lost could not start ({missing} was not found) and was left out.")), "{notes:?}");
    assert!(notes.iter().all(|note| !note.contains("DOCS_TOKEN") && !note.contains("kept")), "no variable of a server is said in a note: {notes:?}");
}
