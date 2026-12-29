//! The version of an agent that npm put on Windows. There npm keeps a shim (`claude.cmd`) in the folder that holds its programs, with the package
//! in `node_modules` beside it, and nothing links the one to the other (a Unix has a link to a file inside the package, and the walk up from the
//! real file finds the package's own `package.json`). The shim says which package it starts, so the version is the one that package says.

use super::found::version_at;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::path::Path;

/// What npm writes for a package whose program is `cli.js` (`cmd-shim`).
const SHIM: &str = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n";

/// A folder of the package's own file `package.json`, with the version it says.
fn package(npm: &Path, scope: &str, name: &str, version: &str) {
    let folder = npm.join("node_modules").join(scope).join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("package.json"), format!("{{\"name\":\"{scope}/{name}\",\"version\":\"{version}\"}}")).unwrap();
}

#[test]
fn the_version_of_an_agent_that_npm_put_on_windows_is_the_one_that_the_package_its_shim_names_says() {
    let npm = Scratch::new("npm-shim");
    npm.create();
    package(&npm, "@anthropic-ai", "claude-code", "9.9.9");
    package(&npm, "@openai", "codex", "1.2.3");
    fs::write(npm.join("claude.cmd"), SHIM).unwrap();
    assert_eq!(version_at(&npm.join("claude.cmd")).as_deref(), Some("9.9.9"), "the package that the shim starts, and not another one beside it");
}

#[test]
fn a_shim_that_names_a_place_outside_node_modules_is_no_way_to_read_a_file_there() {
    let root = Scratch::new("npm-shim-outside");
    root.create();
    let npm = root.join("npm");
    fs::create_dir_all(npm.join("node_modules")).unwrap();
    // A package.json where `..` out of `node_modules` would lead, and shims that lead there by a name that is no package's.
    fs::create_dir_all(root.join("outside")).unwrap();
    fs::write(root.join("outside").join("package.json"), "{\"version\":\"6.6.6\"}").unwrap();
    for (file, text) in [
        ("up.cmd", "\"%dp0%\\node_modules\\..\\..\\outside\\cli.js\" %*\r\n"),
        ("slash.cmd", "\"$basedir/node_modules/../../outside/cli.js\" \"$@\"\n"),
        ("scope.cmd", "\"%dp0%\\node_modules\\@..\\..\\outside\\cli.js\" %*\r\n"),
        ("bare.cmd", "\"%dp0%\\node_modules\\\" %*\r\n"),
    ] {
        fs::write(npm.join(file), text).unwrap();
        assert_eq!(version_at(&npm.join(file)), None, "{file} names no package: nothing of what is outside is read");
    }
}

/// What npm writes for a package that has no scope, whose program is the file `file` of its folder (`opencode-ai\bin\opencode`): the text of `SHIM` with the other package's file in it replaced.
fn shim_of(file: &str) -> String {
    SHIM.replace(r"@anthropic-ai\claude-code\cli.js", file)
}

#[test]
fn a_package_with_no_scope_is_read_by_its_name_and_the_ending_of_the_shim_may_be_in_capitals() {
    let npm = Scratch::new("npm-shim-plain");
    npm.create();
    let folder = npm.join("node_modules").join("opencode-ai");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("package.json"), "{\"name\":\"opencode-ai\",\"version\":\"0.5.1\"}").unwrap();
    package(&npm, "@openai", "codex", "1.2.3");
    let text = shim_of(r"opencode-ai\bin\opencode");
    for name in ["opencode.cmd", "OPENCODE.CMD", "Opencode.Cmd"] {
        fs::write(npm.join(name), &text).unwrap();
        assert_eq!(version_at(&npm.join(name)).as_deref(), Some("0.5.1"), "{name}: the package that the shim names, and not the one beside it");
    }
}

#[test]
fn a_shim_in_folders_with_cyrillic_letters_and_a_space_reads_the_package_beside_it() {
    let root = Scratch::new("npm-shim-cyrillic");
    root.create();
    let npm = root.join("Пользователи").join("Иван Петров").join("AppData").join("Роуминг").join("npm");
    package(&npm, "@anthropic-ai", "claude-code", "2.1.4");
    for text in [SHIM.to_string(), format!("\u{feff}{SHIM}"), SHIM.replace("\r\n", "\n")] {
        fs::write(npm.join("claude.cmd"), text).unwrap();
        assert_eq!(version_at(&npm.join("claude.cmd")).as_deref(), Some("2.1.4"), "a shim as written by npm, by PowerShell with the mark of UTF-8, and with `LF` line ends");
    }
}

#[test]
fn a_shim_whose_package_is_gone_or_says_no_version_has_none_and_no_other_package_is_read() {
    let npm = Scratch::new("npm-shim-stale");
    npm.create();
    // Another agent's package is there, and the one that the shim names is not.
    package(&npm, "@openai", "codex", "1.2.3");
    fs::write(npm.join("claude.cmd"), SHIM).unwrap();
    assert_eq!(version_at(&npm.join("claude.cmd")), None, "the package is gone, and the one beside it is another agent's");
    // The folder of the package is there, and its file says no version that can be read.
    let file = npm.join("node_modules").join("@anthropic-ai").join("claude-code").join("package.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    for text in ["", "{", "[]", "{}", "{\"version\":3}", "{\"version\":null}", "{\"version\":\"latest\"}", "{\"name\":\"@anthropic-ai/claude-code\"}"] {
        fs::write(&file, text).unwrap();
        assert_eq!(version_at(&npm.join("claude.cmd")), None, "{text:?}");
    }
    // A folder in the place of the file says none either, and the file that is there again says its version.
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert_eq!(version_at(&npm.join("claude.cmd")), None, "a folder in the place of package.json");
    fs::remove_dir(&file).unwrap();
    fs::write(&file, "{\"version\":\"2.0.1\"}").unwrap();
    assert_eq!(version_at(&npm.join("claude.cmd")).as_deref(), Some("2.0.1"));
}
