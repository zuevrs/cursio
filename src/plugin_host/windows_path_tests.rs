//! The PATH that a plugin's process is given: the folders of the PATH it was started from, cut and joined by the letter that the system cuts a
//! PATH by (a semicolon on Windows, where a colon would cut a drive from its folder).

use super::*;

/// Two folders named from the root, written the way this system writes them.
fn two_folders() -> [PathBuf; 2] {
    if cfg!(windows) {
        [PathBuf::from(r"C:\Windows\System32"), PathBuf::from(r"C:\Tools\bin")]
    } else {
        [PathBuf::from("/usr/bin"), PathBuf::from("/work/bin")]
    }
}

#[test]
fn a_plugin_is_given_the_folders_of_the_path_it_was_started_from_joined_as_this_system_joins_them() {
    let wanted = two_folders();
    let path = std::env::join_paths(&wanted).unwrap().into_string().unwrap();
    let env = build_plugin_env("demo", Path::new("sock"), &[], |name| (name == "PATH").then(|| path.clone()));
    let given: Vec<PathBuf> = std::env::split_paths(&env["PATH"]).take(2).collect();
    assert_eq!(given, wanted, "the PATH of the plugin is {:?}", env["PATH"]);
}