//! The files that tell the state of pi and of OpenCode (`extensions/pi.ts`, and the part of OpenCode's plugin that runs in its screen, `extensions/opencode_tui.js`) say it as one escape sequence with a line
//! of JSON in it. A Mac has `/dev/tty` to write it to; Windows has none, and there the files write it to standard output, which a pane's program has on the pseudo-console. On the one PC where the two
//! agents were tried they showed no state, so this follows the words from the files to the reader, by every stop that Cursio has on the way: the files themselves are run under node on a real
//! pseudo-console (a stand-in for the agent that loads them, which gives them the events that the agent gives), what the console hands on is read as `server::read_pane` reads it, the reader of
//! a pane hears each report, and the table of what an agent says (`hooks::warp`) makes the state of it.
//!
//! Where there is no node here the test says `SKIPPED` and ends, as the other tests that run a file of JavaScript do.

use super::passthrough_tests::{commands, shown, End};
use super::win::spawn;
use super::win_tests::{cmd_exe, environment, read_to_the_end, MAKING_A_CONSOLE};
use crate::osc::{self, Heard};
use crate::wire::AgentState;
use std::ffi::OsString;
use std::path::Path;
use std::sync::PoisonError;

/// The sequence that every report is: `OSC 777 ; notify ; warp://cli-agent ; json`.
const REPORT: &str = "777;notify;warp://cli-agent;";

/// Whether a version of node (`v24.1.0`) runs a file of TypeScript as it stands, which pi's extension is: from 22.18 and 23.6 on.
fn runs_typescript(version: &str) -> bool {
    let mut parts = version.trim().trim_start_matches('v').split('.').filter_map(|part| part.parse::<u32>().ok());
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) => major > 23 || (major == 23 && minor >= 6) || (major == 22 && minor >= 18),
        _ => false,
    }
}

fn node() -> Option<String> {
    let found = crate::os_exec::find_program("node", &std::env::var_os("PATH").unwrap_or_default());
    let version = found.as_ref().and_then(|path| crate::os_exec::command(path).arg("--version").output().ok()).map(|done| String::from_utf8_lossy(&done.stdout).into_owned());
    if !version.as_deref().is_some_and(runs_typescript) {
        eprintln!("SKIPPED: no node here that runs the extensions ({version:?})");
        return None;
    }
    found.map(|path| path.to_string_lossy().into_owned())
}

/// The environment of a pane of Cursio that says it hears reports and names a program that is there (`CURSIO_BIN`: the extensions say nothing where it is gone): the person's own, with the
/// variables that make an agent tell Cursio of its tools taken out. The program is one that answers what pi asks of it for the words of the start with nothing and ends.
fn pane_environment() -> Vec<(OsString, OsString)> {
    let mut variables: Vec<(OsString, OsString)> = environment()
        .into_iter()
        .filter(|(name, _)| {
            let name = name.to_string_lossy().to_ascii_uppercase();
            !["CURSIO_BIN", "CURSIO_TOOLS", "CURSIO_CHAT", "CURSIO_MCP_ARGS", "CURSIO_CONFIG", "CURSIO_PANE", "WARP_CLI_AGENT_PROTOCOL_VERSION"].contains(&name.as_str())
        })
        .collect();
    variables.push(("WARP_CLI_AGENT_PROTOCOL_VERSION".into(), "1".into()));
    variables.push(("CURSIO_BIN".into(), cmd_exe().into()));
    variables
}

/// Runs the script on a pseudo-console, as a pane runs a program, and gives the bytes that the console handed on until its screen ended.
fn run_in_a_pane(node: &str, script: &Path, folder: &Path) -> Vec<u8> {
    let arguments = vec![script.to_string_lossy().into_owned()];
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let made = {
        let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
        spawn(node, &arguments, Some(folder), &pane_environment(), 120, 30)
    };
    let (mut process, handle) = made.expect("a console and a program on it");
    let raw = read_to_the_end(&handle).expect("the screen of a program that has ended does end");
    assert_eq!(process.wait().unwrap().code(), Some(0), "{}", shown(&raw));
    raw
}

/// What the console handed on of the reports, in order: the bodies of the sequences, and how each ended.
fn handed_on(raw: &[u8]) -> Vec<(String, End)> {
    commands(raw).into_iter().filter(|(_, body, _)| body.starts_with(REPORT)).map(|(_, body, end)| (body, end)).collect()
}

/// What the reader of a pane hears of the bytes, and what the table of what an agent says makes of each report: the event, and the state with the name of the agent in lower case.
fn heard_as(raw: &[u8]) -> Vec<(String, Option<AgentState>, Option<String>)> {
    osc::Scanner::with_limit(osc::REPORT_LIMIT)
        .hear(raw)
        .into_iter()
        .filter_map(|heard| match heard {
            Heard::Report(json) => Some(json),
            _ => None,
        })
        .map(|json| {
            let report: serde_json::Value = serde_json::from_str(&json).unwrap_or_else(|error| panic!("a report that is no JSON ({error}): {json}"));
            let event = report["event"].as_str().unwrap_or_default().to_string();
            match crate::hooks::warp(&report) {
                crate::hooks::Verdict::Say(told) => (event, told.state, told.agent.map(|name| name.to_ascii_lowercase())),
                _ => (event, None, None),
            }
        })
        .collect()
}

#[test]
fn the_files_that_tell_the_state_of_pi_and_opencode_are_heard_through_this_windows_console_as_the_agent_at_work_and_done() {
    let Some(node) = node() else { return };
    let scratch = crate::testkit::scratch::Scratch::new("state-reports");
    let folder = scratch.create().to_path_buf();

    // pi: the extension is given a place to take hooks, and then what pi gives it as a session starts, a prompt is sent, a run ends and pi settles.
    let extension = folder.join("cursio.ts");
    std::fs::write(&extension, crate::plugins::Which::Pi.source()).unwrap();
    let runner = folder.join("run-pi.mjs");
    std::fs::write(
        &runner,
        format!(
            r#"const ext = (await import({url:?})).default;
const handlers = new Map();
ext({{ on(name, fn) {{ handlers.set(name, fn); }} }});
handlers.get("session_start")({{}}, {{ sessionManager: {{ getSessionId: () => "s1" }} }});
handlers.get("before_agent_start")({{ prompt: "hi", systemPrompt: "You are pi." }});
handlers.get("agent_end")({{ messages: [{{ role: "assistant", content: [{{ type: "text", text: "done" }}] }}] }});
handlers.get("agent_settled")({{}});
"#,
            url = format!("file:///{}", extension.to_string_lossy().replace('\\', "/"))
        ),
    )
    .unwrap();
    let raw = run_in_a_pane(&node, &runner, &folder);
    let handed = handed_on(&raw);
    assert_eq!(handed.len(), 3, "the console handed on all three of pi's reports: {}", shown(&raw));
    assert!(handed.iter().all(|(_, end)| *end == End::Bell), "each ends as it was written: {}", shown(&raw));
    assert_eq!(
        heard_as(&raw),
        [
            ("session_start".to_string(), None, None),
            ("prompt_submit".to_string(), Some(AgentState::Working), Some("pi".to_string())),
            ("stop".to_string(), Some(AgentState::Done), Some("pi".to_string())),
        ],
        "what the reader of a pane makes of pi's words: {}",
        shown(&raw)
    );

    // OpenCode: the part that runs in its screen is given a context that lets it listen, and then the events that the agent sends: a turn begins and succeeds.
    let screen = folder.join("tui.js");
    std::fs::write(&screen, include_str!("../../../extensions/opencode_tui.js")).unwrap();
    let runner = folder.join("run-opencode.mjs");
    std::fs::write(
        &runner,
        format!(
            r#"const plugin = (await import({url:?})).default;
let listener = () => {{}};
plugin.setup({{ location: {{ directory: process.cwd() }}, data: {{ listen: (heard) => {{ listener = heard; return () => {{}}; }} }} }});
listener({{ details: {{ type: "session.execution.started", data: {{ sessionID: "s1" }} }} }});
listener({{ details: {{ type: "session.execution.succeeded", data: {{ sessionID: "s1" }} }} }});
"#,
            url = format!("file:///{}", screen.to_string_lossy().replace('\\', "/"))
        ),
    )
    .unwrap();
    let raw = run_in_a_pane(&node, &runner, &folder);
    let handed = handed_on(&raw);
    assert_eq!(handed.len(), 2, "the console handed on both of OpenCode's reports: {}", shown(&raw));
    assert!(handed.iter().all(|(_, end)| *end == End::Bell), "each ends as it was written: {}", shown(&raw));
    let heard = heard_as(&raw);
    let said: Vec<(&str, Option<AgentState>)> = heard.iter().map(|(event, state, _)| (event.as_str(), *state)).collect();
    assert_eq!(said, [("prompt_submit", Some(AgentState::Working)), ("stop", Some(AgentState::Done))], "what the reader of a pane makes of OpenCode's words: {}", shown(&raw));
    assert!(heard.iter().all(|(_, _, agent)| agent.as_deref() == Some("opencode")), "{heard:?}");
}
