//! The scope of one window (`--tools attended`) as a Thread's session is begun with it: the agent is handed Cursio's server of one window (`cursio mcp --attended`) and no other server, not the
//! programs of the person's Library, and the scope is a word of its own that no level and no other scope can be joined to. What that server lists and refuses is `mcp/attended_tests.rs` and
//! `mcp_http/tests/attended.rs`; here is what begins a session. Nothing is started: the agent is a stand-in that says hello, and the library is made in a scratch folder.

use super::*;
use crate::config::ChatTools;

fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}})
}

/// A library with a server that can start and one that cannot, both enabled and both with a secret in their environment, and the folder of programs that the first is found in.
#[cfg(unix)]
fn library_of_programs(name: &str) -> (crate::library::Library, String) {
    let dir = crate::testkit::scratch::fresh(name);
    let (lib_dir, bin_dir) = (dir.join("library"), dir.join("bin"));
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&bin_dir).unwrap();
    crate::testkit::stage::executable(&bin_dir.join("lib-mcp"), "#!/bin/sh\nexit 0\n");
    let library = crate::library::Library::at(&lib_dir);
    let mut secret_env = std::collections::BTreeMap::new();
    secret_env.insert("LINEAR_API_KEY".into(), "lin_secret_value_123".into());
    for (server, command) in [("linear", "lib-mcp".to_string()), ("broken-srv", dir.join("no-such-mcp-binary").to_string_lossy().into_owned())] {
        library
            .add_server(
                crate::library::Server { name: server.into(), command, args: vec!["--team".into(), "core".into()], env: secret_env.clone(), enabled: true, ..Default::default() },
                false,
            )
            .unwrap();
    }
    (library, bin_dir.to_string_lossy().into_owned())
}

#[test]
fn the_scope_of_one_window_is_a_word_of_its_own_and_is_none_of_the_levels_and_joins_no_other_scope() {
    if !cfg!(target_os = "macos") {
        // Where no window can be lent the word is refused, as a chat that was begun with it would be told of a tool that its list never has.
        assert!(ToolScope::parse("attended").is_err());
        return;
    }
    let scope = ToolScope::parse_on("attended", false).expect("the word of the scope of one window");
    assert_eq!(scope, ToolScope::attended());
    assert!(scope.attended && !scope.is_none() && !scope.read && !scope.all && scope.groups.is_empty());
    assert_eq!(scope.to_chat_tools(), ChatTools::None, "it is none of the levels: the Thread is told of no level of tools, and of the window apart");
    assert_eq!(scope.serve_args(), Some(vec!["mcp".to_string(), "--attended".to_string()]));
    let flags = scope.serve_args().expect("a server")[1..].to_vec();
    assert!(crate::mcp::Options::parse(&flags).expect("what `cursio mcp` takes").attended, "the words that start the server are the words that make it the server of one window");
    assert!(crate::acp::scope_gives_tools("attended") && !crate::acp::scope_reads_threads("attended"));
    for joined in ["attended,read", "read,attended", "attended,none", "none,attended", "attended,panes", "attended,all", "attended,screen", "attended,plugins", "attended,attended"] {
        assert!(ToolScope::parse_on(joined, false).is_err(), "{joined}");
    }
    assert!(ToolScope::parse_on("attended", true).is_err(), "a PC does not offer window control");
    // The others are as they were.
    for level in ["none", "read", "panes", "all", "read,browser,git"] {
        let other = ToolScope::parse_on(level, false).expect(level);
        assert!(!other.attended, "{level}");
    }
    assert_eq!(ToolScope::none().serve_args(), None);
    assert_eq!(ToolScope::from_chat_tools(ChatTools::Read).serve_args(), Some(vec!["mcp".to_string(), "--read-only".to_string()]));
}

#[cfg(unix)]
#[test]
fn a_thread_with_the_scope_of_one_window_is_handed_that_server_alone_and_none_of_the_librarys() {
    let (library, bin) = library_of_programs("acp-attended-servers");
    let exe = Path::new("/opt/cursio/bin/cursio");
    let env = |name: &str| match name {
        "CURSIO_PANE" => Some("9".to_string()),
        "PATH" => Some(bin.clone()),
        _ => None,
    };
    // The level that gives the Library, for what the scope leaves out.
    let (with_library, _) = servers_for_session(&ToolScope::from_chat_tools(ChatTools::Panes), exe, &library, env);
    assert_eq!(with_library.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["cursio", "linear"]);

    let (servers, notes) = servers_for_session(&ToolScope::attended(), exe, &library, env);
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!((servers[0].name.as_str(), servers[0].command.as_str()), ("cursio", "/opt/cursio/bin/cursio"));
    assert_eq!(servers[0].args, ["mcp", "--attended"]);
    assert!(notes.is_empty(), "the Library is not looked into, so nothing is left out and nothing is said of it: {notes:?}");
    let said = servers[0].to_json().to_string();
    for library_word in ["linear", "lib-mcp", "broken-srv", "LINEAR_API_KEY", "lin_secret_value_123"] {
        assert!(!said.contains(library_word), "`{library_word}` of the Library is in what the agent is told: {said}");
    }
    // None of the tools of a level: a scope of none is still nothing at all.
    assert!(servers_for_session(&ToolScope::none(), exe, &library, env).0.is_empty());
}

#[cfg(unix)]
#[test]
fn the_requests_that_begin_a_session_or_go_back_to_one_carry_the_server_of_one_window_alone() {
    let (library, bin) = library_of_programs("acp-attended-session");
    let exe = Path::new("/opt/cursio/bin/cursio");
    let servers = servers_for_session(&ToolScope::attended(), exe, &library, |name| (name == "PATH").then(|| bin.clone())).0;
    let wanted = json!([{ "name": "cursio", "command": "/opt/cursio/bin/cursio", "args": ["mcp", "--attended"], "env": [] }]);
    for (resume, method) in [(None, "session/new"), (Some("earlier".to_string()), "session/load")] {
        let mut talk = Talk::new(Options { chat: true, resume, mcp_servers: servers.clone(), ..options(true) });
        talk.ev(Ev::Start);
        talk.hears(hello(1));
        assert_eq!(talk.sent_methods(), ["initialize", method]);
        assert_eq!(talk.sent[1]["params"]["mcpServers"], wanted, "{method}: the server of one window, and not one program of the Library");
    }
}
