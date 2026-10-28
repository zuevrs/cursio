//! The map of the doors that open inward, kept as a test (`fix102_security_inbound`, s1). Every place that listens on a socket or takes a
//! connection, outside the tests, is named here with how it is shut, so that a new one fails this until a person has read it and given it a
//! row: the other users of the computer, and any program that is not the person, must find it shut.
//!
//! The text of the files is read, not the program run: the claim is about every place in `src/`, the ones that no test reaches too.

use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// A file's text without the modules of tests that it holds in its own text (`#[cfg(test)]` or `#[cfg(all(test, ...))]` over `mod NAME {`):
/// a module ends at the first line that is only a closing brace at the left edge (what stands inside it is indented), and the code that
/// comes after it stays (`controls.rs` has some). A module of tests that is a file of its own (`mod NAME;`) is left out by its path.
fn without_tests(text: &str) -> String {
    let (mut kept, mut inside) = (String::new(), false);
    let lines: Vec<&str> = text.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        if inside {
            inside = *line != "}";
            continue;
        }
        let gate = line.starts_with("#[cfg(") && line.contains("test");
        let block = lines.get(at + 1).is_some_and(|next| next.starts_with("mod ") && next.ends_with('{'));
        if gate && block {
            inside = true;
            // The gate's line goes with its module, and so does the `mod` line that is next.
            continue;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// What is not a test: a file of the code, without the `mod tests` that it may hold, as `(path from the crate, lines)`.
pub(crate) fn code() -> Vec<(String, Vec<String>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);
    files
        .into_iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            // (A `..._fixture.rs` is a module that only the tests build: `#[cfg(test)] mod codex_fixture;`.)
            if rel.contains("tests.rs") || rel.contains("/tests/") || rel.contains("/window_tests/") || rel.contains("/outbound_tests/") || rel.contains("/testkit/") || rel.ends_with("_fixture.rs") {
                return None;
            }
            let text = fs::read_to_string(&path).unwrap();
            // A line that is only a comment says nothing of what the code does.
            let lines = without_tests(&text).lines().filter(|line| !line.trim_start().starts_with("//")).map(str::to_string).collect();
            Some((rel, lines))
        })
        .collect()
}

/// The files that take a connection on a unix socket: the session server, the window's answer to `cursio rail status`, the host of the
/// browser that agents drive, and the relay of a Codex Thread that is steered. Each is shut in the same three ways: the socket is made by
/// `peer::bind_private` (file 0600 at once, a link at its name replaced and never followed), the folder it stands in is the user's alone,
/// and the connection is asked who is on the other end (`peer::same_user`) before a byte of it is read.
const SOCKET_DOORS: [&str; 4] = ["src/browser.rs", "src/codex_bridge.rs", "src/railstatus.rs", "src/server.rs"];

#[test]
fn every_unix_socket_that_is_listened_on_is_made_shut_and_asks_who_connects() {
    let mut taking = Vec::new();
    for (rel, lines) in code() {
        for (n, line) in lines.iter().enumerate() {
            if line.contains("UnixListener::bind(") {
                assert_eq!(rel, "src/peer.rs", "{rel}: a unix socket is made here and not by `peer::bind_private`: the file is shut late or not at all");
            }
            if line.contains(".incoming()") || line.contains("listener.accept()") {
                let after = lines[n..(n + 14).min(lines.len())].join("\n");
                assert!(after.contains("peer::same_user"), "{rel}: a connection is taken and the user on the other end is not asked who it is");
                if !taking.contains(&rel) {
                    taking.push(rel.clone());
                }
            }
        }
    }
    taking.sort();
    assert_eq!(
        taking,
        SOCKET_DOORS,
        "a place that takes connections is new or gone: read it with a hostile eye, and name it in `SOCKET_DOORS` with how it is shut"
    );
}

#[test]
fn no_port_is_listened_on_but_loopback_and_the_one_udp_socket_only_sends() {
    let mut udp = Vec::new();
    for (rel, lines) in code() {
        for line in &lines {
            if line.contains("TcpListener::bind(") {
                assert_eq!(rel, "src/forward.rs", "{rel}: a port is listened on here: read it, and name it in this test");
                assert!(line.contains("LOCALHOST"), "{rel}: a port is listened on at an address that is not loopback: {line}");
            }
            if line.contains("UdpSocket::bind(") && !udp.contains(&rel) {
                udp.push(rel.clone());
            }
        }
    }
    // The magic packet that wakes a computer goes out of a socket bound to any address and an own port, and is let go of at once.
    assert_eq!(udp, ["src/wake.rs"], "a UDP socket is new or gone: read it, and name it in this test");
    let wake = code().into_iter().find(|(rel, _)| rel == "src/wake.rs").unwrap().1.join("\n");
    assert!(!wake.contains(".recv"), "the socket that sends the magic packet is never read from: nothing that is sent to it is heard");
}
