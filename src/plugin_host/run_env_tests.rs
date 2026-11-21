//! The environment that a plugin's process is started with: scrubbed of what is a person's, with what the system's own programs cannot start
//! without. A Windows program that is given no `SystemRoot` cannot open a socket (os error 10106: its network library cannot find its own files)
//! and takes `C:\windows\` for its temporary folder, and the two places that a Mac's package manager and a Unix's own programs use are folders
//! of the current drive there (`C:\opt\homebrew\bin`), which any account may make.

use super::*;

/// The names of a Windows process that the system's own programs ask for.
const SYSTEM_NAMES: [&str; 7] = ["SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "TEMP", "TMP"];

#[test]
fn a_plugin_is_given_the_names_that_its_programs_cannot_start_without_and_no_place_of_a_unix_on_windows() {
    let folders: [&str; 2] = if cfg!(windows) { [r"C:\Windows\System32", r"C:\Tools\bin"] } else { ["/usr/bin", "/work/bin"] };
    let path = std::env::join_paths(folders).unwrap().into_string().unwrap();
    let mut process: BTreeMap<&str, &str> = SYSTEM_NAMES.iter().map(|name| (*name, "a value")).collect();
    // What the account's own folders say is its name: a plugin is given them only when the person grants them by name, as before.
    process.extend([("PATH", path.as_str()), ("USERPROFILE", r"C:\Users\someone"), ("APPDATA", r"C:\Users\someone\AppData\Roaming"), ("OPENAI_API_KEY", "sk-secret")]);

    let env = build_plugin_env("demo", Path::new("sock"), &[], |name| process.get(name).map(|value| value.to_string()));

    // A Unix has none of these names, so a plugin there is given none.
    for name in SYSTEM_NAMES {
        assert_eq!(env.contains_key(name), cfg!(windows), "{name} in {env:?}");
    }
    for name in ["USERPROFILE", "APPDATA", "OPENAI_API_KEY"] {
        assert!(!env.contains_key(name), "{name} is the person's to grant");
    }
    // The folders of the PATH it was started from stay, and the two places of a Unix are added where they are places of that system.
    let places: Vec<PathBuf> = std::env::split_paths(&env["PATH"]).collect();
    assert!(folders.iter().all(|folder| places.contains(&PathBuf::from(*folder))), "{:?}", env["PATH"]);
    for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
        assert_eq!(places.contains(&PathBuf::from(extra)), !cfg!(windows), "{extra} in {:?}", env["PATH"]);
    }
}
