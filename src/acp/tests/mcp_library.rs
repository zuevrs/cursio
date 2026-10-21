use super::*;

#[test]
fn servers_for_session_includes_project_and_library_mcp_servers_after_cursio_mcp_and_skips_unstartable_without_secrets() {
    let dir = std::env::temp_dir().join(format!("cursio-acp-lib-servers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("project");
    let lib_dir = dir.join("library");
    let bin_dir = dir.join("bin");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&bin_dir).unwrap();

    let make_exec = |path: &Path| {
        std::fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(path, perms).unwrap();
        }
    };
    let proj_bin = bin_dir.join("proj-mcp");
    let lib_bin = bin_dir.join("lib-mcp");
    make_exec(&proj_bin);
    make_exec(&lib_bin);

    std::fs::write(
        project.join(".mcp.json"),
        serde_json::to_string(&json!({
            "mcpServers": {
                "proj-one": {
                    "command": proj_bin.to_string_lossy(),
                    "args": ["--stdio"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let library = crate::library::Library::at(&lib_dir);
    let mut secret_env = std::collections::BTreeMap::new();
    secret_env.insert("LINEAR_API_KEY".into(), "lin_secret_value_123".into());
    library
        .add_server(
            crate::library::Server {
                name: "linear".into(),
                command: "lib-mcp".into(),
                args: vec!["--team".into(), "core".into()],
                env: secret_env.clone(),
                enabled: true,
                ..Default::default()
            },
            false,
        )
        .unwrap();
    library
        .add_server(
            crate::library::Server {
                name: "broken-srv".into(),
                command: dir.join("no-such-mcp-binary").to_string_lossy().into_owned(),
                args: vec!["--serve".into()],
                env: secret_env,
                enabled: true,
                ..Default::default()
            },
            false,
        )
        .unwrap();
    library
        .add_server(
            crate::library::Server {
                name: "disabled-srv".into(),
                command: lib_bin.to_string_lossy().into_owned(),
                enabled: false,
                ..Default::default()
            },
            false,
        )
        .unwrap();

    let exe = Path::new("/opt/cursio/bin/cursio");
    let path_str = bin_dir.to_string_lossy().into_owned();
    let env = |name: &str| match name {
        "CURSIO_PANE" => Some("9".to_string()),
        "PATH" => Some(path_str.clone()),
        _ => None,
    };

    // A Thread started with `none` gets nothing new.
    let (none_servers, none_notes) = servers_for_session(&ToolScope::none(), exe, &project, &library, env);
    assert!(none_servers.is_empty());
    assert!(none_notes.is_empty());

    // A Thread started with tools gets `cursio mcp` first, then project `.mcp.json` and enabled Library servers;
    // the unstartable server is left out with a quiet note that never contains its `env` secrets.
    let scope = ToolScope::from_chat_tools(crate::config::ChatTools::Panes);
    let (servers, notes) = servers_for_session(&scope, exe, &project, &library, env);
    let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["cursio", "proj-one", "linear"]);
    assert_eq!(servers[0].args, vec!["mcp"]);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("broken-srv") && notes[0].contains("left out"), "{notes:?}");
    for note in &notes {
        assert!(!note.contains("LINEAR_API_KEY"), "secret key name leaked: {note}");
        assert!(!note.contains("lin_secret_value_123"), "secret value leaked: {note}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn session_new_load_and_resume_leave_out_failing_library_server_with_a_quiet_note_and_no_secrets() {
    let cursio = cursio_server(&["mcp"]);
    let healthy = McpServerSpec {
        name: "proj-mcp".into(),
        command: "/opt/proj-mcp".into(),
        args: vec!["--stdio".into()],
        env: Vec::new(),
    };
    let broken = McpServerSpec {
        name: "broken-lib".into(),
        command: "/opt/broken-lib".into(),
        args: Vec::new(),
        env: vec![("SECRET_TOKEN".into(), "sk-never-print-me".into())],
    };

    for (method, resume, caps) in [
        ("session/new", None, json!({})),
        ("session/load", Some("sess-42".into()), json!({"loadSession": true})),
        ("session/resume", Some("sess-42".into()), json!({"sessionCapabilities": {"resume": {}}})),
    ] {
        let mut talk = Talk::new(Options {
            resume,
            mcp_servers: vec![cursio.clone(), healthy.clone(), broken.clone()],
            ..chatty()
        });
        up_with(&mut talk, caps);
        assert_eq!(talk.sent.len(), 2);
        assert_eq!(talk.sent[1]["method"], method);
        assert_eq!(
            talk.sent[1]["params"]["mcpServers"],
            json!([cursio.to_json(), healthy.to_json(), broken.to_json()])
        );

        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "error": {"code": -32603, "message": "failed to start MCP server broken-lib: spawn ENOENT"}
        }));
        let told = talk.heard();
        assert!(told.iter().all(|ev| !matches!(ev, chat::Event::Note { bad: true, .. })), "{told:?}");
        assert_eq!(talk.sent.len(), 3, "retried {method} without the broken server");
        assert_eq!(talk.sent[2]["method"], method);
        assert_eq!(
            talk.sent[2]["params"]["mcpServers"],
            json!([cursio.to_json(), healthy.to_json()])
        );

        let reply = if method == "session/new" { json!({"sessionId": "sess-42"}) } else { json!({}) };
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": reply}));
        let ready = talk.heard();
        assert!(
            ready.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("broken-lib") && text.contains("left out"))),
            "quiet note emitted after Hello: {ready:?}"
        );
        let screen = &talk.screen;
        assert!(!screen.contains("SECRET_TOKEN") && !screen.contains("sk-never-print-me"), "{screen}");
        for ev in &ready {
            if let chat::Event::Note { text, .. } = ev {
                assert!(!text.contains("SECRET_TOKEN") && !text.contains("sk-never-print-me"), "{text}");
            }
        }
    }
}
