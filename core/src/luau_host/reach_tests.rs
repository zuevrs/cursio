//! What the host can reach, pinned by what its own files name. A plugin has no way to a file, a connection or a program except through the host, so the host's code is where
//! one would have to be added: these tests read it, and a line that adds one is a new door to be read before it is let in (the window has no HTTP client, and every program
//! that it starts is listed in the tests of `outbound_tests`).

/// The host's files that are not tests.
fn files_text() -> [(&'static str, &'static str); 10] {
    [
        ("luau_host.rs", crate::testkit::tree::read("core/src/luau_host.rs")),
        ("convert.rs", crate::testkit::tree::read("core/src/luau_host/convert.rs")),
        ("modules.rs", include_str!("modules.rs")),
        ("sandbox.rs", include_str!("sandbox.rs")),
        ("vm_thread.rs", include_str!("vm_thread.rs")),
        ("api.rs", include_str!("api.rs")),
        ("document.rs", include_str!("document.rs")),
        ("runner.rs", crate::testkit::tree::read("core/src/luau_host/runner.rs")),
        ("told.rs", include_str!("told.rs")),
        ("ui.rs", include_str!("ui.rs")),
    ]
}

/// The lines of `text` that are code, not comment, with their numbers.
fn code(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().filter(|(_, line)| !line.trim_start().starts_with("//")).map(|(at, line)| (at + 1, line))
}

/// Where the code of the files (but those in `except`) names any of `tokens`.
fn naming(tokens: &[&str], except: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, text) in files_text().iter().filter(|(file, _)| !except.contains(file)) {
        for (number, line) in code(text) {
            if let Some(token) = tokens.iter().find(|token| line.contains(**token)) {
                found.push(format!("{file}:{number}: {token}"));
            }
        }
    }
    found
}

#[test]
fn the_host_opens_no_connection_starts_no_program_and_reads_no_environment() {
    let found = naming(
        &[
            "std::net", "TcpStream", "TcpListener", "UdpSocket", "std::process", "Command", "Stdio", "std::env", "reqwest", "ureq", "hyper", "curl", "http", "libc", "dlopen", "ffi",
        ],
        &[],
    );
    assert!(found.is_empty(), "the host reaches outside: {found:?}");
}

#[test]
fn only_the_loader_of_modules_touches_the_disk() {
    let found = naming(&["std::fs", "File::", "OpenOptions", "read_dir", "canonicalize", "metadata("], &["modules.rs"]);
    assert!(found.is_empty(), "a file other than modules.rs touches the disk: {found:?}");
    let modules = files_text().iter().find(|(file, _)| *file == "modules.rs").expect("the loader").1;
    assert!(code(modules).any(|(_, line)| line.contains("canonicalize")), "the loader no longer resolves a path before it reads it");
}

#[test]
fn the_host_is_safe_code() {
    let found = naming(&["unsafe"], &[]);
    assert!(found.is_empty(), "the host has unsafe code: {found:?}");
}
