//! The PATH of the line that the bridge runs the adapter of Codex as when it falls back from the adapter's folder (b5824): `npx -y ...`, found in a folder that this process's PATH lacks
//! (the app opened from the Dock), asks `env` for the `node` beside it. The folder of the `npx` is added to the PATH of the child, last; the adapter that starts from its own folder has its
//! folder first and nothing else added. A stand-in `npx` and `node` in a folder of their own: nothing runs.

use super::*;
use std::ffi::OsStr;

fn path_set(run: &Command) -> Option<OsString> {
    run.get_envs().find(|(name, _)| *name == OsStr::new("PATH")).and_then(|(_, value)| value.map(OsStr::to_os_string))
}

#[cfg(unix)]
#[test]
fn the_line_that_was_given_has_the_folder_its_npx_was_found_in_last_on_its_path() {
    let here = crate::testkit::programs_first::with(&["npx", "node"]);
    let line = ["npx", "-y", "@agentclientprotocol/codex-acp"].map(String::from).to_vec();
    let run = adapter_command(&line, None, &[], Path::new("/cursio-home/adapters"), &|_| false);
    assert!(Path::new(run.get_program()).starts_with(here.folder()), "the `npx` that was found is the one that runs: {:?}", run.get_program());
    let path = path_set(&run).expect("the child is given a PATH that names the folder its `node` stands in");
    let folders = crate::os_exec::split_search_path(&path);
    assert_eq!(folders.last().map(PathBuf::as_path), Some(here.folder()), "last: what the person has first still wins");
}

#[cfg(unix)]
#[test]
fn the_adapter_that_starts_from_its_folder_has_that_folder_first_and_none_of_the_other() {
    let here = crate::testkit::programs_first::with(&["npx", "node"]);
    let folder = Path::new("/adapters/codex-acp/node_modules/.bin");
    let direct = ["/adapters/node".to_string(), "/adapters/codex-acp/bin.js".to_string()];
    let run = adapter_command(&direct, Some(folder), &[], Path::new("/cursio-home/adapters"), &|_| false);
    let folders = crate::os_exec::split_search_path(&path_set(&run).expect("the folder's PATH"));
    assert_eq!(folders.first().map(PathBuf::as_path), Some(folder));
    assert!(!folders.iter().any(|one| one == here.folder()), "the folder of an `npx` that is not run is not on it: {folders:?}");
}
