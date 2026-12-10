//! The compile cache of Node on the bridge's start of the adapter (build89 s1). Codex's adapter is not started by `cursio acp` itself but by the
//! bridge it is wrapped in, so this is the start where the cache does Codex any good: the adapter that stands in its folder gets the cache
//! under the adapters' home, and the line that was given (`npx`, or the fall back from the folder) gets no cache. The roots of the system are
//! the other thing a Node start is given: the line that was given has them too when its program is Node's, unless the person set them.

use super::*;

/// What the command was given to add to its environment, by name (`None` is a variable it was told to remove).
fn given(run: &Command, name: &str) -> Option<Option<String>> {
    run.get_envs().find(|(var, _)| var.to_str() == Some(name)).map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

fn node_line() -> Vec<String> {
    vec!["/adapters/node".to_string(), "/adapters/codex-acp/bin.js".to_string()]
}

#[test]
fn the_adapter_started_from_its_folder_gets_the_cache_and_the_line_that_was_given_does_not() {
    let home = Path::new("/cursio-home/adapters");
    let nobody = |_: &str| false;
    let folder = Path::new("/adapters/codex-acp/node_modules/.bin");
    let env = [("CURSIO_CODEX_SOCK", OsString::from("/run/codex.sock"))];
    // From its folder: the cache, the bridge's own additions and the folder's `PATH` are all there.
    let direct = adapter_command(&node_line(), Some(folder), &env, home, &nobody);
    // The folder under the home of the adapters, joined as the system joins a folder to a path.
    assert_eq!(given(&direct, "NODE_COMPILE_CACHE"), Some(Some(home.join(".compile-cache").to_string_lossy().into_owned())));
    assert_eq!(given(&direct, "CURSIO_CODEX_SOCK"), Some(Some("/run/codex.sock".to_string())));
    assert!(given(&direct, "PATH").is_some_and(|path| path.is_some_and(|path| path.starts_with("/adapters/codex-acp/node_modules/.bin"))));
    // The line that was given runs as it always did: nothing of the cache, and the bridge's additions only.
    let line = adapter_command(&["npx".to_string(), "-y".to_string(), "@agentclientprotocol/codex-acp".to_string()], None, &env, home, &nobody);
    assert_eq!(given(&line, "NODE_COMPILE_CACHE"), None);
    assert_eq!(given(&line, "CURSIO_CODEX_SOCK"), Some(Some("/run/codex.sock".to_string())));
    // Mended to the new fact: the folder that `npx` was found in is added LAST to the PATH where this process's PATH lacks it, so the line has a PATH on a computer that keeps Node outside it
    // (`launcher_path_tests`); what stays is that no folder of an adapter is put first on it.
    assert!(given(&line, "PATH").is_none_or(|path| path.is_some_and(|path| !path.starts_with("/adapters"))));
}

#[test]
fn the_line_that_was_given_believes_the_roots_of_the_system_when_its_program_is_nodes_unless_the_person_set_them() {
    let home = Path::new("/cursio-home/adapters");
    let nobody = |_: &str| false;
    let roots = crate::adapters::SYSTEM_CA_VAR;
    let npx = ["npx".to_string(), "-y".to_string(), "@agentclientprotocol/codex-acp".to_string()];
    // `npx` as it was given, with no folder to start from: the roots of the system, as every other start of a line that is Node's has them (`acp::cli::agent_env`).
    assert_eq!(given(&adapter_command(&npx, None, &[], home, &nobody), roots), Some(Some("1".to_string())));
    // The ending of a program and the folder it stands in do not change what it is.
    for program in ["npx.cmd", "/opt/node/bin/npx", "node", "NPM.EXE"] {
        let line = [program.to_string(), "x".to_string()];
        assert_eq!(given(&adapter_command(&line, None, &[], home, &nobody), roots), Some(Some("1".to_string())), "{program}");
    }
    // What the person set is theirs, `0` too: the program inherits it as it is and the bridge says nothing.
    let own = |name: &str| name == roots;
    assert_eq!(given(&adapter_command(&npx, None, &[], home, &own), roots), None);
    // A program that is not Node's has its own way to trust a network, and is given nothing.
    for program in ["codex-acp", "/usr/local/bin/codex-acp", "omp"] {
        let line = [program.to_string()];
        assert_eq!(given(&adapter_command(&line, None, &[], home, &nobody), roots), None, "{program}");
    }
    // The cache is still no part of the line that was given, and the start from the folder has the roots as it had.
    assert_eq!(given(&adapter_command(&npx, None, &[], home, &nobody), "NODE_COMPILE_CACHE"), None);
    let direct = adapter_command(&node_line(), Some(Path::new("/adapters/codex-acp/node_modules/.bin")), &[], home, &nobody);
    assert_eq!(given(&direct, roots), Some(Some("1".to_string())));
}

#[test]
fn a_cache_that_the_person_set_is_theirs() {
    let own = |name: &str| name == "NODE_COMPILE_CACHE";
    let direct = adapter_command(&node_line(), Some(Path::new("/adapters/codex-acp/node_modules/.bin")), &[], Path::new("/cursio-home/adapters"), &own);
    assert_eq!(given(&direct, "NODE_COMPILE_CACHE"), None, "the variable the program inherits is left as it is");
}
