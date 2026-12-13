//! The places that bun, cargo, nvm, nix and MacPorts keep a program in, beyond the folders that were named first (`agents::manager_dirs`). An app that was opened from the Dock has a bare PATH and none of
//! the variables that a person's startup file exports, so an agent that one of them installed was found only when the login shell was asked, which is slow and may be silent. Each place is one
//! row of a table: a program in its folder is found with launchd's PATH, and where a variable decides the place it is not found without the variable. The folders of the system itself cannot
//! be made by a test, so they are held by their names and their order.
#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage::executable;
use std::ffi::{OsStr, OsString};

/// The PATH that launchd gives an app that is opened from the Dock or from Finder.
const FROM_THE_DOCK: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// The places for a process with this PATH, this home and these variables.
fn places_of(home: &Path, env: &[(&str, OsString)]) -> Vec<PathBuf> {
    let var = |name: &str| env.iter().find(|(key, _)| *key == name).map(|(_, value)| value.clone());
    places_for(Some(OsStr::new(FROM_THE_DOCK)), Some(home), &var, &[])
}

/// A line of the table below: how the program is kept, the variables of the process that decide where, and the folder of the programs.
type Manager = (&'static str, &'static [(&'static str, &'static str)], &'static str);

/// What the table below names: how the program is kept, the variables of the process that decide where (each value is a folder under the made-up home, none where the place is the same
/// whatever the process has), and the folder of the programs under that home. The name that the test puts there is its own: the computer that runs the test may have an agent of a real name.
const IN_THE_HOME: &[Manager] = &[
    ("bun that BUN_INSTALL moved", &[("BUN_INSTALL", "moved/bun")], "moved/bun/bin"),
    ("cargo that CARGO_HOME moved", &[("CARGO_HOME", "moved/cargo")], "moved/cargo/bin"),
    ("nvm that NVM_DIR moved", &[("NVM_DIR", "moved/nvm")], "moved/nvm/versions/node/v22.11.0/bin"),
    ("nvm where its install script puts it for a person who has XDG_CONFIG_HOME", &[("XDG_CONFIG_HOME", "xdg")], "xdg/nvm/versions/node/v22.11.0/bin"),
    ("nvm under ~/.config, which a window from the Dock has no XDG_CONFIG_HOME to say", &[], ".config/nvm/versions/node/v22.11.0/bin"),
    ("the profile of nix that nix-env, nix profile install and home-manager make", &[], ".nix-profile/bin"),
    ("the profile of nix under XDG_STATE_HOME", &[("XDG_STATE_HOME", "state")], "state/nix/profile/bin"),
    ("the profile of nix under the usual state folder", &[], ".local/state/nix/profile/bin"),
    ("the folder bin of the person's own, which OpenCode's installer takes where it is there", &[], "bin"),
];

#[test]
fn what_each_of_these_managers_put_is_found_by_an_app_from_the_dock_and_a_place_that_a_variable_decides_is_no_guess() {
    for (at, (way, env, folder)) in IN_THE_HOME.iter().enumerate() {
        let home = Scratch::new(&format!("manager-places-{at}"));
        let folder = home.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let put = executable(&folder.join("cursio-manager-agent"), "#!/bin/sh\nexit 0\n");
        let env: Vec<(&str, OsString)> = env.iter().map(|(name, value)| (*name, home.path().join(value).into_os_string())).collect();
        assert_eq!(find("cursio-manager-agent", &places_of(home.path(), &env)), Some(put), "{way}");
        if !env.is_empty() {
            assert_eq!(find("cursio-manager-agent", &places_of(home.path(), &[])), None, "{way}: a window that has not the variable is not made to look there");
        }
    }
}

#[test]
fn a_folder_that_a_variable_moved_comes_before_the_usual_one_and_one_that_is_not_whole_or_is_the_usual_adds_nothing() {
    let home = Scratch::new("manager-places-order");
    let moved = home.path().join("moved/bun");
    let dirs = places_of(home.path(), &[("BUN_INSTALL", moved.clone().into_os_string())]);
    let at = |dirs: &[PathBuf], folder: &Path| dirs.iter().position(|dir| dir == folder).unwrap_or_else(|| panic!("{folder:?} is looked in: {dirs:?}"));
    assert!(at(&dirs, &moved.join("bin")) < at(&dirs, &home.path().join(".bun/bin")), "where the person put it is where their terminal runs it from");
    let usual = home.path().join(".bun");
    let dirs = places_of(home.path(), &[("BUN_INSTALL", usual.into_os_string()), ("CARGO_HOME", OsString::from("relative/cargo"))]);
    assert_eq!(dirs.iter().filter(|dir| **dir == home.path().join(".bun/bin")).count(), 1, "the variable that says the usual place is one folder: {dirs:?}");
    assert!(dirs.iter().all(|dir| dir.is_absolute() && !dir.ends_with("relative/cargo/bin")), "a value that is not named from the root is no place: {dirs:?}");
    let plain = places_of(home.path(), &[]);
    let first_of_the_home = plain.iter().find(|dir| dir.starts_with(home.path()));
    assert_eq!(first_of_the_home, Some(&home.path().join(".local/bin")), "with no variable the folders of the home come as they always did");
}

#[test]
fn macports_and_the_profiles_that_nix_shares_come_after_both_homebrews_and_before_the_systems_own_folders() {
    let home = Scratch::new("manager-places-system");
    let dirs = places_of(home.path(), &[]);
    // The PATH of an app from the Dock already names `/usr/bin` and `/bin`, at its very start: the system's own folders of the table come last, so it is their last place that counts.
    let first = |folder: &str| dirs.iter().position(|dir| dir == Path::new(folder)).unwrap_or_else(|| panic!("{folder} is looked in: {dirs:?}"));
    let last = |folder: &str| dirs.iter().rposition(|dir| dir == Path::new(folder)).unwrap_or_else(|| panic!("{folder} is looked in: {dirs:?}"));
    for (way, folder) in [
        ("MacPorts", "/opt/local/bin"),
        ("the default profile of the multi-user install of nix", "/nix/var/nix/profiles/default/bin"),
        ("the packages of the system with nix-darwin or NixOS", "/run/current-system/sw/bin"),
    ] {
        assert!(first("/opt/homebrew/bin") < first(folder) && first("/usr/local/bin") < first(folder), "{way}: after Homebrew, as the PATH of a terminal has it");
        assert!(first(folder) < last("/usr/bin") && first(folder) < last("/bin"), "{way}: before the system's own folders");
    }
}

#[test]
fn the_profiles_that_nix_keeps_for_an_account_are_named_by_the_account_and_a_name_that_is_a_place_names_none() {
    let home = Scratch::new("manager-places-account");
    let with = |env: &[(&str, &str)]| {
        let env: Vec<(&str, OsString)> = env.iter().map(|(name, value)| (*name, OsString::from(value))).collect();
        places_of(home.path(), &env)
    };
    let of = |account: &str| [format!("/nix/var/nix/profiles/per-user/{account}/profile/bin"), format!("/etc/profiles/per-user/{account}/bin")].map(PathBuf::from);
    let named_by_the_home = home.path().file_name().unwrap().to_str().unwrap().to_string();
    // `USER` first, `LOGNAME` next, and the last name of the home folder where the process has neither.
    let accounts = [
        ("USER", with(&[("USER", "someone"), ("LOGNAME", "other")]), "someone"),
        ("LOGNAME", with(&[("LOGNAME", "other")]), "other"),
        ("the home folder", with(&[]), named_by_the_home.as_str()),
    ];
    for (way, dirs, account) in accounts {
        for folder in of(account) {
            assert!(dirs.contains(&folder), "{way}: {folder:?} is looked in: {dirs:?}");
        }
    }
    // A name that has a place in it is no account: it is as if the process had none, and nothing is put outside the folder of the profiles.
    for hostile in ["../etc", "a/b", "..", ".", "", "a\\b"] {
        assert_eq!(with(&[("USER", hostile)]), with(&[]), "{hostile:?}");
    }
}
