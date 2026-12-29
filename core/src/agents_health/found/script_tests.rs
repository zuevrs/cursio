//! The version that the place of a program says (`version_at`) for a program that is a script of Windows (`.cmd`, `.bat`). npm leaves such a script in its prefix, beside the
//! package that it runs, and no link into the package: the package file that lies above the script is that of whatever project the folders above it are, and not the program's.

use super::*;
use crate::testkit::scratch::Scratch;

/// A package file in `dir` that says `version`.
fn package(dir: &Path, version: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("package.json"), format!(r#"{{"name":"x","version":"{version}"}}"#)).unwrap();
}

#[test]
fn the_package_file_of_a_project_above_a_script_of_npm_is_not_the_version_of_the_program() {
    let scratch = Scratch::new("health-version-script");
    let home = scratch.create().to_path_buf();
    // What `npm init` leaves in a person's own folder, and the folder where npm puts the programs of Windows.
    package(&home, "1.0.0");
    let prefix = home.join("AppData/Roaming/npm");
    std::fs::create_dir_all(&prefix).unwrap();
    for name in ["codex.cmd", "codex.CMD", "codex.bat"] {
        std::fs::write(prefix.join(name), "@echo off\r\n").unwrap();
        assert_eq!(version_at(&prefix.join(name)), None, "{name}: the project is the person's, and what it says is not the program's version");
    }
    // The same file above a program that is not a script is the rule that was there before: the package that holds the program says its version.
    let tool = prefix.join("tool");
    std::fs::write(&tool, "#!/bin/sh\n").unwrap();
    assert_eq!(version_at(&tool).as_deref(), Some("1.0.0"));
}

#[test]
fn a_script_in_a_folder_that_is_named_for_a_version_says_that_version_and_the_package_of_a_script_inside_it_does_too() {
    let scratch = Scratch::new("health-version-script-named");
    let home = scratch.create().to_path_buf();
    let named = home.join("tools/claude/versions/2.1.310");
    std::fs::create_dir_all(&named).unwrap();
    std::fs::write(named.join("claude.cmd"), "@echo off\r\n").unwrap();
    assert_eq!(version_at(&named.join("claude.cmd")).as_deref(), Some("2.1.310"));
    // A script inside the package that it runs: the package is above it, as it is for a script of another kind.
    let inside = home.join("lib/node_modules/@openai/codex");
    package(&inside, "0.164.1");
    std::fs::create_dir_all(inside.join("bin")).unwrap();
    std::fs::write(inside.join("bin/codex.js"), "").unwrap();
    assert_eq!(version_at(&inside.join("bin/codex.js")).as_deref(), Some("0.164.1"));
}
