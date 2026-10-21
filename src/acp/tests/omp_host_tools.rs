use super::*;

/// Stages an executable script in a hidden file, syncs and closes it, and renames it into place so
/// concurrent `fork`+`exec` in the test process cannot see an open write descriptor (`ETXTBSY`).
fn write_stand_in(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::io::Write;
    let stage = dir.join(format!(".{name}.stage"));
    let path = dir.join(name);
    let mut file = std::fs::File::create(&stage).unwrap();
    file.write_all(body.as_bytes()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    file.sync_all().unwrap();
    drop(file);
    std::fs::rename(&stage, &path).unwrap();
    path
}

#[test]
fn three_omp_rpc_agent_start_host_tool_calls_in_one_turn_complete_without_hanging() {
    let dir = std::env::temp_dir().join(format!(
        "cursio-omp-three-starts-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let started_log = dir.join("started.log");
    let fake_cursio = write_stand_in(
        &dir,
        "fake-cursio.sh",
        &format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"agent\" ] && [ \"$2\" = \"start\" ]; then\n\
               name=\"\"\n\
               while [ $# -gt 0 ]; do\n\
                 if [ \"$1\" = \"--name\" ]; then\n\
                   shift\n\
                   name=\"$1\"\n\
                 fi\n\
                 shift\n\
               done\n\
               printf '%s\\n' \"$name\" >> \"{}\"\n\
               count=$(wc -l < \"{}\" | tr -d ' ')\n\
               printf '%s\\n' \"$((100 + count))\"\n\
               exit 0\n\
             fi\n\
             printf '{{\"ok\":true}}\\n'\n",
            started_log.display(),
            started_log.display(),
        ),
    );

    // Stand-in `omp --mode rpc` that executes three sequential `write` calls to `xd://agent_start`
    // in one assistant turn, waiting for each `host_tool_result` on stdin before starting the next.
    let fake_omp_py = dir.join("fake_omp_rpc.py");
    std::fs::write(
        &fake_omp_py,
        r#"import json, sys

def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()

def read_until_host_tool_result(expected_id):
    while True:
        line = sys.stdin.readline()
        if not line:
            sys.exit(1)
        msg = json.loads(line)
        if msg.get("type") == "host_tool_result" and msg.get("id") == expected_id:
            return msg

while True:
    line = sys.stdin.readline()
    if not line:
        break
    msg = json.loads(line)
    t = msg.get("type")
    req_id = msg.get("id")
    if t in ("set_subagent_subscription", "get_available_models", "get_available_thinking_levels", "get_available_commands", "set_host_tools", "set_ask_dialog"):
        send({"id": req_id, "type": "response", "command": t, "success": True, "data": {}})
    elif t == "get_state":
        send({"id": req_id, "type": "response", "command": "get_state", "success": True, "data": {"sessionId": "s-omp-mgr", "isStreaming": False}})
    elif t == "get_session_stats":
        send({"id": req_id, "type": "response", "command": "get_session_stats", "success": True, "data": {"tokens": {"input": 10, "output": 10, "total": 20}, "cost": 0.01}})
    elif t == "prompt":
        send({"id": req_id, "type": "response", "command": "prompt", "success": True})
        send({"type": "agent_start"})
        send({"type": "turn_start"})
        for idx, name in enumerate(["omp-1", "omp-2", "omp-3"], start=1):
            call_id = f"call_{idx}"
            ht_id = f"ht_{idx}"
            path = "xd://agent_start"
            content = json.dumps({"command": "omp", "name": name, "cwd": "/tmp"})
            send({
                "type": "tool_execution_start",
                "toolCallId": call_id,
                "toolName": "write",
                "args": {"path": path, "content": content},
            })
            send({
                "type": "host_tool_call",
                "id": ht_id,
                "toolCallId": call_id,
                "toolName": "agent_start",
                "arguments": {"command": "omp", "name": name, "cwd": "/tmp"},
            })
            res = read_until_host_tool_result(ht_id)
            send({
                "type": "tool_execution_end",
                "toolCallId": call_id,
                "toolName": "write",
                "result": res.get("result", {}),
                "isError": bool(res.get("isError", False)),
            })
        send({
            "type": "message_end",
            "message": {
                "role": "assistant",
                "stopReason": "stop",
                "content": [{"type": "text", "text": "Started omp-1, omp-2, omp-3."}],
            },
        })
        send({"type": "agent_end", "messages": [{"role": "assistant", "stopReason": "stop"}]})
"#,
    )
    .unwrap();

    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let cmd = vec![
        "python3".to_string(),
        "-u".to_string(),
        fake_omp_py.to_string_lossy().into_owned(),
    ];
    let agent = cli::start_agent_mode(&cmd, &dir, &tx, &backlog, true).expect("start stand-in omp --mode rpc");

    let mut opts = options(false);
    opts.omp_rpc = true;
    opts.chat = true;
    opts.mcp_servers = vec![McpServerSpec {
        name: "cursio".to_string(),
        command: fake_cursio.to_string_lossy().into_owned(),
        args: vec!["mcp".to_string(), "--tools".to_string(), "all".to_string()],
        env: vec![("CURSIO_PANE".to_string(), "1".to_string())],
    }];
    let started = Instant::now();
    let mut engine = Engine::new(opts);
    for out in engine.on(Ev::Start, started.elapsed()) {
        if let Out::Agent(line) = out {
            let _ = agent.to.send(line);
        }
    }

    // Under a load of >100 (two concurrent gate runs), spawning `python3` and three `sh` child
    // processes in sequence can take over 2 s of wall time; the loop exits as soon as `Done`
    // arrives (~60 ms on a quiet machine).
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut sent_prompt = false;
    let mut turn_finished = false;
    while Instant::now() < deadline && !turn_finished {
        let wait = deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(50));
        match rx.recv_timeout(wait) {
            Ok(ev) => {
                for out in engine.on(ev, started.elapsed()) {
                    match out {
                        Out::Agent(line) => {
                            let _ = agent.to.send(line);
                        }
                        Out::Chat(chat::Event::Hello { ready: true, .. }) if !sent_prompt => {
                            sent_prompt = true;
                            for pout in engine.on(
                                Ev::Said("запусти три агента на омп".to_string()),
                                started.elapsed(),
                            ) {
                                if let Out::Agent(line) = pout {
                                    let _ = agent.to.send(line);
                                }
                            }
                        }
                        Out::Chat(chat::Event::Done { .. }) => {
                            turn_finished = true;
                        }
                        _ => {}
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);

    let launched: Vec<String> = std::fs::read_to_string(&started_log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        launched,
        vec!["omp-1".to_string(), "omp-2".to_string(), "omp-3".to_string()],
        "all three xd://agent_start calls in one turn must receive their host_tool_result and launch in order"
    );
    assert!(turn_finished, "the Manager turn must finish instead of hanging on the first host_tool_call");
}

#[test]
fn parallel_and_cancelled_host_tool_calls_do_not_wedge_the_rpc_stream() {
    let dir = std::env::temp_dir().join(format!(
        "cursio-omp-parallel-cancel-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let started_log = dir.join("started.log");
    let fake_cursio = write_stand_in(
        &dir,
        "fake-cursio.sh",
        &format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"agent\" ] && [ \"$2\" = \"start\" ]; then\n\
               name=\"\"\n\
               while [ $# -gt 0 ]; do\n\
                 if [ \"$1\" = \"--name\" ]; then\n\
                   shift\n\
                   name=\"$1\"\n\
                 fi\n\
                 shift\n\
               done\n\
               printf '%s\\n' \"$name\" >> \"{}\"\n\
               if [ \"$name\" = \"slow-1\" ]; then\n\
                 i=0\n\
                 while [ $i -lt 200 ]; do\n\
                   if grep -q '^fast-2$' \"{}\" 2>/dev/null && grep -q '^fast-3$' \"{}\" 2>/dev/null; then\n\
                     printf '201\\n'\n\
                     exit 0\n\
                   fi\n\
                   sleep 0.05\n\
                   i=$((i + 1))\n\
                 done\n\
                 echo 'slow-1 wedged fast-2 and fast-3' >&2\n\
                 exit 1\n\
               fi\n\
               if [ \"$name\" = \"hang-forever\" ]; then\n\
                 sleep 30\n\
                 exit 0\n\
               fi\n\
               printf '202\\n'\n\
               exit 0\n\
             fi\n\
             printf '{{\"ok\":true}}\\n'\n",
            started_log.display(),
            started_log.display(),
            started_log.display(),
        ),
    );

    let fake_omp_py = dir.join("fake_omp_parallel.py");
    std::fs::write(
        &fake_omp_py,
        r#"import json, sys

def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()

while True:
    line = sys.stdin.readline()
    if not line:
        break
    msg = json.loads(line)
    t = msg.get("type")
    req_id = msg.get("id")
    if t in ("set_subagent_subscription", "get_available_models", "get_available_thinking_levels", "get_available_commands", "set_host_tools", "set_ask_dialog"):
        send({"id": req_id, "type": "response", "command": t, "success": True, "data": {}})
    elif t == "get_state":
        send({"id": req_id, "type": "response", "command": "get_state", "success": True, "data": {"sessionId": "s-omp-par", "isStreaming": False}})
    elif t == "get_session_stats":
        send({"id": req_id, "type": "response", "command": "get_session_stats", "success": True, "data": {"tokens": {"input": 10, "output": 10, "total": 20}, "cost": 0.01}})
    elif t == "prompt":
        text = msg.get("message", "")
        send({"id": req_id, "type": "response", "command": "prompt", "success": True})
        send({"type": "agent_start"})
        send({"type": "turn_start"})
        if "parallel" in text:
            # Emit all three host_tool_call frames back-to-back before reading any result.
            for idx, name in enumerate(["slow-1", "fast-2", "fast-3"], start=1):
                send({
                    "type": "host_tool_call",
                    "id": f"ht_p{idx}",
                    "toolCallId": f"call_p{idx}",
                    "toolName": "agent_start",
                    "arguments": {"command": "omp", "name": name, "cwd": "/tmp"},
                })
            got = {}
            while len(got) < 3:
                rline = sys.stdin.readline()
                if not rline:
                    sys.exit(1)
                rmsg = json.loads(rline)
                if rmsg.get("type") == "host_tool_result":
                    got[rmsg.get("id")] = rmsg
            any_err = any(bool(v.get("isError")) for v in got.values())
            send({
                "type": "agent_end",
                "messages": [{
                    "role": "assistant",
                    "stopReason": "error" if any_err else "stop",
                    "errorMessage": "parallel tool failed" if any_err else None,
                }],
            })
        elif "cancel" in text:
            send({
                "type": "host_tool_call",
                "id": "ht_cancel",
                "toolCallId": "call_cancel",
                "toolName": "agent_start",
                "arguments": {"command": "omp", "name": "hang-forever", "cwd": "/tmp"},
            })
            while True:
                rline = sys.stdin.readline()
                if not rline:
                    sys.exit(1)
                rmsg = json.loads(rline)
                if rmsg.get("type") == "abort":
                    send({"id": rmsg.get("id"), "type": "response", "command": "abort", "success": True})
                    send({"type": "host_tool_cancel", "id": "hc_1", "targetId": "ht_cancel"})
                    send({"type": "agent_end", "messages": [{"role": "assistant", "stopReason": "aborted"}]})
                    break
"#,
    )
    .unwrap();

    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let cmd = vec![
        "python3".to_string(),
        "-u".to_string(),
        fake_omp_py.to_string_lossy().into_owned(),
    ];
    let agent = cli::start_agent_mode(&cmd, &dir, &tx, &backlog, true).expect("start stand-in omp --mode rpc");

    let mut opts = options(false);
    opts.omp_rpc = true;
    opts.chat = true;
    opts.mcp_servers = vec![McpServerSpec {
        name: "cursio".to_string(),
        command: fake_cursio.to_string_lossy().into_owned(),
        args: vec!["mcp".to_string(), "--tools".to_string(), "all".to_string()],
        env: vec![("CURSIO_PANE".to_string(), "1".to_string())],
    }];
    let started = Instant::now();
    let mut engine = Engine::new(opts);
    for out in engine.on(Ev::Start, started.elapsed()) {
        if let Out::Agent(line) = out {
            let _ = agent.to.send(line);
        }
    }

    // 1. Run parallel host_tool_calls where slow-1 only succeeds if fast-2 and fast-3 run concurrently.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut sent_parallel = false;
    let mut parallel_how = None;
    while Instant::now() < deadline && parallel_how.is_none() {
        let wait = deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(50));
        match rx.recv_timeout(wait) {
            Ok(ev) => {
                for out in engine.on(ev, started.elapsed()) {
                    match out {
                        Out::Agent(line) => {
                            let _ = agent.to.send(line);
                        }
                        Out::Chat(chat::Event::Hello { ready: true, .. }) if !sent_parallel => {
                            sent_parallel = true;
                            for pout in engine.on(Ev::Said("run parallel".to_string()), started.elapsed()) {
                                if let Out::Agent(line) = pout {
                                    let _ = agent.to.send(line);
                                }
                            }
                        }
                        Out::Chat(chat::Event::Done { how, .. }) => {
                            parallel_how = Some(how);
                        }
                        _ => {}
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert_eq!(
        parallel_how,
        Some(chat::How::Fine),
        "parallel host_tool_calls must execute concurrently without slow-1 wedging fast-2 and fast-3"
    );

    // 2. Start a blocking host_tool_call ("hang-forever") and cancel the turn; abort must not block on bridge mutex.
    for pout in engine.on(Ev::Said("run cancel".to_string()), started.elapsed()) {
        if let Out::Agent(line) = pout {
            let _ = agent.to.send(line);
        }
    }
    let cancel_deadline = Instant::now() + Duration::from_secs(30);
    let mut sent_cancel = false;
    let mut cancel_done = false;
    while Instant::now() < cancel_deadline && !cancel_done {
        if !sent_cancel
            && std::fs::read_to_string(&started_log)
                .unwrap_or_default()
                .lines()
                .any(|l| l == "hang-forever")
        {
            sent_cancel = true;
            for cout in engine.on(Ev::Key(Key::Ctrl('c')), started.elapsed()) {
                if let Out::Agent(line) = cout {
                    let _ = agent.to.send(line);
                }
            }
        }
        let wait = cancel_deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(30));
        match rx.recv_timeout(wait) {
            Ok(ev) => {
                for out in engine.on(ev, started.elapsed()) {
                    match out {
                        Out::Agent(line) => {
                            let _ = agent.to.send(line);
                        }
                        Out::Chat(chat::Event::Done { .. }) if sent_cancel => {
                            cancel_done = true;
                        }
                        _ => {}
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(sent_cancel, "hang-forever host tool call should have started");
    assert!(cancel_done, "cancelling a turn while a host_tool_call is running must not wedge on the bridge mutex");
}

