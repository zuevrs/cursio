//! The facts of a clean PC that a file or a flag holds (`build183`, t5): the C runtime is linked in for the Windows target alone, and no source
//! file reads the registry for WebView2, which nothing in Cursio uses (the README of the folder says so, and `readme.rs` holds what it says).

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

#[test]
fn no_source_file_reads_the_registry_for_webview2_which_nothing_in_cursio_uses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 500, "the sources were not found ({})", files.len());
    // The two files that hold the key's name to say what it is are not sources that read it.
    let own = [root.join("src/win_image_tests/clean_pc.rs"), root.join("src/win_image_tests/readme.rs")];
    for file in files.iter().filter(|file| !own.contains(file)) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for needle in ["WebView2", "webview2", "EdgeUpdate", "F3017226-FE2A-4295-8BDF-00C3A9A7E4C5"] {
            assert!(!text.contains(needle), "{} names {needle}: the README of release/windows says that nothing reads it", file.display());
        }
    }
    // Nor does a crate of the tree bring one in by name.
    let lock = read("Cargo.lock").to_lowercase();
    assert!(!lock.contains("name = \"webview2"), "a webview2 crate is in Cargo.lock: the README of release/windows has to say what it is for");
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
    for file in ["src/app.rs", "src/win_git.rs"] {
        let text = unix(&read(file));
        assert!(!text.contains("console that the program opens"), "{file} says that the words show in a console that the program opens, which a double-click does not have");
    }
    assert!(unix(&read("src/app.rs")).contains("start by double-click has no console to show it in"));
    assert!(unix(&read("src/win_git.rs")).contains("a start by double-click has no console"));
}