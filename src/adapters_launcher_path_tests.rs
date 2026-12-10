//! The PATH of a start of `npx` that was found in a folder that the PATH of this process lacks (b5824). `npx` is a script that asks `env` for `node` by its name; a window opened from the Dock
//! has a PATH with neither in it, `agents::search_dirs` finds the `npx` of Homebrew or nvm all the same, and the start ended with 127 and `env: node: No such file or directory`. The folder of
//! the program is added to the PATH of the child, LAST. These are the two functions that make it; the starts that use them are pinned beside the code of each (`acp::tests::launcher_path`,
//! `codex_bridge::launcher_path_tests`). No program runs.

use super::*;

fn folders(path: &OsStr) -> Vec<PathBuf> {
    crate::os_exec::split_search_path(path)
}

#[cfg(unix)]
#[test]
fn the_folder_of_the_program_is_added_last_to_a_path_that_lacks_it() {
    let old = std::env::join_paths(["/usr/bin", "/bin"]).unwrap();
    let joined = path_with_last_in(&old, Path::new("/opt/node/bin")).expect("a folder that the PATH lacks is added");
    assert_eq!(folders(&joined), [PathBuf::from("/usr/bin"), PathBuf::from("/bin"), PathBuf::from("/opt/node/bin")], "after what the person has, never before it");
}

#[cfg(unix)]
#[test]
fn a_folder_that_the_path_has_is_left_alone_and_an_empty_path_is_the_folder_alone() {
    let old = std::env::join_paths(["/usr/bin", "/opt/node/bin"]).unwrap();
    assert_eq!(path_with_last_in(&old, Path::new("/opt/node/bin")), None, "it is on the PATH: nothing is set and the child inherits as it did");
    assert_eq!(path_with_last_in(&old, Path::new("/opt/node/bin/")), None, "a slash at the end is the same folder");
    let joined = path_with_last_in(OsStr::new(""), Path::new("/opt/node/bin")).expect("the folder alone");
    assert_eq!(folders(&joined), [PathBuf::from("/opt/node/bin")], "an empty PATH is no entry: the folder that the child is in is not put on it");
}

#[cfg(unix)]
#[test]
fn only_a_program_of_nodes_that_was_found_by_its_whole_way_brings_its_folder() {
    for program in ["/opt/node/bin/npx", "/opt/node/bin/node", "/opt/node/bin/npm"] {
        let joined = path_for_launcher(Path::new(program)).unwrap_or_else(|| panic!("{program} brings the folder it stands in"));
        assert_eq!(folders(&joined).last().map(PathBuf::as_path), Some(Path::new("/opt/node/bin")), "{program}");
    }
    // A program that is not Node's has a way of its own to find what it needs.
    for program in ["/opt/omp/bin/omp", "/usr/local/bin/codex-acp", "/opt/node/bin/claude"] {
        assert_eq!(path_for_launcher(Path::new(program)), None, "{program}");
    }
    // A name that no folder had is left to fail as a program that is not there always failed; and a way from the folder the child starts in is no folder to put on a PATH.
    for program in ["npx", "./npx", "bin/npx"] {
        assert_eq!(path_for_launcher(Path::new(program)), None, "{program}");
    }
}
