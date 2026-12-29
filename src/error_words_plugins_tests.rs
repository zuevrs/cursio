//! What the plugin commands, the hooks, the worktrees, the checkpoints and the machine verbs tell of a failure of the disk or of a program
//! (fix132 r4, F18): the cause in plain words after what was being done, never the system's own `Permission denied (os error 13)`.
//! Three kinds of test: the failures that a test makes for itself at the places that were changed, the hostile table of errnos through the
//! one builder that is new, and a reading of the sources that fails when a place that formats an `io::Error` goes back to the raw text.

#[cfg(unix)]
use crate::io_words;
#[cfg(unix)]
use std::io::Error;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-error-words-plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The seven that a disk or a folder gives most, as the owner's list names them, with what each is told as.
#[cfg(unix)]
const ERRNOS: [(i32, &str, &str); 7] = [
    (libc::EPERM, "EPERM", "permission was denied"),
    (libc::ENOENT, "ENOENT", "it is not there"),
    (libc::EACCES, "EACCES", "permission was denied"),
    (libc::ENOSPC, "ENOSPC", "the disk is full"),
    (libc::EROFS, "EROFS", "the disk is read-only"),
    // A name that is too long has words of its own, the same as on Windows: the system's `File name too long` is no longer passed on.
    (libc::ENAMETOOLONG, "ENAMETOOLONG", "the name is too long"),
    (libc::EEXIST, "EEXIST", "it is there already"),
];

/// No number, no full stop at the end, and no capital where a cause begins (after a colon, a bracket or the start).
#[cfg(unix)]
fn is_plain(text: &str) -> Result<(), String> {
    if text.contains("os error") || text.contains("(os ") {
        return Err("the system's number is in it".into());
    }
    if text.ends_with('.') {
        return Err("it ends with a full stop".into());
    }
    let chars: Vec<char> = text.chars().collect();
    for at in 0..chars.len().saturating_sub(2) {
        if chars[at] == ':' && chars[at + 1] == ' ' && chars[at + 2].is_uppercase() {
            return Err(format!("a capital begins a cause after a colon at {at}"));
        }
    }
    Ok(())
}

// The numbers are those of a Unix (`EPERM` is 1): on Windows a number given to `from_raw_os_error` is another error, told in the words of the system.
#[cfg(unix)]
#[test]
fn every_errno_of_the_list_is_told_in_words_by_why_and_by_the_builders_made_from_it() {
    let dir = folder("errnos");
    for (code, name, words) in ERRNOS {
        let error = Error::from_raw_os_error(code);
        assert_eq!(io_words::why(&error), words, "{name}");
        for line in [
            format!("create {}: {}", dir.display(), io_words::why(&error)),
            io_words::cannot("write", dir.display(), &error),
            io_words::not_started("make", &error),
            crate::plugin_build::build_start_failure("make", &dir, &error),
            crate::plugin_build::build_start_failure("cargo", &dir, &error),
        ] {
            assert_eq!(is_plain(&line), Ok(()), "{name}: {line}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_build_that_did_not_start_says_what_to_get_where_rust_is_missing_and_why_where_it_is_something_else() {
    let dir = folder("build-start");
    let gone = dir.join("no-such-plugin");
    let not_there = Error::from_raw_os_error(libc::ENOENT);
    let table: Vec<(&str, PathBuf, Error, String)> = vec![
        ("cargo", dir.clone(), Error::from_raw_os_error(libc::ENOENT), "plugin build needs Rust (cargo was not found); get it from rustup.rs".into()),
        ("/Users/me/.cargo/bin/cargo", dir.clone(), Error::from_raw_os_error(libc::ENOENT), "plugin build needs Rust (cargo was not found); get it from rustup.rs".into()),
        ("rustc", dir.clone(), Error::from_raw_os_error(libc::ENOENT), "plugin build needs Rust (rustc was not found); get it from rustup.rs".into()),
        ("make", dir.clone(), Error::from_raw_os_error(libc::ENOENT), format!("plugin build could not start in {}: make was not found", dir.display())),
        ("cargo", dir.clone(), Error::from_raw_os_error(libc::EACCES), format!("plugin build could not start in {}: cargo did not start: permission was denied", dir.display())),
        ("make", dir.clone(), Error::from_raw_os_error(libc::ENOEXEC), format!("plugin build could not start in {}: make did not start: exec format error", dir.display())),
        // A folder that is gone is `NotFound` as a program is, and a program that is there is not called missing for it.
        ("cargo", gone.clone(), Error::from_raw_os_error(libc::ENOENT), format!("plugin build could not start: the plugin's folder {} is not there", gone.display())),
    ];
    for (program, plugin_dir, error, expected) in table {
        let said = crate::plugin_build::build_start_failure(program, &plugin_dir, &error);
        assert_eq!(said, expected, "{program} in {}: {error:?}", plugin_dir.display());
        assert_eq!(is_plain(&said), Ok(()), "{said}");
    }
    assert_eq!(not_there.kind(), std::io::ErrorKind::NotFound);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_a_plugin_build_names_and_that_is_not_there_is_told_by_a_real_start() {
    let dir = folder("build-real");
    let plugin = dir.join("plugin");
    std::fs::create_dir_all(&plugin).unwrap();
    let build = ["cursio-no-such-program-fix132".to_string()];
    let said = crate::plugin_build::build_plugin_dir("demo", &plugin, &dir.join("data"), Some(&build[..]), None, &crate::plugin_host::Budgets::default())
        .expect_err("a program that is not there does not build");
    assert_eq!(said, format!("plugin build could not start in {}: cursio-no-such-program-fix132 was not found", plugin.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_places_that_make_a_folder_a_copy_or_a_snapshot_say_why_in_plain_words() {
    let dir = folder("places");
    let file = dir.join("a-file");
    std::fs::write(&file, "x").unwrap();

    // The scaffold of a new plugin inside what is not a folder.
    let said = crate::testkit::plugin_scaffold::scaffold_plugin(&file, "demo", None).expect_err("a plugin cannot be made inside a file");
    assert_eq!(said, format!("failed to create {}: part of the path is not a folder", file.join("demo").join("src").display()));

    // A folder to install from that is not there.
    let missing = dir.join("no-such-source");
    let limits = crate::plugin_install::CopyLimits { max_total_bytes: 1 << 20, max_file_bytes: 1 << 20, max_entries: 100 };
    let said = crate::plugin_install::copy_source_tree(&missing, &dir.join("copy"), limits).expect_err("a source that is not there is not copied");
    assert_eq!(said, format!("resolve {}: it is not there", missing.display()));

    // Where the data folder cannot hold the plugin's folders: the snapshot of an update and the build's own folder.
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("plugins"), "not a folder").unwrap();
    let plugin = dir.join("plugin");
    std::fs::create_dir_all(&plugin).unwrap();
    let said = crate::plugin_install::create_snapshot("demo", &plugin, &data).expect_err("no snapshot can be made inside a file");
    assert_eq!(said, format!("create {}: part of the path is not a folder", data.join("plugins").join(".snapshots").join("demo").display()));
    let build = ["sh".to_string(), "-c".to_string(), "true".to_string()];
    let said = crate::plugin_build::build_plugin_dir("demo", &plugin, &data, Some(&build[..]), None, &crate::plugin_host::Budgets::default())
        .expect_err("no build folder can be made inside a file");
    assert_eq!(said, format!("failed to create {}: part of the path is not a folder", data.join("plugins").join("demo").display()));
    assert_eq!(is_plain(&said), Ok(()), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The places of a source that format what a call of the disk or of a program said, as the system said it: a `map_err` closure whose body
/// shows its error as it is (`{e}`, `e.to_string()`), on a line that is, or whose line before is, a call that gives an `io::Error`. A
/// closure that goes through `io_words` or `server_words` is right. Only the code before the unit tests is read; a line of a comment is not.
fn raw_places(name: &str, text: &str) -> Vec<String> {
    const CALLS: &[&str] = &[
        "fs::",
        ".spawn()",
        "File::",
        "create_dir",
        "read_dir",
        "read_to_string",
        ".read_line(",
        "canonicalize",
        "current_dir()",
        ".save(",
        "Line::open",
        ".call(",
        "write_all",
        ".flush()",
        "io::copy",
        "remove_file",
        "remove_dir",
    ];
    let text = text.find("\n#[cfg(test)]\nmod tests {").map_or(text, |at| &text[..at]);
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let Some(open) = line.find("map_err(|") else { continue };
        let rest = &line[open + "map_err(|".len()..];
        let Some(close) = rest.find('|') else { continue };
        let var = rest[..close].trim();
        if var.is_empty() || var == "_" {
            continue;
        }
        let body = &rest[close + 1..];
        let shown_raw = body.contains(&format!("{{{var}}}")) || body.contains(&format!("{var}.to_string()")) || body.contains(&format!(", {var})"));
        if !shown_raw || body.contains("io_words::") || body.contains("server_words") {
            continue;
        }
        let context = format!("{} {}", if at > 0 { lines[at - 1] } else { "" }, line);
        if CALLS.iter().any(|call| context.contains(call)) {
            found.push(format!("{name}:{}: {}", at + 1, line.trim()));
        }
    }
    found
}

#[test]
fn the_check_for_a_raw_place_finds_the_old_lines_and_leaves_the_new_ones() {
    let old = [
        "    fs::create_dir_all(&base).map_err(|e| format!(\"create {}: {e}\", base.display()))?;",
        "    fs::create_dir_all(&base)\n        .map_err(|e| format!(\"create {}: {}\", base.display(), e))?;",
        "    std::io::stdin().read_to_string(&mut piped).map_err(|error| error.to_string())?;",
        "        Line::open(true).map_err(|e| format!(\"no session server to reload `{id}` ({e})\"))?;",
    ];
    for line in old {
        assert_eq!(raw_places("old", line).len(), 1, "{line}");
    }
    let new = [
        "    fs::create_dir_all(&base).map_err(|e| format!(\"create {}: {}\", base.display(), crate::io_words::why(&e)))?;",
        "    std::io::stdin().read_to_string(&mut piped).map_err(|error| crate::io_words::cannot(\"read\", \"input\", &error))?;",
        "        Line::open(true).map_err(|e| format!(\"cannot reload: {}\", control::server_words(&e)))?;",
        // What is not a call of the disk: a parser's own words are the parser's.
        "    toml::from_str(raw).map_err(|e| format!(\"invalid index.toml: {e}\"))?;",
        "    // fs::create_dir_all(&base).map_err(|e| format!(\"create {}: {e}\", base.display()))?;",
    ];
    for line in new {
        assert_eq!(raw_places("new", line), Vec::<String>::new(), "{line}");
    }
}

#[test]
fn no_place_of_the_plugin_hook_worktree_checkpoint_and_machine_verbs_shows_an_io_error_as_the_system_said_it() {
    let mut found = Vec::new();
    for (name, text) in [
        ("core/src/plugin_install.rs", crate::testkit::tree::read("core/src/plugin_install.rs")),
        ("core/src/plugin_host.rs", crate::testkit::tree::read("core/src/plugin_host.rs")),
        ("core/src/plugin_cmd.rs", crate::testkit::tree::read("core/src/plugin_cmd.rs")),
        ("core/src/plugin_scaffold.rs", crate::testkit::tree::read("core/src/plugin_scaffold.rs")),
        ("core/src/plugin_build.rs", crate::testkit::tree::read("core/src/plugin_build.rs")),
        ("core/src/plugin_proto.rs", crate::testkit::tree::read("core/src/plugin_proto.rs")),
        ("core/src/hooks.rs", crate::testkit::tree::read("core/src/hooks.rs")),
        ("core/src/worktree.rs", crate::testkit::tree::read("core/src/worktree.rs")),
        ("core/src/checkpoint.rs", crate::testkit::tree::read("core/src/checkpoint.rs")),
        ("src/machines.rs", crate::testkit::tree::read("src/machines.rs")),
        ("core/src/control.rs", crate::testkit::tree::read("core/src/control.rs")),
        ("src/main.rs", crate::testkit::tree::read("src/main.rs")),
        // The one place of `cursio schedule run` that shows a failure of the connection to the session server (b407, i8 a).
        ("core/src/schedule_cmd.rs", crate::testkit::tree::read("core/src/schedule_cmd.rs")),
    ] {
        found.extend(raw_places(name, text));
    }
    assert_eq!(found, Vec::<String>::new(), "these show what the system said, with its number: take them through io_words::why");
}
