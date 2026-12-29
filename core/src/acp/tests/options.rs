use super::*;


#[test]
fn what_can_be_changed_is_told_to_a_window_and_the_user_changes_it() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    let items = settings_told(&talk.heard());
    // What is a choice among values; the values of a group are in one list; what is a switch is a choice of two (On, Off), last.
    assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["mode", "model", "verbose"]);
    assert_eq!(items[2].current, "true");
    assert_eq!(items[2].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["true", "false"]);
    assert_eq!(items[0].current_name(), "Default");
    assert_eq!(items[1].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["m1", "m2"]);
    assert_eq!(items[1].choices.iter().map(|choice| choice.group.as_str()).collect::<Vec<_>>(), ["Group", "Group"]);
    assert_eq!(items[0].choices[1].note, "Read-only planning");
    // A change is asked of the agent, and the window is told that it is so at once.
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": "m2"}));
    assert_eq!(settings_told(&talk.heard())[1].current, "m2");
    // What the agent answers is what the settings are.
    let call = asked["id"].clone();
    let mut after = omps_options();
    after["configOptions"][1]["currentValue"] = json!("m2");
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": after["configOptions"]}}));
    assert!(talk.plain().contains("model: Model Two"), "{}", talk.plain());
    // A value that is none of the values, and the one that is, are no change.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: "nope".into() });
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    talk.says(chat::Input::Set { id: "unknown".into(), value: "x".into() });
    assert_eq!(talk.sent.len(), sent);
    // A window that comes later is told what it is now, with the rest.
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(settings_told(&told)[1].current, "m2");
    assert!(matches!(told[0], chat::Event::Reset), "{told:?}");
}

#[test]
fn the_commands_of_the_agent_are_told_to_a_window_once_and_again_to_one_that_comes_later() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    let list = json!([
        {"name": "compact", "description": "Free up\n room  by summing up"},
        {"name": "/review", "description": "Review a change", "input": {"hint": "a branch or a commit"}},
        {"name": "two words"},
        {"name": ""},
        {"name": "compact", "description": "the same name again"},
    ]);
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
    let told = commands_told(&talk.heard()).expect("the commands are told");
    // A name is a word without its slash, said once; what it does is on one line; what it takes is its hint.
    assert_eq!(
        told,
        vec![
            chat::Command { name: "compact".into(), about: "Free up room by summing up".into(), hint: None },
            chat::Command { name: "review".into(), about: "Review a change".into(), hint: Some("a branch or a commit".into()) },
        ]
    );
    // The same list again is no news.
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
    assert!(commands_told(&talk.heard()).is_none());
    // A window that comes later is told them after what the agent is, and before the conversation.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(commands_told(&again), Some(told));
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    // They are no part of what the screen of the program says.
    assert!(!talk.plain().contains("compact"), "{}", talk.plain());
    // An agent that has none says so, and the window is told that there are none now. Mended to the new fact (a deliberate change, `engine/list_holds.rs`): a list with nothing in it over a whole one is
    // believed when it is said twice in a row, so the first is held and nothing is told of it.
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    assert!(commands_told(&talk.heard()).is_none());
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    assert_eq!(commands_told(&talk.heard()), Some(Vec::new()));
}

#[test]
fn a_change_that_the_agent_refuses_is_undone_and_said() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    assert_eq!(settings_told(&talk.heard())[0].current, "plan");
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such mode"}}));
    let told = talk.heard();
    assert_eq!(settings_told(&told)[0].current, "default");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("no such mode"))), "{told:?}");
}

#[test]
fn the_older_ways_of_saying_modes_and_models_are_changed_the_older_ways() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
        "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}]},
    }));
    let items = settings_told(&talk.heard());
    assert_eq!(items.iter().map(|item| (item.id.as_str(), item.current.as_str())).collect::<Vec<_>>(), [("mode", "ask"), ("model", "a")]);
    talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_mode");
    assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modeId": "code"}));
    let mode_call = talk.sent.last().unwrap()["id"].clone();
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_model");
    assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modelId": "b"}));
    // What the agent says of itself changes them too. Mended to the new fact (a deliberate change, `kept_for`): while the change of the mode waits for its answer, the mode that the person
    // moved off, said by the agent, is what it knew before it took the change and the pick stays; once the agent has answered, the same word is its own.
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Settings { .. })), "the pick stands while it waits");
    talk.hears(json!({"jsonrpc": "2.0", "id": mode_call, "result": {}}));
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
    assert_eq!(settings_told(&talk.heard())[0].current, "ask");
    // An agent that says nothing has nothing to change, and a window is told nothing of it.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Settings { .. })));
}


#[test]
fn omps_model_mode_and_thinking_are_what_omp_says_and_each_change_is_asked_the_way_omp_takes_it() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omp_session("anthropic/claude-sonnet-4-5", "auto", &["minimal", "low", "medium", "high"], "default"));
    let items = settings_told(&talk.heard());
    // All three, by what each is for, in omp's order; the older `modes` that come with them are not a second picker.
    assert_eq!(
        items.iter().map(|item| (item.id.as_str(), item.category.as_str())).collect::<Vec<_>>(),
        [("mode", "mode"), ("model", "model"), ("thinking", "thought_level")]
    );
    assert_eq!(items.iter().map(|item| item.current_name()).collect::<Vec<_>>(), ["Default", "Claude Sonnet 4.5", "Auto"]);
    // The same model by two providers has one name: what tells them apart is the description, `provider/id`, which is also the value.
    let sonnets: Vec<(&str, &str)> =
        items[1].choices.iter().filter(|choice| choice.name == "Claude Sonnet 4.5").map(|choice| (choice.value.as_str(), choice.note.as_str())).collect();
    assert_eq!(sonnets, [("anthropic/claude-sonnet-4-5", "anthropic/claude-sonnet-4-5"), ("openrouter/anthropic/claude-sonnet-4.5", "openrouter/anthropic/claude-sonnet-4.5")]);
    assert_eq!(items[2].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["off", "auto", "minimal", "low", "medium", "high"]);
    assert_eq!((items[2].choices[0].name.as_str(), items[2].choices[1].note.as_str()), ("Off", "Auto-detect per prompt"));
    assert_eq!(items[0].choices[1].note, "Read-only planning mode that drafts a plan to a markdown file before any code changes");

    // The effort is a config option like the other two: there is no `session/set_model` or `set_mode` for omp to be asked.
    talk.says(chat::Input::Set { id: "thinking".into(), value: "high".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "thinking", "value": "high"}));
    assert_eq!(picked(&talk.heard(), "thinking"), "high", "the window is told that it is so at once");
    let high = omp_session("anthropic/claude-sonnet-4-5", "high", &["minimal", "low", "medium", "high"], "default");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": high["configOptions"]}}));
    assert_eq!(picked_now(&mut talk, "thinking"), "high");
    assert!(talk.plain().contains("thinking: high"), "{}", talk.plain());

    // A model whose value has slashes in it is asked for by that value. A model that does not reason has no levels: omp answers
    // with the options as they are now, the effort is Off and the list of it is shorter.
    talk.says(chat::Input::Set { id: "model".into(), value: "openrouter/anthropic/claude-sonnet-4.5".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": "openrouter/anthropic/claude-sonnet-4.5"}));
    talk.heard();
    let plain = omp_session("openrouter/anthropic/claude-sonnet-4.5", "off", &[], "default");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": plain["configOptions"]}}));
    let items = settings_now(&mut talk);
    assert_eq!((items[1].current.as_str(), items[2].current.as_str(), items[2].choices.len()), ("openrouter/anthropic/claude-sonnet-4.5", "off", 2), "{items:?}");

    // omp changes the model by itself (it falls back to another when one fails) and says so as an update of the options.
    talk.update(json!({"sessionUpdate": "config_option_update",
        "configOptions": omp_session("openai/gpt-5.2", "medium", &["low", "medium", "high"], "default")["configOptions"]}));
    let items = settings_now(&mut talk);
    assert_eq!((items[1].current_name(), items[2].current.as_str(), items[2].choices.len()), ("GPT-5.2", "medium", 5), "{items:?}");

    // The mode is asked the same way, and what omp says of it (`current_mode_update`) is the mode.
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!((asked["method"].as_str(), &asked["params"]), (Some("session/set_config_option"), &json!({"sessionId": "s1", "configId": "mode", "value": "plan"})));
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    assert_eq!(picked_now(&mut talk, "mode"), "plan");
    // omp refuses what it does not have (`Unknown ACP model`): the choice goes back, and it is said.
    talk.says(chat::Input::Set { id: "model".into(), value: "anthropic/claude-sonnet-4-5".into() });
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "Internal error", "data": {"details": "Unknown ACP model: anthropic/claude-sonnet-4-5"}}}));
    let told = talk.heard();
    assert_eq!(picked(&told, "model"), "openai/gpt-5.2");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("Unknown ACP model"))), "{told:?}");
    // A window that comes later is told what it all is now.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!((picked(&again, "model"), picked(&again, "mode"), picked(&again, "thinking")), ("openai/gpt-5.2".into(), "plan".into(), "medium".into()));
}

#[test]
fn an_omp_with_nothing_signed_in_offers_no_model_and_the_pickers_it_has_stay() {
    // `models.length > 0` is what puts the model in the options (acp-agent.ts:1757): signed out, there is none.
    let mut session = omp_session("", "off", &[], "default");
    let options = session["configOptions"].as_array_mut().unwrap();
    options.retain(|option| option["id"] != "model");
    let mut talk = Talk::new(chatty());
    talk.up_saying(session);
    let items = settings_told(&talk.heard());
    assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["mode", "thinking"]);
}

#[test]
fn an_omp_session_that_is_gone_back_to_is_loaded_with_its_pickers_its_commands_and_its_title() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // omp tells both ways of going back; the one that tells what was said is the one that is asked for.
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    assert_eq!(talk.sent[1]["params"]["sessionId"], id);
    // omp replays the session as updates (`#replaySessionHistory`): what the user said, what it thought and said, each tool call.
    in_session(&mut talk, id, user_said("m1", "plan the parser"));
    in_session(&mut talk, id, json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "A look first."}}));
    in_session(&mut talk, id, call("t1", "Read main.rs", "read", "completed"));
    in_session(&mut talk, id, said("Here it is."));
    // Its answer has no `sessionId` of its own: the session is the one that was asked for.
    let mut session = omp_session("anthropic/claude-sonnet-4-5", "high", &["minimal", "low", "medium", "high"], "plan");
    session.as_object_mut().unwrap().remove("sessionId");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(known), .. } if known == id)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told } if *told >= 4)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: false, .. } if text == "plan the parser")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Here it is.")), "{told:?}");
    // The pickers are what the loaded session is in, and not what a new one would be.
    assert_eq!((picked(&told, "mode"), picked(&told, "model"), picked(&told, "thinking")), ("plan".into(), "anthropic/claude-sonnet-4-5".into(), "high".into()));
    // What omp adds after it answered: its commands, and the title that the pane is called by.
    in_session(&mut talk, id, json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "compact", "description": "Compact the context"}, {"name": "plan", "description": "Plan mode"}]}));
    in_session(&mut talk, id, json!({"sessionUpdate": "session_info_update", "title": "Plan the parser", "updatedAt": "2026-10-12T10:00:00.000Z"}));
    let later = talk.heard();
    assert_eq!(commands_told(&later).map(|items| items.into_iter().map(|command| command.name).collect::<Vec<_>>()), Some(vec!["compact".to_string(), "plan".to_string()]));
    assert_eq!(titles_of(&talk.screen), ["Plan the parser"], "the pane is called by the session's title");
    // What is said next goes to that session.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!(id)));
}

#[test]
fn an_omp_session_that_is_not_there_is_said_with_omps_words_and_not_asked_for_again() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // What omp throws (`ACP session not found`, acp-agent.ts:1249) reaches a client as an internal error with the words in its details.
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": format!("ACP session not found: {id}")}}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "not asked for again");
    assert_eq!(talk.exit, None, "the window stays, to say why and to offer the way out");
    let told = talk.heard();
    let bad: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(bad, [format!("no session: Internal error (ACP session not found: {id})")], "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over), "{told:?}");
}

#[test]
fn boolean_config_options_mixed_modes_and_subagent_compaction_notice_updates_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "cursor-agent"}}}));
    // Verify initialize advertised subagents, boolean configOptions, notices, compaction.
    let caps = &talk.sent[0]["params"]["clientCapabilities"];
    assert_eq!(caps["subagents"], json!({}));
    assert_eq!(caps["session"]["configOptions"]["boolean"], json!({}));
    assert_eq!(caps["session"]["notices"], json!({}));
    assert_eq!(caps["session"]["compaction"], json!({}));

    // session/new returns configOptions with model + boolean fast_mode AND a separate modes block (as cursor-agent does).
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": {
            "sessionId": "s1",
            "configOptions": [
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "sonnet-4.6",
                    "options": [{"value": "sonnet-4.6", "name": "Sonnet 4.6"}]
                },
                {
                    "id": "fast_mode",
                    "name": "Fast Mode",
                    "type": "boolean",
                    "currentValue": false
                }
            ],
            "modes": {
                "currentModeId": "agent",
                "availableModes": [
                    {"id": "agent", "name": "Agent"},
                    {"id": "plan", "name": "Plan"}
                ]
            }
        }
    }));
    let settings = talk
        .heard()
        .into_iter()
        .rev()
        .find_map(|ev| match ev {
            chat::Event::Settings { items } => Some(items),
            _ => None,
        })
        .expect("settings emitted");
    assert!(settings.iter().any(|s| s.id == "model"), "{settings:?}");
    assert!(settings.iter().any(|s| s.id == "mode" && s.current == "agent"), "modes must be merged beside configOptions: {settings:?}");
    let fast = settings.iter().find(|s| s.id == "fast_mode").expect("boolean fast_mode learned");
    assert_eq!(fast.current, "false");
    assert_eq!(fast.choices.len(), 2);

    // Toggling boolean configOption sends JSON boolean in session/set_config_option.
    talk.says(chat::Input::Set { id: "fast_mode".into(), value: "true".into() });
    let last_sent = talk.sent.last().unwrap();
    assert_eq!(last_sent["method"], "session/set_config_option");
    assert_eq!(last_sent["params"]["configId"], "fast_mode");
    assert_eq!(last_sent["params"]["value"], json!(true));

    // Subagent spawned + state update + compaction + notice updates.
    talk.update(json!({
        "sessionUpdate": "subagent_spawned",
        "subagentId": "sub-1",
        "title": "Explore auth module"
    }));
    talk.update(json!({
        "sessionUpdate": "subagent_state_update",
        "subagentId": "sub-1",
        "status": "completed",
        "summary": "Found 3 handlers"
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_update",
        "status": "in_progress",
        "title": "Compacting conversation"
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_summary_chunk",
        "content": {"type": "text", "text": "Summary of earlier turns"}
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_update",
        "status": "completed"
    }));
    talk.update(json!({
        "sessionUpdate": "notice",
        "level": "warning",
        "message": "Rate limit approaching"
    }));
    let events = talk.heard();
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "sub-1" && title == "Explore auth module")));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, ok: true, .. } if id == "sub-1")));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Thought { text } if text.contains("Summary of earlier turns"))));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Context compacted")));
    // A warning is a note like the others: red is for what failed.
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("Rate limit approaching"))));
}

#[test]
fn pi_acp_session_new_synthesizes_a_mode_setting_from_legacy_thinking_modes() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "pi-acp", "version": "0.0.25"},
            "agentCapabilities": {"loadSession": true},
            "authMethods": []
        }
    }));
    // Shape from pi-acp 0.0.25 dist/index.js:2735-2791 (getSessionConfiguration + buildConfigOptions + getThinkingState):
    // configOptions has only "model" and "thought_level" (no "mode"), while legacy "modes" holds the thinking levels.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": crate::chat_options::fixtures::pi()
    }));
    let items = talk
        .heard()
        .into_iter()
        .find_map(|ev| match ev {
            chat::Event::Settings { items } => Some(items),
            _ => None,
        })
        .expect("settings event from session/new");
    let summary: Vec<(&str, &str, &str, &str)> = items
        .iter()
        .map(|s| (s.id.as_str(), s.category.as_str(), s.current.as_str(), s.current_name()))
        .collect();
    // learn_settings (src/acp/engine/session.rs:520-539) skips synthesizing a "mode" setting from said["modes"]
    // when modes_repeat_thinking sees that modes merely repeat the agent's own thought_level values.
    assert_eq!(
        summary,
        vec![
            ("model", "model", "anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5"),
            ("thought_level", "thought_level", "medium", "Thinking: medium"),
        ]
    );

    // current_mode_update for Pi is a no-op when there is no mode setting.
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "high"}));
    assert!(!talk.heard().iter().any(|ev| matches!(ev, chat::Event::Settings { .. })));

    // Changing Pi's level through thought_level still reaches the window and asks the agent.
    talk.says(chat::Input::Set { id: "thought_level".into(), value: "high".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "pi-s1", "configId": "thought_level", "value": "high"}));
    assert_eq!(picked(&talk.heard(), "thought_level"), "high");
}

#[test]
fn omp_model_presets_and_roles_synthesize_preset_setting_and_slash_commands() {
    let dir = crate::testkit::scratch::fresh("acp-omp-presets");
    let cfg_path = dir.join("config.yml");
    std::fs::write(
        &cfg_path,
        "\
modelRoles:
  default: anthropic/claude-sonnet-4-5
  smol: anthropic/claude-haiku-4-5
  slow: openai/gpt-5.3-codex
  plan: anthropic/claude-opus-4-6
modelPresets:
  fast:
    default: anthropic/claude-sonnet-4-5
    smol: anthropic/claude-haiku-4-5
    slow: openai/gpt-5.3-codex
    plan: anthropic/claude-opus-4-6
  deep:
    default: anthropic/claude-opus-4-6
    smol: anthropic/claude-sonnet-4-5
    slow: openai/gpt-5.3-codex:xhigh
    plan: anthropic/claude-opus-4-6:high
",
    )
    .unwrap();

    super::omp_rpc::with_test_omp_agent_dir(&dir, || {
        let mut talk = Talk::new(Options {
            command: vec!["omp".into()],
            omp_rpc: true,
            ..chatty()
        });
        talk.ev(Ev::Start);
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "omp", "version": "13.17.0"},
                "agentCapabilities": {"loadSession": true},
                "authMethods": []
            }
        }));
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "sessionId": "omp-s1",
                "configOptions": [
                    {
                        "id": "model",
                        "name": "Model",
                        "category": "model",
                        "type": "select",
                        "currentValue": "anthropic/claude-sonnet-4-5",
                        "options": [
                            {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"},
                            {"value": "anthropic/claude-opus-4-6", "name": "Claude Opus 4.6"}
                        ]
                    }
                ]
            }
        }));

        let events = talk.heard();
        let settings = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Settings { items } => Some(items.clone()),
                _ => None,
            })
            .expect("settings event from session/new");
        let preset_setting = settings.iter().find(|s| s.id == "omp_preset").expect("omp_preset synthesized");
        assert_eq!(preset_setting.name, "Preset");
        assert_eq!(preset_setting.category, "model_config");
        assert_eq!(preset_setting.current, "fast");
        let choice_values: Vec<&str> = preset_setting.choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(choice_values, vec!["fast", "deep"]);

        let cmds = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Commands { items } => Some(items.clone()),
                _ => None,
            })
            .expect("commands event");
        for expected in ["modelpreset", "smol", "slow", "role"] {
            assert!(cmds.iter().any(|c| c.name == expected), "missing /{expected} in {cmds:?}");
        }

        // 1. Switch omp_preset via footer menu (chat::Input::Set): sends session/set_config_option for "model",
        // updates config.yml atomically, and emits a summary Note.
        talk.says(chat::Input::Set { id: "omp_preset".into(), value: "deep".into() });
        let asked = talk.sent.last().expect("session/set_config_option sent").clone();
        assert_eq!(asked["method"], "session/set_config_option");
        assert_eq!(
            asked["params"],
            json!({"sessionId": "omp-s1", "configId": "model", "value": "anthropic/claude-opus-4-6"})
        );
        let events = talk.heard();
        assert_eq!(picked(&events, "omp_preset"), "deep");
        assert_eq!(picked(&events, "model"), "anthropic/claude-opus-4-6");
        let note = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Note { text, bad: false } => Some(text.clone()),
                _ => None,
            })
            .expect("summary note after preset switch");
        for role_part in ["default", "smol", "slow", "plan", "anthropic/claude-opus-4-6", "openai/gpt-5.3-codex:xhigh"] {
            assert!(note.contains(role_part), "note missing {role_part}: {note}");
        }
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("default").map(String::as_str), Some("anthropic/claude-opus-4-6"));
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(reloaded.roles.get("slow").map(String::as_str), Some("openai/gpt-5.3-codex:xhigh"));
        assert_eq!(reloaded.roles.get("plan").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));

        // 2. Switch via /modelpreset fast
        talk.says(chat::Input::Say { text: "/modelpreset fast".into(), files: vec![] });
        let asked = talk.sent.last().expect("session/set_config_option sent from /modelpreset").clone();
        assert_eq!(asked["method"], "session/set_config_option");
        assert_eq!(
            asked["params"],
            json!({"sessionId": "omp-s1", "configId": "model", "value": "anthropic/claude-sonnet-4-5"})
        );
        let events = talk.heard();
        assert_eq!(picked(&events, "omp_preset"), "fast");
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("default").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("anthropic/claude-haiku-4-5"));

        // 3. /smol, /slow, and /role <role> <model> update config.yml and emit a quiet Note without starting a prompt turn.
        let sent_before = talk.sent.len();
        talk.says(chat::Input::Say { text: "/smol openai/gpt-5.4-mini".into(), files: vec![] });
        assert_eq!(talk.sent.len(), sent_before, "/smol should not send a prompt turn");
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("smol") && text.contains("openai/gpt-5.4-mini"))),
            "expected quiet note for /smol: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("openai/gpt-5.4-mini"));

        talk.says(chat::Input::Say { text: "/slow anthropic/claude-opus-4-6:high".into(), files: vec![] });
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("slow") && text.contains("anthropic/claude-opus-4-6:high"))),
            "expected quiet note for /slow: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("slow").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));

        talk.says(chat::Input::Say { text: "/role plan openai/gpt-5.3-codex:xhigh".into(), files: vec![] });
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("plan") && text.contains("openai/gpt-5.3-codex:xhigh"))),
            "expected quiet note for /role plan: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("plan").map(String::as_str), Some("openai/gpt-5.3-codex:xhigh"));
    });
}

#[test]
fn omp_role_slash_commands_are_advertised_on_session_new_even_when_config_yml_has_no_roles_or_presets_yet() {
    let dir = crate::testkit::scratch::fresh("acp-omp-empty-cfg");

    super::omp_rpc::with_test_omp_agent_dir(&dir, || {
        let mut talk = Talk::new(Options {
            command: vec!["omp".into()],
            omp_rpc: true,
            ..chatty()
        });
        talk.ev(Ev::Start);
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "omp", "version": "13.17.0"},
                "agentCapabilities": {"loadSession": true},
                "authMethods": []
            }
        }));
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "sessionId": "omp-empty-1",
                "configOptions": [
                    {
                        "id": "model",
                        "name": "Model",
                        "category": "model",
                        "type": "select",
                        "currentValue": "anthropic/claude-sonnet-4-5",
                        "options": [
                            {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"}
                        ]
                    }
                ]
            }
        }));

        let events = talk.heard();
        let mut log = chat::ChatLog::default();
        for ev in events {
            log.apply(ev);
        }
        for expected in ["modelpreset", "smol", "slow", "role"] {
            assert!(
                log.commands.iter().any(|c| c.name == expected),
                "missing /{expected} in log.commands when config.yml is empty: {:?}",
                log.commands
            );
        }
        #[cfg(feature = "gui")]
        {
            let offer_talk = crate::chat_offer::Talk {
                who: "omp".into(),
                ready: log.ready,
                commands: log.commands.clone(),
                settings: log.settings.clone(),
                ..crate::chat_offer::Talk::default()
            };
            for slash in ["/role", "/role smol anthropic/claude-haiku-4-5", "/smol", "/slow", "/modelpreset"] {
                assert_eq!(
                    crate::chat_offer::said(&offer_talk, &[], slash),
                    crate::chat_offer::Said::Agent,
                    "{slash} should be routed to the omp engine, not blocked as TERMINAL_ONLY"
                );
            }
        }
    });
}
