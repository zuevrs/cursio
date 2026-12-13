//! The tool of pi's extension that asks the person (`extensions/pi.ts`) and the card of pi's own protocol that makes it possible (`pi_rpc::SPEC`). The card says that pi takes Cursio's tools at the Thread's address and has
//! no question tool of its own (the card of pi itself is the adapter's and says what it always did); the word that tells the extension that there is an address is put on the start of that road alone; the words of the
//! tool are the ones that the address lists for it; and the extension, run under node as pi runs it, puts the questions to a REAL door of a Thread, at the address that the REAL bridge tells it, several questions in one
//! call, and puts them again when the hold of the door ended with the person not answered yet. No pi runs, and nothing is written outside a scratch folder.

use super::*;
use crate::acp::pi_rpc::PiRpcBridge;
use crate::mcp::Cancel;
use crate::mcp::ask::{Answer, Asker, Question, Said};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

fn line(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_road_that_cursio_drives_gives_pi_its_tools_at_an_address_and_lacks_a_question_tool_while_the_adapters_road_and_the_card_of_pi_say_what_they_always_did() {
    let road = acp_vendor(&line(&["pi", "--mode", "rpc"]), "pi", false).expect("a card for the line of pi's own protocol");
    assert_eq!((road.id, road.tools_door, road.lacks_question_tool, road.refuses_programs), (VendorId::Pi, ToolsDoor::Http, true, false));
    for adapter in [line(&["pi-acp"]), line(&["npx", "-y", "pi-acp@0.0.35"]), line(&["sh", "-c", "pi-acp"])] {
        let card = acp_vendor(&adapter, "pi", false).expect("a card for the adapter's line");
        assert_eq!((card.id, card.tools_door, card.lacks_question_tool), (VendorId::Pi, ToolsDoor::Stdio, false), "{adapter:?}");
    }
    let own = VendorId::Pi.spec();
    assert_eq!((own.tools_door, own.lacks_question_tool, own.refuses_programs), (ToolsDoor::Stdio, false, false), "the card of pi is the adapter's");
}

#[test]
fn only_the_start_of_pis_own_protocol_with_tools_of_cursios_is_given_the_word_that_the_extension_reads() {
    use super::pi_rpc::{ASKS_ENV, asks_env};
    let given = Some((ASKS_ENV, "1"));
    for level in ["read", "panes", "all"] {
        assert_eq!(asks_env(&line(&["pi", "--mode", "rpc"]), level), given, "{level}");
    }
    assert_eq!(asks_env(&line(&["pi", "--mode=rpc"]), "panes"), given);
    assert_eq!(asks_env(&line(&["/opt/homebrew/bin/pi", "--mode", "rpc", "--session", "abc"]), "panes"), given);
    assert_eq!(asks_env(&line(&["pi", "--mode", "rpc"]), "none"), None, "a Thread with no tools of Cursio's has no address to put a question at");
    for other in [line(&["pi-acp"]), line(&["npx", "-y", "pi-acp@0.0.35"]), line(&["pi"]), line(&["omp", "--mode", "rpc"]), line(&["claude"]), Vec::new()] {
        assert_eq!(asks_env(&other, "panes"), None, "{other:?}");
    }
}

/// The tool that the extension registers, as its file holds it between two marks: strict JSON, so that a test reads it with no parser of TypeScript.
fn tool_of_the_extension() -> Value {
    let source = crate::plugins::Which::Pi.source();
    let after = source.split_once("const ASK_TOOL = ").expect("the tool is in the extension").1;
    let (text, _) = after.split_once("};\n// cursio-ask-tool:end").expect("the tool ends at its mark");
    serde_json::from_str(&format!("{text}}}")).expect("the tool is strict JSON")
}

#[test]
fn the_words_of_the_tool_in_the_extension_are_the_ones_that_the_address_lists_for_it_and_the_two_names_that_meet_are_one() {
    let listed = crate::mcp::ask::listed_for(None);
    let held = tool_of_the_extension();
    for key in ["name", "title", "description", "inputSchema"] {
        assert_eq!(held[key], listed[key], "{key}: the extension holds what the address lists, word for word");
    }
    let source = crate::plugins::Which::Pi.source();
    assert!(source.contains(&format!("process.env.{} === \"1\"", pi_rpc::ASKS_ENV)), "the word that the card's road puts on the start is the one the extension reads");
    assert!(source.contains(&format!("const ADDRESS_DIALOG = \"{}\";", pi_rpc::DOOR_DIALOG)), "the dialog that the extension asks is the one that the bridge answers");
}

/// The person at the other end of the door: it answers the first row of every question, or lets the hold of a call end with nothing answered, and remembers what it was asked.
#[derive(Debug, Default)]
struct Person {
    /// The ids of the questions of each call that reached the person, in the order of the calls.
    asked: Mutex<Vec<Vec<String>>>,
    /// The next call is one whose hold ends with the person not answered yet.
    holds_once: AtomicBool,
}

impl Person {
    fn calls(&self) -> Vec<Vec<String>> {
        self.asked.lock().unwrap().clone()
    }
}

impl Asker for Person {
    fn ask(&self, questions: &[Question], _cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        self.asked.lock().unwrap().push(questions.iter().map(|question| question.id.clone()).collect());
        if self.holds_once.swap(false, Ordering::SeqCst) {
            return Ok(Said::Pending);
        }
        let answers = questions
            .iter()
            .map(|question| Answer { id: question.id.clone(), selected: question.options.iter().take(1).map(|option| option.label.clone()).collect(), custom: None })
            .collect();
        Ok(Said::Answers(answers))
    }
}

/// What the bridge tells the extension when it asks where the tools of the Thread are, once the request that began the session has named the address `door`: the value of its answer, as one line of JSON.
fn told_by_the_bridge(door: &Value) -> Option<String> {
    let mut bridge = PiRpcBridge::new();
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1}}).to_string());
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/work", "mcpServers": [door]}}).to_string());
    let dialog = json!({"type": "extension_ui_request", "id": "d1", "method": "input", "title": pi_rpc::DOOR_DIALOG, "placeholder": ""}).to_string();
    let (to_pi, to_engine) = bridge.from_pi(&dialog)?;
    assert!(to_engine.is_empty(), "nothing of it goes to the engine: no card is made of the dialog");
    let reply: Value = serde_json::from_str(to_pi.first()?).ok()?;
    reply["value"].as_str().map(str::to_string)
}

#[cfg(unix)]
#[test]
fn the_extension_puts_several_questions_in_one_call_to_a_real_door_at_the_address_that_the_bridge_tells_and_goes_on_waiting_when_the_hold_ends() {
    let Some(node) = ["node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
        .into_iter()
        .find(|bin| std::process::Command::new(bin).arg("-v").output().is_ok_and(|o| o.status.success()))
    else {
        return;
    };
    let person = Arc::new(Person::default());
    let asker: Arc<dyn Asker> = person.clone();
    let door = match crate::mcp_http::open(crate::mcp_http::Wish { args: vec!["--panes".to_string()], pane: None, asker: Some(asker) }) {
        Ok(door) => door,
        Err(why) => {
            eprintln!("SKIPPED: no door can be opened here: {why}");
            return;
        }
    };
    let told = told_by_the_bridge(&door.entry("cursio")).expect("the bridge tells the address of a Thread that was given one");

    let dir = crate::testkit::scratch::fresh("pi-ask");
    let extension = dir.join("cursio.ts");
    std::fs::write(&extension, crate::plugins::Which::Pi.source()).unwrap();
    // The tools of `cursio mcp` that the extension lists as it is read: one, so that the tool that asks is seen to stand beside them. A shell script and not a node program, as the other tests of this extension have it.
    let fake_cursio = dir.join("fake-cursio");
    crate::testkit::stage::executable(
        &fake_cursio,
        r#"#!/bin/sh
read line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"pane_list","description":"lists panes","inputSchema":{"type":"object","properties":{}}}]}}'
"#,
    );
    crate::testkit::stage::first_run(&fake_cursio);
    // What pi does with an extension: reads it, takes the tools it registers, and gives a tool's call the context that holds the dialogs. The watchdog is for a call that nothing answers.
    let runner = dir.join("run.mjs");
    std::fs::write(
        &runner,
        format!(
            r#"import ext from {extension:?};
setTimeout(() => {{ console.log(JSON.stringify({{ timedOut: true }})); process.exit(3); }}, 30000).unref();
const tools = new Map();
ext({{ registerTool(def) {{ tools.set(def.name, def); }}, on() {{}} }});
const registered = [...tools.keys()];
const tool = tools.get("ask_user_question");
if (!tool) {{ console.log(JSON.stringify({{ registered }})); process.exit(0); }}
const said = process.env.ADDRESS;
const context = {{ ui: {{ input: async (title) => (title === "cursio:door" ? said : undefined) }} }};
const result = await tool.execute("call-1", JSON.parse(process.env.QUESTIONS), undefined, undefined, context);
console.log(JSON.stringify({{ registered, result }}));
process.exit(0);
"#,
            extension = extension.to_string_lossy()
        ),
    )
    .unwrap();
    let run = |envs: &[(&str, &str)]| -> Value {
        let mut cmd = std::process::Command::new(node);
        cmd.arg(&runner).env("CURSIO_BIN", &fake_cursio);
        for gone in ["CURSIO_TOOLS", "CURSIO_PI_ASKS", "CURSIO_CHAT", "CURSIO_MCP_ARGS", "CURSIO_CONFIG", "CURSIO_PANE", "WARP_CLI_AGENT_PROTOCOL_VERSION", "ADDRESS", "QUESTIONS"] {
            cmd.env_remove(gone);
        }
        for (key, value) in envs {
            cmd.env(key, value);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap_or_else(|why| panic!("{why}: {}", String::from_utf8_lossy(&out.stdout)))
    };
    let text_of = |said: &Value| said["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();

    let questions = json!({"questions": [
        {"id": "colour", "header": "Colour", "question": "Which colour should the button be?", "options": [{"label": "Green", "description": "the calm one"}, {"label": "Red"}]},
        {"id": "ship", "question": "Ship it?", "options": [{"label": "Yes"}, {"label": "No"}]},
    ]})
    .to_string();
    let thread = [("CURSIO_TOOLS", "panes"), ("CURSIO_PI_ASKS", "1"), ("QUESTIONS", questions.as_str())];
    let with_address = [thread[0], thread[1], thread[2], ("ADDRESS", told.as_str())];
    let both_answered = json!({"answers": [{"id": "colour", "selected": ["Green"]}, {"id": "ship", "selected": ["Yes"]}]});

    // 1. Two questions put at once are one call at the door, which the person is asked once; what comes back is the tool's own result, and the tool stands beside those of `cursio mcp`.
    let said = run(&with_address);
    assert_eq!(said["registered"], json!(["pane_list", "ask_user_question"]), "{said}");
    assert!(said["result"]["isError"].is_null(), "{said}");
    assert_eq!(serde_json::from_str::<Value>(&text_of(&said)).expect("JSON"), both_answered, "{said}");
    assert_eq!(person.calls(), [["colour", "ship"]], "both questions were put in ONE call");

    // 2. A hold that ended with the person not answered yet is put again: the same two questions, and the agent sees only the answer.
    person.holds_once.store(true, Ordering::SeqCst);
    let said = run(&with_address);
    assert_eq!(serde_json::from_str::<Value>(&text_of(&said)).expect("JSON"), both_answered, "{said}");
    assert_eq!(person.calls(), [["colour", "ship"], ["colour", "ship"], ["colour", "ship"]], "the question was put twice for the second run, the same");

    // 3. Where the bridge has told no address (the dialog is not answered) the agent is told so in words, and the person is asked nothing.
    let said = run(&thread);
    assert_eq!(said["result"]["isError"], true, "{said}");
    assert!(text_of(&said).contains("no one to put a question to"), "{said}");
    assert_eq!(person.calls().len(), 3, "nobody was asked");

    // 4. An address with a key that the door does not take is told as a question that could not be put, and nobody was asked.
    let wrong = json!({"url": serde_json::from_str::<Value>(&told).expect("JSON")["url"], "authorization": format!("Bearer {}", "0".repeat(64))}).to_string();
    let said = run(&[thread[0], thread[1], thread[2], ("ADDRESS", wrong.as_str())]);
    assert_eq!(said["result"]["isError"], true, "{said}");
    assert!(text_of(&said).starts_with("The question could not be put"), "{said}");
    assert_eq!(person.calls().len(), 3, "a door that does not know the key put nothing to the person");

    // 5. Not on the adapter's road (no word of an address): the tool is not registered, and what `cursio mcp` lists is as it was.
    let said = run(&[thread[0], thread[2]]);
    assert_eq!(said["registered"], json!(["pane_list"]), "{said}");
}
