//! The Python and the Node SDKs (`extensions/cursio_plugin.py` and `.mjs`) against the Rust one, by what each writes on the wire. The Rust SDK is
//! compiled into this test and answers a recorded conversation with a host (`plugin_sdk_scripts/transcript.jsonl`: every line that the host says in a
//! whole session, each call of the SDK among them answered); the Python and the Node probe (`plugin_sdk_scripts/probe.py` and `probe.mjs`, the same plugin
//! written once in each language) are run as real programs on the same lines and must write the same frames, one by one. What a script does on purpose
//! differently (a fault in a callback is answered and the program goes on, where the Rust one ends; a `print` goes to stderr) has tests of its own.
//! A computer without Python 3.8 or Node 18 says `SKIPPED` and passes.

use super::plugin_sdk_tests::sdk;
use crate::plugin_scaffold::{Language, scaffold_plugin_in};
use crate::testkit::scratch::Scratch;
use crate::testkit::script_interpreters::has_interpreter;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TRANSCRIPT: &str = include_str!("../../src/plugin_sdk_scripts/transcript.jsonl");
const PROBE_PY: &str = include_str!("../../src/plugin_sdk_scripts/probe.py");
const PROBE_MJS: &str = include_str!("../../src/plugin_sdk_scripts/probe.mjs");

const SDK_PY: &str = include_str!("../../extensions/cursio_plugin.py");
const SDK_MJS: &str = include_str!("../../extensions/cursio_plugin.mjs");

/// The eighteen requests of the protocol that a plugin makes of the host, and the seven events that the host sends it.
const REQUESTS: [&str; 18] = [
    "host.info", "panes.list", "panes.focused", "panes.read", "panes.send", "panes.keys", "panes.spawn", "panes.close", "agents.start", "agents.prompt",
    "agents.wait", "agents.answer", "agents.roster", "agents.explain", "kv.get", "kv.set", "kv.delete", "settings.get",
];
const EVENTS: [&str; 7] = ["pane_started", "pane_exited", "agent_state", "subagent_wake", "command_started", "command_finished", "cwd_changed"];
/// What a plugin also says to the host: a line of its log, and what it does to the window.
const TO_THE_WINDOW: [&str; 7] = ["log", "ui.toast", "ui.rail.set", "ui.rail.clear", "ui.panel.set", "ui.open", "ui.compose.insert"];
/// The method that `call_raw` is given in the probes: one that the SDK has no call for, which the transcript's host answers all the same.
const LATER: &str = "later.call";

// ---- The probe in Rust: the oracle ----------------------------------------------------------------------------------------------------------

fn document(title: &str) -> sdk::Doc {
    use sdk::{Node, Tone};
    sdk::Doc::new(Node::col([
        Node::card(title, [Node::text("one"), Node::badge("ok", Tone::Good), Node::progress(1.5, "p")]),
        Node::section("", [Node::kv([("k", "v")]), Node::rule(Some("r")), Node::spacer(true)]),
        Node::list([Node::item("a", "A").detail("d").value("1").checked(true), Node::item("b", "B")]).selected("a"),
        Node::tabs("t1", [("t1", "One"), ("t2", "Two")]),
        Node::input("in", "typed", "hint"),
        Node::row([Node::button("Go", "go").tone(Tone::Accent), Node::button("Off", "off").disabled(true)]),
        Node::table(["A", "B"]).align(1, "end").text_row(["1", "2"]),
        Node::select("sel", "x", [("x", "X"), ("y", "Y")]),
        Node::switch("sw", "Switch", true, "flip"),
        Node::code("rs", "fn main() {}"),
        Node::diff("+a\n-b"),
        Node::md("**bold**"),
        Node::spinner("wait"),
        Node::status([Node::text("s")]),
    ]))
    .id("main_panel")
    .mode("screen")
}

/// What an event is written down with: its kind, `ts`, and its fields in the order of the probes' `EVENT_FIELDS`, `-` for one that it has not.
fn written_down(event: &sdk::Event) -> String {
    fn shown<T: std::fmt::Display>(value: &Option<T>) -> String {
        value.as_ref().map_or_else(|| "-".to_string(), ToString::to_string)
    }
    match event {
        sdk::Event::PaneStarted { pane, ts, name, cwd, process, parent } => format!("pane_started:{ts}:{pane}:{}:{}:{process}:{}", shown(name), shown(cwd), shown(parent)),
        sdk::Event::PaneExited { pane, ts, code } => format!("pane_exited:{ts}:{pane}:{code}"),
        sdk::Event::AgentState { pane, ts, state, agent, message, task, activity } => {
            format!("agent_state:{ts}:{pane}:{state}:{}:{}:{}:{}", shown(agent), shown(message), shown(task), shown(activity))
        }
        sdk::Event::SubagentWake { pane, child, ts, wake_kind, summary } => format!("subagent_wake:{ts}:{pane}:{child}:{wake_kind}:{summary}"),
        sdk::Event::CommandStarted { pane, ts } => format!("command_started:{ts}:{pane}"),
        sdk::Event::CommandFinished { pane, ts, exit, duration_ms } => format!("command_finished:{ts}:{pane}:{}:{}", shown(exit), shown(duration_ms)),
        sdk::Event::CwdChanged { pane, ts, cwd } => format!("cwd_changed:{ts}:{pane}:{cwd}"),
    }
}

fn every_call(ctx: &mut sdk::Ctx, pane: u32) -> Result<(), sdk::Error> {
    use sdk::{RailChip, Tone};
    ctx.host_info()?;
    ctx.panes_list()?;
    ctx.panes_focused()?;
    ctx.panes_read(pane, Some(20))?;
    ctx.panes_send(pane, "ls", true)?;
    ctx.panes_keys(pane, &["Enter".to_string()])?;
    ctx.panes_spawn(sdk::SpawnOpts { name: Some("w".into()), cwd: Some("/tmp".into()), command: Some("sh".into()), parent: Some(pane), idem: Some("k".into()) })?;
    ctx.panes_close(9, true)?;
    ctx.agents_start(sdk::AgentStartOpts {
        name: Some("a".into()),
        cwd: Some("/tmp".into()),
        command: Some("sh -c x".into()),
        prompt: Some("go".into()),
        parent: Some(pane),
        idem: Some("j".into()),
    })?;
    ctx.agents_prompt(10, "more")?;
    ctx.agents_wait(sdk::AgentWaitOpts { panes: vec![10], states: vec!["done".into()], any: true, timeout_ms: Some(500) })?;
    ctx.agents_answer(10, Some(2), Some("Yes"))?;
    ctx.agents_deny(10)?;
    ctx.agents_roster()?;
    ctx.agents_explain(Some(10))?;
    ctx.kv_get("k")?;
    ctx.kv_get_str("k")?;
    ctx.kv_get_i64("n")?;
    ctx.kv_set("k", json!({"a": [1, 2]}))?;
    ctx.kv_delete("k")?;
    ctx.settings_get()?;
    ctx.settings()?;
    ctx.log("info", "m")?;
    ctx.info("i")?;
    ctx.warn("w")?;
    ctx.error("e")?;
    ctx.ui_toast(Tone::Good, "t", Some("s"))?;
    ctx.toast(Tone::Warn, "t2", None)?;
    ctx.ui_rail_set(RailChip::new("agents", "1").tone(Tone::Accent).command("status"))?;
    ctx.rail_set(RailChip::new("x", "2"))?;
    ctx.ui_rail_clear("agents")?;
    ctx.rail_clear("x")?;
    ctx.ui_panel_set("main", Some("T"), document("Doc"))?;
    ctx.panel_set("main", None, sdk::Doc::new(sdk::Node::text("bare")))?;
    ctx.ui_open("https://example.com")?;
    ctx.open("/tmp/f")?;
    ctx.ui_compose_insert(pane, "hey")?;
    ctx.compose_insert(pane, "yo")?;
    ctx.call_raw(LATER, json!({"x": 1}))?;
    if let Err(error) = ctx.call_raw("panes.send", json!({"pane": 1, "text": "x", "enter": false})) {
        ctx.log("info", &format!("caught {} {}", error.code, error.message))?;
    }
    Ok(())
}

#[derive(Default)]
struct RustProbe {
    seen: Vec<String>,
}

impl sdk::Plugin for RustProbe {
    fn init(&mut self, _ctx: &mut sdk::Ctx, init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
        let label = init.setting_str("greeting").unwrap_or("none");
        let count = init.setting_f64("n").unwrap_or_default();
        let flag = init.setting_bool("on").unwrap_or_default();
        Ok(sdk::InitReply::new()
            .with_events(EVENTS)
            .with_rail_chip(sdk::RailChip::new("agents", format!("{label} {count} {}", if flag { "on" } else { "off" })).tone(sdk::Tone::Good).command("status"))
            .with_command(sdk::CommandSpec::new("all", "All").keywords(["a", "b"]).description("d"))
            .with_panel(sdk::PanelSpec::new("main", "Main")))
    }

    fn command(&mut self, ctx: &mut sdk::Ctx, id: &str, pane: Option<u32>) -> Result<(), sdk::Error> {
        match id {
            "all" => every_call(ctx, pane.ok_or_else(|| sdk::Error::bad_params("the command `all` is run on a pane"))?),
            "report" => ctx.toast(sdk::Tone::Info, "events", Some(self.seen.join(",").as_str())),
            other => Err(sdk::Error::unknown_method(format!("unknown command `{other}`"))),
        }
    }

    fn event(&mut self, _ctx: &mut sdk::Ctx, event: sdk::Event) {
        self.seen.push(written_down(&event));
    }

    fn open(&mut self, _ctx: &mut sdk::Ctx, call: sdk::OpenCall) -> Result<sdk::Doc, sdk::Error> {
        let pane = call.pane.map_or_else(|| "None".to_string(), |pane| pane.to_string());
        Ok(document(&format!("open {} {} {pane}", call.id, call.path)))
    }

    fn tool(&mut self, _ctx: &mut sdk::Ctx, name: &str, args: Value) -> Result<sdk::ToolResult, sdk::Error> {
        if name != "echo" {
            return Err(sdk::Error::refused(format!("no tool called {name}")));
        }
        let sorted: std::collections::BTreeMap<String, Value> = args.as_object().cloned().unwrap_or_default().into_iter().collect();
        Ok(sdk::ToolResult::text(format!("echo:{}", serde_json::to_string(&sorted).expect("a map is JSON"))))
    }

    fn cli(&mut self, _ctx: &mut sdk::Ctx, _name: &str, args: Vec<String>) -> Result<sdk::CliResult, sdk::Error> {
        Ok(sdk::CliResult::ok(format!("hi {}", args.join(" "))))
    }
}

/// A plugin that gives the SDK nothing but `init`: every other callback is the SDK's own default.
struct Bare;

impl sdk::Plugin for Bare {
    fn init(&mut self, _ctx: &mut sdk::Ctx, _init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
        Ok(sdk::InitReply::new())
    }
}

/// The frames that the Rust SDK writes when it is given `input` as the host's side of a session.
fn written_by_rust(plugin: impl sdk::Plugin, input: &str) -> Vec<Value> {
    let mut reader = input.as_bytes();
    let mut written: Vec<u8> = Vec::new();
    sdk::serve(plugin, &mut reader, &mut written).expect("the Rust SDK serves the session to its end");
    frames_of(&String::from_utf8(written).expect("the frames are text"))
}

fn oracle() -> Vec<Value> {
    written_by_rust(RustProbe::default(), TRANSCRIPT)
}

// ---- Running the same plugin in Python and in Node ------------------------------------------------------------------------------------------

/// `1.0` and `1` are the same number to a person who reads the frame and to the host, and the languages print a whole float differently: every whole
/// number is made an integer before two frames are compared.
fn plain_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() && float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(plain_numbers).collect()),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(key, value)| (key, plain_numbers(value))).collect()),
        other => other,
    }
}

fn frames_of(text: &str) -> Vec<Value> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| plain_numbers(serde_json::from_str(line).unwrap_or_else(|why| panic!("a line of the wire is not JSON ({why}): {line:?}"))))
        .collect()
}

struct Ended {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Runs `argv` in `dir` with `input` on its stdin (closed after it), and takes what it wrote and how it ended; one that is still there after a minute is killed.
fn run_program(argv: &[String], dir: &Path, input: &str) -> Ended {
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|why| panic!("the program `{}` did not start: {why}", argv[0]));
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let said = input.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(said.as_bytes());
    });
    let out = drain(child.stdout.take().expect("stdout is piped"));
    let err = drain(child.stderr.take().expect("stderr is piped"));
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    let code = loop {
        match child.try_wait().expect("the program can be waited for") {
            Some(status) => break status.code(),
            None if Instant::now() > by => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the program did not end within a minute of its input");
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let _ = writer.join();
    Ended { code, stdout: out.join().expect("stdout was read"), stderr: err.join().expect("stderr was read") }
}

fn run_argv(dir: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join("plugin.toml")).expect("the manifest is there");
    let manifest: toml::Table = text.parse().expect("the manifest is TOML");
    manifest["run"].as_array().expect("`run` is a list").iter().map(|word| word.as_str().expect("a word of `run`").to_string()).collect()
}

/// What the program of `language` writes when the host says `input`: the plugin that `plugin new` makes with its main file replaced by `source`, or as it is
/// made when there is none, started by the line that its manifest gives. `None` when this computer cannot run that language.
fn replay(language: Language, source: Option<&str>, input: &str) -> Option<Ended> {
    if !has_interpreter(language) {
        return None;
    }
    let root = Scratch::new("sdk-scripts");
    root.create();
    let dir = scaffold_plugin_in(&root.join("plugins"), "probe", None, language).expect("the template is written");
    if let Some(source) = source {
        std::fs::write(dir.join(language.main_file()), source).expect("the program is put where the starter was");
    }
    Some(run_program(&run_argv(&dir), &dir, input))
}

fn probe_of(language: Language) -> &'static str {
    match language {
        Language::Python => PROBE_PY,
        Language::Node => PROBE_MJS,
        Language::Rust => unreachable!("the Rust SDK is the oracle, not a probe"),
    }
}

fn assert_same_frames(language: Language, got: &[Value], want: &[Value]) {
    for (index, (got, want)) in got.iter().zip(want).enumerate() {
        assert_eq!(got, want, "frame {index} that the {} SDK writes is not the one that the Rust SDK writes", language.name());
    }
    assert_eq!(got.len(), want.len(), "how many frames the {} SDK writes and the Rust SDK writes", language.name());
}

// ---- The tests ------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_transcript_makes_the_rust_sdk_use_every_call_and_see_every_event() {
    let frames = oracle();
    let called: BTreeSet<&str> = frames.iter().filter_map(|frame| frame["method"].as_str()).collect();
    let mut wanted: BTreeSet<&str> = REQUESTS.into_iter().chain(TO_THE_WINDOW).collect();
    wanted.insert(LATER);
    assert_eq!(called, wanted, "what the Rust SDK asks of the host in the transcript");
    assert_eq!(frames[0]["result"]["events"], json!(EVENTS), "the events that the probe asks the host for");
    let report = frames.iter().find(|frame| frame["params"]["title"] == "events").expect("the transcript ends with a report of the events");
    let seen = report["params"]["sub"].as_str().expect("the report is a line");
    for kind in EVENTS {
        assert!(seen.split(',').any(|entry| entry.starts_with(&format!("{kind}:"))), "the transcript sends no `{kind}` event: {seen}");
    }
    assert!(frames.last().is_some_and(|frame| frame["id"] == 10 && frame["result"]["ok"] == true), "the answer to `shutdown` is the last frame");
}

fn the_probe_writes_what_the_rust_sdk_writes(language: Language) {
    let Some(ended) = replay(language, Some(probe_of(language)), TRANSCRIPT) else { return };
    assert_eq!(ended.code, Some(0), "the {} probe ends cleanly where its input does; stderr said: {}", language.name(), ended.stderr);
    let stray: &[&str] = match language {
        Language::Python => &["stray line from print", "stray line from a program"],
        _ => &["stray line from console.log", "stray line from process.stdout"],
    };
    for line in stray {
        assert!(ended.stderr.contains(line), "the line {line:?} that a {} program prints belongs on stderr, not on the wire; stderr: {:?}", language.name(), ended.stderr);
    }
    assert_same_frames(language, &frames_of(&ended.stdout), &oracle());
}

#[test]
fn the_python_sdk_writes_what_the_rust_sdk_writes() {
    the_probe_writes_what_the_rust_sdk_writes(Language::Python);
}

#[test]
fn the_node_sdk_writes_what_the_rust_sdk_writes() {
    the_probe_writes_what_the_rust_sdk_writes(Language::Node);
}

const BARE_IN: &str = r#"{"id":1,"method":"init","params":{"protocol":1,"id":"bare","dir":"/tmp/bare","data_dir":"/tmp/bare-data","settings":{}}}
{"id":2,"method":"command","params":{"id":"nope","pane":3}}
{"id":3,"method":"tool","params":{"name":"t","arguments":{}}}
{"id":4,"method":"cli","params":{"name":"x","args":["a"]}}
{"id":5,"method":"open","params":{"id":"o","path":"/tmp/x"}}

{"method":"event","params":{"kind":"cwd_changed","pane":1,"ts":1,"cwd":"/"}}
{"id":6,"method":"bogus","params":{}}
{"id":7,"method":"shutdown","params":{}}
"#;

const BARE_PY: &str = "from cursio_plugin import InitReply, Plugin, run\n\n\nclass Bare(Plugin):\n    def init(self, ctx, init):\n        return InitReply()\n\n\nrun(Bare())\n";
const BARE_MJS: &str = "import { InitReply, Plugin, run } from \"./cursio_plugin.mjs\";\n\nclass Bare extends Plugin {\n  async init() {\n    return new InitReply();\n  }\n}\n\nrun(new Bare());\n";

fn a_plugin_that_gives_nothing_but_init_is_answered_alike(language: Language, source: &str) {
    let Some(ended) = replay(language, Some(source), BARE_IN) else { return };
    assert_eq!(ended.code, Some(0), "the {} program ends cleanly where its input does; stderr said: {}", language.name(), ended.stderr);
    let want = written_by_rust(Bare, BARE_IN);
    assert_eq!(want.len(), 7, "the Rust SDK answers the six requests and the init: {want:?}");
    assert_same_frames(language, &frames_of(&ended.stdout), &want);
}

#[test]
fn the_python_sdk_answers_what_a_plugin_leaves_out_as_the_rust_sdk_does() {
    a_plugin_that_gives_nothing_but_init_is_answered_alike(Language::Python, BARE_PY);
}

#[test]
fn the_node_sdk_answers_what_a_plugin_leaves_out_as_the_rust_sdk_does() {
    a_plugin_that_gives_nothing_but_init_is_answered_alike(Language::Node, BARE_MJS);
}

const BOOM_IN: &str = r#"{"id":1,"method":"init","params":{"protocol":1,"id":"boom","dir":"/tmp/boom","data_dir":"/tmp/boom-data","settings":{}}}
{"id":2,"method":"command","params":{"id":"boom","pane":1}}
{"method":"event","params":{"kind":"agent_state","pane":1,"ts":1,"state":"working"}}
{"id":3,"method":"command","params":{"id":"refuse"}}
{"id":4,"method":"command","params":{"id":"nope"}}
{"id":5,"method":"tool","params":{"name":"t","arguments":{}}}
{"id":6,"method":"command","params":{"id":"ok"}}
{"id":1,"result":{"ok":true}}
{"id":7,"method":"cli","params":{"name":"x","args":[]}}
this is not json
{"id":8,"method":"command","params":{"id":"nope"}}
"#;

const BOOM_PY: &str = r#"from cursio_plugin import HostError, InitReply, Plugin, run

class Boom(Plugin):
    def init(self, ctx, init):
        return InitReply(events=["agent_state"])

    def command(self, ctx, id, pane):
        if id == "boom":
            print("printed before the fault")
            raise ValueError("bad thing")
        if id == "refuse":
            raise HostError.refused("not this")
        if id == "ok":
            ctx.info("fine")
            return
        raise HostError.unknown_method("unknown command `%s`" % id)

    def event(self, ctx, event):
        raise RuntimeError("event fault")

    def tool(self, ctx, name, args):
        raise KeyError("missing")

run(Boom())
"#;

const BOOM_MJS: &str = r#"import { HostError, InitReply, Plugin, run } from "./cursio_plugin.mjs";

class Boom extends Plugin {
  async init(ctx, init) {
    return new InitReply().withEvents("agent_state");
  }

  async command(ctx, id, pane) {
    if (id === "boom") {
      console.log("printed before the fault");
      throw new TypeError("bad thing");
    }
    if (id === "refuse") throw HostError.refused("not this");
    if (id === "ok") {
      await ctx.info("fine");
      return;
    }
    throw HostError.unknownMethod(`unknown command \`${id}\``);
  }

  async event(ctx, event) {
    throw new Error("event fault");
  }

  async tool(ctx, name, args) {
    throw new RangeError("missing");
  }
}

run(new Boom());
"#;

/// A fault in a callback of a script is told to the host as an error of that call and to stderr in full, and the program goes on: the next command is answered,
/// an event that fails is dropped, and a program that `print`s does not put the line on the wire. A line that is not JSON ends the program, as it ends a Rust one.
fn a_fault_in_a_callback_is_answered_and_the_program_goes_on(language: Language, source: &str, command_fault: &str, tool_fault: &str) {
    let Some(ended) = replay(language, Some(source), BOOM_IN) else { return };
    let frames = frames_of(&ended.stdout);
    let wanted = [
        json!({"id": 1, "result": {"protocol": 1, "commands": [], "rail_chips": [], "panels": [], "events": ["agent_state"]}}),
        json!({"id": 2, "error": {"code": "plugin_error", "message": format!("{command_fault} in command: bad thing")}}),
        json!({"id": 3, "error": {"code": "refused", "message": "not this"}}),
        json!({"id": 4, "error": {"code": "unknown_method", "message": "unknown command `nope`"}}),
        json!({"id": 5, "error": {"code": "plugin_error", "message": tool_fault}}),
        json!({"id": 1, "method": "log", "params": {"level": "info", "message": "fine"}}),
        json!({"id": 6, "result": {"ok": true}}),
        json!({"id": 7, "error": {"code": "unknown_method", "message": "unknown cli command `x`"}}),
    ];
    assert_same_frames(language, &frames, &wanted);
    assert!(ended.stderr.contains("printed before the fault"), "what the program prints is on stderr: {:?}", ended.stderr);
    assert!(ended.stderr.contains("bad thing") && ended.stderr.contains("event fault"), "the faults are told to stderr in full: {:?}", ended.stderr);
    assert_eq!(ended.code, Some(1), "a line that is not JSON ends the program with the code that the Rust SDK ends with; stderr said: {}", ended.stderr);
    assert!(ended.stderr.contains("cursio-plugin: bad_params"), "it says why on stderr: {:?}", ended.stderr);
}

#[test]
fn a_python_plugin_that_fails_in_a_callback_answers_and_goes_on() {
    a_fault_in_a_callback_is_answered_and_the_program_goes_on(Language::Python, BOOM_PY, "ValueError", "KeyError in tool: 'missing'");
}

#[test]
fn a_node_plugin_that_fails_in_a_callback_answers_and_goes_on() {
    a_fault_in_a_callback_is_answered_and_the_program_goes_on(Language::Node, BOOM_MJS, "TypeError", "RangeError in tool: missing");
}

const STARTER_IN: &str = r#"{"id":1,"method":"init","params":{"protocol":1,"id":"demo","dir":"/tmp/demo","data_dir":"/tmp/demo-data","settings":{}}}
{"id":1,"result":{"ok":true}}
{"method":"event","params":{"kind":"agent_state","pane":4,"ts":1,"state":"working"}}
{"id":2,"result":{"ok":true}}
{"method":"event","params":{"kind":"agent_state","pane":5,"ts":2,"state":"working"}}
{"id":3,"result":{"ok":true}}
{"method":"event","params":{"kind":"agent_state","pane":4,"ts":3,"state":"done"}}
{"id":4,"result":{"ok":true}}
{"method":"event","params":{"kind":"pane_exited","pane":5,"ts":4,"code":0}}
{"id":5,"result":{"ok":true}}
{"method":"event","params":{"kind":"cwd_changed","pane":4,"ts":5,"cwd":"/tmp"}}
{"id":9,"method":"command","params":{"id":"status","pane":4}}
{"id":6,"result":{"ok":true}}
{"id":7,"result":{"ok":true}}
"#;

/// The starter that `plugin new` makes does what its README says: it counts the agents that work, shows the count as a chip of the rail that turns accent while it is
/// not nought, drops a pane that exits, and answers its command `status` with a line of its log and a toast. It is run as the person would run it, unchanged.
fn the_starter_counts_the_agents_that_work(language: Language) {
    let Some(ended) = replay(language, None, STARTER_IN) else { return };
    assert_eq!(ended.code, Some(0), "the {} starter ends cleanly where its input does; stderr said: {}", language.name(), ended.stderr);
    let chip = |label: &str, tone: &str| json!({"id": "agents", "label": label, "tone": tone, "command": "status"});
    let rail = |id: u32, label: &str, tone: &str| json!({"id": id, "method": "ui.rail.set", "params": chip(label, tone)});
    let wanted = [
        json!({"id": 1, "method": "log", "params": {"level": "info", "message": "started demo in /tmp/demo"}}),
        json!({"id": 1, "result": {"protocol": 1, "commands": [], "rail_chips": [chip("0 working", "neutral")], "panels": [], "events": ["agent_state", "pane_exited"]}}),
        rail(2, "1 working", "accent"),
        rail(3, "2 working", "accent"),
        rail(4, "1 working", "accent"),
        rail(5, "0 working", "neutral"),
        json!({"id": 6, "method": "log", "params": {"level": "info", "message": "demo: 0 working, 1 tracked"}}),
        json!({"id": 7, "method": "ui.toast", "params": {"level": "info", "title": "demo: 0 working, 1 tracked"}}),
        json!({"id": 9, "result": {"ok": true}}),
    ];
    assert_same_frames(language, &frames_of(&ended.stdout), &wanted);
}

#[test]
fn the_python_starter_counts_the_agents_that_work() {
    the_starter_counts_the_agents_that_work(Language::Python);
}

#[test]
fn the_node_starter_counts_the_agents_that_work() {
    the_starter_counts_the_agents_that_work(Language::Node);
}

// ---- What the three SDKs have in common, read from their sources ----------------------------------------------------------------------------

fn rust_methods_of_ctx(text: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        if line.starts_with("impl<'a> Ctx<'a> {") {
            inside = true;
        } else if inside && line == "}" {
            inside = false;
        } else if inside && let Some(rest) = line.strip_prefix("    pub fn ") {
            names.extend(rest.split('(').next().map(str::to_string));
        }
    }
    names
}

fn python_methods_of_ctx(text: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        if line.starts_with("class Ctx") {
            inside = true;
        } else if inside && (line.starts_with("class ") || line.starts_with("def ")) {
            inside = false;
        } else if inside && let Some(rest) = line.strip_prefix("    def ") {
            let name = rest.split('(').next().unwrap_or_default();
            if !name.starts_with('_') {
                names.insert(name.to_string());
            }
        }
    }
    names
}

fn node_methods_of_ctx(text: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        if line.starts_with("export class Ctx") {
            inside = true;
        } else if inside && line == "}" {
            inside = false;
        } else if inside && let Some(rest) = line.strip_prefix("  ") {
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            let name: String = rest.chars().take_while(|letter| letter.is_alphanumeric() || *letter == '_').collect();
            if !name.is_empty() && rest[name.len()..].starts_with('(') && name != "constructor" && !name.starts_with('_') {
                names.insert(name);
            }
        }
    }
    names
}

fn camel(snake: &str) -> String {
    let mut words = snake.split('_');
    let mut name = words.next().unwrap_or_default().to_string();
    for word in words {
        let mut letters = word.chars();
        if let Some(head) = letters.next() {
            name.extend(head.to_uppercase());
            name.push_str(letters.as_str());
        }
    }
    name
}

#[test]
fn the_three_sdks_give_a_plugin_the_same_methods_to_call_the_host_with() {
    let rust = rust_methods_of_ctx(crate::testkit::tree::read("extensions/cursio_plugin.rs"));
    for request in REQUESTS {
        assert!(rust.contains(&request.replace('.', "_")), "the Rust `Ctx` has no method for the request `{request}`");
    }
    assert_eq!(python_methods_of_ctx(SDK_PY), rust, "the methods of `Ctx` in Python, and in Rust");
    let in_node: BTreeSet<String> = rust.iter().map(|name| camel(name)).collect();
    assert_eq!(node_methods_of_ctx(SDK_MJS), in_node, "the methods of `Ctx` in Node, and in Rust (in camel case)");
}

/// The number after `NAME = ` (or `NAME: u32 = `) in the source of an SDK.
fn constant_in(text: &str, name: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let line = line.trim_start_matches("export const ").trim_start_matches("pub const ");
        let rest = line.strip_prefix(name)?.trim_start_matches(": u32").trim_start();
        rest.strip_prefix('=')?.trim().trim_end_matches(';').parse().ok()
    })
}

#[test]
fn the_three_sdks_have_one_number_on_their_first_line_and_in_their_constants() {
    let stamp = |text: &str| text.lines().next().and_then(|line| line.split_once("cursio-plugin-sdk:")).map(|(_, rest)| rest.trim().to_string());
    let number = format!("{}.{}", sdk::SDK_VERSION, sdk::SDK_MINOR);
    for (language, text) in [("Rust", crate::testkit::tree::read("extensions/cursio_plugin.rs")), ("Python", SDK_PY), ("Node", SDK_MJS)] {
        assert_eq!(stamp(text).as_deref(), Some(number.as_str()), "the first line of the {language} SDK is the number of the Rust one");
        assert_eq!(
            (constant_in(text, "SDK_VERSION"), constant_in(text, "SDK_MINOR")),
            (Some(sdk::SDK_VERSION), Some(sdk::SDK_MINOR)),
            "the constants of the {language} SDK"
        );
    }
}

#[test]
fn the_python_sdk_asks_for_nothing_newer_than_python_3_8() {
    for newer in [
        ".removeprefix(", ".removesuffix(", "functools.cache(", "functools.cache\n", "@cache\n", "zip(strict", "math.lcm", ".bit_count(", "tomllib", "ExceptionGroup",
        "except*", "typing.Self", "TaskGroup", "asyncio.timeout(", "StrEnum", ": list[", ": dict[", "-> list[", "-> dict[",
    ] {
        for (file, text) in [("cursio_plugin.py", SDK_PY), ("probe.py", PROBE_PY)] {
            assert!(!text.contains(newer), "`{file}` has `{newer}`, which a Python older than the one that brought it does not have");
        }
    }
    for (file, text) in [("cursio_plugin.py", SDK_PY), ("probe.py", PROBE_PY)] {
        assert!(!text.lines().any(|line| line.trim_start().starts_with("match ") && line.trim_end().ends_with(':')), "`{file}` has a `match` statement, which Python 3.10 brought");
    }
    if !has_interpreter(Language::Python) {
        return;
    }
    let root = Scratch::new("sdk-py38");
    root.create();
    let dir = scaffold_plugin_in(&root.join("plugins"), "probe", None, Language::Python).expect("the template is written");
    std::fs::write(dir.join("src/probe.py"), PROBE_PY).expect("the probe is written");
    let check = "import ast, sys\nfor path in sys.argv[1:]:\n    ast.parse(open(path, encoding='utf-8').read(), path, feature_version=(3, 8))\n";
    let python = run_argv(&dir).remove(0);
    let output = Command::new(python)
        .args(["-B", "-c", check])
        .args([dir.join("src/cursio_plugin.py"), dir.join("src/main.py"), dir.join("src/probe.py")])
        .output()
        .expect("python starts");
    assert!(output.status.success(), "a file of the Python plugin does not parse as Python 3.8: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn the_node_sdk_asks_for_nothing_newer_than_node_18() {
    for newer in [
        "toSorted", "toReversed", "toSpliced", ".with(", "groupBy", "withResolvers", "fromAsync", "isWellFormed", "import.meta.dirname", "import.meta.filename",
        "getBuiltinModule", "AbortSignal.any", "Promise.try(", "RegExp.escape", ".union(", ".isSubsetOf(",
    ] {
        for (file, text) in [("cursio_plugin.mjs", SDK_MJS), ("probe.mjs", PROBE_MJS)] {
            assert!(!text.contains(newer), "`{file}` has `{newer}`, which a Node older than the one that brought it does not have");
        }
    }
}
