//! Unit tests for the single-file Rust plugin SDK (`extensions/cursio_plugin.rs`).
//!
//! Compiles the SDK directly into the crate's test binary and verifies that its wire types,
//! `Ctx` host calls, `serve` loop, and `Doc`/`Node` surface builders stay in lockstep with
//! `src/plugin_proto.rs` and `src/tsp.rs`.

#[path = "../../extensions/cursio_plugin.rs"]
pub(super) mod sdk;

use crate::plugin_proto::{self as proto, HostCall};
use crate::tsp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Cursor;

struct TestPlugin {
    seen_events: Vec<sdk::Event>,
    shut_down: bool,
}

impl TestPlugin {
    fn new() -> Self {
        Self { seen_events: Vec::new(), shut_down: false }
    }
}

impl sdk::Plugin for TestPlugin {
    fn init(&mut self, ctx: &mut sdk::Ctx, init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
        let info = ctx.host_info()?;
        let prev = ctx.kv_get_i64("starts")?.unwrap_or(0);
        ctx.kv_set("starts", prev + 1)?;
        ctx.info(&format!("initialized {} on {}", init.id, info.cursio_version))?;
        Ok(sdk::InitReply::new()
            .with_events(["agent_state", "command_finished"])
            .with_command(
                sdk::CommandSpec::new("sync", "Sync Now")
                    .keywords(["refresh", "pr"])
                    .description("Refresh pull requests"),
            )
            .with_rail_chip(
                sdk::RailChip::new("status", format!("starts={}", prev + 1))
                    .tone(sdk::Tone::Good)
                    .command("sync"),
            )
            .with_panel(sdk::PanelSpec::new("prs", "PRs")))
    }

    fn command(&mut self, ctx: &mut sdk::Ctx, id: &str, pane: Option<u32>) -> Result<(), sdk::Error> {
        match id {
            "sync" => {
                let panes = ctx.panes_list()?;
                ctx.ui_toast(
                    sdk::Tone::Info,
                    &format!("Synced {} panes", panes.len()),
                    pane.map(|p| format!("from pane {p}")).as_deref(),
                )?;
                Ok(())
            }
            "fail_host" => {
                // Triggers a host call that returns an error reply from the host.
                ctx.panes_send(999, "echo hi", true)
            }
            other => Err(sdk::Error::unknown_method(format!("unknown command `{other}`"))),
        }
    }

    fn event(&mut self, ctx: &mut sdk::Ctx, event: sdk::Event) {
        self.seen_events.push(event.clone());
        if let sdk::Event::AgentState { pane, state, .. } = event {
            let _ = ctx.ui_rail_set(
                sdk::RailChip::new("status", format!("pane {pane}: {state}")).tone(sdk::Tone::Accent),
            );
        }
    }

    fn shutdown(&mut self, _ctx: &mut sdk::Ctx) {
        self.shut_down = true;
    }
}

#[test]
fn sdk_header_matches_doctor_version_check() {
    let raw = crate::testkit::tree::read("extensions/cursio_plugin.rs");
    let first_line = raw.lines().next().expect("non-empty SDK file");
    // Mended to the new fact: the stamp is `1.1` since the method `agents_deny` (it was `1`, which reads as `1.0`); `ADDED_BY` says what each stamp added.
    assert_eq!(first_line, "// cursio-plugin-sdk: 1.1");
    assert_eq!((sdk::SDK_VERSION, sdk::SDK_MINOR), (1, 1));
    assert_eq!(sdk::PROTOCOL_VERSION, proto::PROTOCOL_VERSION);
    assert_eq!(sdk::MAX_LINE_BYTES, proto::MAX_LINE_BYTES);
}

/// The four copies of the SDK: the one that Cursio embeds, and the ones that the plugins of the repository carry.
fn copies_text() -> [(&'static str, &'static str); 4] {
    [
        ("extensions/cursio_plugin.rs", crate::testkit::tree::read("extensions/cursio_plugin.rs")),
        ("plugins/open-prs/src/cursio_plugin.rs", crate::testkit::tree::read("plugins/open-prs/src/cursio_plugin.rs")),
        ("plugins/reviewer/src/cursio_plugin.rs", crate::testkit::tree::read("plugins/reviewer/src/cursio_plugin.rs")),
        ("plugins/test-watch/src/cursio_plugin.rs", crate::testkit::tree::read("plugins/test-watch/src/cursio_plugin.rs")),
    ]
}

/// The methods of `Ctx` (its `pub fn`) that each stamp of the SDK added, the oldest stamp first. `1.0` is the stamp that the SDK had when it began to be read, and
/// all that it had until the first bump.
///
/// What a bump is owed for: a method in a copy of the SDK that the stamp of the copy does not know. A plugin carries the stamp of the copy it was made with, and a
/// Cursio turns on no plugin that carries a stamp newer than its own (`turn_on_refusal`), so a method that the stamp does not know is one that a Cursio of that stamp
/// may not have, and the plugin that calls it is turned on and fails at the call. A new method is a new MINOR number, here and on the first line of the four copies.
const ADDED_BY: &[((u32, u32), &[&str])] = &[
    (
        (1, 0),
        &[
            "call_raw", "host_info", "panes_list", "panes_focused", "panes_read", "panes_send", "panes_keys", "panes_spawn", "panes_close", "agents_start", "agents_prompt",
            "agents_wait", "agents_answer", "agents_roster", "agents_explain", "kv_get", "kv_get_str", "kv_get_i64", "kv_set", "kv_delete", "settings_get", "settings",
            "log", "info", "warn", "error", "ui_toast", "toast", "ui_rail_set", "rail_set", "ui_rail_clear", "rail_clear", "ui_panel_set", "panel_set", "ui_open", "open",
            "ui_compose_insert", "compose_insert",
        ],
    ),
    // `agents.answer` with `deny`: a plugin can say No at a helper's permission ask, and only No.
    ((1, 1), &["agents_deny"]),
];

/// The number on the first line of a copy of the SDK, as (major, minor): `1` is `1.0`.
fn stamp_of(copy: &str) -> (u32, u32) {
    let first = copy.lines().next().expect("a first line");
    let number = first.strip_prefix("// cursio-plugin-sdk:").and_then(|rest| rest.split_whitespace().next()).expect("a stamp on the first line");
    let (major, minor) = number.split_once('.').unwrap_or((number, "0"));
    (major.parse().expect("a major number"), minor.parse().expect("a minor number"))
}

/// The names of the `pub fn` of the `impl Ctx` blocks of a copy of the SDK.
fn methods_of(copy: &str) -> Vec<&str> {
    let mut inside = false;
    let mut names = Vec::new();
    for line in copy.lines() {
        if line.starts_with("impl<'a> Ctx<'a> {") {
            inside = true;
        } else if line == "}" {
            inside = false;
        } else if inside && let Some(rest) = line.strip_prefix("    pub fn ") {
            names.push(rest.split(['(', '<']).next().unwrap_or(rest));
        }
    }
    names
}

#[test]
fn a_method_in_a_copy_that_the_stamp_does_not_know_is_owed_a_bump() {
    for (name, copy) in copies_text() {
        let stamp = stamp_of(copy);
        let known: Vec<&str> = ADDED_BY.iter().filter(|(at, _)| *at <= stamp).flat_map(|(_, methods)| methods.iter().copied()).collect();
        let methods = methods_of(copy);
        assert!(methods.len() >= 30, "{name}: the methods of `Ctx` were not found: {methods:?}");
        let unknown: Vec<&&str> = methods.iter().filter(|method| !known.contains(method)).collect();
        assert!(
            unknown.is_empty(),
            "{name}: SDK {}.{} does not know the method {unknown:?} of `Ctx`. A method that is new in a copy is owed a bump of the stamp (the first line of the four copies and \
             `SDK_MINOR`) and a row of ADDED_BY with its name: a plugin that calls it must not be turned on by a Cursio that has not got it",
            stamp.0,
            stamp.1
        );
        let gone: Vec<&&str> = known.iter().filter(|method| !methods.contains(method)).collect();
        assert!(
            gone.is_empty(),
            "{name}: SDK {}.{} had the method {gone:?} of `Ctx` and the copy has not: a plugin that calls it would not build, which is a new MAJOR number",
            stamp.0,
            stamp.1
        );
    }
}

#[test]
fn the_copies_of_the_sdk_in_the_plugins_are_the_sdk_but_for_the_note_on_the_first_line() {
    let (_, sdk_text) = copies_text()[0];
    let (_, body) = sdk_text.split_once('\n').expect("lines");
    for (name, copy) in &copies_text()[1..] {
        assert_eq!(stamp_of(copy), stamp_of(sdk_text), "{name}: its stamp is not the SDK's");
        let (_, copy_body) = copy.split_once('\n').expect("lines");
        assert!(copy_body == body, "{name} is not the SDK below its first line: a change of the SDK is made in the four copies");
    }
}

#[test]
fn serve_drives_init_command_event_host_calls_and_error_replies_over_cursor() {
    // Stage the incoming stream from the host:
    // 1. Host sends `init` (id: 10).
    //    Inside `init`, plugin calls:
    //    - `host.info` (plugin req id: 1) -> host replies id: 1
    //    - `kv.get` (plugin req id: 2) -> while waiting, an `event` notification arrives! -> host replies id: 2
    //    - `kv.set` (plugin req id: 3) -> host replies id: 3
    //    - `log` (plugin req id: 4) -> host replies id: 4
    // 2. Queued `event` (AgentState) runs right after `init` and calls `ui.rail.set` (plugin req id: 5).
    // 3. Host sends `command` "sync" (id: 11).
    //    Inside `command`, plugin calls:
    //    - `panes.list` (plugin req id: 6) -> host replies id: 6
    //    - `ui.toast` (plugin req id: 7) -> host replies id: 7
    // 4. Host sends `command` "fail_host" (id: 12).
    //    Inside `command`, plugin calls:
    //    - `panes.send` (plugin req id: 8) -> host replies with `not_yours` error!
    // 5. Host sends `shutdown` (id: 13).
    let host_lines = [
        json!({
            "id": 10,
            "method": "init",
            "params": {
                "protocol": 1,
                "id": "open-prs",
                "dir": "/tmp/plugins/open-prs",
                "data_dir": "/tmp/data/open-prs",
                "settings": { "repo": "cursio/cursio", "limit": 10.0, "auto": true },
                "machine": "local"
            }
        }),
        json!({
            "id": 1,
            "result": {
                "cursio_version": "0.1.0",
                "cursio_build": "test-build",
                "protocol": 1,
                "safe_mode": false,
                "machine": "local"
            }
        }),
        // Notification arriving mid-call while plugin awaits `kv.get` (id: 2):
        json!({
            "method": "event",
            "params": {
                "kind": "agent_state",
                "pane": 4,
                "ts": 1700000000,
                "state": "waiting",
                "agent": "claude",
                "message": "Approve tool?"
            }
        }),
        json!({ "id": 2, "result": { "value": 2 } }),
        json!({ "id": 3, "result": { "ok": true } }),
        json!({ "id": 4, "result": { "ok": true } }),
        // Reply to `ui.rail.set` (id: 5) triggered by the queued `agent_state` event:
        json!({ "id": 5, "result": { "ok": true } }),
        json!({
            "id": 11,
            "method": "command",
            "params": { "id": "sync", "pane": 4 }
        }),
        json!({
            "id": 6,
            "result": {
                "panes": [{
                    "id": 4,
                    "pid": 1234,
                    "cols": 80,
                    "rows": 24,
                    "scrollback": 1000,
                    "process": "claude",
                    "cwd": "/tmp",
                    "title": "claude"
                }]
            }
        }),
        json!({ "id": 7, "result": { "ok": true } }),
        json!({
            "id": 12,
            "method": "command",
            "params": { "id": "fail_host", "pane": 999 }
        }),
        json!({
            "id": 8,
            "error": {
                "code": proto::ERR_NOT_YOURS,
                "message": "pane 999 was not started by this plugin"
            }
        }),
        json!({
            "id": 13,
            "method": "shutdown",
            "params": {}
        }),
    ];

    let mut input_bytes = Vec::new();
    for line in &host_lines {
        input_bytes.extend_from_slice(serde_json::to_string(line).unwrap().as_bytes());
        input_bytes.push(b'\n');
    }

    let mut reader = Cursor::new(input_bytes);
    let mut output_bytes: Vec<u8> = Vec::new();
    sdk::serve(TestPlugin::new(), &mut reader, &mut output_bytes).expect("serve should succeed");

    let out_text = String::from_utf8(output_bytes).expect("valid utf8 output");
    let frames: Vec<Value> = out_text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("valid json frame"))
        .collect();

    // Expect:
    // 0: req id=1 host.info
    // 1: req id=2 kv.get
    // 2: req id=3 kv.set
    // 3: req id=4 log
    // 4: resp id=10 (init result)
    // 5: req id=5 ui.rail.set (from queued event)
    // 6: req id=6 panes.list
    // 7: req id=7 ui.toast
    // 8: resp id=11 (command sync ok)
    // 9: req id=8 panes.send
    // 10: resp id=12 (command fail_host error: not_yours)
    // 11: resp id=13 (shutdown ok)
    assert_eq!(frames.len(), 12, "unexpected frames: {frames:#?}");
    assert_eq!(frames[0]["method"], "host.info");
    assert_eq!(frames[1]["method"], "kv.get");
    assert_eq!(frames[1]["params"]["key"], "starts");
    assert_eq!(frames[2]["method"], "kv.set");
    assert_eq!(frames[2]["params"]["value"], 3);
    assert_eq!(frames[3]["method"], "log");

    let init_resp: proto::RpcResponse = serde_json::from_value(frames[4].clone()).unwrap();
    assert_eq!(init_resp.id, json!(10));
    let init_result: proto::InitResult = serde_json::from_value(init_resp.result.unwrap()).unwrap();
    assert_eq!(init_result.protocol, 1);
    assert_eq!(init_result.commands.len(), 1);
    assert_eq!(init_result.commands[0].id, "sync");
    assert_eq!(init_result.rail_chips.len(), 1);
    assert_eq!(init_result.rail_chips[0].label, "starts=3");
    assert_eq!(init_result.panels.len(), 1);
    assert_eq!(init_result.panels[0].id, "prs");
    assert_eq!(init_result.events, vec!["agent_state", "command_finished"]);

    assert_eq!(frames[5]["method"], "ui.rail.set");
    assert_eq!(frames[5]["params"]["label"], "pane 4: waiting");

    assert_eq!(frames[6]["method"], "panes.list");
    assert_eq!(frames[7]["method"], "ui.toast");
    assert_eq!(frames[7]["params"]["title"], "Synced 1 panes");
    assert_eq!(frames[7]["params"]["sub"], "from pane 4");

    assert_eq!(frames[8]["id"], 11);
    assert_eq!(frames[8]["result"]["ok"], true);

    assert_eq!(frames[9]["method"], "panes.send");
    assert_eq!(frames[10]["id"], 12);
    assert_eq!(frames[10]["error"]["code"], proto::ERR_NOT_YOURS);

    assert_eq!(frames[11]["id"], 13);
    assert_eq!(frames[11]["result"]["ok"], true);
}

#[test]
fn doc_and_node_builders_parse_into_tsp_doc_without_error() {
    use sdk::{Doc, Node, Tone};

    // Build a comprehensive tree exercising all 19 required builders:
    // col, row, card, section, text, markdown, code, diff, kv, badge,
    // list, item, tabs, input, status, spinner, progress, rule, spacer.
    let tree = Doc::new(
        Node::col([
            Node::tabs("open", [("open", "Open (2)"), ("merged", "Merged")]),
            Node::row([
                Node::input("filter", "", "Filter pull requests..."),
                Node::spacer(true),
                Node::badge("2 ready", Tone::Good),
            ]),
            Node::rule(Some("Pull Requests")),
            Node::card(
                "Repository Summary",
                [
                    Node::kv([("repo", "cursio/cursio"), ("branch", "main")]),
                    Node::markdown("Updated **just now** from `gh pr list`."),
                ],
            ),
            Node::section(
                "Queue",
                [
                    Node::list([
                        Node::item("pr-142", "#142 Fix PTY hangup")
                            .detail("par/panicfix")
                            .value("3/3")
                            .checked(true)
                            .on_click("open:142"),
                        Node::item("pr-143", "#143 Rust plugin SDK")
                            .detail("par/plugins_2_rust_sdk")
                            .value("running"),
                    ])
                    .selected("pr-142"),
                    Node::code("rust", "fn main() { cursio_plugin::run(MyPlugin); }"),
                    Node::diff("--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1 @@\n-old\n+new"),
                    Node::progress(0.75, "Checks"),
                    Node::spinner("Polling GitHub"),
                ],
            ),
            Node::status([
                Node::text("Connected"),
                Node::spacer(false),
                Node::badge("ok", Tone::Accent),
            ]),
        ]),
    );

    let value = tree.to_value();

    // 1. Parse as `tsp::Opened` and apply to `tsp::Doc` via `Native::Open`.
    let opened: tsp::Opened = serde_json::from_value(value.clone()).expect("Doc value must parse as tsp::Opened");
    assert_eq!(opened.id, "panel");
    assert_eq!(opened.mode, "inline");
    assert!(opened.listen);
    assert_eq!(opened.ops.len(), 1);

    let mut doc = tsp::Doc::default();
    doc.apply_native(&tsp::Native::Open(opened.clone()));
    assert!(doc.is_open(), "tsp::Doc should have an open surface");
    let snap = doc.snapshot();
    assert_eq!(snap.len(), 1);
    assert!(
        snap[0].ops.len() >= 19,
        "rebuilt surface must contain all 19 builder nodes, got {} ops",
        snap[0].ops.len()
    );

    // 2. Also feed the open + frame ops through `tsp::Tsp::feed` to verify that `Surface::apply`
    //    accepts every node kind and property with zero protocol error events.
    let mut engine = tsp::Tsp::new(
        crate::pty::Size { rows: 40, cols: 100, cell_w: 8, cell_h: 16 },
        true,
    );
    let open_msg = format!(
        "\x1b_tsp;o;{}\x1b\\",
        serde_json::to_string(&json!({ "id": opened.id, "mode": opened.mode, "listen": true })).unwrap()
    );
    let frame_msg = format!(
        "\x1b_tsp;f;{}\x1b\\",
        serde_json::to_string(&json!({ "sf": opened.id, "s": 1, "ops": opened.ops })).unwrap()
    );
    let fed_open = engine.feed(open_msg.as_bytes());
    let fed_frame = engine.feed(frame_msg.as_bytes());
    let reply_open = String::from_utf8_lossy(&fed_open.reply);
    let reply_frame = String::from_utf8_lossy(&fed_frame.reply);
    assert!(
        !reply_open.contains("\"ev\":\"error\""),
        "opening surface must not emit a tsp error: {reply_open}"
    );
    assert!(
        !reply_frame.contains("\"ev\":\"error\""),
        "applying Doc ops must not emit a tsp error: {reply_frame}"
    );
    let painted = String::from_utf8_lossy(&engine.paint()).into_owned();
    assert!(painted.contains("Repository Summary"), "painted screen missing card head: {painted}");
    assert!(painted.contains("#142 Fix PTY hangup"), "painted screen missing list item: {painted}");
}

fn assert_wire_roundtrip<H, S>(host_val: &H) -> S
where
    H: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    S: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
{
    let host_json = serde_json::to_value(host_val).expect("serialize host type");
    let sdk_val: S = serde_json::from_value(host_json.clone()).expect("parse host JSON into SDK type");
    let sdk_json = serde_json::to_value(&sdk_val).expect("serialize SDK type");
    let host_back: H = serde_json::from_value(sdk_json.clone()).expect("parse SDK JSON back into host type");
    assert_eq!(*host_val, host_back, "host <-> SDK round-trip mismatch:\nhost_json={host_json}\nsdk_json={sdk_json}");
    sdk_val
}

#[test]
fn sdk_and_host_protocol_structs_agree_on_every_field_name() {
    // 1. Envelopes and errors
    assert_wire_roundtrip::<proto::RpcError, sdk::Error>(&proto::RpcError {
        code: proto::ERR_REFUSED.into(),
        message: "not allowed".into(),
    });
    assert_wire_roundtrip::<proto::RpcRequest, sdk::RpcRequest>(&proto::RpcRequest {
        id: Some(json!(42)),
        method: "command".into(),
        params: json!({ "id": "run", "pane": 3 }),
    });
    assert_wire_roundtrip::<proto::RpcResponse, sdk::RpcResponse>(&proto::RpcResponse {
        id: json!(42),
        result: Some(json!({ "ok": true })),
        error: None,
    });

    // 2. All Tone variants
    for tone in [
        proto::Tone::Neutral,
        proto::Tone::Accent,
        proto::Tone::Good,
        proto::Tone::Warn,
        proto::Tone::Bad,
        proto::Tone::Info,
    ] {
        assert_wire_roundtrip::<proto::Tone, sdk::Tone>(&tone);
    }

    // 3. Declarations & states
    assert_wire_roundtrip::<proto::RailChip, sdk::RailChip>(&proto::RailChip {
        id: "tests".into(),
        label: "14 passed".into(),
        tone: Some(proto::Tone::Good),
        command: Some("rerun".into()),
    });
    assert_wire_roundtrip::<proto::PluginCommandSpec, sdk::CommandSpec>(&proto::PluginCommandSpec {
        id: "rerun".into(),
        title: "Rerun Tests".into(),
        keywords: vec!["cargo".into(), "test".into()],
        description: Some("Run the test suite again".into()),
    });
    assert_wire_roundtrip::<proto::PluginPanelSpec, sdk::PanelSpec>(&proto::PluginPanelSpec {
        id: "prs".into(),
        title: "Pull Requests".into(),
    });
    assert_wire_roundtrip::<proto::PluginPanelState, sdk::PanelState>(&proto::PluginPanelState {
        id: "prs".into(),
        title: Some("PRs (4)".into()),
        content: json!({ "k": "text", "p": { "text": "hello" } }),
    });

    // 4. Init handshake and Command dispatch
    let mut settings = BTreeMap::new();
    settings.insert("branch".into(), json!("main"));
    settings.insert("count".into(), json!(5));
    assert_wire_roundtrip::<proto::InitParams, sdk::Init>(&proto::InitParams {
        protocol: 1,
        id: "my-plugin".into(),
        dir: "/Users/me/.config/cursio/plugins/my-plugin".into(),
        data_dir: "/Users/me/Library/Application Support/Cursio/plugins/my-plugin".into(),
        settings: settings.clone(),
        machine: Some("devbox".into()),
    });
    assert_wire_roundtrip::<proto::InitResult, sdk::InitReply>(&proto::InitResult {
        protocol: 1,
        commands: vec![proto::PluginCommandSpec {
            id: "c1".into(),
            title: "Cmd 1".into(),
            keywords: vec!["k1".into()],
            description: Some("desc".into()),
        }],
        rail_chips: vec![proto::RailChip {
            id: "r1".into(),
            label: "Chip".into(),
            tone: Some(proto::Tone::Accent),
            command: Some("c1".into()),
        }],
        panels: vec![proto::PluginPanelSpec { id: "p1".into(), title: "Panel 1".into() }],
        events: vec!["pane_started".into(), "agent_state".into()],
    });
    assert_wire_roundtrip::<proto::CommandParams, sdk::CommandCall>(&proto::CommandParams {
        id: "c1".into(),
        pane: Some(7),
    });
    assert_wire_roundtrip::<proto::CommandResult, sdk::CommandReply>(&proto::CommandResult {
        ok: true,
        message: Some("done".into()),
    });

    // 5. Every PluginEvent variant
    let events = [
        proto::PluginEvent::PaneStarted {
            pane: 1,
            ts: 100,
            name: Some("worker".into()),
            cwd: Some("/tmp".into()),
            process: "zsh".into(),
            parent: Some(0),
        },
        proto::PluginEvent::PaneExited { pane: 1, ts: 101, code: 0 },
        proto::PluginEvent::AgentState {
            pane: 2,
            ts: 102,
            state: "working".into(),
            agent: Some("claude".into()),
            message: Some("Editing file".into()),
            task: Some("Write SDK".into()),
            activity: Some("Read src/plugin_proto.rs".into()),
        },
        proto::PluginEvent::SubagentWake {
            pane: 2,
            child: 3,
            ts: 103,
            wake_kind: "done".into(),
            summary: "Finished slice".into(),
        },
        proto::PluginEvent::CommandStarted { pane: 1, ts: 104 },
        proto::PluginEvent::CommandFinished {
            pane: 1,
            ts: 105,
            exit: Some(0),
            duration_ms: Some(420),
        },
        proto::PluginEvent::CwdChanged {
            pane: 1,
            ts: 106,
            cwd: "/Users/me/proj".into(),
        },
    ];
    for event in &events {
        assert_wire_roundtrip::<proto::PluginEvent, sdk::Event>(event);
    }

    // 6. Host call result structs
    assert_wire_roundtrip::<proto::HostInfoResult, sdk::HostInfo>(&proto::HostInfoResult {
        cursio_version: "0.1.0".into(),
        cursio_build: "abc1234".into(),
        protocol: 1,
        safe_mode: false,
        machine: Some("mini".into()),
    });
    assert_wire_roundtrip::<proto::PanesListResult, sdk::PanesListReply>(&proto::PanesListResult {
        panes: vec![crate::wire::PaneInfo {
            pid: 99,
            cols: 120,
            rows: 40,
            scrollback: 5000,
            cwd: Some("/tmp".into()),
            title: Some("zsh".into()),
            name: Some("main".into()),
            ports: vec![3000],
            children: vec![2],
            ..crate::wire::pane_info_for_test(1)
        }],
    });
    assert_wire_roundtrip::<proto::PaneFocusedResult, sdk::PaneFocusedReply>(&proto::PaneFocusedResult {
        pane: Some(1),
    });
    assert_wire_roundtrip::<proto::PaneReadResult, sdk::PaneReadReply>(&proto::PaneReadResult {
        text: "hello world\n".into(),
    });
    assert_wire_roundtrip::<proto::PaneSpawnResult, sdk::PaneSpawnReply>(&proto::PaneSpawnResult {
        pane: 5,
    });
    assert_wire_roundtrip::<proto::AgentAnswerResult, sdk::AgentAnswerReply>(&proto::AgentAnswerResult {
        ok: true,
        chosen: Some("Yes".into()),
    });
    assert_wire_roundtrip::<proto::OkReply, sdk::OkReply>(&proto::OkReply { ok: true });
}

#[cfg(unix)]
#[test]
fn every_ctx_host_call_parses_with_host_call_from_rpc() {
    struct AllCallsPlugin;
    impl sdk::Plugin for AllCallsPlugin {
        fn init(&mut self, ctx: &mut sdk::Ctx, _init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
            let _ = ctx.host_info()?;
            let _ = ctx.panes_list()?;
            let _ = ctx.panes_focused()?;
            let _ = ctx.panes_read(2, Some(50))?;
            ctx.panes_send(2, "ls", true)?;
            ctx.panes_keys(2, &["Enter".to_string(), "Escape".to_string()])?;
            let _ = ctx.panes_spawn(sdk::SpawnOpts {
                name: Some("build".into()),
                cwd: Some("/tmp".into()),
                command: Some("sh -c echo".into()),
                parent: Some(1),
                idem: Some("k1".into()),
            })?;
            ctx.panes_close(2, true)?;
            let _ = ctx.agents_start(sdk::AgentStartOpts {
                name: Some("reviewer".into()),
                cwd: Some("/tmp".into()),
                command: Some("sh -c echo".into()),
                prompt: Some("Review diff".into()),
                parent: Some(1),
                idem: Some("k2".into()),
            })?;
            ctx.agents_prompt(3, "Continue")?;
            let _ = ctx.agents_wait(sdk::AgentWaitOpts {
                panes: vec![3],
                states: vec!["done".into()],
                any: true,
                timeout_ms: Some(1000),
            })?;
            let _ = ctx.agents_answer(3, Some(1), Some("Approve"))?;
            let _ = ctx.agents_deny(3)?;
            let _ = ctx.agents_roster()?;
            let _ = ctx.agents_explain(Some(3))?;
            let _ = ctx.kv_get("k")?;
            ctx.kv_set("k", json!(123))?;
            ctx.kv_delete("k")?;
            let _ = ctx.settings_get()?;
            ctx.log("info", "hello")?;
            ctx.ui_toast(sdk::Tone::Good, "Built", Some("in 0.4s"))?;
            ctx.ui_rail_set(sdk::RailChip::new("c1", "OK").tone(sdk::Tone::Good).command("cmd"))?;
            ctx.ui_rail_clear("c1")?;
            ctx.ui_panel_set("p1", Some("Title"), sdk::Doc::new(sdk::Node::text("body")))?;
            ctx.ui_open("https://example.com")?;
            Ok(sdk::InitReply::new())
        }
    }

    // Prepare 1 init request + 25 canned responses + 1 shutdown request.
    let mut lines = vec![json!({
        "id": 99,
        "method": "init",
        "params": {
            "protocol": 1,
            "id": "all-calls",
            "dir": "/tmp/p",
            "data_dir": "/tmp/d",
            "settings": {}
        }
    })];
    let replies = [
        json!({ "cursio_version": "0.1.0", "cursio_build": "b", "protocol": 1, "safe_mode": false }),
        json!({ "panes": [] }),
        json!({ "pane": 1 }),
        json!({ "pane": 2, "text": "out" }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "pane": 2 }),
        json!({ "ok": true }),
        json!({ "pane": 3 }),
        json!({ "ok": true }),
        json!({ "panes": [], "timed_out": false }),
        json!({ "ok": true, "chosen": "Approve" }),
        json!({ "ok": true, "chosen": "No" }),
        json!({ "agents": [] }),
        json!({ "explained": [] }),
        json!({ "value": null }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "settings": {} }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "ok": true }),
        json!({ "ok": true }),
    ];
    for (idx, result) in replies.iter().enumerate() {
        lines.push(json!({ "id": idx + 1, "result": result }));
    }
    lines.push(json!({ "id": 100, "method": "shutdown", "params": {} }));

    let mut input = Vec::new();
    for line in &lines {
        input.extend_from_slice(serde_json::to_string(line).unwrap().as_bytes());
        input.push(b'\n');
    }
    let mut reader = Cursor::new(input);
    let mut output = Vec::new();
    sdk::serve(AllCallsPlugin, &mut reader, &mut output).expect("AllCallsPlugin serve should succeed");

    let out_str = String::from_utf8(output).unwrap();
    let sent_requests: Vec<proto::RpcRequest> = out_str
        .lines()
        .filter_map(|line| {
            let v: Value = serde_json::from_str(line).unwrap();
            v.get("method").is_some().then(|| serde_json::from_value(v).unwrap())
        })
        .collect();
    assert_eq!(sent_requests.len(), 25, "expected 25 outgoing host calls");

    for req in &sent_requests {
        let parsed = HostCall::from_rpc(&req.method, &req.params);
        assert!(
            parsed.is_ok(),
            "HostCall::from_rpc rejected SDK call `{}` with params {}: {:?}",
            req.method,
            req.params,
            parsed.err()
        );
    }
}

#[test]
fn serve_handles_refused_host_call_malformed_line_and_panic_in_command() {
    struct PanicPlugin;
    impl sdk::Plugin for PanicPlugin {
        fn init(&mut self, _ctx: &mut sdk::Ctx, _init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
            Ok(sdk::InitReply::new())
        }
        fn command(&mut self, ctx: &mut sdk::Ctx, id: &str, _pane: Option<u32>) -> Result<(), sdk::Error> {
            match id {
                "refused" => ctx.agents_start(sdk::AgentStartOpts::new("claude", "do work")).map(|_| ()),
                "boom" => panic!("deliberate panic in command"),
                other => Err(sdk::Error::unknown_method(format!("unknown `{other}`"))),
            }
        }
    }

    // 1. Refused host call + panic in command.
    let lines = [
        json!({
            "id": 1,
            "method": "command",
            "params": { "id": "refused" }
        }),
        json!({
            "id": 1,
            "error": { "code": sdk::ERR_REFUSED, "message": "safe mode refuses agents.start" }
        }),
        json!({
            "id": 2,
            "method": "command",
            "params": { "id": "boom" }
        }),
    ];
    let mut input = Vec::new();
    for line in &lines {
        input.extend_from_slice(serde_json::to_string(line).unwrap().as_bytes());
        input.push(b'\n');
    }
    let mut reader = Cursor::new(input);
    let mut output = Vec::new();
    let err = sdk::serve(PanicPlugin, &mut reader, &mut output).expect_err("panic in command should end serve");
    assert_eq!(err.code, "panic");
    assert!(err.message.contains("deliberate panic in command"), "got: {err}");

    let frames: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    // Frame 0: outgoing `agents.start` request; Frame 1: error response for command id=1 (`refused`);
    // Frame 2: error response for command id=2 (`panic`).
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[1]["id"], json!(1));
    assert_eq!(frames[1]["error"]["code"], json!(sdk::ERR_REFUSED));
    assert_eq!(frames[2]["id"], json!(2));
    assert_eq!(frames[2]["error"]["code"], json!("panic"));

    // 2. Malformed JSON line.
    let mut bad_reader = Cursor::new(b"{not valid json\n".to_vec());
    let mut bad_output = Vec::new();
    let bad_err = sdk::serve(PanicPlugin, &mut bad_reader, &mut bad_output)
        .expect_err("malformed line should return error");
    assert_eq!(bad_err.code, sdk::ERR_BAD_PARAMS);
}

#[test]
fn an_open_is_read_as_the_host_writes_it_and_answered_with_a_document_and_words_for_the_composer_go_as_the_request_the_host_reads() {
    struct Buttons;
    impl sdk::Plugin for Buttons {
        fn init(&mut self, _ctx: &mut sdk::Ctx, _init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
            Ok(sdk::InitReply::new())
        }
        fn command(&mut self, ctx: &mut sdk::Ctx, id: &str, pane: Option<u32>) -> Result<(), sdk::Error> {
            match (id, pane) {
                ("review", Some(pane)) => ctx.compose_insert(pane, "Review PR 12"),
                _ => Err(sdk::Error::bad_params("a button of a pane")),
            }
        }
        fn open(&mut self, _ctx: &mut sdk::Ctx, call: sdk::OpenCall) -> Result<sdk::Doc, sdk::Error> {
            match call.id.as_str() {
                "tables" => Ok(sdk::Doc::new(sdk::Node::text(format!("{} in pane {:?}", call.path, call.pane)))),
                other => Err(sdk::Error::bad_params(format!("no opener `{other}`"))),
            }
        }
    }
    // What the host writes for an `open` is `proto::OpenParams`: the SDK reads it, with and without a pane.
    let opened = serde_json::to_value(proto::OpenParams { id: "tables".into(), path: "/p/My Data/a b.SQLITE".into(), pane: Some(3) }).unwrap();
    let opened_without_pane = serde_json::to_value(proto::OpenParams { id: "tables".into(), path: "/p/c.db".into(), pane: None }).unwrap();
    let wrong = json!({ "id": "other", "path": "/p/c.db" });
    let lines = [
        json!({ "id": 10, "method": "open", "params": opened }),
        json!({ "id": 11, "method": "open", "params": opened_without_pane }),
        json!({ "id": 12, "method": "open", "params": wrong }),
        json!({ "id": 13, "method": "command", "params": { "id": "review", "pane": 3 } }),
        // The plugin asks the host for `ui.compose.insert` as its first request (id 1) and waits for this answer.
        json!({ "id": 1, "result": { "ok": true } }),
        json!({ "id": 14, "method": "command", "params": { "id": "review" } }),
        json!({ "id": 15, "method": "shutdown", "params": {} }),
    ];
    let mut input = Vec::new();
    for line in &lines {
        input.extend_from_slice(serde_json::to_string(line).unwrap().as_bytes());
        input.push(b'\n');
    }
    let mut output = Vec::new();
    sdk::serve(Buttons, &mut Cursor::new(input), &mut output).expect("serve");
    let frames: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let answer = |id: i64| frames.iter().find(|frame| frame["id"] == json!(id) && frame.get("method").is_none()).unwrap_or_else(|| panic!("no answer {id}: {frames:?}"));

    let doc = &answer(10)["result"]["doc"];
    let news = tsp::panel::news(doc).expect("a document that the host takes");
    let mut drawn = tsp::Doc::default();
    drawn.apply_native(&news);
    assert!(tsp::panel::describe(&drawn).contains("/p/My Data/a b.SQLITE in pane Some(3)"), "{doc}");
    assert!(tsp::panel::describe(&{
        let mut other = tsp::Doc::default();
        other.apply_native(&tsp::panel::news(&answer(11)["result"]["doc"]).unwrap());
        other
    })
    .contains("/p/c.db in pane None"));
    assert!(answer(12)["error"]["message"].as_str().unwrap().contains("no opener `other`"));

    // The words go out as a request of the host's own kind, with the pane and the text, and the command is answered ok.
    let asked = frames.iter().find(|frame| frame["method"] == json!("ui.compose.insert")).expect("the request");
    assert_eq!(
        HostCall::from_rpc("ui.compose.insert", &asked["params"]).unwrap(),
        HostCall::UiComposeInsert { pane: 3, text: "Review PR 12".into() }
    );
    assert_eq!(answer(13)["result"], json!({ "ok": true }));
    assert!(answer(14)["error"].is_object(), "a command that names no pane has none to put words in");
    assert_eq!(frames.iter().filter(|frame| frame["method"] == json!("ui.compose.insert")).count(), 1, "one request, for the one command that had a pane");
    // The default of a plugin that says nothing of `open` is that it cannot.
    struct Plain;
    impl sdk::Plugin for Plain {
        fn init(&mut self, _ctx: &mut sdk::Ctx, _init: sdk::Init) -> Result<sdk::InitReply, sdk::Error> {
            Ok(sdk::InitReply::new())
        }
    }
    let mut output = Vec::new();
    let line = format!("{}\n", json!({ "id": 3, "method": "open", "params": { "id": "tables", "path": "/p/a.db" } }));
    sdk::serve(Plain, &mut Cursor::new(line.into_bytes()), &mut output).expect("serve");
    let reply: Value = serde_json::from_str(String::from_utf8(output).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], json!(sdk::ERR_UNKNOWN_METHOD));
}

#[test]
fn the_builders_of_a_button_a_table_a_choice_and_a_switch_make_nodes_that_tsp_reads() {
    let doc = sdk::Doc::new(sdk::Node::col([
        sdk::Node::button("Merge", "merge").id("merge").tone(sdk::Tone::Accent),
        sdk::Node::table(["PR", "State"]).align(1, "end").text_row(["#12", "open"]).text_row(["#13", "merged"]).id("prs"),
        sdk::Node::select("sort", "new", [("new", "Newest"), ("old", "Oldest")]),
        sdk::Node::switch("drafts", "Drafts", true, "toggle-drafts").disabled(false),
    ]));
    let news = tsp::panel::news(&doc.to_value()).expect("a document tsp takes");
    let mut held = tsp::Doc::default();
    held.apply_native(&news);
    let surface = held.live().expect("a surface");
    let kind = |id: &str| surface.nodes.get(id).map(|node| node.kind.as_str());
    assert_eq!((kind("merge"), kind("prs"), kind("sort"), kind("drafts")), (Some("button"), Some("table"), Some("select"), Some("switch")));
    assert_eq!(surface.nodes["merge"].props["actions"]["click"], json!("merge"));
    assert_eq!(surface.nodes["prs"].props["cols"][1]["align"], json!("end"));
    assert_eq!(surface.nodes["prs"].props["rows"], json!([["#12", "open"], ["#13", "merged"]]));
    assert_eq!(surface.nodes["sort"].props["choices"][1], json!({ "id": "old", "label": "Oldest" }));
    assert_eq!(surface.nodes["drafts"].props["value"], json!(true));
}
