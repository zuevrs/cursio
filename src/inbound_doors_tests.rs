//! The map of the doors that open inward, kept as a test (`fix102_security_inbound`, s1). Every place that listens on a socket or takes a
//! connection, outside the tests, is named here with how it is shut, so that a new one fails this until a person has read it and given it a
//! row: the other users of the computer, and any program that is not the person, must find it shut.
//!
//! The text of the files is read, not the program run: the claim is about every place in `src/`, the ones that no test reaches too.

use std::fs;

pub(crate) use crate::testkit::rs_files::walk;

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
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);
    walk(&root.join("core/src"), &mut files);
    files
        .into_iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            // (A `..._fixture.rs` is a module that only the tests build: `#[cfg(test)] mod codex_fixture;`. So is the kit of the writer of Cursio's own
            // files, `#[cfg(test)] pub(crate) mod kit;` of `atomic_file`: it starts THIS test binary again for a test that needs a limit of its own process,
            // and is never the program. It was added by `night_disk_full_and_readonly` before the table of programs existed on its base, so the
            // merge of r121 met the two; the path is exact because `workspace/peek/kit.rs` is the program's.)
            // (`src/agent_files_tests/` is the folder of `night_agent_files_matrix`: its `states.rs` runs one test again as a child of this test binary, with a home and agent variables of
            // its own (`run_child_with`), and its `mod.rs` and `states.rs` have no `tests` in their names, so the merge of r124 met them as the program's and added the folder here.)
            // (`src/lock_rules.rs` is the lint of the locks that are held over a call that waits: `#[cfg(test)] mod lock_rules;` is built by the tests only and is never the program, and the calls it
            // looks for are the strings of its own table, which read as calls that start programs.)
            if rel == "core/src/atomic_file/kit.rs" || rel == "src/lock_rules.rs" || rel.contains("tests.rs") || rel.contains("/tests/") || rel.contains("/window_tests/") || rel.contains("/outbound_tests/") || rel.contains("/agent_files_tests/") || rel.contains("/testkit/") || rel.ends_with("_fixture.rs") {
                return None;
            }
            let text = fs::read_to_string(&path).unwrap();
            // A line that is only a comment says nothing of what the code does.
            let lines = without_tests(&text).lines().filter(|line| !line.trim_start().starts_with("//")).map(str::to_string).collect();
            Some((rel, lines))
        })
        .collect()
}

/// The files that take a connection on a unix socket: the holder of a warm adapter (`build226`: the one Thread that is to take the adapter connects to
/// it, and the line it says first is checked before the adapter is given), the session server, the window's answer to `cursio rail status`, the host
/// of the browser that agents drive, the relay of a Codex Thread that is steered, and the questions that ssh asks while a Computer is reached (`ssh_ask`:
/// the program that ssh runs puts the question to the window, which answers it). Each is shut in the same three ways: the socket is made by
/// `peer::bind_private` (file 0600 at once, a link at its name replaced and never followed), the folder it stands in is the user's alone,
/// and the connection is asked who is on the other end (`peer::same_user`) before a byte of it is read.
// Mended to the new fact (b4036): six doors, the sixth being the window's questions of ssh.
const SOCKET_DOORS: [&str; 6] = ["core/src/acp/warm.rs", "core/src/browser/mod.rs", "core/src/codex_bridge.rs", "src/railstatus.rs", "core/src/server.rs", "core/src/ssh_ask.rs"];

/// The file that takes connections on a TCP port, outside the forwarding of a person's own ports (`src/forward.rs`): the door that a Thread
/// opens for the tools of Cursio, for an agent that takes tool servers over HTTP only (`build88`, h1 and h2). A TCP connection has no user to
/// ask (`peer::same_user` is for the unix sockets above), so it is shut in the ways of `TCP_DOOR_SHUT`.
const TCP_DOORS: [&str; 1] = ["core/src/mcp_http/door.rs"];

/// How the door of a Thread is shut, one row for each way: the file of tests in `src/mcp_http/tests/` and the test that holds it, and the reason.
/// A row whose test is gone fails the test below, so a way that is taken out is taken out by a person who has read why it was there.
const TCP_DOOR_SHUT: [(&str, &str, &str); 11] = [
    (
        "shut",
        "a_wrong_or_missing_key_gets_401_and_nothing_else",
        "any program of this computer can reach a loopback port, so the address keeps nobody out: the key of 32 random bytes, made for this Thread and \
         given to its agent in the request that began the session, is what tells the agent from the rest; a wrong or missing one gets 401 and nothing else",
    ),
    (
        "shut",
        "a_key_is_32_random_bytes_in_hex_and_each_door_has_one_of_its_own",
        "a key that one door gave is no key of another, and none is made from the time or the process: the system's random numbers, or no door",
    ),
    (
        "shut",
        "the_key_is_compared_whole_and_a_word_that_is_one_off_anywhere_is_not_it",
        "the comparison takes the same time for any word of the same length, so what is guessed is not found by how soon the 401 comes",
    ),
    (
        "shut",
        "a_name_that_is_not_exactly_the_loopback_address_and_the_port_gets_403_whatever_the_key",
        "a page that is talked into asking this port under a name of its own (a name that is made to point here) says another name: `Host` is \
         exactly 127.0.0.1:PORT or the answer is 403",
    ),
    (
        "shut",
        "any_origin_at_all_gets_403_whatever_the_name_and_the_key",
        "a browser puts an `Origin` on what a page sends and the client of an agent puts none: any `Origin`, even an empty one, is 403",
    ),
    (
        "shut",
        "the_three_questions_are_asked_in_their_order_and_the_first_that_fails_is_answered",
        "the name, then the origin, then the key, and the first that fails is the one that is told: a request is answered for what is wrong with it \
         and no more",
    ),
    (
        "shut",
        "what_is_asked_of_the_door_is_not_looked_at_for_one_that_may_not_ask_it",
        "the path, the method and the size of a body are not looked at before the three questions are answered, so that one who may not ask learns \
         nothing of what the door has",
    ),
    (
        "shut",
        "a_body_of_more_than_a_mebibyte_gets_413_and_one_of_exactly_that_is_taken",
        "a body is bounded at 1 MiB and refused by its length before a byte of it is read: nothing that is sent here is kept whole in memory",
    ),
    (
        "shut",
        "a_slow_client_is_cut_and_the_bound_is_ten_seconds",
        "a client that does not finish what it began within 10 seconds is cut (408), so that a door that was told nothing holds no connection for ever",
    ),
    (
        "serve",
        "shutting_the_door_lets_go_of_the_port_and_a_dropped_door_does_too",
        "the port is let go of when the door is shut or dropped, and a call that waits is ended with it (the engine drops the door when the Thread, \
         or the agent's process, ends)",
    ),
    (
        "shut",
        "the_key_is_read_out_in_one_place_and_written_nowhere",
        "the key is put in words by the one line that hands it to the agent and never in a file, a log, a line of a Thread or a command line",
    ),
];

#[test]
fn the_tcp_door_of_a_thread_is_shut_in_each_way_it_says_and_asks_before_it_reads() {
    let root = crate::testkit::tree::root();
    for (file, name, why) in TCP_DOOR_SHUT {
        let path = root.join("core/src/mcp_http/tests").join(format!("{file}.rs"));
        let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(text.contains(&format!("fn {name}(")), "{file}.rs has no test `{name}`: the way it held is gone, and this is why it was there: {why}");
    }
    let door = code().into_iter().find(|(rel, _)| rel == TCP_DOORS[0]).expect("the door's file").1.join("\n");
    let at = |word: &str| door.find(word).unwrap_or_else(|| panic!("the door no longer has `{word}`"));
    // Who knocks is asked before the path, the method and the body are looked at.
    let judged = at("shared.access.judge(");
    for later in ["incoming.head.target != PATH", "incoming.head.method != \"POST\"", "incoming.body("] {
        assert!(judged < at(later), "the door looks at `{later}` before it has asked who knocks");
    }
    assert!(door.contains("TcpListener::bind((Ipv4Addr::LOCALHOST, 0))"), "the door listens on the loopback address and a port of the system's pick");
    assert!(!door.contains("0.0.0.0") && !door.contains("UNSPECIFIED") && !door.contains("Ipv6Addr"), "the door must never listen on any address but the loopback one");
}

/// Who opens the door, and when it is shut: the rows of the engine's side, each a test of `src/acp/tests/tools_door.rs` and the reason.
const TCP_DOOR_ENGINE: [(&str, &str); 3] = [
    (
        "a_thread_that_has_no_tools_is_given_no_door",
        "the setting `chat_tools` (and the folder's own card of tools) decides whether a Thread has tools at all: a Thread that has none opens no \
         door, whatever the agent takes",
    ),
    (
        "the_door_is_shut_when_the_agent_ends",
        "the door lives as long as the agent's process: when it ends, or is begun again, the port is let go of, so a Thread that is over leaves no \
         address that answers",
    ),
    (
        "an_agent_that_a_card_says_takes_programs_is_given_the_program_whatever_it_says_of_an_address",
        "no agent but the one whose card says it takes an address is moved from the program it always had: the door is not a way round the program",
    ),
];

#[test]
fn the_engine_opens_a_door_only_for_a_thread_that_has_tools_and_an_agent_that_takes_an_address_and_shuts_it_with_the_agent() {
    let root = crate::testkit::tree::root();
    let path = root.join("core/src/acp/tests/tools_door.rs");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    for (name, why) in TCP_DOOR_ENGINE {
        assert!(text.contains(&format!("fn {name}(")), "tools_door.rs has no test `{name}`: the way it held is gone, and this is why it was there: {why}");
    }
    // The door is opened in ONE place of the engine, and nowhere else in the program but the test kit of the door itself. MENDED to the new fact: the engine opens it with `open_lent`, the same door
    // given the tool of a window that the person may lend to the Thread's agent (`mcp::window`), so that is the call that is looked for; `open` and `open_with` are the test kit's now. It is still ONE place.
    let mut opened = Vec::new();
    for (rel, lines) in code() {
        if lines.iter().any(|line| line.contains("mcp_http::open(") || line.contains("mcp_http::open_with(") || line.contains("mcp_http::open_lent(")) {
            opened.push(rel);
        }
    }
    opened.sort();
    assert_eq!(opened, ["core/src/acp/engine/door.rs"], "a place opens a door of a Thread that is new or gone: read it with a hostile eye");
}

#[test]
fn every_unix_socket_that_is_listened_on_is_made_shut_and_asks_who_connects() {
    let mut taking = Vec::new();
    for (rel, lines) in code() {
        for (n, line) in lines.iter().enumerate() {
            if line.contains("UnixListener::bind(") {
                assert_eq!(rel, "core/src/peer.rs", "{rel}: a unix socket is made here and not by `peer::bind_private`: the file is shut late or not at all");
            }
            if line.contains(".incoming()") || line.contains("listener.accept()") {
                if TCP_DOORS.contains(&rel.as_str()) {
                    // A TCP connection has no user on the other end to ask: it is shut by its key, its name and its origin (`TCP_DOOR_SHUT`).
                    continue;
                }
                if rel == "core/src/os_socket.rs" {
                    // The seam of the socket (`build113`): on Windows it is the listener that every door above is given, and it hands a connection out only
                    // after the key of the server came right, so there is no user left to ask (`peer::same_user` answers yes for a stream that gave it).
                    // That it is shut so, and only listens on the loopback address, is pinned by the tests of the file itself, which read its text.
                    continue;
                }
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
                // `src/os_socket.rs` is the Windows twin of every unix socket above (`build113`): a port on the loopback address, a key that is asked
                // first, and the key file in the person's own folder; its own tests read its text for each of those.
                assert!(
                    rel == "src/forward.rs" || rel == "core/src/os_socket.rs" || TCP_DOORS.contains(&rel.as_str()),
                    "{rel}: a port is listened on here: read it, and name it in this test"
                );
                assert!(line.contains("LOCALHOST"), "{rel}: a port is listened on at an address that is not loopback: {line}");
            }
            if line.contains("UdpSocket::bind(") && !udp.contains(&rel) {
                udp.push(rel.clone());
            }
        }
    }
    // The magic packet that wakes a computer goes out of a socket bound to any address and an own port, and is let go of at once.
    assert_eq!(udp, ["core/src/wake.rs"], "a UDP socket is new or gone: read it, and name it in this test");
    let wake = code().into_iter().find(|(rel, _)| rel == "core/src/wake.rs").unwrap().1.join("\n");
    assert!(!wake.contains(".recv"), "the socket that sends the magic packet is never read from: nothing that is sent to it is heard");
}
