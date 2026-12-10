//! The start of an agent by `npx` (the fall back from the adapter's own folder) when the folder that `npx` stands in is none of the PATH of this process (b5824). `agents::search_dirs` finds the
//! `npx` of Homebrew, nvm or Volta in the places such tools install to, but the PATH that the child gets is the process's, and a window opened from the Dock has neither `npx` nor the `node`
//! that `npx` asks `env` for: the start ended with `env: node: No such file or directory` and 127. The folder of the program is added to the child's PATH, last. A stand-in `npx` and `node`
//! in a folder that is no part of the PATH: nothing runs.

use super::*;
use crate::testkit::small::strings as words;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

fn built(command: &[String], cwd: &Path) -> std::process::Command {
    let accounts = crate::testkit::scratch::fresh("launcher-path-accounts");
    let own = |_: &str| false;
    cli::agent_command(&cli::Start { command, cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false }).cmd
}

/// The PATH that Cursio set on the command, none where it set none.
fn path_set(cmd: &std::process::Command) -> Option<OsString> {
    cmd.get_envs().find(|(name, _)| *name == OsStr::new("PATH")).and_then(|(_, value)| value.map(OsStr::to_os_string))
}

#[cfg(unix)]
#[test]
fn the_start_by_npx_from_a_folder_that_the_path_lacks_has_that_folder_last_on_its_path() {
    let here = crate::testkit::programs_first::with(&["npx", "node"]);
    let cwd = crate::testkit::scratch::fresh("launcher-path-cwd");
    let cmd = built(&words(&["npx", "-y", "pi-acp"]), &cwd);
    assert!(Path::new(cmd.get_program()).starts_with(here.folder()), "the `npx` that was found is the one that runs: {:?}", cmd.get_program());
    let path = path_set(&cmd).expect("the child is given a PATH that names the folder its `node` stands in");
    let folders = crate::os_exec::split_search_path(&path);
    assert_eq!(folders.last().map(PathBuf::as_path), Some(here.folder()), "the folder is the LAST of the PATH: what the person has first still wins");
    // What the process had stays where it was, in its order (an entry that is empty is the folder the child is in, and is no part of a PATH that is kept).
    let had: Vec<PathBuf> = crate::os_exec::split_search_path(&std::env::var_os("PATH").unwrap_or_default()).into_iter().filter(|folder| !folder.as_os_str().is_empty()).collect();
    assert_eq!(folders[..folders.len() - 1], had[..]);
}

#[cfg(unix)]
#[test]
fn a_program_that_is_not_nodes_is_given_no_path_of_its_own() {
    let here = crate::testkit::programs_first::with(&["launcher-path-stand-in-agent"]);
    let cwd = crate::testkit::scratch::fresh("launcher-path-cwd-other");
    let cmd = built(&words(&["launcher-path-stand-in-agent", "--mode", "rpc"]), &cwd);
    assert!(Path::new(cmd.get_program()).starts_with(here.folder()), "it is found where the stand-in is: {:?}", cmd.get_program());
    assert_eq!(path_set(&cmd), None, "a program that is not Node's has a way of its own to find what it needs: the child inherits the PATH as it did");
}
