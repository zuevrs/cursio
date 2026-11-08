//! The compile cache of Node on the bridge's start of the adapter (build89 s1). Codex's adapter is not started by `cursio acp` itself but by the
//! bridge it is wrapped in, so this is the start where the cache does Codex any good: the adapter that stands in its folder gets the cache
//! under the adapters' home, and the line that was given (`npx`, or the fall back from the folder) gets nothing.

use super::*;

/// What the command was given to add to its environment, by name (`None` is a variable it was told to remove).
fn given(run: &Command, name: &str) -> Option<Option<String>> {
    run.get_envs().find(|(var, _)| var.to_str() == Some(name)).map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

fn node_line() -> Vec<String> {
    vec!["/adapters/node".to_string(), "/adapters/codex-acp/bin.js".to_string()]
}

#[cfg_attr(windows, ignore = "the words name the path with a backslash where the test expects a slash")]
#[test]
fn the_adapter_started_from_its_folder_gets_the_cache_and_the_line_that_was_given_does_not() {
    let home = Path::new("/cursio-home/adapters");
    let nobody = |_: &str| false;
    let folder = Path::new("/adapters/codex-acp/node_modules/.bin");
    let env = [("CURSIO_CODEX_SOCK", OsString::from("/run/codex.sock"))];
    // From its folder: the cache, the bridge's own additions and the folder's `PATH` are all there.
    let direct = adapter_command(&node_line(), Some(folder), &env, home, &nobody);
    assert_eq!(given(&direct, "NODE_COMPILE_CACHE"), Some(Some("/cursio-home/adapters/.compile-cache".to_string())));
    assert_eq!(given(&direct, "CURSIO_CODEX_SOCK"), Some(Some("/run/codex.sock".to_string())));
    assert!(given(&direct, "PATH").is_some_and(|path| path.is_some_and(|path| path.starts_with("/adapters/codex-acp/node_modules/.bin"))));
    // The line that was given runs as it always did: nothing of the cache, and the bridge's additions only.
    let line = adapter_command(&["npx".to_string(), "-y".to_string(), "@agentclientprotocol/codex-acp".to_string()], None, &env, home, &nobody);
    assert_eq!(given(&line, "NODE_COMPILE_CACHE"), None);
    assert_eq!(given(&line, "CURSIO_CODEX_SOCK"), Some(Some("/run/codex.sock".to_string())));
    assert_eq!(given(&line, "PATH"), None);
}

#[test]
fn a_cache_that_the_person_set_is_theirs() {
    let own = |name: &str| name == "NODE_COMPILE_CACHE";
    let direct = adapter_command(&node_line(), Some(Path::new("/adapters/codex-acp/node_modules/.bin")), &[], Path::new("/cursio-home/adapters"), &own);
    assert_eq!(given(&direct, "NODE_COMPILE_CACHE"), None, "the variable the program inherits is left as it is");
}
