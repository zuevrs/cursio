//! The facts of a clean PC that a file or a flag holds (`build183`, t5): the C runtime is linked in for the Windows target alone, and WebView2, the web view that Windows has of its own,
//! is named only by the Windows page of the Browser and is a dependency of a Windows build with the native page and of nothing else (the README of the folder says what its crates are
//! for, and `readme.rs` holds what it says).

use super::{read, unix};
use std::path::{Path, PathBuf};

#[test]
fn the_config_file_links_the_c_runtime_in_for_the_windows_target_and_for_no_other_target() {
    let text = unix(&read(".cargo/config.toml"));
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    assert_eq!(
        lines,
        ["[target.x86_64-pc-windows-msvc]", r#"rustflags = ["-C", "target-feature=+crt-static"]"#],
        "the file holds the one table of the Windows target and its one flag, so that a Mac and Linux build as they did"
    );
    // The script makes its own list (an environment's list replaces the config file's whole) and has this flag in it, and the config says so.
    assert!(read("release/windows/package.ps1").contains("target-feature=+crt-static"));
    assert!(text.contains("replaces this list whole"), "the file says why the script has a list of its own");
}

/// Every `.rs` file below `dir`.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a folder of the sources").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The one place of the sources that may name WebView2, its crates (`webview2_com`) or the key by which a runtime is known: the files of the Windows page of the Browser. They are told by
/// where they stand (`src/browser/native/windows.rs`, `src/browser/native/windows/...`), so that the page can be as many files as it needs. `relative` is a path from the repository's root.
fn is_the_windows_page(relative: &Path) -> bool {
    relative.to_string_lossy().replace('\\', "/").starts_with("src/browser/native/windows")
}

/// The packages of the binding that `Cargo.lock` may hold, as the README of `release/windows` names them. A fourth `webview2` package is a new door: it is read first, said there, and added here.
const THE_BINDING: [&str; 3] = ["webview2-com", "webview2-com-macros", "webview2-com-sys"];

/// Mended to the new fact (WebView2 is bound in for the Windows page of the Browser): the test said that no source names WebView2 or its key and that no `webview2` package is in the lock, because
/// nothing in Cursio used it. The page is to use it now, so the rule is where it may be named (the files of the Windows page and nowhere else) and that the lock holds only the three packages of
/// the binding, each said in the README of the folder with what it is for.
#[test]
fn only_the_windows_page_of_the_browser_names_webview2_or_its_key_and_the_readme_says_what_the_crates_in_the_lock_are_for() {
    let root = crate::testkit::tree::root().to_path_buf();
    let mut files = Vec::new();
    sources(&root.join("core/src"), &mut files);
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 500, "the sources were not found ({})", files.len());
    // The two files that hold the key's name to say what it is are not sources that read it.
    let own = [root.join("src/win_image_tests/clean_pc.rs"), root.join("src/win_image_tests/readme.rs")];
    for file in files.iter().filter(|file| !own.contains(file)) {
        let relative = file.strip_prefix(&root).unwrap_or(file);
        if is_the_windows_page(relative) {
            continue;
        }
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for needle in ["WebView2", "webview2", "EdgeUpdate", "F3017226-FE2A-4295-8BDF-00C3A9A7E4C5"] {
            assert!(!text.contains(needle), "{} names {needle}: only the files of src/browser/native/windows* may, and the README of release/windows says what the crates are for", relative.display());
        }
    }
    // The lock may hold the binding, and only it, and the README has the part that says what each package is for.
    let lock = unix(&read("Cargo.lock"));
    let held: Vec<&str> = lock.lines().filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"')).filter(|name| name.to_lowercase().starts_with("webview2")).collect();
    let readme = unix(&read("release/windows/README.md"));
    let part = readme.split("\n### WebView2:").nth(1).and_then(|rest| rest.split("\n#").next()).expect("the README of release/windows has a part on WebView2");
    for name in held {
        assert!(THE_BINDING.contains(&name), "Cargo.lock holds `{name}`, a webview2 package that the README of release/windows does not name: read what it is for, say so there, and add it to THE_BINDING");
        assert!(part.contains(&format!("`{name}`")), "Cargo.lock holds `{name}` and the part of the README of release/windows on WebView2 does not say what it is for");
    }
}

#[test]
fn the_windows_page_is_told_by_where_it_stands_and_by_nothing_else() {
    for page in ["src/browser/native/windows.rs", "src/browser/native/windows/page.rs", "src/browser/native/windows_page.rs", "src\\browser\\native\\windows\\page.rs"] {
        assert!(is_the_windows_page(Path::new(page)), "{page} is a file of the Windows page");
    }
    for other in ["src/browser/native/macos.rs", "src/browser/native.rs", "src/browser/windows.rs", "src/win_install/windows.rs", "src/browser/native/mac_windows.rs", "tests/browser/native/windows.rs"] {
        assert!(!is_the_windows_page(Path::new(other)), "{other} is not a file of the Windows page");
    }
}

/// The binding for WebView2 is a dependency of a Windows build that has the feature of the native page, and of nothing else: it stands in the table of Windows, it is optional, and only that
/// feature turns it on. So the graph of a Mac, of a headless server and of a Windows build without the feature has none of it (`cargo tree --target ...` shows no `webview2` there).
#[test]
fn the_binding_for_webview2_is_a_dependency_of_windows_only_and_only_the_feature_of_the_native_page_turns_it_on() {
    let manifest: toml::Table = toml::from_str(&unix(&read("Cargo.toml"))).expect("Cargo.toml is TOML");
    let table = |value: Option<&toml::Value>| value.and_then(toml::Value::as_table).cloned().unwrap_or_default();
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    // No table that every system reads names it, and of the tables of one system only the dependencies of Windows do.
    for kind in kinds {
        assert!(!table(manifest.get(kind)).contains_key("webview2-com"), "[{kind}] names webview2-com, and then a Mac and a headless server have it too");
    }
    let systems = table(manifest.get("target"));
    for (system, tables) in &systems {
        for kind in kinds {
            let named = table(tables.get(kind)).contains_key("webview2-com");
            assert_eq!(named, system == "cfg(windows)" && kind == "dependencies", "webview2-com is named, or is not, in [target.'{system}'.{kind}]: only [target.'cfg(windows)'.dependencies] has it");
        }
    }
    let windows = table(systems.get("cfg(windows)").and_then(|tables| tables.get("dependencies")));
    let binding = windows.get("webview2-com").and_then(toml::Value::as_table).expect("the dependencies of Windows have webview2-com with its settings in a table");
    assert_eq!(binding.get("optional").and_then(toml::Value::as_bool), Some(true), "webview2-com is not optional: a Windows build without the native page would have it");
    assert_eq!(binding.get("version").and_then(toml::Value::as_str), Some("=0.39.1"), "webview2-com is not at the exact version that the lock and the vendored copy hold");
    // Only the feature of the native page turns it on.
    for (feature, list) in &table(manifest.get("features")) {
        let turns_on = list.as_array().is_some_and(|items| items.iter().any(|item| item.as_str().is_some_and(|name| name.contains("webview2"))));
        assert_eq!(turns_on, feature == "native-browser", "the feature `{feature}` turns webview2-com on, or it does not: only `native-browser` does");
    }
}

#[test]
fn the_window_looks_for_git_when_it_starts_after_its_log_has_begun_and_not_in_a_scripted_run() {
    let app = unix(&read("src/app.rs"));
    let run = app.split("pub fn run() {").nth(1).expect("app.rs has run");
    let (log, git) = (run.find("crate::window_log::start();").expect("the log starts"), run.find("crate::win_git::look_at_start();").expect("git is looked for at start"));
    assert!(log < git, "the look for git comes after the log has begun, so that its words are in the log");
    // Both are in the block of a run that is not scripted: a test run leaves nothing behind.
    let block = &run[run.find("if std::env::var_os(\"CURSIO_SCRIPT\").is_none() {").expect("the block of a run that is no script")..];
    assert!(block.find("crate::win_git::look_at_start();").unwrap() < block.find("\n    }\n").unwrap(), "the look for git is inside the block of a run that is no script");
}

#[test]
fn the_words_of_a_missing_git_are_said_to_show_in_a_terminal_and_in_the_log_and_never_in_a_console_that_the_program_opens() {
    // The window lets go of its own console when it is alone in it (`src/os_console.rs`), so a start by double-click has no console to show the words
    // in, and the program opens none: there only the log has them, and in a terminal that the program runs in the terminal shows them too.
    for file in ["src/app.rs", "core/src/win_git.rs"] {
        let text = unix(&read(file));
        assert!(!text.contains("console that the program opens"), "{file} says that the words show in a console that the program opens, which a double-click does not have");
    }
    assert!(unix(&read("src/app.rs")).contains("start by double-click has no console to show it in"));
    assert!(unix(&read("core/src/win_git.rs")).contains("a start by double-click has no console"));
}