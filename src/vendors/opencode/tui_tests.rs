//! The part of Cursio's plugin that OpenCode 2 runs in its own screen (`extensions/opencode_tui.js`), run by node with a context of the test's own: the one function
//! it exports is called, the events of a session are given to what it listens with, one by one, and what it says is read back as the reports that it carries. The
//! screen is the program that holds the terminal of the pane, so what is said there is what the pane hears. Where there is no node here the tests say `SKIPPED` and end,
//! as the tests of the other file of JavaScript do. Nothing is said to a terminal of a person's: the runner takes what the part says in both places that it says it in.

use serde_json::{Value, json};
use std::sync::OnceLock;

/// What the part says, as it says it: what every report has, and what is its own.
fn report(event: &str, session: &str, more: Value) -> Value {
    let mut said = json!({"v": 1, "agent": "opencode", "event": event, "session_id": session, "cwd": "/work/proj", "project": "proj"});
    if let (Some(said), Some(more)) = (said.as_object_mut(), more.as_object()) {
        said.extend(more.clone());
    }
    said
}

fn seen(part: &str) -> Option<&'static Value> {
    static RAN: OnceLock<Option<Value>> = OnceLock::new();
    RAN.get_or_init(run_in_node).as_ref().map(|all| &all[part])
}

fn run_in_node() -> Option<Value> {
    let Some(node) = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
        .into_iter()
        .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|done| done.status.success()))
    else {
        eprintln!("SKIPPED: no node here to run the part of the plugin of OpenCode 2 that runs in its screen");
        return None;
    };
    let dir = crate::testkit::scratch::fresh("opencode-tui");
    let part = dir.join("tui.mjs");
    // What the card puts in the folder, not a copy of the file: the part for the screen is the second of its two files.
    let form = super::SPEC.extension.as_ref().and_then(|extension| extension.folder_form).expect("OpenCode has a folder form");
    std::fs::write(&part, form.files.iter().find(|(name, _)| *name == "tui.js").expect("the folder has a tui.js").1).unwrap();
    let runner = dir.join("run.mjs");
    std::fs::write(&runner, RUNNER).unwrap();
    let done = std::process::Command::new(node).arg(&runner).arg(&part).output().unwrap();
    assert!(done.status.success(), "the runner failed: {}", String::from_utf8_lossy(&done.stderr));
    let said = String::from_utf8_lossy(&done.stdout);
    Some(serde_json::from_str(said.trim()).unwrap_or_else(|error| panic!("the runner did not end on a line of JSON ({error}): {said}")))
}

#[test]
fn outside_a_pane_of_cursio_it_listens_to_nothing_and_says_nothing() {
    let Some(outside) = seen("outside") else { return };
    assert_eq!(outside["listening"], json!(false));
    assert_eq!(outside["said"], json!([]));
}

#[test]
fn a_turn_is_told_from_its_start_to_its_stop_with_what_the_agent_answered() {
    let Some(turn) = seen("turn") else { return };
    assert_eq!(*turn, json!([report("prompt_submit", "s1", json!({})), report("stop", "s1", json!({"query": "", "response": "All done."}))]));
}

#[test]
fn a_permission_that_is_asked_is_told_and_so_is_its_answer_but_a_refusal_is_not() {
    let Some(permission) = seen("permission") else { return };
    assert_eq!(
        *permission,
        json!([
            report("permission_request", "s1", json!({"summary": "Wants to run bash: ls", "tool_name": "bash"})),
            report("permission_replied", "s1", json!({})),
        ])
    );
}

#[test]
fn a_turn_that_failed_is_told_as_a_failure_and_that_is_the_only_event_that_is() {
    let Some(failure) = seen("failure") else { return };
    assert_eq!(*failure, json!([report("stop_failure", "s1", json!({"response": "boom", "error_type": "error"}))]));
}

#[test]
fn a_no_to_a_command_ends_the_turn_as_done_and_not_as_an_error() {
    let Some(decline) = seen("decline") else { return };
    assert_eq!(
        *decline,
        json!([
            report("prompt_submit", "s3", json!({})),
            report("permission_request", "s3", json!({"summary": "Wants to run shell: touch hooks-check-opencode.txt", "tool_name": "shell"})),
            report("stop", "s3", json!({"query": "", "response": ""})),
            report("prompt_submit", "s3", json!({})),
            report("stop", "s3", json!({"query": "", "response": "PONG"})),
        ])
    );
}

#[test]
fn a_double_escape_ends_the_turn_as_done_and_does_not_leave_it_working() {
    let Some(escape) = seen("escape") else { return };
    assert_eq!(*escape, json!([report("prompt_submit", "s4", json!({})), report("stop", "s4", json!({"query": "", "response": ""}))]));
}

#[test]
fn a_question_is_told_from_its_form_and_its_answer_too_and_a_form_of_another_kind_is_not_a_question() {
    let Some(question) = seen("question") else { return };
    assert_eq!(
        *question,
        json!([
            report("prompt_submit", "s5", json!({})),
            report("question_asked", "s5", json!({"tool_name": "question"})),
            report("permission_replied", "s5", json!({})),
            report("stop", "s5", json!({"query": "", "response": "You chose red."})),
        ])
    );
}

#[test]
fn a_helper_that_is_interrupted_is_a_helper_that_stopped_and_not_the_end_of_the_agents_turn() {
    let Some(helper) = seen("helper_interrupted") else { return };
    assert_eq!(
        *helper,
        json!([
            report("subagent_start", "h2", json!({"name": "subagent", "query": "Reply with PONG"})),
            report("subagent_stop", "h2", json!({"response": ""})),
        ])
    );
}

#[test]
fn a_helper_is_told_by_its_own_session_and_never_as_the_agent() {
    let Some(helper) = seen("helper") else { return };
    assert_eq!(
        *helper,
        json!([
            report("subagent_start", "h1", json!({"name": "explore", "query": "Look at it"})),
            report("subagent_stop", "h1", json!({"response": "found it"})),
        ])
    );
}

#[test]
fn an_event_that_comes_as_it_is_and_one_that_is_none_of_its_own_are_both_taken_without_a_fault() {
    let Some(shapes) = seen("shapes") else { return };
    assert_eq!(*shapes, json!([report("prompt_submit", "s2", json!({}))]));
}

#[test]
fn the_part_gives_back_what_stops_its_listening_and_a_screen_that_cannot_be_listened_to_is_left_quiet() {
    let Some(ending) = seen("ending") else { return };
    assert_eq!(ending["stopped"], json!(true));
    assert_eq!(ending["no_listen_said"], json!([]));
}

/// The runner, run by node with the path of the part as its one argument; it ends on one line of JSON that holds what each scenario saw.
const RUNNER: &str = r#"import { pathToFileURL } from "node:url";

// What the part says goes to standard output on Windows, which has no /dev/tty: the platform is said to be that, so that nothing reaches the terminal of whoever runs this.
const PREFIX = "\x1b]777;notify;warp://cli-agent;";
Object.defineProperty(process, "platform", { value: "win32" });
const heard = [];
const realWrite = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk) => {
  heard.push(String(chunk));
  return true;
};
const reportOf = (chunk) => (chunk.startsWith(PREFIX) && chunk.endsWith("\x07") ? JSON.parse(chunk.slice(PREFIX.length, -1)) : { unframed: chunk });
const taken = () => heard.splice(0).map(reportOf);

const part = (await import(pathToFileURL(process.argv[2]).href)).default;
const out = {};
let listener = null;
const context = () => ({
  location: { directory: "/work/proj" },
  data: {
    listen: (fn) => {
      listener = fn;
      return () => {
        listener = null;
      };
    },
  },
});

// Outside a pane of Cursio.
delete process.env.WARP_CLI_AGENT_PROTOCOL_VERSION;
part.setup(context());
out.outside = { listening: listener !== null, said: taken() };

// In one.
process.env.WARP_CLI_AGENT_PROTOCOL_VERSION = "1";
const stop = part.setup(context());
const send = (type, data) => listener({ details: { type, data } });

send("session.execution.started", { sessionID: "s1" });
send("session.text.ended", { sessionID: "s1", text: "All done." });
send("session.execution.succeeded", { sessionID: "s1" });
out.turn = taken();

send("permission.asked", { sessionID: "s1", action: "bash", metadata: { command: "ls" } });
send("permission.replied", { sessionID: "s1", reply: "once" });
send("permission.replied", { sessionID: "s1", reply: "reject" });
out.permission = taken();

send("session.execution.failed", { sessionID: "s1", error: { message: "boom" } });
out.failure = taken();

send("session.created", { sessionID: "h1", parentID: "s1", title: "Look at it (@explore subagent)" });
send("session.execution.started", { sessionID: "h1" });
send("session.text.ended", { sessionID: "h1", text: "found it" });
send("session.execution.succeeded", { sessionID: "h1" });
out.helper = taken();

// A helper that a hand interrupts is a helper that stopped (a real helper's title has no name of its agent in it; its agent is in `agent`).
send("session.created", { sessionID: "h2", parentID: "s7", title: "Reply with PONG", agent: "general" });
send("session.execution.started", { sessionID: "h2" });
send("session.execution.interrupted", { sessionID: "h2", reason: "shutdown" });
out.helper_interrupted = taken();

// A No to a command, as 2.4.4 sends it: the answer, the failed call and the failed step (none of them told), and then the turn interrupted with the reason `shutdown`.
send("session.execution.started", { sessionID: "s3" });
send("permission.asked", { id: "per_1", sessionID: "s3", action: "shell", resources: ["touch hooks-check-opencode.txt"], save: ["touch *"], source: { type: "tool", messageID: "msg_1", id: "call_1" } });
send("permission.replied", { sessionID: "s3", requestID: "per_1", reply: "reject" });
send("session.tool.failed", { sessionID: "s3", assistantMessageID: "msg_1", id: "call_1", error: { type: "aborted", message: "The user declined this tool call" }, executed: false });
send("session.step.failed", { sessionID: "s3", assistantMessageID: "msg_1", error: { type: "aborted", message: "Step interrupted" } });
send("session.execution.interrupted", { sessionID: "s3", reason: "shutdown" });
send("session.execution.started", { sessionID: "s3" });
send("session.text.ended", { sessionID: "s3", text: "PONG" });
send("session.execution.succeeded", { sessionID: "s3" });
out.decline = taken();

// A double Escape while the agent answers: the step failed, and the turn interrupted with the reason `user`.
send("session.execution.started", { sessionID: "s4" });
send("session.step.failed", { sessionID: "s4", assistantMessageID: "msg_2", error: { type: "aborted", message: "Step interrupted" } });
send("session.execution.interrupted", { sessionID: "s4", reason: "user" });
out.escape = taken();

// A question, as 2.4.4 sends it: a form whose kind is `question` and whose session is inside it, answered by `form.replied`, whose session is at the top. A form of another kind is no question.
send("session.execution.started", { sessionID: "s5" });
send("form.created", { form: { id: "frm_1", sessionID: "s5", title: "Questions", metadata: { kind: "question", tool: { messageID: "msg_3", id: "call_3" } }, fields: [{ key: "q0", title: "Colour", description: "Which colour do you like?", type: "string", options: [{ value: "Red", label: "Red", description: "Choose red" }, { value: "Blue", label: "Blue", description: "Choose blue" }], custom: true }] } });
send("form.replied", { id: "frm_1", sessionID: "s5", answer: { q0: "Red" } });
send("form.created", { form: { id: "frm_2", sessionID: "s5", title: "Setup", metadata: { kind: "setup" }, fields: [] } });
send("session.text.ended", { sessionID: "s5", text: "You chose red." });
send("session.execution.succeeded", { sessionID: "s5" });
out.question = taken();

listener({ type: "session.execution.started", data: { sessionID: "s2" } });
send("something.else", {});
listener(undefined);
out.shapes = taken();

stop();
out.ending = { stopped: listener === null };

// A context that cannot be listened to.
const broken = part.setup({ location: { directory: "/work/proj" }, data: { listen: () => { throw new Error("no"); } } });
broken();
out.ending.no_listen_said = taken();

realWrite(JSON.stringify(out));
"#;
