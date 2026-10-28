use super::*;

#[test]
fn servers_for_session_includes_project_and_library_mcp_servers_after_cursio_mcp_and_skips_unstartable_without_secrets() {
    let dir = crate::testkit::scratch::fresh("acp-lib-servers");
    let project = dir.join("project");
    let lib_dir = dir.join("library");
    let bin_dir = dir.join("bin");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&bin_dir).unwrap();

    let make_exec = |path: &Path| {
        crate::testkit::stage::executable(path, "#!/bin/sh\nexit 0\n");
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

    // What the folder names and the person has allowed (`folder_tools`): the list is given what it is allowed to hand over.
    let folder = discover_project_mcp(&project);

    // A Thread started with `none` gets nothing new.
    let (none_servers, none_notes) = servers_for_session(&ToolScope::none(), exe, &folder, &library, env);
    assert!(none_servers.is_empty());
    assert!(none_notes.is_empty());

    // A Thread started with tools gets `cursio mcp` first, then project `.mcp.json` and enabled Library servers;
    // the unstartable server is left out with a quiet note that never contains its `env` secrets.
    let scope = ToolScope::from_chat_tools(crate::config::ChatTools::Panes);
    let (servers, notes) = servers_for_session(&scope, exe, &folder, &library, env);
    let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["cursio", "proj-one", "linear"]);
    assert_eq!(servers[0].args, vec!["mcp"]);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("broken-srv") && notes[0].contains("left out"), "{notes:?}");
    for note in &notes {
        assert!(!note.contains("LINEAR_API_KEY"), "secret key name leaked: {note}");
        assert!(!note.contains("lin_secret_value_123"), "secret value leaked: {note}");
    }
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

#[test]
fn pi_thread_does_not_say_no_tools_when_pi_acp_refuses_mcp_servers() {
    let mut talk = Talk::new(Options {
        command: vec!["npx".into(), "-y".into(), "pi-acp".into()],
        name: Some("pi".into()),
        tools: crate::config::ChatTools::Panes,
        mcp_servers: vec![cursio_server(&["mcp"])],
        ..chatty()
    });
    up_with(&mut talk, json!({"agentInfo": {"name": "pi-acp", "title": "Pi", "version": "0.73.1"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let mut told = talk.heard();

    talk.hears(refuses_servers(2));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]));
    assert!(!talk.plain().contains("does not take tools"), "{}", talk.plain());
    told.extend(talk.heard());

    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "pi-s1"}}));
    told.extend(talk.heard());

    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(
        log.quiet_of(chat::QuietKey::Tools),
        None,
        "pi Thread footer must not say No tools when tools are on: {:?}",
        log.describe()
    );
}

#[test]
fn pi_extension_registers_cursio_tools_for_active_level_and_keeps_self_pane_refusal() {
    let Some(node) = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
        .into_iter()
        .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|o| o.status.success()))
    else {
        return;
    };

    let dir = crate::testkit::scratch::fresh("pi-ext-test");

    let ext_path = dir.join("cursio.ts");
    std::fs::write(&ext_path, crate::plugins::Which::Pi.source()).unwrap();

    // Stand-in `cursio` binary that speaks the `cursio mcp` JSON-RPC protocol for `tools/list` and `tools/call`, including
    // `Server`'s self-pane refusal when `CURSIO_PANE` matches `arguments.pane`. It is a shell script and not a node program: the
    // extension gives it 5 s for the first answer (`spawnSync` with `timeout: 5000` in `extensions/pi.ts`) and takes a later one for
    // none, and the start of a node program (a runtime that loads its modules) is the dearest part of that on a machine that is not
    // running it for seconds, while the shell starts on a few milliseconds of CPU and needs no `node` on the PATH of the program that
    // starts it.
    let fake_cursio = dir.join("fake-cursio");
    crate::testkit::stage::executable(
        &fake_cursio,
        r#"#!/bin/sh
read_only=no
all=no
for arg in "$@"; do
  case "$arg" in
    --read-only) read_only=yes ;;
    --all) all=yes ;;
  esac
done
while IFS= read -r line; do
  case "$line" in
    *'"method":"tools/list"'*)
      tools='{"name":"pane_list","description":"List panes","inputSchema":{"type":"object","properties":{}}}'
      if [ "$read_only" = no ]; then
        tools="$tools"',{"name":"pane_send","description":"Send text","inputSchema":{"type":"object","properties":{"pane":{"type":"integer"},"text":{"type":"string"}}}}'
      fi
      if [ "$all" = yes ]; then
        tools="$tools"',{"name":"screen_capture","description":"Capture screen","inputSchema":{"type":"object","properties":{}}}'
      fi
      printf '{"jsonrpc":"2.0","id":1,"result":{"tools":[%s]}}\n' "$tools"
      ;;
    *'"method":"tools/call"'*)
      name=${line#*'"params":{"name":"'}
      name=${name%%'"'*}
      case "$line" in
        *'"name":"pane_send"'*'"pane":'"${CURSIO_PANE:-none}"[,}]*)
          printf '{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"pane %s is this agent\047s own pane; it will not send keys to itself"}],"isError":true}}\n' "$CURSIO_PANE"
          ;;
        *)
          printf '{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"ok:%s"}]}}\n' "$name"
          ;;
      esac
      ;;
  esac
done
"#,
    );
    // The extension waits 5 s at most for the first answer of this program and takes a later one for none (`[]`). On macOS the
    // first run of a program that has never run is held back by the system, one program at a time over the whole Mac, and in a gate
    // (hundreds of tests that start a stand-in they have just written) that can be more than 5 s: the `read` case below, the first
    // to run it, then saw no tools (r66: `left: []`, `right: ["pane_list"]`). So it runs once here with nothing to read, and ends
    // at once, where the wait is this test's own and not the extension's.
    crate::testkit::stage::first_run(&fake_cursio);

    let runner = dir.join("run.mjs");
    std::fs::write(
        &runner,
        format!(
            r#"import ext from {:?};
const registered = new Map();
const events = [];
const pi = {{
  registerTool(tool) {{ registered.set(tool.name, tool); }},
  on(ev, fn) {{ events.push(ev); }},
}};
ext(pi);
const names = [...registered.keys()];
let selfCall = null;
let otherCall = null;
if (registered.has("pane_send")) {{
  selfCall = await registered.get("pane_send").execute("c1", {{ pane: 7, text: "echo hi" }});
  otherCall = await registered.get("pane_send").execute("c2", {{ pane: 8, text: "echo hi" }});
}}
console.log(JSON.stringify({{ names, events, selfCall, otherCall }}));
"#,
            ext_path.to_string_lossy()
        ),
    )
    .unwrap();

    let run_case = |envs: &[(&str, &str)]| -> Value {
        let mut cmd = std::process::Command::new(node);
        cmd.arg(&runner)
            .env("CURSIO_BIN", &fake_cursio)
            .env("CURSIO_PANE", "7")
            .env_remove("CURSIO_TOOLS")
            .env_remove("CURSIO_MCP_ARGS")
            .env_remove("CURSIO_CONFIG")
            .env_remove("WARP_CLI_AGENT_PROTOCOL_VERSION");
        for (k, v) in envs {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };

    // 1. Thread with `none` registers nothing.
    let none_out = run_case(&[("CURSIO_TOOLS", "none")]);
    assert_eq!(none_out["names"], json!([]));

    // 2. Thread with `read` registers only read tools.
    let read_out = run_case(&[("CURSIO_TOOLS", "read"), ("CURSIO_MCP_ARGS", "mcp --read-only")]);
    assert_eq!(read_out["names"], json!(["pane_list"]));

    // 3. Thread with `panes` registers pane tools and preserves self-pane refusal on `CURSIO_PANE`.
    let panes_out = run_case(&[("CURSIO_TOOLS", "panes"), ("CURSIO_MCP_ARGS", "mcp")]);
    assert_eq!(panes_out["names"], json!(["pane_list", "pane_send"]));
    assert_eq!(panes_out["selfCall"]["isError"], json!(true));
    assert!(
        panes_out["selfCall"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("own pane"),
        "{panes_out}"
    );
    assert_eq!(panes_out["otherCall"]["content"][0]["text"], json!("ok:pane_send"));

    // 4. Terminal pane (`WARP_CLI_AGENT_PROTOCOL_VERSION=1`) reads `CURSIO_CONFIG` and registers both tools and status hooks.
    let cfg_all = dir.join("config-all.toml");
    std::fs::write(&cfg_all, "chat_tools = \"all\"\n").unwrap();
    let term_all = run_case(&[
        ("WARP_CLI_AGENT_PROTOCOL_VERSION", "1"),
        ("CURSIO_CONFIG", cfg_all.to_str().unwrap()),
    ]);
    assert_eq!(term_all["names"], json!(["pane_list", "pane_send", "screen_capture"]));
    assert!(term_all["events"].as_array().unwrap().iter().any(|e| e == "session_start"));

    let cfg_none = dir.join("config-none.toml");
    std::fs::write(&cfg_none, "chat_tools = \"none\"\n").unwrap();
    let term_none = run_case(&[
        ("WARP_CLI_AGENT_PROTOCOL_VERSION", "1"),
        ("CURSIO_CONFIG", cfg_none.to_str().unwrap()),
    ]);
    assert_eq!(term_none["names"], json!([]));
}
