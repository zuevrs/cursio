//! Scratch stores and protocol replies only. No account, agent or server is started.
use super::*;
use crate::acp::tests::{Talk, chatty, last_id, up_with};
use crate::assistants::{
    connectors::{self, BotMcpServer, Change, Transport},
    file, fixtures::{personal, place, store_at}, id::AssistantId, store::Store,
};
use crate::library::{Library, Server};

struct Bot {
    file: PathBuf,
    store: Store,
    id: AssistantId,
    library: Library,
}

impl Bot {
    fn new() -> Self {
        let file = place("acp-servers");
        let store = store_at(&file);
        let id = store.create(personal("Plover")).unwrap();
        let library = Library::at(file.parent().unwrap().join("library"));
        let command = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        for name in ["chosen", "other", "disabled"] {
            library.add_server(Server {
                name: name.into(), command: command.clone(), enabled: name != "disabled", ..Server::default()
            }, false).unwrap();
        }
        Self { file, store, id, library }
    }

    fn change(&self, action: Change) {
        connectors::apply(&self.store, self.store.inspect().get(&self.id).unwrap(), action, &[]).unwrap();
    }

    fn policy_dir(&self) -> PathBuf {
        self.file.parent().unwrap().join("assistant-toolbox")
    }

    fn policy(&self, bytes: &str) {
        let root = self.policy_dir();
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join(format!("{}.blocked", self.id));
        crate::atomic_file::write(&file, bytes.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
    }

    fn servers(&self, scope: &ToolScope) -> (Vec<McpServerSpec>, Vec<String>) {
        let scope = assistant_scope(scope.clone(), &self.policy_dir(), self.id.as_str());
        servers_for_assistant(&scope, Path::new("/test/cursio"), &self.library, self.id.as_str(), &self.store, |key| match key {
            "SERVICE_KEY" => Some("fixture-value".into()),
            "MY_TOKEN" => Some("Bearer fixture-token".into()),
            "BAD_VALUE" => Some("fixture-value\r\nInjected: yes".into()),
            "EMPTY" => Some(String::new()),
            "PATH" => Some("/bin".into()),
            _ => None,
        })
    }
}

fn http(name: &str, url: &str) -> BotMcpServer {
    BotMcpServer {
        id: name.into(), name: name.into(), transport: Transport::StreamableHttp { url: url.into() },
        // Every configured variable is required. Invalid bindings have their own isolation tests.
        enabled: true, env_var_names: vec!["SERVICE_KEY".into()], last_check: None,
    }
}

fn names(servers: &[McpServerSpec]) -> Vec<&str> {
    servers.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn the_bot_owns_its_library_allowlist_even_with_no_workspace_tools() {
    let bot = Bot::new();
    let panes = ToolScope::from_chat_tools(ChatTools::Panes);
    assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
    bot.change(Change::Inherit(true));
    assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
    for name in ["chosen", "disabled"] {
        bot.change(Change::Host(name.into(), true));
    }
    for name in ["cursio", "chosen", "docs", "off"] {
        bot.change(Change::Add(http(name, "https://example.invalid/mcp")));
    }
    bot.change(Change::Enable("off".into(), false));
    assert_eq!(names(&bot.servers(&panes).0), ["cursio", "chosen", "docs"]);
    let (servers, notes) = bot.servers(&ToolScope::none());
    // Both losing bot entries and the unavailable host now explain their omission.
    assert!(notes.contains(&Diagnostic::Collision(Source::BuiltIn).skip_note("cursio")));
    assert!(notes.contains(&Diagnostic::Collision(Source::Host).skip_note("chosen")));
    assert!(notes.contains(&Diagnostic::LaunchFailed.skip_note("disabled")));
    assert_eq!(names(&servers), ["chosen", "docs"]);
    assert!(servers[0].http_url().is_none());
    assert_eq!(names(&bot.servers(&ToolScope::attended()).0), ["cursio"]);
    bot.change(Change::Inherit(false));
    assert_eq!(names(&bot.servers(&ToolScope::none()).0), ["chosen", "docs"]);
    assert!(bot.servers(&ToolScope::none()).0[0].http_url().is_some());
}

#[test]
fn explicit_ceiling_survives_restore_and_precedes_discovery_and_environment_reads() {
    let bot = Bot::new();
    bot.change(Change::Add(http("docs", "https://example.invalid")));
    bot.change(Change::Inherit(true));
    bot.change(Change::Host("chosen".into(), true));
    let blocked = ToolScope::parse("no-servers").unwrap();
    assert_eq!(restored_scope("no-servers", ChatTools::All), "no-servers");
    assert!(ToolScope::parse("no-servers,read").is_err());
    let never = |_: &str| -> Option<String> { panic!("read environment despite ceiling") };
    let exe = Path::new("/test/cursio");
    assert!(servers_for_assistant(&blocked, exe, &bot.library, bot.id.as_str(), &bot.store, never).0.is_empty());
    assert!(servers_for_session(&blocked, exe, &bot.library, never).0.is_empty());
    let scope = ToolScope::from_chat_tools(ChatTools::All);
    assert_eq!(names(&bot.servers(&scope).0), ["cursio", "chosen", "docs"]);
    bot.policy("v1\nlaunch:none\n");
    assert_eq!(names(&bot.servers(&scope).0), ["chosen", "docs"]);
    for bad in ["", "broken", "v2 other 1 0\n", "v1\ninvalid\n", "v1\nlaunch:no-servers\n"] {
        bot.policy(bad);
        assert!(bot.servers(&scope).0.is_empty());
    }
    bot.policy(&format!("v2 {} 4 0\n", bot.id));
    assert_eq!(names(&bot.servers(&scope).0), ["cursio", "chosen", "docs"]);
    bot.policy(&format!("v2 {} 5 1\nlaunch:no-servers\n", bot.id));
    assert!(bot.servers(&ToolScope::none()).0.is_empty());
    assert!(bot.servers(&ToolScope::attended()).0.is_empty());
}

#[test]
fn collisions_use_the_same_source_in_both_orders_without_falling_back_to_another_account() {
    for host_first in [true, false] {
        let bot = Bot::new();
        let allow = || {
            bot.change(Change::Inherit(true));
            for name in ["chosen", "disabled", "Cursio"] { bot.change(Change::Host(name.into(), true)); }
        };
        if host_first { allow() }
        for name in ["CHOSEN", "disabled", "cursio"] {
            bot.change(Change::Add(http(name, "https://private.invalid")));
        }
        if !host_first { allow() }
        let (servers, notes) = bot.servers(&ToolScope::none());
        assert_eq!(names(&servers), ["chosen"]);
        assert!(servers[0].http_url().is_none());
        for (name, winner) in [("CHOSEN", Source::Host), ("disabled", Source::Host),
            ("Cursio", Source::BuiltIn), ("cursio", Source::BuiltIn)] {
            assert!(notes.contains(&Diagnostic::Collision(winner).skip_note(name)));
        }
        bot.change(Change::Host("chosen".into(), false));
        let (servers, _) = bot.servers(&ToolScope::none());
        assert_eq!(names(&servers), ["CHOSEN"]);
        assert_eq!(servers[0].http_url(), Some("https://private.invalid"));
    }
}

#[test]
fn mapped_headers_and_legacy_names_are_resolved_only_for_the_wire() {
    let bot = Bot::new();
    let mut row = http("docs", "https://example.invalid/mcp");
    row.env_var_names = vec!["Authorization=MY_TOKEN".into(), "X-Api-Key=SERVICE_KEY".into(), "SERVICE_KEY".into()];
    bot.change(Change::Add(row));
    let (servers, notes) = bot.servers(&ToolScope::none());
    assert!(notes.is_empty());
    let wire = servers[0].to_json();
    assert_eq!(wire["headers"], json!([
        {"name":"Authorization","value":"Bearer fixture-token"},
        {"name":"X-Api-Key","value":"fixture-value"},
        {"name":"SERVICE_KEY","value":"fixture-value"}
    ]));
    let request = json!({"params":{"mcpServers":[wire]}});
    let log = super::super::cli::outgoing_record(&request.to_string()).into_owned();
    let saved = std::fs::read_to_string(&bot.file).unwrap();
    assert!(saved.contains("X-Api-Key=SERVICE_KEY"));
    for secret in ["fixture-value", "fixture-token"] {
        assert!(!format!("{saved}{servers:?}{notes:?}{log}").contains(secret));
    }
}

#[test]
fn unresolved_invalid_and_empty_bindings_isolate_only_the_affected_servers() {
    let bot = Bot::new();
    for (name, key) in [("missing", "ABSENT"), ("empty", "EMPTY"), ("invalid", "BAD_VALUE")] {
        let mut row = http(name, "https://example.invalid");
        row.env_var_names.push(format!("X-Api-Key={key}"));
        bot.change(Change::Add(row));
    }
    bot.change(Change::Add(BotMcpServer {
        transport: Transport::Stdio { command: "helper".into(), args: vec![] },
        env_var_names: vec!["ABSENT".into()], ..http("stdio", "")
    }));
    bot.change(Change::Add(http("healthy", "https://example.invalid")));
    let (servers, notes) = bot.servers(&ToolScope::none());
    assert_eq!(names(&servers), ["healthy"]);
    assert_eq!(notes.len(), 4);
    for (name, failure) in [("missing", Diagnostic::MissingEnv("ABSENT".into())),
        ("empty", Diagnostic::MissingEnv("EMPTY".into())), ("invalid", Diagnostic::InvalidEnv("BAD_VALUE".into())),
        ("stdio", Diagnostic::MissingEnv("ABSENT".into()))] {
        assert!(notes.contains(&failure.skip_note(name)));
    }
    assert!(!format!("{notes:?}").contains("fixture-value"));
    let mut doc: file::Doc = serde_json::from_slice(&std::fs::read(&bot.file).unwrap()).unwrap();
    doc.assistants[0]["connectors"]["servers"][0]["env_var_names"] = json!(["Authorization=raw-canary"]);
    file::save(&bot.file, &doc).unwrap();
    let (servers, notes) = bot.servers(&ToolScope::none());
    assert_eq!(names(&servers), ["healthy"]);
    assert!(notes.contains(&Diagnostic::Syntax.skip_note("missing")));
    assert!(!format!("{notes:?}").contains("canary"));
}

#[cfg(unix)]
#[test]
fn stdio_resolves_only_named_nonempty_values_without_recording_them() {
    let bot = Bot::new();
    for (name, command) in [("local", "sh"), ("broken", "missing-bot-mcp")] {
        bot.change(Change::Add(BotMcpServer {
            transport: Transport::Stdio { command: command.into(), args: vec!["--stdio".into()] },
            ..http(name, "")
        }));
    }
    let (servers, notes) = bot.servers(&ToolScope::none());
    assert_eq!(names(&servers), ["local"]);
    assert_eq!(servers[0].to_json(), json!({
        "name":"local", "command":"/bin/sh", "args":["--stdio"], "env":[{"name":"SERVICE_KEY","value":"fixture-value"}]
    }));
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("broken"));
    assert!(!format!("{servers:?}{notes:?}").contains("fixture-value"));
    assert!(!std::fs::read_to_string(&bot.file).unwrap().contains("fixture-value"));
}

#[test]
fn invalid_remote_archived_or_missing_owners_never_receive_host_or_custom_servers() {
    let bot = Bot::new();
    bot.change(Change::Inherit(true));
    bot.change(Change::Host("chosen".into(), true));
    bot.change(Change::Add(http("docs", "https://example.invalid")));
    let original: file::Doc = serde_json::from_slice(&std::fs::read(&bot.file).unwrap()).unwrap();
    let panes = ToolScope::from_chat_tools(ChatTools::Panes);
    assert_eq!(bot.servers(&panes).0.len(), 3);
    bot.store.archive(&bot.id, bot.store.inspect().get(&bot.id).unwrap().revision).unwrap();
    assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
    for (field, value) in [("host", json!("remote")), ("connectors", json!("bad")), ("id", json!(AssistantId::fresh(|_| false).unwrap()))] {
        let mut doc = original.clone();
        doc.assistants[0][field] = value;
        file::save(&bot.file, &doc).unwrap();
        assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
        assert!(bot.servers(&ToolScope::none()).0.is_empty());
    }
    for url in ["https://user@example.invalid", "https://example.invalid/?key=abc", "https://example.invalid/#value", "https://example.invalid/sk-fake"] {
        let mut doc = original.clone();
        doc.assistants[0]["connectors"]["servers"][0]["transport"]["url"] = json!(url);
        file::save(&bot.file, &doc).unwrap();
        assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
    }
    crate::atomic_file::write(&bot.file, b"broken", crate::atomic_file::PRIVATE).unwrap();
    assert_eq!(names(&bot.servers(&panes).0), ["cursio"]);
    assert_eq!(std::fs::read(&bot.file).unwrap(), b"broken");
}

#[test]
fn cleartext_is_local_only_and_wire_logs_omit_headers_and_environment_values() {
    let bot = Bot::new();
    for (name, url) in [
        ("v4", "http://127.0.0.1:8000"), ("v6", "http://[::1]:8000/mcp"), ("local", "http://localhost"),
        ("public", "http://localhost.example.invalid/mcp"), ("remote", "http://[2001:db8::1]/mcp"),
    ] {
        bot.change(Change::Add(http(name, url)));
    }
    let (servers, notes) = bot.servers(&ToolScope::none());
    assert_eq!(names(&servers), ["v4", "v6", "local"]);
    assert_eq!(notes.len(), 2);
    let request = json!({"params":{"mcpServers":[servers[0].to_json(), {"env":[{"name":"NAME","value":"fixture-value"}]}]}});
    let record = super::super::cli::outgoing_record(&request.to_string()).into_owned();
    assert!(!record.contains("fixture-value"));
    assert!(request.to_string().contains("fixture-value"));
}

#[test]
fn new_load_and_resume_only_offer_addresses_when_the_agent_accepts_them() {
    let bot = Bot::new();
    bot.change(Change::Add(http("docs", "https://example.invalid/mcp")));
    let (servers, _) = bot.servers(&ToolScope::none());
    for accepted in [true, false] {
        for (method, mut caps) in [
            ("session/new", json!({})), ("session/load", json!({"loadSession":true})),
            ("session/resume", json!({"sessionCapabilities":{"resume":{}}})),
        ] {
            caps["mcpCapabilities"] = json!({"http":accepted});
            let resume = (method != "session/new").then(|| "s1".into());
            let mut talk = Talk::new(Options { resume, mcp_servers: servers.clone(), ..chatty() });
            up_with(&mut talk, caps);
            assert_eq!(talk.sent[1]["method"], method);
            let expected = if accepted {
                json!([{"type":"http","name":"docs","url":"https://example.invalid/mcp","headers":[{"name":"SERVICE_KEY","value":"fixture-value"}]}])
            } else { json!([]) };
            assert_eq!(talk.sent[1]["params"]["mcpServers"], expected);
            talk.hears(json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}));
            let events = talk.heard();
            assert!(events.iter().any(|e| matches!(e, chat::Event::Hello { ready: true, .. })));
            assert_eq!(events.iter().filter(|e| matches!(e, chat::Event::Note { text, bad: false } if text.contains("docs"))).count(), usize::from(!accepted));
            assert!(!format!("{events:?}").contains("fixture-value"));
        }
    }
}

#[test]
fn a_named_launch_failure_retries_without_the_rejected_server_and_reports_only_its_name() {
    let bot = Bot::new();
    for name in ["healthy", "broken"] {
        bot.change(Change::Add(http(name, "https://example.invalid")));
    }
    let servers = bot.servers(&ToolScope::none()).0;
    let mut talk = Talk::new(Options { mcp_servers: servers.clone(), ..chatty() });
    up_with(&mut talk, json!({"mcpCapabilities":{"http":true}}));
    talk.hears(json!({"jsonrpc":"2.0","id":2,"error":{"code":-32603,"message":"failed to start MCP server broken"}}));
    assert_eq!(talk.sent[2]["params"]["mcpServers"], json!([servers[0].to_json()]));
    talk.hears(json!({"jsonrpc":"2.0","id":3,"result":{"sessionId":"s1"}}));
    let events = talk.heard();
    assert!(events.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false }
        if Diagnostic::from_note(text) == Some(("broken", Diagnostic::LaunchFailed)))));
    assert!(!format!("{events:?}").contains("fixture-value"));
}

#[test]
fn restarting_a_thread_replaces_the_bot_list_from_disk() {
    let bot = std::sync::Arc::new(Bot::new());
    bot.change(Change::Add(http("old", "https://old.invalid")));
    let mut talk = Talk::new(Options {
        command: vec!["/opt/fake/claude".into(), "--acp".into()],
        mcp_servers: bot.servers(&ToolScope::none()).0, ..chatty()
    });
    let reader = bot.clone();
    talk.engine.reads_assistant_servers_by(move |level| reader.servers(&ToolScope::from_chat_tools(level)).0);
    let caps = json!({"loadSession":true,"mcpCapabilities":{"http":true}});
    up_with(&mut talk, caps.clone());
    assert_eq!(talk.sent[1]["params"]["mcpServers"][0]["name"], "old");
    talk.hears(json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}));
    bot.change(Change::Remove("old".into()));
    bot.change(Change::Add(http("new", "https://new.invalid")));
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
    talk.hears(json!({"jsonrpc":"2.0","id":last_id(&talk),"result":{"protocolVersion":1,"agentCapabilities":caps}}));
    let load = talk.sent.last().unwrap();
    assert_eq!(load["method"], "session/load");
    assert_eq!(load["params"]["sessionId"], "s1");
    assert_eq!(load["params"]["mcpServers"], json!([bot.servers(&ToolScope::none()).0[0].to_json()]));
    talk.hears(json!({"jsonrpc":"2.0","id":last_id(&talk),"result":{"sessionId":"s1"}}));
    bot.policy("v1\nlaunch:no-servers\n");
    talk.says(chat::Input::RestartAgent);
    talk.hears(json!({"jsonrpc":"2.0","id":last_id(&talk),"result":{"protocolVersion":1,"agentCapabilities":caps}}));
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]));
}

#[test]
fn the_assistant_flag_is_verified_and_survives_fresh_chat_commands() {
    use crate::agents::{acp_command_of, fresh_chat_command, saved_tools_scope, verified_chat_options};
    let line = "cursio acp --assistant Bot_1-A --resume sess --tools none -- adapter --assistant other";
    let args: Vec<_> = line.split_whitespace().skip(2).map(str::to_string).collect();
    let launch = super::super::options::parse_launch(&args, false, false, 80).unwrap();
    assert_eq!(launch.assistant.as_deref(), Some("Bot_1-A"));
    assert_eq!(launch.options.command, ["adapter", "--assistant", "other"]);
    assert_eq!(launch.options.tools, ChatTools::None);
    let fresh = fresh_chat_command(line).unwrap();
    assert_eq!(fresh, line.replace(" --resume sess", ""));
    assert_eq!(verified_chat_options(&fresh), Some(("adapter --assistant other", Some("none"))));
    assert_eq!(acp_command_of(&fresh), Some("adapter --assistant other"));
    assert_eq!(saved_tools_scope(&fresh), Some("none"));
    for id in ["", "--", "../x", "a b", "a;b", "из", &"x".repeat(129)] {
        let args = ["--assistant", id, "--", "adapter"].map(String::from);
        assert!(parse_args(&args, false, false, 80).is_err());
    }
    assert!(parse_args(&["--assistant".into()], false, false, 80).is_err());
    let twice = ["--assistant", "a", "--assistant", "b", "--", "adapter"].map(String::from);
    assert!(parse_args(&twice, false, false, 80).is_err());
}
