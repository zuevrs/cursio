//! The PATH that the `codex` of the shared server's proxy is run with (fix107 s6). The proxy is started in the folder that the program is in,
//! and a PATH that has a relative entry in it (an empty one, `.`, `bin`, `node_modules/.bin`) looks for `codex` there: a cloned folder that has a
//! file called `codex` at its top would be run in place of the person's. Only the folders named from the root go to it, in the order they had
//! (`agents::path_dirs`, as every other lookup of Cursio's does).

use super::*;

fn target_with(path: Option<&str>) -> Target {
    Target {
        sockets: Vec::new(),
        codex: "codex".into(),
        path: path.map(OsString::from),
        framing: Framing::Socket,
        upgrade_within: Duration::from_secs(1),
        ask_within: Duration::from_secs(1),
    }
}

/// The PATH that the command was told to have: none when it is told nothing and so has this program's own.
fn path_of(command: &Command) -> Option<OsString> {
    command.get_envs().find(|(name, _)| *name == "PATH").and_then(|(_, value)| value.map(std::ffi::OsStr::to_os_string))
}

#[cfg_attr(windows, ignore = "folders written with a leading slash and no drive are not whole paths on Windows, so the program leaves them out")]
#[test]
fn the_codex_of_the_proxy_is_looked_for_in_folders_named_from_the_root_only() {
    let socket = Path::new("/tmp/s.sock");
    let hostile = target_with(Some("bin:.:/usr/bin::node_modules/.bin:/opt/homebrew/bin:relative/dir:~/bin"));
    assert_eq!(path_of(&proxy_command(&hostile, socket)), Some(OsString::from("/usr/bin:/opt/homebrew/bin")), "a relative entry is not searched for the program");
    // A PATH of folders from the root is handed over as it was, in its order.
    let whole = target_with(Some("/opt/x/bin:/usr/bin:/bin"));
    assert_eq!(path_of(&proxy_command(&whole, socket)), Some(OsString::from("/opt/x/bin:/usr/bin:/bin")));
    // A PATH that has nothing from the root leaves the program nowhere to be found, and says so when it is run, rather than finding the folder's.
    assert_eq!(path_of(&proxy_command(&target_with(Some(".:bin")), socket)), Some(OsString::new()));
    // Told no PATH, the command is told none (it has the one that this program has).
    assert_eq!(path_of(&proxy_command(&target_with(None), socket)), None);
}
