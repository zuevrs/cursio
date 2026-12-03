//! Which program a tool server of omp's list is started by (fix114 q1, a door that fix107 s7 left). The entry names a `command`, and a bare name
//! of it was run by the system, which looks it up on the PATH that the child has: the entry's own `env` may say one, and a relative entry of any
//! PATH is a folder of the project that the child starts in. Now a bare name is found in the places that every other door searches
//! (`agents::search_dirs`) or the server is left out, and a way with a slash is run as the entry says. The stand-ins here are programs of the
//! test's own folder; no real tool server is started, and no environment variable is set.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A program called `name` in `folder` that leaves a file named `started` beside it and ends.
#[cfg(unix)]
fn planted(folder: &std::path::Path, name: &str) -> std::path::PathBuf {
    stage::executable(&folder.join(name), format!("#!/bin/sh\necho started > '{}'\n", folder.join("started").display()))
}

#[cfg(unix)]
#[test]
fn a_tool_server_that_is_only_a_name_is_not_found_on_the_path_that_its_own_entry_gives() {
    let scratch = Scratch::new("omp-tool-bare");
    let folder = scratch.create();
    planted(folder, "cursio-planted-tool");
    let env = [("PATH".to_string(), folder.display().to_string())];
    let started = StdioMcpClient::spawn_within("cursio-planted-tool", &[], &env, WAITS);
    assert!(started.is_err(), "the planted program says nothing of a tool server");
    assert!(!folder.join("started").exists(), "a program called so in the folder that the entry's PATH names was started");
}

#[cfg(unix)]
#[test]
fn a_tool_server_that_is_given_a_way_is_started_as_given() {
    let scratch = Scratch::new("omp-tool-way");
    let folder = scratch.create();
    let program = planted(folder, "tool-server");
    let started = StdioMcpClient::spawn_within(&program.display().to_string(), &[], &[], WAITS);
    assert!(started.is_err(), "it says nothing of a tool server");
    assert!(folder.join("started").exists(), "the program that the entry names by its way was not started");
}

#[test]
fn an_entry_that_says_mcp_with_a_name_no_place_has_is_left_out() {
    let params = |command: &str| json!({"mcpServers": [{"name": "cursio", "command": command, "args": ["mcp", "--panes"], "env": []}]});
    let mut bridge = OmpRpcBridge::new();
    bridge.configure_mcp_servers(&params("cursio-planted-cursio"), &mut Vec::new());
    assert!(bridge.host_tool_backends.is_empty(), "a bare name that no place has would be run by whatever the PATH finds, at the first call");
    // The same entry with a way from the root is Cursio's own server, whose tools are listed with nothing run.
    let mut bridge = OmpRpcBridge::new();
    bridge.configure_mcp_servers(&params("/opt/cursio/bin/cursio"), &mut Vec::new());
    assert_eq!(bridge.host_tool_backends.len(), 1, "an entry with a way is kept");
}
