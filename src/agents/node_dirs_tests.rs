//! Where the programs are that `npm install -g` and the managers of Node put: the page that says an agent is not installed after the person ran its install line in a pane looked in the
//! folders of a bare PATH only, and an agent that npm had put under another prefix, or in the folder of a version that nvm keeps, was not found (`agents::home_dirs`).
#![cfg(unix)]

use super::node_dirs::{prefix_in, MOST_VERSIONS};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage::executable;
use std::ffi::OsString;

/// The programs of a home that has no variable set.
fn dirs_of(home: &Path) -> Vec<PathBuf> {
    home_dirs(home, &|_| None)
}

fn program(folder: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    executable(&folder.join(name), "#!/bin/sh\nexit 0\n")
}

#[test]
fn a_program_that_is_only_in_the_npm_global_folder_of_the_home_is_found() {
    let home = Scratch::new("node-dirs-global");
    let put = program(&home.path().join(".npm-global/bin"), "gemini");
    assert_eq!(find("gemini", &dirs_of(home.path())), Some(put));
}

#[test]
fn a_program_that_is_installed_after_the_first_look_is_found_by_the_next_one() {
    let home = Scratch::new("node-dirs-later");
    assert_eq!(find("hermes", &dirs_of(home.path())), None, "nothing is installed yet");
    // The install ran in a pane: into a folder that did not exist at the first look, and under a version that nvm made after it.
    let put = program(&home.path().join(".nvm/versions/node/v22.11.0/bin"), "hermes");
    assert_eq!(find("hermes", &dirs_of(home.path())), Some(put), "the lookup that follows the install sees it");
}

#[test]
fn a_program_that_is_nowhere_is_not_found_and_no_folder_is_a_guess_from_a_relative_name() {
    let home = Scratch::new("node-dirs-nowhere");
    program(&home.path().join("elsewhere/bin"), "gemini");
    let dirs = dirs_of(home.path());
    assert_eq!(find("gemini", &dirs), None);
    assert!(dirs.iter().all(|dir| dir.is_absolute()), "{dirs:?}");
}

#[test]
fn the_prefix_that_npmrc_sets_is_where_a_global_install_goes_and_its_bin_is_looked_in() {
    let home = Scratch::new("node-dirs-npmrc");
    home.create();
    std::fs::write(home.path().join(".npmrc"), "; settings\nregistry=https://registry.npmjs.org/\nprefix=${HOME}/tools/npm\n").unwrap();
    let put = program(&home.path().join("tools/npm/bin"), "gemini");
    assert_eq!(find("gemini", &dirs_of(home.path())), Some(put));
}

#[test]
fn what_npmrc_says_is_read_the_way_npm_reads_it() {
    let home = Path::new("/Users/someone");
    let prefix = |text: &str| prefix_in(text, home);
    assert_eq!(prefix("prefix=/opt/npm"), Some(PathBuf::from("/opt/npm")));
    assert_eq!(prefix("  prefix = ~/.npm-tools  "), Some(PathBuf::from("/Users/someone/.npm-tools")));
    assert_eq!(prefix("prefix=$HOME/n"), Some(PathBuf::from("/Users/someone/n")));
    assert_eq!(prefix("prefix=\"/opt/with quotes\""), Some(PathBuf::from("/opt/with quotes")));
    assert_eq!(prefix("prefix=/first\nprefix=/second"), Some(PathBuf::from("/second")), "the last line wins");
    assert_eq!(prefix("# prefix=/commented\n;prefix=/also"), None, "a comment says nothing");
    assert_eq!(prefix("prefix=relative/folder"), None, "a folder that is not named from the root is the folder a command runs in");
    assert_eq!(prefix("prefix=~other/folder"), None, "another account's home is not this person's");
    assert_eq!(prefix("prefix="), None);
    assert_eq!(prefix("registry=https://example.org\nstrict-ssl=false"), None);
    assert_eq!(prefix("cache-prefix=/not/this"), None, "only the key prefix");
}

#[test]
fn a_prefix_that_the_environment_names_is_looked_in_and_a_relative_one_is_not() {
    let home = Scratch::new("node-dirs-env");
    let var = |name: &str| -> Option<OsString> {
        match name {
            "NPM_CONFIG_PREFIX" => Some("/custom/prefix".into()),
            "npm_config_prefix" => Some("relative/prefix".into()),
            "PNPM_HOME" => Some("/pnpm/home".into()),
            _ => None,
        }
    };
    let dirs = home_dirs(home.path(), &var);
    assert!(dirs.contains(&PathBuf::from("/custom/prefix/bin")), "{dirs:?}");
    assert!(dirs.contains(&PathBuf::from("/pnpm/home")), "{dirs:?}");
    assert!(!dirs.iter().any(|dir| dir.starts_with("relative")), "{dirs:?}");
}

#[test]
fn the_versions_of_node_that_a_manager_keeps_are_looked_in_newest_first_and_only_the_ones_that_are_there() {
    let home = Scratch::new("node-dirs-nvm");
    let versions = home.path().join(".nvm/versions/node");
    let older = program(&versions.join("v20.9.0/bin"), "droid");
    let newer = program(&versions.join("v22.11.0/bin"), "other");
    std::fs::create_dir_all(versions.join("v9.1.0")).unwrap();
    std::fs::create_dir_all(versions.join("default/bin")).unwrap();
    let dirs = dirs_of(home.path());
    let at = |folder: &Path| dirs.iter().position(|dir| dir == folder).unwrap_or_else(|| panic!("{folder:?} is looked in: {dirs:?}"));
    assert!(at(newer.parent().unwrap()) < at(older.parent().unwrap()), "the newest version comes first");
    assert!(!dirs.contains(&versions.join("default/bin")), "a name that is no version is none");
    assert!(!dirs.contains(&versions.join("v9.1.0/bin")), "a version with no bin folder has nothing to find");
    assert_eq!(find("droid", &dirs), Some(older), "a program of an older version is still the person's");
}

#[test]
fn nvm_dir_moves_the_place_of_the_versions_and_fnm_and_asdf_have_their_own() {
    let home = Scratch::new("node-dirs-managers");
    let moved = home.path().join("elsewhere/nvm");
    let in_moved = program(&moved.join("versions/node/v18.0.0/bin"), "one");
    let in_fnm = program(&home.path().join(".local/share/fnm/node-versions/v20.1.0/installation/bin"), "two");
    let in_asdf = program(&home.path().join(".asdf/installs/nodejs/21.0.0/bin"), "three");
    let var = |name: &str| (name == "NVM_DIR").then(|| moved.clone().into_os_string());
    let dirs = home_dirs(home.path(), &var);
    assert_eq!(find("one", &dirs), Some(in_moved));
    assert_eq!(find("two", &dirs), Some(in_fnm));
    assert_eq!(find("three", &dirs), Some(in_asdf));
}

#[test]
fn only_the_newest_few_versions_are_looked_in_and_a_folder_is_named_once() {
    let home = Scratch::new("node-dirs-many");
    for minor in 0..20 {
        program(&home.path().join(format!(".nvm/versions/node/v18.{minor}.0/bin")), "tool");
    }
    let dirs = dirs_of(home.path());
    let looked = dirs.iter().filter(|dir| dir.starts_with(home.path().join(".nvm/versions/node"))).count();
    assert_eq!(looked, MOST_VERSIONS);
    assert!(dirs.contains(&home.path().join(".nvm/versions/node/v18.19.0/bin")));
    assert!(!dirs.contains(&home.path().join(".nvm/versions/node/v18.0.0/bin")));
    let named_twice = |var: &dyn Fn(&str) -> Option<OsString>| {
        let dirs = home_dirs(home.path(), var);
        dirs.iter().enumerate().any(|(ix, dir)| dirs[..ix].contains(dir))
    };
    let own_global = home.path().join(".npm-global").into_os_string();
    assert!(!named_twice(&|name| (name == "NPM_CONFIG_PREFIX").then(|| own_global.clone())), "the prefix that is the usual one is one folder");
}
