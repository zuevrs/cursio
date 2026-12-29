//! Grok Build 1.0.89 against the engine, with the answers that it REALLY gave (a check of 2026-11-21: a private home, a placeholder key and a stand-in model; the run folder
//! `agents_here/grok`: `acp_list_full.json` holds the whole `initialize`, `session/new` and `session/list` answers, `acp_hooks.json` the kinds, titles and statuses of a turn that read a file).
//! They are typed here as they were printed, with the host name, the two ids of the agent and the instance, and the folder of the work replaced; every other word and number is the
//! agent's. The older file of this topic, `grok_dialect.rs`, holds the shapes that were ASSUMED before (a single way to sign in, a `session/new` of the 1.0.41 capture with a level
//! of thinking) and stays as it is, for `gemini_grok_standins.rs` reads it. No tap recorded these, so the README of `wires/` still says that Grok has no wire; what was seen and what was not
//! is in the report of `pack_grok_real_look_card_m`. No real agent runs in this file.

use super::dialect_helpers::{ends_turn, ids, ready, say, setting, state_of, thread_of, values};
use super::*;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// The id that `session/new` gave in the run that read a file, and under which that run's hooks and its `session/list` said the same session.
const SEEN_ID: &str = "01a1fd93-c43e-7283-a773-2a5935740b40";

/// The answer to `initialize`: protocol 1, no `agentInfo`, `loadSession`, a list, resume and close, pictures and no audio, both kinds of tool server, an empty `auth`, and TWO ways in:
/// the key (`XAI_API_KEY` or the config's) and `grok.com`, whose default is the key.
pub(in crate::acp) const HELLO: &str = r##"{"protocolVersion":1,"agentCapabilities":{"loadSession":true,"promptCapabilities":{"image":true,"audio":false,"embeddedContext":true},"mcpCapabilities":{"http":true,"sse":true},"sessionCapabilities":{"list":{},"resume":{},"close":{}},"auth":{},"_meta":{"x.ai/fs_notify":true,"x.ai/hooks":{"blockingEvents":["pre_tool_use","stop","subagent_stop"],"decisions":["deny","block"],"stopSignals":["continue","stopReason","additionalContext"]},"x.ai/capabilities":{"toolOverrides":{"x_keyword_search":true,"x_semantic_search":true,"x_user_search":false,"x_thread_fetch":false}}}},"authMethods":[{"id":"xai.api_key","name":"xai.api_key","description":"XAI_API_KEY or api_key/env_key in config.toml"},{"id":"grok.com","name":"Grok","description":"Sign in with Grok"}],"_meta":{"currentWorkingDirectory":"/tmp/work","agentVersion":"1.0.89","agentId":"AGENT","agentInstanceId":"INSTANCE","hostname":"host","metadata":null,"grokShell":true,"defaultAuthMethodId":"xai.api_key","x.ai/mcp/sdk":true,"x.ai/pluginDirs":true,"modelState":{"currentModelId":"deepseek","availableModels":[{"modelId":"deepseek","name":"deepseek","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"deepseek-flash","name":"deepseek-flash","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"deepseek-official","name":"deepseek-official","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"nano-thinking","name":"nano-thinking","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"nano-vision","name":"nano-vision","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3","name":"glm-5.3","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3-flash","name":"glm-5.3-flash","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3-flashx","name":"glm-5.3-flashx","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}}]},"mcpServers":[],"mcpApps":false,"availableCommands":[{"name":"compact","description":"Compress conversation history to save context window","input":null},{"name":"always-approve","description":"Toggle always-approve mode (skip all permission prompts)","input":{"hint":"on|off"}},{"name":"context","description":"Show context window usage and session stats","input":null},{"name":"session-info","description":"Show session details (model, turns, context usage)","input":null},{"name":"deep-research","description":"Research with bounded parallel agents, cross-check evidence, and write a cited report","input":{"hint":"<query>"}},{"name":"workflow","description":"Launch a saved workflow, list runs, or manage a run (pause, resume, stop, save)","input":{"hint":"<name> [--agent-budget N] [--effort LEVEL] [args] | runs | pause|resume|stop|save [name]"}},{"name":"goal","description":"Set, manage, or check an autonomous goal","input":{"hint":"<objective> [--budget <tokens>] | status | pause | resume | clear"}}],"cancelRewind":true,"sessionRecap":true,"feedbackTraceOffer":false,"voiceMode":true}}"##;

/// The answer to `session/new` of a second run (its session is `01a1fd99-...`; the list below is the first run's): `models` with eight ids and their context size, ONE option, the model, and NO modes.
pub(in crate::acp) const SESSION: &str = r##"{"sessionId":"01a1fd99-1545-7df3-88b1-4c47c6622aee","models":{"currentModelId":"deepseek","availableModels":[{"modelId":"deepseek","name":"deepseek","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"deepseek-flash","name":"deepseek-flash","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"deepseek-official","name":"deepseek-official","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"nano-thinking","name":"nano-thinking","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"nano-vision","name":"nano-vision","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3","name":"glm-5.3","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3-flash","name":"glm-5.3-flash","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}},{"modelId":"glm-5.3-flashx","name":"glm-5.3-flashx","_meta":{"totalContextTokens":256000,"agentType":"grok-build-plan"}}]},"configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"deepseek","options":[{"value":"deepseek","name":"deepseek"},{"value":"deepseek-flash","name":"deepseek-flash"},{"value":"deepseek-official","name":"deepseek-official"},{"value":"nano-thinking","name":"nano-thinking"},{"value":"nano-vision","name":"nano-vision"},{"value":"glm-5.3","name":"glm-5.3"},{"value":"glm-5.3-flash","name":"glm-5.3-flash"},{"value":"glm-5.3-flashx","name":"glm-5.3-flashx"}]}],"_meta":{"currentWorkingDirectory":"/tmp/work","isGitRepo":false,"gitRoot":null,"showNonGitWarning":false,"feedbackEnabled":true,"codebaseIndexed":[],"x.ai/sessionConfig":{"options":[{"id":"deepseek","category":"model","label":"deepseek","selected":true},{"id":"deepseek-flash","category":"model","label":"deepseek-flash","selected":false},{"id":"deepseek-official","category":"model","label":"deepseek-official","selected":false},{"id":"nano-thinking","category":"model","label":"nano-thinking","selected":false},{"id":"nano-vision","category":"model","label":"nano-vision","selected":false},{"id":"glm-5.3","category":"model","label":"glm-5.3","selected":false},{"id":"glm-5.3-flash","category":"model","label":"glm-5.3-flash","selected":false},{"id":"glm-5.3-flashx","category":"model","label":"glm-5.3-flashx","selected":false}]},"x.ai/sessionDetail":{"sessionId":"01a1fd99-1545-7df3-88b1-4c47c6622aee","kind":"build","cwd":"/tmp/work","currentModelId":"deepseek"},"x.ai/memoryNotesWritable":false}}"##;

/// The answer to `session/list` for the folder: the one session that had a turn (the run that read a file); the session that `session/new` had just made had had none and was not in it.
const LIST: &str = r##"{"sessions":[{"sessionId":"01a1fd93-c43e-7283-a773-2a5935740b40","cwd":"/tmp/work","title":"Read notes.txt and report first word","updatedAt":"2026-11-21T10:08:15.302828+00:00","_meta":{"x.ai/session":{"kind":"build","facets":{"cwd":"/tmp/work","kind":"build"}}}}],"_meta":{"x.ai/facets":{"scope":"window","keys":[{"key":"cwd","values":[{"value":"/tmp/work","count":1}]},{"key":"kind","values":[{"value":"build","count":1}]}]},"x.ai/partial":{"conversations":false}}}"##;

fn grok() -> Options {
    thread_of(VendorId::Grok)
}

fn seen(json: &str) -> Value {
    serde_json::from_str(json).expect("what the agent printed is JSON")
}

fn answer(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// A line that Grok sends while it makes a session, none of it the protocol's: `_x.ai/session/setup` for each phase, the tool servers, the commands.
fn setup(phase: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/session/setup", "params": {"method": "session/new", "phase": phase, "sessionId": null}})
}

/// A `session/update` of the session of the read turn.
fn note(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SEEN_ID, "update": update}})
}

/// A Thread of Grok that is up in the session of the read turn: `initialize` answered as it was, and `session/new` answered with the id of that turn's session and the options as they were.
fn up() -> Talk {
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(answer(1, seen(HELLO)));
    let mut result = seen(SESSION);
    result["sessionId"] = json!(SEEN_ID);
    talk.hears(answer(2, result));
    talk
}

#[test]
fn a_thread_of_grok_1_0_89_is_ready_with_one_option_the_model_and_no_mode_and_takes_pictures() {
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(answer(1, seen(HELLO)));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    // While the session is made it says where it is, in lines of its own that are no events of a Thread.
    for phase in ["auth", "resolve_workspace", "folder_trust", "plugin_registry", "mcp_merge", "persistence_init", "spawn_session_actor", "agent_build"] {
        talk.hears(setup(phase));
    }
    talk.hears(json!({"jsonrpc": "2.0", "method": "_x.ai/mcp/servers_updated", "params": {"mcpServers": []}}));
    let early = talk.heard();
    assert!(!ready(&early), "the Thread is not ready before the answer: {early:?}");
    assert!(!early.iter().any(|event| matches!(event, chat::Event::Said { .. } | chat::Event::ToolBegan { .. } | chat::Event::Ask { .. })), "{early:?}");
    talk.hears(answer(2, seen(SESSION)));
    let told = talk.heard();
    assert!(ready(&told), "{told:?}");
    let items = settings_told(&told);
    assert_eq!(ids(&items), ["model"], "no level of thinking and no mode: only the model is an option of this Grok");
    let model = setting(&items, "model");
    assert_eq!(model.category, "model");
    assert_eq!(
        (model.current.as_str(), values(model)),
        ("deepseek", vec!["deepseek", "deepseek-flash", "deepseek-official", "nano-thinking", "nano-vision", "glm-5.3", "glm-5.3-flash", "glm-5.3-flashx"])
    );
    // Pictures are told with the answer to `initialize` (`promptCapabilities.image` is true), which is before the answer that makes the session.
    assert!(early.iter().chain(told.iter()).any(|event| matches!(event, chat::Event::Takes { image: true })), "its `promptCapabilities.image` is true: {early:?} {told:?}");
    // The model is the one thing the Thread can change, and it asks with the option method, as the others do.
    let from = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: "glm-5.3-flash".into() });
    assert_eq!(talk.sent[from]["method"], "session/set_config_option");
    assert_eq!(talk.sent[from]["params"]["configId"], "model");
    assert_eq!(talk.sent[from]["params"]["value"], "glm-5.3-flash");
}

#[test]
fn a_signed_out_grok_lists_two_ways_in_and_the_thread_offers_both_by_the_names_the_agent_gives() {
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(answer(1, seen(HELLO)));
    // SEEN on 2026-12-08 (Grok 1.0.106, `real_signed_out/grok-1.0.106.json`, replayed by `real_signed_out.rs`): a signed-out Grok refuses `session/new` with this code, -32000, and the words
    // `Authentication required`, adding the sentence `no auth method id provided` in `data`. The handshake above is 1.0.89's, which lists the key too; the refusal is the newer program's, and the engine
    // reads its code. (Its SCREEN was seen unsigned on 1.0.89: it opens a browser and shows `Paste your token here`.)
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!(title, "Grok Build is not signed in");
    assert_eq!(offers, ["xai.api_key", "Grok"], "in the order the agent lists them, by the names it gives (the key's name is its id)");
    // Both are ways that the agent could drive itself (no `type`). The key is: `authenticate` with the id of the way and nothing else, and nothing is run at the terminal for it. `grok.com` is the page whose
    // last screen gives a code to paste (the owner's sign-in in a Thread, 2026-11-21), and a Thread has no place for a code: its row runs the card's own line, `grok login`, at the terminal of the pane,
    // and the agent is not asked to `authenticate` for it.
    // Mended to the NEW fact (pack_thread_sign_in_code_m, `SignInRoute`): this loop pinned `authenticate` for `grok.com` too, which was ASSUMED here (no signed-out Grok had been asked for a session over ACP then; one was on 2026-12-08, above).
    for (choice, method) in [(0, Some("xai.api_key")), (1, None)] {
        let mut talk = Talk::new(grok());
        talk.ev(Ev::Start);
        talk.hears(answer(1, seen(HELLO)));
        talk.hears(wants_signing_in(2));
        let told = talk.heard();
        let (ask, ..) = ask_of(&told);
        talk.says(chat::Input::Answer { ask, choice: Some(choice) });
        match method {
            Some(method) => {
                let sent = talk.sent.last().unwrap();
                assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": method})), "choice {choice}");
                assert!(talk.logins.is_empty(), "choice {choice}: a key has no page, nothing is run at the terminal: {:?}", talk.logins);
            }
            None => {
                assert_eq!(
                    (talk.logins.clone(), talk.login_programs.clone()),
                    (vec![(vec!["login".to_string()], Vec::new())], vec![Some("grok".to_string())]),
                    "choice {choice}: the card's line, `grok login`, is run at the terminal"
                );
                assert!(!talk.sent_methods().iter().any(|sent| sent == "authenticate"), "choice {choice}: the agent is not asked to authenticate: {:?}", talk.sent_methods());
            }
        }
    }
}

/// The kinds, titles and statuses of the turn that read a file (`acp_hooks.json`, `tool_rows`): a `tool_call` titled `read_file` with its input and no kind, a `tool_call_update` that gives the kind
/// `read` and the title ``Read `notes.txt` ``, and a `tool_call_update` that says `completed` and nothing else. The recording cut every line it kept at 303 characters, so what lies beyond those
/// three words (the content of the result, `rawOutput`) was never recorded and is owed; this is what `NO_QUIRKS` was held to.
#[test]
fn a_turn_of_grok_that_reads_a_file_shows_one_row_that_ends_done_with_the_words_it_gave_and_asks_nothing() {
    let mut talk = up();
    talk.heard();
    say(&mut talk, "Read the file notes.txt in the current folder with your read tool and tell me its first word.");
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    talk.hears(note(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "I should read the file."}})));
    talk.hears(note(json!({"sessionUpdate": "tool_call", "toolCallId": "call_00", "title": "read_file", "rawInput": {"target_file": "notes.txt"}})));
    talk.hears(note(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_00", "kind": "read", "title": "Read `notes.txt`"})));
    talk.hears(note(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_00", "status": "completed"})));
    talk.hears(note(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The first word is alpha."}})));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no permission was asked for a read: {told:?}");
    let began: Vec<(&str, &str, &str)> =
        told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, title, kind, .. } = event { Some((id.as_str(), title.as_str(), kind.as_str())) } else { None }).collect();
    let ended: Vec<(&str, bool)> = told.iter().filter_map(|event| if let chat::Event::ToolEnded { id, ok, .. } = event { Some((id.as_str(), *ok)) } else { None }).collect();
    assert_eq!(ended, [("call_00", true)], "one row, and it ended well: {told:?}");
    assert!(began.iter().all(|(id, ..)| *id == "call_00") && !began.is_empty(), "{began:?}");
    let last = began.last().unwrap();
    // The row is named at its first mention, from `read_file` and the `target_file` of its input (`dialect::normalize_title`: `Read notes.txt`, kind `read`); the title that comes later, with its
    // code marks (``Read `notes.txt` ``), is no better one and the row is not told again, so the last `ToolBegan` is the first.
    assert_eq!((last.1, last.2), ("Read notes.txt", "read"), "the row is named from the tool and the file of its input: {began:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { .. })), "{told:?}");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(state_of(&talk), Some(AgentState::Done));
}

#[test]
fn the_session_list_that_grok_gave_is_taken_whole_and_goes_back_by_session_load() {
    use super::super::list::{Lister, page_of, seconds_of};
    let result = seen(LIST);
    let (page, next) = page_of(&result, "session/load");
    assert_eq!(next, None, "one page: no `nextCursor`");
    assert_eq!(page.len(), 1, "{page:?}");
    let first = &page[0];
    assert_eq!(first.session_id, SEEN_ID);
    assert_eq!(first.cwd, "/tmp/work");
    assert_eq!(first.title.as_deref(), Some("Read notes.txt and report first word"));
    assert_eq!(first.updated_at.as_deref(), Some("2026-11-21T10:08:15.302828+00:00"));
    assert_eq!(first.resume, "session/load");
    // The time has a fraction of a second and a zone that is `+00:00`: it is read as the second it is.
    assert_eq!(seconds_of("2026-11-21T10:08:15.302828+00:00"), Some(1_795_255_695));
    // The whole conversation of `--list`: `initialize` as it was answered, the question for the folder, the page, and the sessions that are in the folder asked about, with no word of why not.
    let mut lister = Lister::new(std::path::Path::new("/tmp/work"));
    let hello = lister.begin();
    assert!(hello.contains("\"initialize\""), "{hello}");
    let asked = lister.hear(parse(&answer(1, seen(HELLO)).to_string()).expect("a message"));
    assert_eq!(asked.len(), 1, "{asked:?}");
    let question: Value = serde_json::from_str(&asked[0]).unwrap();
    assert_eq!((question["method"].as_str(), &question["params"]), (Some("session/list"), &json!({"cwd": "/tmp/work"})));
    assert!(lister.hear(parse(&answer(question["id"].as_u64().unwrap(), result).to_string()).expect("a message")).is_empty());
    let (kept, why) = lister.finish();
    assert_eq!((kept.len(), why), (1, None));
    assert_eq!(kept[0], *first);
}

/// What the Sessions panel does with what Grok said: the title and the time are kept as they came, and the row goes back to the session in the screen by the id that was said. Nothing is read of Grok's
/// own files (`sessions: None`): the guide names them (`~/.grok/sessions/<folder>/<id>/summary.json`, `updates.jsonl`) and a reader of them is a decision of its own.
#[test]
fn the_session_grok_listed_is_shown_with_its_title_and_time_and_goes_back_in_the_screen_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("grok_seen_list");
    let data = scratch.create().to_path_buf();
    let root = data.join("work");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let mut result = seen(LIST);
    result["sessions"][0]["cwd"] = json!(folder);
    let (page, _) = super::super::list::page_of(&result, "session/load");
    // What `asked::refresh` makes of each session it is told of (`said_of`): the id, the folder, the title and the second.
    let said: Vec<Said> = page
        .into_iter()
        .map(|listed| Said {
            // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
            agent: "Grok Build".to_string(),
            id: listed.session_id,
            cwd: listed.cwd,
            title: listed.title,
            at: listed.updated_at.as_deref().and_then(super::super::list::seconds_of).and_then(|secs| u64::try_from(secs).ok()),
        })
        .collect();
    assert_eq!(said[0].at, Some(1_795_255_695));
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    crate::asked::save(&data, &Cache { agent: "Grok Build".to_string(), root: folder.clone(), machine: None, when: crate::asked::unix_now(), sessions: said }).expect("kept");
    let found = VendorId::Grok.spec().asked_sessions.expect("it is asked").sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    assert_eq!(found.len(), 1, "{found:?}");
    let past = &found[0];
    assert_eq!((past.id.as_str(), past.title.as_str(), past.product), (SEEN_ID, "Read notes.txt and report first word", Product::Grok));
    assert_eq!(past.at, crate::asked::time_of(1_795_255_695));
    assert_eq!(Product::Grok.resume(&past.id).as_deref(), Some(format!("grok --resume {SEEN_ID}").as_str()));
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert!(VendorId::Grok.spec().asked_sessions.expect("it is asked").has_content(&data, "Grok Build", &root, SEEN_ID));
}
