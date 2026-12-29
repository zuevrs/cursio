//! The extensions that Cursio puts in the folders of pi and OpenCode stay there when the app is taken away without `cursio hooks uninstall`, and a pi or an OpenCode that was started in a shell, a
//! tmux or a terminal that kept the environment of a pane still has `CURSIO_BIN` naming the program that is not there any more. Both extensions are run under node as the agents run them, with
//! that environment: where the program is gone they take no hook, register no tool and write nothing to the terminal, and where it is there, or is named by no whole path, they are what they were.
//! Where there is no node here the tests say `SKIPPED` and end, as the other tests that run a file of JavaScript do.

#[cfg(unix)]
mod under_node {
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    fn node() -> Option<&'static str> {
        let found = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
            .into_iter()
            .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|done| done.status.success()));
        if found.is_none() {
            eprintln!("SKIPPED: no node here to run the extensions with");
        }
        found
    }

    /// Runs `runner` with the environment of a pane of Cursio whose program is `program` (none: the variable is not there); what the runner ends on is one line of JSON.
    fn run(node: &str, runner: &Path, program: Option<&str>, extra: &[(&str, &str)]) -> Value {
        let mut cmd = std::process::Command::new(node);
        cmd.arg(runner);
        for gone in ["CURSIO_BIN", "CURSIO_TOOLS", "CURSIO_CHAT", "CURSIO_MCP_ARGS", "CURSIO_CONFIG", "CURSIO_PANE", "XDG_CONFIG_HOME", "APPDATA", "PI_CODING_AGENT_DIR", "RUN_REGISTER"] {
            cmd.env_remove(gone);
        }
        // The home of the run is the folder of the test, so that nothing of a person's is read.
        cmd.env("HOME", runner.parent().unwrap());
        cmd.env("WARP_CLI_AGENT_PROTOCOL_VERSION", "1");
        if let Some(program) = program {
            cmd.env("CURSIO_BIN", program);
        }
        for (key, value) in extra {
            cmd.env(key, value);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let said = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str(said.trim()).unwrap_or_else(|error| panic!("the runner did not end on a line of JSON ({error}): {said}"))
    }

    /// The folder of the test with a program that is there (a file, never run) and the name of one that is not.
    fn programs(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir = crate::testkit::scratch::fresh(name);
        let there = dir.join("cursio");
        std::fs::write(&there, b"#!/bin/sh\nexit 0\n").unwrap();
        let gone = dir.join("taken-away").join("cursio");
        (dir, there, gone)
    }

    /// The runner of pi's extension: the extension is given what pi gives it (a place to take hooks and tools), the session starts, and what the terminal was told is read back.
    fn pi_runner(dir: &Path) -> PathBuf {
        let extension = dir.join("cursio.ts");
        std::fs::write(&extension, crate::plugins::Which::Pi.source()).unwrap();
        let runner = dir.join("run-pi.mjs");
        std::fs::write(
            &runner,
            format!(
                r#"import ext from {extension:?};
Object.defineProperty(process, "platform", {{ value: "win32" }});
const handlers = new Map();
const tools = [];
// Tools are offered to take only where the run says so: asking for them is a program started, which only the case of a program that is gone does.
const host = {{ on(name, fn) {{ handlers.set(name, fn); }} }};
if (process.env.RUN_REGISTER) host.registerTool = (tool) => {{ tools.push(tool.name); }};
ext(host);
const said = [];
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {{ said.push(String(chunk)); return true; }};
const start = handlers.get("session_start");
if (start) start({{}}, {{ sessionManager: {{ getSessionId: () => "s1" }} }});
process.stdout.write = write;
console.log(JSON.stringify({{ events: [...handlers.keys()], tools, said }}));
"#,
                extension = extension.to_string_lossy()
            ),
        )
        .unwrap();
        runner
    }

    /// The runner of OpenCode's plugin, which has the two forms of OpenCode 1 and 2 in one file: both are called with a host of the test's own, a tool that ran is told, and what was written is read back.
    fn opencode_runner(dir: &Path) -> PathBuf {
        let plugin = dir.join("cursio.mjs");
        std::fs::write(&plugin, crate::plugins::Which::OpenCode.source()).unwrap();
        let runner = dir.join("run-opencode.mjs");
        std::fs::write(
            &runner,
            format!(
                r#"import plugin from {plugin:?};
Object.defineProperty(process, "platform", {{ value: "win32" }});
const said = [];
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {{ said.push(String(chunk)); return true; }};
const hooks = await plugin.server({{ client: {{}}, directory: "/work/proj" }});
if (hooks["tool.execute.after"]) await hooks["tool.execute.after"]({{ tool: "bash", sessionID: "s1" }});
let registered = 0;
const hook = () => {{ registered += 1; return {{ dispose() {{}} }}; }};
const context = {{ location: {{ directory: "/work/proj" }}, session: {{ hook }}, tool: {{ hook }}, event: {{ subscribe: async function* () {{}} }} }};
const back = await plugin.setup(context);
process.stdout.write = write;
console.log(JSON.stringify({{ hooks: Object.keys(hooks).sort(), registered, setup: typeof back, said }}));
"#,
                plugin = plugin.to_string_lossy()
            ),
        )
        .unwrap();
        runner
    }

    fn told(said: &Value) -> usize {
        said["said"].as_array().unwrap().iter().filter(|line| line.as_str().unwrap().contains("warp://cli-agent")).count()
    }

    #[test]
    fn pi_takes_no_hook_registers_no_tool_and_says_nothing_where_the_program_of_its_pane_is_gone() {
        let Some(node) = node() else { return };
        let (dir, there, gone) = programs("pi-program-gone");
        let runner = pi_runner(&dir);
        let (there, gone) = (there.to_str().unwrap(), gone.to_str().unwrap());

        // Where the program is there pi is what it was: the hooks are taken and the start of the session is told.
        let kept = run(node, &runner, Some(there), &[]);
        assert!(kept["events"].as_array().unwrap().iter().any(|event| event == "before_agent_start"), "{kept}");
        assert_eq!(told(&kept), 1, "{kept}");
        // A name that is no whole path is not judged: the shell may find it where the extension cannot say.
        let named = run(node, &runner, Some("cursio"), &[]);
        assert_eq!(named["events"], kept["events"], "{named}");
        assert_eq!(told(&named), 1, "{named}");
        // No program named at all is what it was too.
        let unnamed = run(node, &runner, None, &[]);
        assert_eq!(told(&unnamed), 1, "{unnamed}");

        // Where the program is gone nothing is taken, registered or said, in a pane and in a Thread (which has its tools by CURSIO_TOOLS, and is offered to register them).
        for extra in [&[][..], &[("CURSIO_TOOLS", "panes"), ("RUN_REGISTER", "1")][..]] {
            let lost = run(node, &runner, Some(gone), extra);
            assert_eq!(lost["events"], json!([]), "{extra:?}: {lost}");
            assert_eq!(lost["tools"], json!([]), "{extra:?}: {lost}");
            assert_eq!(lost["said"], json!([]), "{extra:?}: {lost}");
        }
    }

    #[test]
    fn opencode_gives_no_hook_and_says_nothing_where_the_program_of_its_pane_is_gone_in_either_of_its_forms() {
        let Some(node) = node() else { return };
        let (dir, there, gone) = programs("opencode-program-gone");
        let runner = opencode_runner(&dir);
        let (there, gone) = (there.to_str().unwrap(), gone.to_str().unwrap());

        let hooks = json!(["chat.message", "event", "tool.execute.after", "tool.execute.before"]);
        for program in [Some(there), Some("cursio"), None] {
            let kept = run(node, &runner, program, &[]);
            assert_eq!(kept["hooks"], hooks, "{program:?}: {kept}");
            assert_eq!(kept["registered"], 3, "{program:?}: the hooks of the second form: {kept}");
            assert_eq!(told(&kept), 1, "{program:?}: the tool that ran is told: {kept}");
        }

        let lost = run(node, &runner, Some(gone), &[]);
        assert_eq!(lost["hooks"], json!([]), "{lost}");
        assert_eq!(lost["registered"], 0, "{lost}");
        assert_eq!(lost["setup"], "undefined", "{lost}");
        assert_eq!(lost["said"], json!([]), "{lost}");
    }
}
