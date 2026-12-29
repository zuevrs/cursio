//! The settings file is read before a pane's lock is taken, and never in the same breath as one. Reading it is a call that can wait (a disk that is busy, a home
//! folder on a share, a program that scans every file that is opened), and the lock of a pane is what the thread that reads the program's output, the windows that
//! draw the pane and every verb that names it stand behind: a pane that is held for the length of a read does not move. `Server::gate_input` marked a plain shell as
//! an agent's hands with the read inside the lock: `lock(&target.inner)` and `Config::load()` were two arguments of one call, and the guard of the first was held
//! while the second ran.
//!
//! The read cannot be made to wait for a test (the file is whatever `CURSIO_CONFIG` names, for the whole program, while the tests run side by side), so what is
//! looked at is the text of the server: no line of it reads the settings and takes a lock too.

/// The text of the method `name` of the server: from its signature to the first line that is a closing brace at the depth of a method.
fn method<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("`{name}` is in the server"));
    let rest = &source[start..];
    &rest[..rest.find("\n    }\n").map_or(rest.len(), |end| end + "\n    }\n".len())]
}

#[test]
fn no_line_of_the_server_reads_the_settings_and_takes_a_lock_in_the_same_breath() {
    let source = crate::testkit::tree::read("core/src/server.rs");
    let reads = source.lines().filter(|line| line.contains("Config::load()")).count();
    assert!(reads > 0, "the server reads the settings, and this test looks at where");
    let together: Vec<String> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("Config::load()") && line.contains("lock("))
        .map(|(at, line)| format!("line {}: {}", at + 1, line.trim()))
        .collect();
    assert!(together.is_empty(), "the settings are read inside a lock: {together:#?}");
}

#[test]
fn the_typing_guard_reads_the_settings_before_it_locks_the_pane_that_it_looks_at() {
    // gate_input now forwards to gate_input_checked, which reads the settings and takes the pane locks.
    let guard = method(crate::testkit::tree::read("core/src/server.rs"), "gate_input_checked");
    let lines: Vec<&str> = guard.lines().collect();
    let reads: Vec<usize> = (0..lines.len()).filter(|at| lines[*at].contains("Config::load()")).collect();
    assert!(!reads.is_empty(), "the guard reads the settings, and this test looks at where");
    for at in reads {
        assert!(!lines[at].contains("lock("), "the guard reads the settings inside a lock: {}", lines[at].trim());
        // The line that reads them is a statement of its own (`let config = ...;`) and not a part of a call that is made with a lock's guard in its hand.
        assert!(lines[at].trim_start().starts_with("let "), "the read is a statement of its own: {}", lines[at].trim());
    }
}
