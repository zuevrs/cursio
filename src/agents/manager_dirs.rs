//! Where bun, cargo and nix put a program when it is not at the usual place that `agents::home_dirs` names, so that an agent they installed is found without asking the login shell.
//!
//! A window that was opened from the Dock has a bare PATH and none of the variables that a person's startup file exports. The login shell is asked for what the folders do not reach, but it is slow
//! and may be silent (`agents::ask_login_shell`), and a person's first minute is the first look. Where bun or cargo was moved with `BUN_INSTALL` or `CARGO_HOME` (a window that was started from a
//! terminal has the variable), the program is in the folder that the variable names. Nix adds its profiles to a startup file of the shell and to no system PATH, so what `nix profile install` or
//! home-manager put was found by the shell only.
//!
//! Nothing is run and no PATH is split here: the places are made from variables that a test hands in, and a program is looked for in them by a stat. Only folders named from the root count, as
//! everywhere else (`agents::path_dirs`).

use crate::os_paths::{below, xdg_folder};
use std::ffi::OsString;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

/// The folders of the programs of bun and of cargo where a variable moved them: `$BUN_INSTALL/bin` and `$CARGO_HOME/bin`. The usual folders (`~/.bun/bin`, `~/.cargo/bin`) are in `agents::home_dirs`,
/// which puts these before them: where the person chose to keep a manager is where their terminal runs its programs from.
pub(super) fn moved_dirs(var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    ["BUN_INSTALL", "CARGO_HOME"].iter().filter_map(|name| xdg_folder(var(*name))).map(|root| below(&root, "bin")).collect()
}

/// The folders where nix puts the programs of one account: the profile that `nix-env`, `nix profile install` and home-manager make (`~/.nix-profile`), the one that nix keeps under the state folder
/// of freedesktop (`use-xdg-base-directories`), the profile that the multi-user install keeps for each account, and the packages that nix-darwin and NixOS give each account. The profiles that are
/// the same for everyone (`/nix/var/nix/profiles/default`, `/run/current-system/sw`) are in `agents::SYSTEM_DIRS`.
#[cfg(unix)]
pub(super) fn nix_dirs(home: &Path, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let state = xdg_folder(var("XDG_STATE_HOME")).unwrap_or_else(|| below(home, ".local/state"));
    let mut dirs = vec![below(home, ".nix-profile/bin"), below(&state, "nix/profile/bin")];
    if let Some(account) = account_name(home, var) {
        dirs.push(Path::new("/nix/var/nix/profiles/per-user").join(&account).join("profile/bin"));
        dirs.push(Path::new("/etc/profiles/per-user").join(&account).join("bin"));
    }
    dirs
}

/// The name of the account that the per-account folders of nix are called by: `USER`, else `LOGNAME`, else the last name of the home folder. A name that is a place (it has a `/` or a `\`, or is `.` or `..`)
/// is none, since it would be put in the middle of a path.
#[cfg(unix)]
fn account_name(home: &Path, var: &dyn Fn(&str) -> Option<OsString>) -> Option<String> {
    let own = ["USER", "LOGNAME"].iter().filter_map(|name| var(*name)).filter_map(|name| name.into_string().ok());
    let of_the_home = home.file_name().and_then(|name| name.to_str()).map(str::to_string);
    own.chain(of_the_home).find(|name| !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']))
}
