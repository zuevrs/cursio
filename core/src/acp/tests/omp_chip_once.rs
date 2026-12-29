//! The chip of the model says the new model, and only it, from the person's choice to omp's answer, through the engine, the bridge and omp's own words
//! (`fix197`, b829). The real omp 18.14.0 told the window FOUR `settings` events for the model after ONE choice: the new model (the engine tells what
//! was chosen at once), the OLD one twice (the bridge told `model_changed` and `thinking_level_changed` out of a cache that had not learned the model
//! yet), and the new one with the answer. A person saw the chip go back to the old model and come forward again, and `fix192`'s hold of the answer did
//! nothing, because the answer was right; the stale words came before it. omp is a stand-in here that speaks the three frames of its real wire for
//! `set_model`, in the order of that wire: the bridge's own tests are `src/acp/omp_rpc/change_in_flight_tests.rs`.

use super::omp_standin::{omp_rpc_options, work_folder};
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use std::collections::VecDeque;

const OLD: &str = "llm-router/glm-5.3";
const NEW: &str = "llm-router/glm-5.3-flash";

fn glm(id: &str, name: &str) -> Value {
    json!({"provider": "llm-router", "id": id, "name": name, "api": "openai-completions", "reasoning": true, "contextWindow": 200_000})
}

/// omp 18.14.0, as it answers the commands of a Thread's start and one change of the model. For `set_model` it writes what the tap saw: the event with no
/// model, the event with the level, and then the answer with the model that is in use.
fn omp_says(line: &str) -> Vec<String> {
    let Ok(frame) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    let reply = |command: &str, data: Value| json!({"id": frame["id"], "type": "response", "command": command, "success": true, "data": data}).to_string();
    match frame["type"].as_str().unwrap_or_default() {
        "get_available_models" => vec![reply("get_available_models", json!({"models": [glm("glm-5.3", "GLM-5.3 (z.ai)"), glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")]}))],
        "get_available_thinking_levels" => vec![reply("get_available_thinking_levels", json!({"levels": ["off", "low", "medium", "high"]}))],
        "get_available_commands" => vec![reply("get_available_commands", json!({"commands": []}))],
        "get_state" => vec![reply("get_state", json!({"model": glm("glm-5.3", "GLM-5.3 (z.ai)"), "thinkingLevel": "high", "isStreaming": false, "sessionId": "omp-s1"}))],
        "set_model" => vec![
            json!({"type": "model_changed"}).to_string(),
            json!({"type": "thinking_level_changed", "thinkingLevel": "high"}).to_string(),
            reply("set_model", glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")),
        ],
        other => vec![reply(other, json!({}))],
    }
}

/// The engine of a Thread, the bridge and that omp, joined: what one says goes to the next until nothing is said.
struct Chain {
    talk: Talk,
    bridge: OmpRpcBridge,
    /// How many of the lines that the engine wrote have gone through the bridge.
    fed: usize,
}

impl Chain {
    /// The Thread begun the way `cursio acp` begins it.
    fn start() -> Chain {
        let options = omp_rpc_options(&work_folder("omp-chip-once"), None);
        let bridge = OmpRpcBridge::for_command(&crate::acp::cli::command_to_start(&options));
        let mut chain = Chain { talk: Talk::new(options), bridge, fed: 0 };
        chain.talk.ev(Ev::Start);
        chain.run();
        chain
    }

    fn run(&mut self) {
        while self.fed < self.talk.sent.len() {
            let line = self.talk.sent[self.fed].to_string();
            self.fed += 1;
            let (to_rpc, told) = self.bridge.from_engine(&line);
            for message in told {
                self.talk.ev(Ev::Agent(message));
            }
            let mut waiting: VecDeque<String> = to_rpc.into();
            while let Some(line) = waiting.pop_front() {
                for answer in omp_says(&line) {
                    let (more, told) = self.bridge.from_rpc(&answer);
                    waiting.extend(more);
                    for message in told {
                        self.talk.ev(Ev::Agent(message));
                    }
                }
            }
        }
    }
}

/// The model that each `settings` event of `told` says, in the order they came: what the chip showed, one frame after another.
fn model_chips(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Settings { items } => items.iter().find(|item| item.id == "model").map(|item| item.current.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn one_choice_of_the_model_tells_the_chip_the_new_model_once_and_never_the_old_one() {
    let mut chain = Chain::start();
    let at_start = chain.talk.heard();
    assert_eq!(model_chips(&at_start).last().map(String::as_str), Some(OLD), "the Thread starts on the model that omp is on: {at_start:?}");

    chain.talk.says(chat::Input::Set { id: "model".into(), value: NEW.into() });
    assert_eq!(chain.talk.sent.last().expect("a request")["method"], "session/set_config_option");
    chain.run();
    let told = chain.talk.heard();
    // Before the fix there were four: [NEW, OLD, OLD, NEW]. Mended to the new fact (a deliberate change: chips that stand are not told again): the choice, which the engine
    // tells at once, is the one that is left, because the answer says the very same chips. It was [NEW, NEW]; the old model is still never said in between.
    assert_eq!(model_chips(&told), [NEW], "the chip never says the old model between the choice and the answer: {told:?}");
    assert!(chain.talk.plain().contains("model: GLM-5.3-Flash (z.ai)"), "{}", chain.talk.plain());
}
