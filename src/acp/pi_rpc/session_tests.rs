//! The session of a Thread on pi's own protocol: how it opens from what `get_state`, `get_available_models` and `get_commands` say, what the model chip and the effort slider are given,
//! how a signed-out pi asks for the sign-in door, and how a session is begun again or gone back to. A stand-in of pi answers (`stand_in`); no real pi runs.

use super::stand_in::*;
use super::*;
use crate::acp::tests::{commands_told, picked};

#[test]
fn the_bridge_answers_initialize_itself_and_says_that_a_message_can_go_into_a_run_and_that_a_session_can_be_gone_back_to() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(1, "initialize", json!({"protocolVersion": 1})));
    assert!(to_pi.is_empty(), "nothing is asked of pi to say what the bridge is: {to_pi:?}");
    let result = answer_to(&to_engine, 1).expect("an answer").expect("not a failure");
    assert_eq!(result["protocolVersion"], PROTOCOL);
    assert_eq!(result["_meta"]["steering"]["supported"], true, "the engine asks the request that takes a message into a run only of an agent that says so");
    assert_eq!(result["agentCapabilities"]["loadSession"], true);
    assert_eq!(result["agentCapabilities"]["promptCapabilities"]["image"], true);
    let door = &result["authMethods"][0];
    assert_eq!(door["id"], "pi_terminal_login");
    assert_eq!(door["_meta"]["terminal-auth"]["command"], "pi", "the sign-in is pi's own program at a terminal, never the line that runs the protocol");
}

#[test]
fn a_session_opens_from_the_state_the_models_and_the_commands_of_pi_and_its_id_is_the_one_pi_gives() {
    let mut rig = Rig::new(None);
    rig.up();
    // pi answers in the order it was asked, and the session is open when its state and its models are in: the commands and the figures follow it, each asked once.
    let mut asked = rig.kinds();
    assert_eq!(asked[0], "get_state");
    asked.sort();
    assert_eq!(asked, ["get_available_models", "get_available_thinking_levels", "get_commands", "get_session_stats", "get_state"], "what is asked to open a session, once each");
    let told = rig.talk.heard();
    let hello = told.iter().find_map(|event| match event {
        chat::Event::Hello { session, .. } => session.clone(),
        _ => None,
    });
    assert_eq!(hello.as_deref(), Some("11111111-2222-3333-4444-555555555555"), "the session is the one pi says it is in: {told:?}");
    assert_eq!(picked(&told, "model"), "anthropic/claude-sonnet-4-5");
    assert_eq!(picked(&told, "thought_level"), "medium");
    let model = settings_of(&told, "model");
    assert_eq!(model.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["anthropic/claude-sonnet-4-5", "openai/gpt-5.2", "openrouter/vendor/plain"]);
    assert_eq!(model.category, "model");
    // The ids are the adapter's (`model`, `thought_level`), and a model's name is `provider/name` as the adapter words it, so that the chip says the same on both roads.
    assert_eq!(model.choices.iter().map(|choice| choice.name.as_str()).collect::<Vec<_>>(), ["anthropic/Claude Sonnet 4.5", "openai/GPT-5.2", "openrouter/Plain"]);
    let effort = settings_of(&told, "thought_level");
    assert_eq!(effort.category, "thought_level");
    assert_eq!(effort.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["off", "low", "medium", "high"], "the levels are the ones that pi says the model takes");
    let names: Vec<String> = commands_told(&told).expect("the commands").into_iter().map(|command| command.name).collect();
    assert_eq!(
        names,
        ["review", "skill:deploy", "stats", "compact", "autocompact", "export", "session", "name"],
        "every kind of command that pi lists is in the slash list, and /compact, /autocompact, /export, /session and /name are the bridge's own (mended to the new fact: the adapter's commands are listed on this road too)"
    );
    let usage = told.iter().find_map(|event| match event {
        chat::Event::Usage { used, size, .. } => Some((*used, *size)),
        _ => None,
    });
    assert_eq!(usage, Some((1500, 200000)), "the ring of the context is told from the stats: {told:?}");
}

fn settings_of(told: &[chat::Event], id: &str) -> chat::Setting {
    crate::acp::tests::settings_told(told).into_iter().find(|setting| setting.id == id).unwrap_or_else(|| panic!("a setting {id} in {told:?}"))
}

#[test]
fn a_model_that_does_not_reason_has_the_one_level_off_and_a_name_with_a_slash_keeps_its_provider() {
    let mut rig = Rig::new(None);
    rig.pi.model = model("openrouter", "vendor/plain", "Plain", false);
    rig.pi.thinking = "off".into();
    rig.up();
    let told = rig.talk.heard();
    assert_eq!(picked(&told, "model"), "openrouter/vendor/plain");
    assert_eq!(settings_of(&told, "thought_level").choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["off"]);
}

#[test]
fn the_model_chip_sets_the_model_and_the_slider_sets_the_level_and_each_answer_says_what_pi_has_now() {
    let mut rig = Rig::new(None);
    rig.up();
    rig.talk.heard();
    rig.talk.says(chat::Input::Set { id: "model".into(), value: "openai/gpt-5.2".into() });
    rig.serve();
    let set = rig.commands_of("set_model");
    assert_eq!(set.len(), 1, "{:?}", rig.kinds());
    assert_eq!((set[0]["provider"].as_str(), set[0]["modelId"].as_str()), (Some("openai"), Some("gpt-5.2")));
    let told = rig.talk.heard();
    assert_eq!(picked(&told, "model"), "openai/gpt-5.2", "the chip says the model pi has on: {told:?}");
    rig.talk.says(chat::Input::Set { id: "thought_level".into(), value: "high".into() });
    rig.serve();
    let level = rig.commands_of("set_thinking_level");
    assert_eq!(level.len(), 1);
    assert_eq!(level[0]["level"], "high");
    assert_eq!(picked(&rig.talk.heard(), "thought_level"), "high");
    // A model that cannot reason brings the level to off, and the slider says so after pi says it (`get_state` is asked after a change).
    rig.talk.says(chat::Input::Set { id: "model".into(), value: "openrouter/vendor/plain".into() });
    rig.serve();
    let told = rig.talk.heard();
    assert_eq!(picked(&told, "model"), "openrouter/vendor/plain");
    assert_eq!(picked(&told, "thought_level"), "off", "the slider follows the model: {told:?}");
    assert_eq!(settings_of(&told, "thought_level").choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["off"], "and offers the levels of the model that is on now");
    assert_eq!(rig.commands_of("get_available_thinking_levels").len(), 3, "once to open the session and once after each change of model");
}

#[test]
fn a_model_is_set_by_the_provider_and_the_id_that_pi_listed_it_with_and_not_by_where_a_slash_is() {
    let mut rig = Rig::new(None);
    // A provider that is named by the address of its endpoint, and a model that pi lists with no provider at all: pi finds the first by that provider and the second by its id alone.
    let mut bare = model("", "bare-model", "Bare", false);
    bare.as_object_mut().expect("a model is an object").remove("provider");
    rig.pi.models.push(model("my.host:8080/v1", "local-model", "Local", false));
    rig.pi.models.push(bare);
    rig.up();
    rig.talk.heard();
    for (value, provider, id) in [("my.host:8080/v1/local-model", Some("my.host:8080/v1"), "local-model"), ("bare-model", None, "bare-model"), ("openrouter/vendor/plain", Some("openrouter"), "vendor/plain")] {
        rig.talk.says(chat::Input::Set { id: "model".into(), value: value.into() });
        rig.serve();
        let sent = rig.commands_of("set_model").pop().expect("the model was asked of pi");
        assert_eq!((sent.get("provider").and_then(Value::as_str), sent["modelId"].as_str()), (provider, Some(id)), "{value}: {sent}");
        assert_eq!(picked(&rig.talk.heard(), "model"), value, "the chip says the model pi has on");
    }
}

#[test]
fn a_pi_that_does_not_say_its_levels_leaves_the_slider_with_the_six_that_its_flag_names() {
    let mut rig = Rig::new(None);
    rig.pi.refuses.insert("get_available_thinking_levels".into(), "Unknown command: get_available_thinking_levels".into());
    rig.up();
    let told = rig.talk.heard();
    assert_eq!(
        settings_of(&told, "thought_level").choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(),
        ["off", "minimal", "low", "medium", "high", "xhigh"],
        "a pi that cannot list the levels still opens the session"
    );
    // pi's words with a first letter that is not a letter of ASCII make a name and no panic.
    let mut bridge = PiRpcBridge::new();
    bridge.levels = Some(vec!["\u{e9}norme".to_string(), "off".to_string()]);
    let options = bridge.config_options();
    let level = options.iter().find(|option| option["id"] == "thought_level").expect("the level option");
    assert_eq!(level["options"][0]["name"], "\u{c9}norme");
}

#[test]
fn a_level_is_taken_when_the_model_takes_it_in_pis_own_word_and_not_when_only_the_flag_names_it() {
    let mut bridge = PiRpcBridge::new();
    bridge.levels = Some(vec!["off".to_string(), "turbo".to_string()]);
    let set = |bridge: &mut PiRpcBridge, id: u64, level: &str| from_engine(bridge, &engine_request(id, "session/set_config_option", json!({"sessionId": "s", "configId": "thought_level", "value": level})));
    let (to_pi, _) = set(&mut bridge, 1, "turbo");
    assert_eq!((to_pi[0]["type"].as_str(), to_pi[0]["level"].as_str()), (Some("set_thinking_level"), Some("turbo")), "a word of pi's own that the flag does not name is a level");
    let (to_pi, to_engine) = set(&mut bridge, 2, "xhigh");
    assert!(to_pi.is_empty(), "a level that the flag names and this model does not take is not sent: {to_pi:?}");
    assert!(answer_to(&to_engine, 2).expect("an answer").is_err());
    // Where pi did not say the levels, the six of the flag are the ones.
    let mut plain = PiRpcBridge::new();
    let (to_pi, _) = set(&mut plain, 3, "xhigh");
    assert_eq!(to_pi[0]["level"], "xhigh");
}

#[test]
fn a_model_that_pi_does_not_have_and_a_level_that_it_does_not_take_are_refused_and_nothing_is_changed() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(7, "session/set_config_option", json!({"sessionId": "s", "configId": "thinking", "value": "ludicrous"})));
    assert!(to_pi.is_empty(), "a level that pi has no word for is not sent: {to_pi:?}");
    assert!(answer_to(&to_engine, 7).expect("an answer").is_err());
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(8, "session/set_config_option", json!({"sessionId": "s", "configId": "model", "value": "no-slash"})));
    assert!(to_pi.is_empty(), "a model with no provider is not sent: {to_pi:?}");
    assert!(answer_to(&to_engine, 8).expect("an answer").is_err());
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(9, "session/set_config_option", json!({"sessionId": "s", "configId": "verbose", "value": "true"})));
    assert!(to_pi.is_empty());
    assert!(answer_to(&to_engine, 9).expect("an answer").is_err(), "pi has no other setting");
    let mut rig = Rig::new(None);
    rig.up();
    rig.talk.heard();
    rig.talk.says(chat::Input::Set { id: "model".into(), value: "openai/missing".into() });
    rig.serve();
    assert_eq!(picked_now_of(&mut rig, "model"), "anthropic/claude-sonnet-4-5", "pi said it has no such model: the chip is as it was");
}

fn picked_now_of(rig: &mut Rig, id: &str) -> String {
    crate::acp::tests::picked_now(&mut rig.talk, id)
}

#[test]
fn a_pi_that_lists_no_model_it_has_a_key_for_asks_for_pis_own_sign_in_and_goes_on_when_it_is_done() {
    let mut rig = Rig::new(None);
    rig.pi.models.clear();
    rig.up();
    let told = rig.talk.heard();
    let (ask, what, title, offers) = crate::acp::tests::ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "pi is not signed in");
    assert_eq!(offers, ["Sign in in a terminal"]);
    rig.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(rig.talk.logins, [(Vec::<String>::new(), Vec::<(String, String)>::new())], "pi's own screen asks for the provider, so nothing is added");
    assert_eq!(rig.talk.login_programs, [Some("pi".to_string())], "pi's own program runs at the terminal, and never the line that speaks the protocol");
    // Signed in: the program is begun again, which is a new bridge, and the session opens.
    rig.begin_again();
    rig.talk.ev(Ev::LoginDone(Ok(())));
    rig.serve();
    let told = rig.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.is_some())), "{told:?}");
    assert_eq!(rig.talk.logins.len(), 1, "the sign-in is not run a second time");
}

#[test]
fn a_session_is_begun_again_with_pis_new_session_and_gone_back_to_by_its_file_and_the_id_pi_says_is_the_threads() {
    let mut bridge = PiRpcBridge::new();
    let ask = |bridge: &mut PiRpcBridge, id: u64, method: &str, params: Value| from_engine(bridge, &engine_request(id, method, params));
    let kinds = |commands: &[Value]| commands.iter().map(|command| command["type"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let on = |provider: &str| json!({"models": [model(provider, "m", "M", true)]});
    // The first session of a program is the one pi started in: it is read, and nothing is begun.
    let (to_pi, _) = ask(&mut bridge, 1, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    assert_eq!(kinds(&to_pi), ["get_state", "get_available_models", "get_available_thinking_levels", "get_commands"]);
    let told = open_answers(&mut bridge, &to_pi, json!({"sessionId": "aaaaaaaa-1111", "model": model("anthropic", "m", "M", true), "thinkingLevel": "low"}), on("anthropic"));
    let opened = answer_to(&told, 1).expect("an answer").expect("opened");
    assert_eq!(opened["sessionId"], "aaaaaaaa-1111");
    // A session begun again is pi's own `new_session`, and its id is the one pi then says.
    let (to_pi, _) = ask(&mut bridge, 2, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    assert_eq!(kinds(&to_pi), ["new_session"]);
    let (next, _) = from_pi(&mut bridge, &json!({"type": "response", "command": "new_session", "success": true, "data": {"cancelled": false}, "id": to_pi[0]["id"]}));
    assert_eq!(kinds(&next), ["get_state", "get_available_models", "get_available_thinking_levels", "get_commands"]);
    let told = open_answers(&mut bridge, &next, json!({"sessionId": "bbbbbbbb-2222", "model": model("anthropic", "m", "M", true)}), on("anthropic"));
    assert_eq!(answer_to(&told, 2).expect("an answer").expect("opened")["sessionId"], "bbbbbbbb-2222");
    // Gone back to a file, pi is asked to switch to it, and the session it says then is the Thread's; a load is told what was said in it too.
    let file = "/pi/sessions/--work--/2026-12-06T10-00-00_cccccccc-3333.jsonl";
    let (to_pi, _) = ask(&mut bridge, 3, "session/load", json!({"sessionId": file, "cwd": "/work", "mcpServers": []}));
    assert_eq!((to_pi[0]["type"].as_str(), to_pi[0]["sessionPath"].as_str()), (Some("switch_session"), Some(file)));
    let (next, _) = from_pi(&mut bridge, &json!({"type": "response", "command": "switch_session", "success": true, "data": {"cancelled": false}, "id": to_pi[0]["id"]}));
    assert_eq!(kinds(&next), ["get_state", "get_available_models", "get_available_thinking_levels", "get_commands", "get_messages"]);
    let told = open_answers(&mut bridge, &next, json!({"sessionId": "cccccccc-3333", "model": model("anthropic", "m", "M", true)}), on("anthropic"));
    assert_eq!(answer_to(&told, 3).expect("an answer").expect("opened")["sessionId"], "cccccccc-3333");
}

/// pi's answers to the commands that open a session, by kind: the state and the models are the test's, and the rest is what pi says by default (its levels, no commands, no messages).
fn open_answers(bridge: &mut PiRpcBridge, commands: &[Value], state: Value, models: Value) -> Vec<Message> {
    let mut told = Vec::new();
    for command in commands {
        let data = match command["type"].as_str().unwrap_or_default() {
            "get_state" => state.clone(),
            "get_available_models" => models.clone(),
            "get_available_thinking_levels" => json!({"levels": ["off", "low"]}),
            "get_commands" => json!({"commands": []}),
            "get_messages" => json!({"messages": []}),
            other => panic!("that is no command that opens a session: {other}"),
        };
        let (_, to_engine) = from_pi(bridge, &json!({"type": "response", "command": command["type"], "success": true, "data": data, "id": command["id"]}));
        told.extend(to_engine);
    }
    told
}

#[test]
fn a_switch_that_pi_cancels_and_a_session_that_has_no_file_are_refused_and_a_newer_request_gives_up_the_older() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, _) = from_engine(&mut bridge, &engine_request(1, "session/load", json!({"sessionId": "/pi/s/x_dddddddd.jsonl", "cwd": "/work"})));
    let (_, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "switch_session", "success": true, "data": {"cancelled": true}, "id": to_pi[0]["id"]}));
    assert!(answer_to(&to_engine, 1).expect("an answer").is_err(), "an extension that cancels the switch leaves the Thread where it was");
    // An id that no file of pi's names, and no path at all.
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(2, "session/load", json!({"sessionId": "zzzz", "cwd": "/work"})));
    assert!(to_pi.is_empty(), "nothing is asked of pi for a session that has no file: {to_pi:?}");
    assert_eq!(answer_to(&to_engine, 2).expect("an answer").expect_err("refused").message, NO_SUCH_SESSION);
    // A second request while the first waits for pi: the first is given up, and only the second is answered.
    let (_, _) = from_engine(&mut bridge, &engine_request(3, "session/new", json!({"cwd": "/work"})));
    let (_, to_engine) = from_engine(&mut bridge, &engine_request(4, "session/new", json!({"cwd": "/work"})));
    assert!(answer_to(&to_engine, 3).expect("the older is answered").is_err());
    assert!(answer_to(&to_engine, 4).is_none());
}

#[test]
fn a_program_started_in_a_session_is_in_it_already_and_a_request_to_go_to_it_is_no_switch() {
    let mut bridge = PiRpcBridge::for_command(&["pi".to_string(), "--mode".to_string(), "rpc".to_string(), "--session".to_string(), "eeeeeeee-5555".to_string()]);
    let (to_pi, _) = from_engine(&mut bridge, &engine_request(1, "session/load", json!({"sessionId": "eeeeeeee-5555", "cwd": "/work"})));
    assert_eq!(
        to_pi.iter().map(|command| command["type"].as_str().unwrap()).collect::<Vec<_>>(),
        ["get_state", "get_available_models", "get_available_thinking_levels", "get_commands", "get_messages"],
        "a load is told what was said, so the messages are read too"
    );
    let mut other = PiRpcBridge::for_command(&["pi".to_string(), "--mode=rpc".to_string(), "--session=ffffffff-6666".to_string()]);
    let (to_pi, _) = from_engine(&mut other, &engine_request(1, "session/resume", json!({"sessionId": "ffffffff-6666", "cwd": "/work"})));
    assert_eq!(to_pi[0]["type"], "get_state");
    assert!(to_pi.iter().all(|command| command["type"] != "get_messages"), "a resume goes on from the session and tells nothing of it: {to_pi:?}");
}

#[test]
fn a_session_file_is_found_by_the_id_in_its_name_and_a_path_is_the_file_itself() {
    let scratch = crate::testkit::scratch::Scratch::new("pi-sessions");
    let folder = scratch.path().join("sessions").join("--work--");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("2026-12-06T10-00-00_aaaaaaaa-bbbb-cccc.jsonl");
    std::fs::write(&file, "{}\n").unwrap();
    assert_eq!(session_file_in(scratch.path(), "aaaaaaaa-bbbb-cccc"), Some(file.clone()));
    assert_eq!(session_file_in(scratch.path(), "aaaaaaaa"), Some(file), "the start of an id is enough, as pi's own list shows it");
    assert_eq!(session_file_in(scratch.path(), "nothing-here"), None);
    assert_eq!(session_file_in(scratch.path(), "../../etc/passwd-and-more"), Some(PathBuf::from("../../etc/passwd-and-more")), "a path is a path: pi reads it, or says it cannot");
    assert_eq!(session_file_in(scratch.path(), "ab"), None, "a short word is no id");
    assert_eq!(session_file_in(scratch.path(), "a b c d e f g h"), None, "a name with a space is neither");
}

#[test]
fn a_session_that_pi_cannot_describe_is_refused_with_its_words() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, _) = from_engine(&mut bridge, &engine_request(2, "session/new", json!({"cwd": "/work", "mcpServers": []})));
    assert_eq!(to_pi.len(), 4, "the state, the models, the levels and the commands: {to_pi:?}");
    let id_of = |command: &Value| command["id"].clone();
    let (_, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "get_state", "success": false, "error": "no session", "id": id_of(&to_pi[0])}));
    assert!(answer_to(&to_engine, 2).is_none(), "it waits for the models too");
    let (_, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "get_available_models", "success": true, "data": {"models": [model("a", "b", "B", true)]}, "id": id_of(&to_pi[1])}));
    assert!(answer_to(&to_engine, 2).is_none(), "and for the levels");
    let (_, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "get_available_thinking_levels", "success": true, "data": {"levels": ["off"]}, "id": id_of(&to_pi[2])}));
    let failure = answer_to(&to_engine, 2).expect("an answer").expect_err("a failure");
    assert_eq!(failure.message, "no session");
}

/// The id of the session that the stand-in says it is in.
const SESSION: &str = "11111111-2222-3333-4444-555555555555";

#[test]
fn a_load_tells_what_was_said_in_the_session_before_it_is_answered_and_a_resume_tells_none() {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "user", "content": "list the files"}),
        json!({"role": "assistant", "content": [
            {"type": "thinking", "thinking": "I will look."},
            {"type": "text", "text": "I will run ls."},
            {"type": "toolCall", "id": "call-1", "name": "bash", "arguments": {"command": "ls"}},
        ]}),
        json!({"role": "toolResult", "toolCallId": "call-1", "toolName": "bash", "isError": false, "content": [{"type": "text", "text": "a.txt\nb.txt"}]}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "Two files."}]}),
        json!({"role": "user", "content": [{"type": "text", "text": "read "}, {"type": "text", "text": "a.txt"}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}]}),
        json!({"role": "toolResult", "toolCallId": "call-2", "toolName": "read", "isError": true, "content": [{"type": "text", "text": "no such file"}]}),
        // A message with nothing in it is not told. A compaction is told as its note (`compaction_replay_tests`), a command that the person ran themselves as the row of a command (`person_command_rows`)
        // and the thought of an answer as a thought (`thought_replay_tests`): this pin said that none of the three was told, and says the new facts.
        json!({"role": "compactionSummary", "summary": "earlier"}),
        json!({"role": "bashExecution", "command": "pwd", "output": "/work"}),
        json!({"role": "assistant", "content": []}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let order: Vec<String> = wire.kept.iter().map(|message| match message {
        Message::Response { id, .. } => format!("answer {id}"),
        Message::Notice { params, .. } => params["update"]["sessionUpdate"].as_str().unwrap_or("?").to_string(),
        _ => "other".to_string(),
    }).collect();
    let told: Vec<&str> = order.iter().map(String::as_str).collect();
    assert_eq!(
        told[..12],
        [
            "user_message_chunk", "agent_thought_chunk", "agent_message_chunk", "tool_call", "tool_call_update", "agent_message_chunk", "user_message_chunk", "tool_call", "tool_call_update",
            "compaction_update", "tool_call", "tool_call_update",
        ],
        "what was said comes in the order it was said: {told:?}"
    );
    assert_eq!(told[12], "answer 1", "and the load is answered after it, not before: {told:?}");
    let updates = updates(&wire.kept);
    assert_eq!(updates[0]["content"]["text"], "list the files");
    assert_eq!(updates[1]["content"]["text"], "I will look.", "pi's thoughts are told again, before the words that they came with");
    assert_eq!(updates[2]["content"]["text"], "I will run ls.");
    // The row of a call is the one that a live call makes: the arguments of the message that made the call, and what the tool returned.
    assert_eq!((updates[3]["title"].as_str(), updates[3]["kind"].as_str(), updates[3]["toolCallId"].as_str()), (Some("bash"), Some("execute"), Some("call-1")));
    assert_eq!(updates[3]["rawInput"]["command"], "ls");
    assert_eq!((updates[4]["status"].as_str(), updates[4]["toolCallId"].as_str()), (Some("completed"), Some("call-1")));
    assert!(updates[4]["content"].to_string().contains("a.txt"));
    assert_eq!(updates[6]["content"]["text"], "read a.txt", "the words of a message of blocks are its text blocks, joined");
    assert_eq!((updates[8]["status"].as_str(), updates[7]["rawInput"].is_null()), (Some("failed"), true), "a call whose arguments were never seen is a row all the same: {updates:?}");
    assert_eq!(updates[9]["status"], "completed", "a compaction that pi made earlier has its note");
    assert_eq!((updates[10]["rawInput"]["command"].as_str(), updates[11]["status"].as_str()), (Some("pwd"), Some("completed")), "a command that the person ran on pi's screen is the row of a command");
    // A resume goes on from the session and says none of it.
    let mut resumed = Wire::started_in(SESSION);
    resumed.pi.history = wire.pi.history.clone();
    resumed.asks(1, "session/resume", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    assert!(resumed.commands_of("get_messages").is_empty());
    assert!(!kinds_of(&updates_of(&resumed)).iter().any(|kind| kind == "user_message_chunk" || kind == "tool_call"), "{:?}", resumed.kept);
}

fn updates_of(wire: &Wire) -> Vec<Value> {
    updates(&wire.kept)
}

#[test]
fn a_session_that_is_too_long_is_told_from_its_latest_messages_and_a_pi_without_the_command_loads_with_nothing_told() {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = (0..MOST_REPLAYED + 5).map(|number| json!({"role": "user", "content": format!("message {number}")})).collect();
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let told = updates(&wire.kept);
    let said: Vec<&Value> = told.iter().filter(|update| update["sessionUpdate"] == "user_message_chunk").collect();
    assert_eq!(said.len(), MOST_REPLAYED, "no more than the latest are told");
    assert_eq!(said[0]["content"]["text"], "message 5", "and they are the latest");
    assert!(wire.answer(1).is_some_and(|answer| answer.is_ok()));
    // An older pi that has no `get_messages` loads the session all the same, and tells nothing.
    let mut older = Wire::started_in(SESSION);
    older.pi.refuses.insert("get_messages".into(), "Unknown command: get_messages".into());
    older.pi.history = vec![json!({"role": "user", "content": "never told"})];
    older.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    assert!(older.answer(1).is_some_and(|answer| answer.is_ok()), "the load is answered: {:?}", older.kept);
    assert!(updates(&older.kept).iter().all(|update| update["sessionUpdate"] != "user_message_chunk"));
}

