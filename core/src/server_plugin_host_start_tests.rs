//! When a server starts its plugin host, and what it says of the plugins when the host does not answer (b4882, b4915).
//!
//! The Quick Terminal has a server of its own beside the standalone one, over the same plugins folder, data folder and socket: it started a host with the server, so the first press of the key
//! started every enabled plugin that has a program a second time and the two hosts wrote one `kv.json`, `log.txt` and `approved.json` over each other. And a host that did not answer in three
//! seconds gave an empty list that the server told the windows as "no plugins".

use super::*;
use std::io::BufReader;

/// A window that joins `server` as a window does (it asks to hear of the agents outside Cursio, which is what a window says), and the line to read what the server says to it.
fn join(server: &Arc<Server>) -> (UnixStream, BufReader<UnixStream>) {
    let mut window = serve_inside(server.clone());
    window.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    window.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: true, native: false, tabs: false })).unwrap();
    let reader = BufReader::new(window.try_clone().unwrap());
    (window, reader)
}

/// Everything that the server says to the window until it has answered `request`, which it only reads once it has made all of what it says at a join: the replies that are of plugins, and the answer.
fn said_until_answered(window: &mut UnixStream, reader: &mut BufReader<UnixStream>, request: &Request) -> (Vec<Reply>, Reply) {
    window.write_all(&wire::control(request)).unwrap();
    let mut before = Vec::new();
    loop {
        match wire::read_raw(reader).and_then(|raw| raw.into_outgoing()).expect("the server says something") {
            wire::Outgoing::Reply(reply) if matches!(request, Request::List) && matches!(reply, Reply::Panes(_)) => return (before, reply),
            wire::Outgoing::Reply(reply) if matches!(request, Request::PluginList) && matches!(reply, Reply::Error { .. } | Reply::Plugins { .. }) => return (before, reply),
            wire::Outgoing::Reply(reply) => before.push(reply),
            _ => {}
        }
    }
}

/// A plugin host that has ended: whatever it is asked, it does not answer.
fn silent_host() -> crate::plugin_host::Handle {
    let (host, sent) = crate::plugin_host::Handle::recording();
    drop(sent);
    host
}

#[test]
fn a_private_server_has_no_plugin_host_until_a_plugin_is_asked_for_and_a_window_that_joins_does_not_start_one() {
    let server = inside_server(false);
    assert!(lock(&server.plugins).is_none(), "the server that the Quick Terminal has beside the standalone one starts no host with it");
    let (mut window, mut reader) = join(&server);
    let (before, _) = said_until_answered(&mut window, &mut reader, &Request::List);
    assert!(lock(&server.plugins).is_none(), "a window that joined made the host start (it is asked of the plugins only where the host runs)");
    assert!(!before.iter().any(|reply| matches!(reply, Reply::Plugins { .. })), "a list of plugins was told that no host made: {before:?}");
    // The first request for a plugin is what starts it.
    let _ = server.plugin_host();
    assert!(lock(&server.plugins).is_some(), "the host starts on the first plugin request");
}

#[test]
fn a_host_that_does_not_answer_gives_a_joining_window_no_list_and_a_request_for_the_list_an_error() {
    let server = Server::new_test_server();
    *lock(&server.plugins) = Some(silent_host());
    let (mut window, mut reader) = join(&server);
    let (before, _) = said_until_answered(&mut window, &mut reader, &Request::List);
    assert!(!before.iter().any(|reply| matches!(reply, Reply::Plugins { .. })), "the window was told a list of plugins made of a host that said nothing: {before:?}");

    let (_, answer) = said_until_answered(&mut window, &mut reader, &Request::PluginList);
    match answer {
        Reply::Error { message, .. } => assert_eq!(message, PLUGIN_HOST_SILENT),
        other => panic!("a list that no host gave was told as {other:?}"),
    }
}

#[test]
fn the_windows_keep_their_list_when_the_host_does_not_answer_after_an_install() {
    let server = Server::new_test_server();
    *lock(&server.plugins) = Some(silent_host());
    let (mut window, mut reader) = join(&server);
    // Once the window has been served its join the server is ready to tell it things; the list that follows an install or an update is told to every window.
    let (_, _) = said_until_answered(&mut window, &mut reader, &Request::List);
    server.tell_plugin_list();
    let (told, _) = said_until_answered(&mut window, &mut reader, &Request::List);
    assert!(!told.iter().any(|reply| matches!(reply, Reply::Plugins { .. })), "a list of no plugins was told to the windows for a host that said nothing: {told:?}");
}
