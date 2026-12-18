//! The paragraph that tells an agent where it runs (b1544): what an agent says in `initialize` that decides whether it is given one, the words
//! for Claude Code and Codex at each level of Cursio's tools, and the four requests that carry it as `systemPrompt` in the mode `append`.
//!
//! The two shapes an agent advertises are the real adapters' own: `claude-agent-acp` 0.102.0 says `{"mode":{"override":{}}}` and `codex-acp`
//! 2.6.0 says `{}`. A stand-in says them in `initialize`; no test here starts a real agent.

use super::*;
use crate::acp::system_paragraph::{advertised, paragraph, paragraph_with, system_prompt};
use crate::briefing::{Fact, Surface, fact_words, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::VendorId;

const LEVELS: [ChatTools; 4] = [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All];

/// What `claude-agent-acp` 0.102.0 says in `sessionCapabilities`: it takes the field in `append` and in `override`.
fn claude_says() -> Value {
    json!({"mode": {"override": {}}})
}

/// What `codex-acp` 2.6.0 says: the field is there and has no member.
fn codex_says() -> Value {
    json!({})
}

/// What an agent that takes a system prompt, as `said`, says in `initialize` besides: that it can go back to a session in both ways.
fn takes(said: Value) -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"systemPrompt": said, "resume": {}}})
}

/// A Thread of the agent that the card `name` is for, at the level `tools` of Cursio's tools as the window starts it (`cursio acp --tools`), with the
/// tool server that the level asks for.
fn thread_of(name: &str, tools: ChatTools) -> Options {
    let mcp_servers = match tools.serve() {
        Some(flags) => {
            let mut args = vec!["mcp"];
            args.extend(flags);
            vec![cursio_server(&args)]
        }
        None => Vec::new(),
    };
    Options { name: Some(name.into()), tools, mcp_servers, ..chatty() }
}

/// A Thread that is told to tell where it runs, as `cursio acp` tells every engine it makes (the config says `on`), and that has heard `capabilities`.
fn begun(options: Options, capabilities: Value) -> Talk {
    let mut talk = Talk::new(options);
    talk.engine.tells_where_by(|| true);
    up_with(&mut talk, capabilities);
    talk
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

/// The field as the schema words it for the mode `append`: one block of text, written out here and not made by `system_prompt`.
fn appended(text: &str) -> Value {
    json!({"mode": "append", "content": [{"type": "text", "text": text}]})
}

#[test]
fn an_agent_advertises_a_system_prompt_with_an_object_and_with_nothing_else() {
    let said = |capabilities: Value| advertised(&capabilities);
    // The two shapes of the real adapters, and an object that has other members.
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": claude_says()}})), "Claude Code's adapter");
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": codex_says()}})), "Codex's adapter");
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": {"mode": {}, "later": 1}}})), "an object with members of a later version");
    // What is not plainly a yes is a no: a request that carries the field to an agent that cannot apply it fails the session.
    for (what, capabilities) in [
        ("null", json!({"sessionCapabilities": {"systemPrompt": null}})),
        ("a string", json!({"sessionCapabilities": {"systemPrompt": "yes"}})),
        ("an array", json!({"sessionCapabilities": {"systemPrompt": [{}]}})),
        ("a number", json!({"sessionCapabilities": {"systemPrompt": 1}})),
        ("a switch that is on", json!({"sessionCapabilities": {"systemPrompt": true}})),
        ("no field", json!({"sessionCapabilities": {"resume": {}}})),
        ("an empty list of capabilities", json!({"sessionCapabilities": {}})),
        ("sessionCapabilities that is not an object", json!({"sessionCapabilities": "systemPrompt"})),
        ("sessionCapabilities that is null", json!({"sessionCapabilities": null})),
        ("no sessionCapabilities", json!({"loadSession": true})),
        ("nothing at all", json!({})),
        ("capabilities that are null", Value::Null),
        ("capabilities that are a string", json!("systemPrompt")),
        ("capabilities that are an array", json!([{"sessionCapabilities": {"systemPrompt": {}}}])),
    ] {
        assert!(!said(capabilities.clone()), "{what}: {capabilities}");
    }
}

/// The facts that the briefing of a Thread carries for `card`, whose Thread has the tools at `tools` and may have Cursio's question tool, with the lines the person keeps by default.
fn thread_facts(card: &'static crate::vendors::VendorSpec, tools: ChatTools, question_tool: bool) -> Vec<Fact> {
    thread_briefing(Some(card), tools, question_tool, false, Kept::TODAY).facts()
}

// Mended to the new fact (`pack_agents_one_briefing_1128`, rule 8: a pin of logic): the Thread tells what every surface tells (where it is, the manual, when to act, the plugins, the pictures,
// who is who) and, besides, what only a Thread knows (its tools, and how to ask where Cursio's question tool is among them). It was three hand-written sentences for two agents and a
// whole text pinned for two cells of the table; now the pin counts FACTS, so a sentence that is reworded does not move it and a fact that is lost or added does.
#[test]
fn the_briefing_of_a_thread_has_the_facts_of_every_surface_and_those_of_the_tools_it_has() {
    let core = [Fact::Where, Fact::Manual, Fact::Act, Fact::Plugins, Fact::Pictures, Fact::Who];
    for tools in LEVELS {
        // Claude Code asks in every mode with a tool of its own, so it is told nothing of Cursio's, whether or not the Thread has one.
        for question_tool in [false, true] {
            let facts = thread_facts(VendorId::Claude.spec(), tools, question_tool);
            // Mended to the new fact: Claude is offered window control, so on a computer that has a window to lend its Thread also tells what the person may lend it, after the tools.
            let mut expected = vec![Fact::Where, Fact::Manual, Fact::Tools];
            if crate::screen::attended_agent::capabilities::offered_here(VendorId::Claude) {
                expected.push(Fact::Window);
            }
            expected.extend([Fact::Act, Fact::Plugins, Fact::Pictures, Fact::Who]);
            assert_eq!(facts, expected, "Claude Code, {tools:?}, question tool {question_tool}");
            assert!(core.iter().all(|fact| facts.contains(fact)));
        }
        // Codex is told how to ask where it has the tool that does, and at no level of tools where it has none.
        let asks = tools != ChatTools::None;
        let with = thread_facts(VendorId::Codex.spec(), tools, true);
        assert_eq!(with.contains(&Fact::Ask), asks, "Codex, {tools:?}");
        assert!(!thread_facts(VendorId::Codex.spec(), tools, false).contains(&Fact::Ask), "Codex with no question tool, {tools:?}");
    }
    // Where the agent has tools the Thread says what they let it do, in the words of the Tools page for the tool server of that level, and where it has none it says that.
    for tools in LEVELS {
        let said = thread_briefing(Some(VendorId::Claude.spec()), tools, false, false, Kept::TODAY);
        let words = said.words_of(Fact::Tools).expect("a Thread always says what tools it has");
        match tools.serve() {
            None => assert!(words.contains("none of Cursio's tools"), "{words}"),
            Some(flags) => {
                let flags: Vec<String> = flags.iter().map(|flag| flag.to_string()).collect();
                let can = crate::mcp::Options::parse(&flags).unwrap().can();
                assert!(words.contains(&can), "{tools:?}: {words}");
            }
        }
    }
    // Only the agents whose card says that their Thread takes the system prompt have a paragraph here; every other agent is told the same words in a note at its first turn.
    for agent in VendorId::ALL {
        for tools in LEVELS {
            assert_eq!(paragraph(agent, tools, true).is_some(), agent.spec().delivery.takes_the_field(), "{agent:?}, {tools:?}");
        }
    }
    assert_eq!(VendorId::ALL.iter().filter(|agent| agent.spec().delivery.takes_the_field()).count(), 2, "Claude Code and Codex: a third agent has to be tried with the field first");
    assert_eq!(VendorId::ALL.len(), 13, "a fourteenth agent has to decide how it is told, and this test says where");
}

/// The most words that any variant of the paragraph may have: the longest, Codex with every tool, its question tool and the visuals on, measured at 2026-11-28 (the briefing's six facts and the
/// most a Thread can add to them), and a few words above. Mended to the new fact: the longest variant now also tells what the person may lend the agent (`Fact::Window`, 42 words, on a Mac), so
/// the bound moved from 320 to 370.
const MOST_WORDS: usize = 370;

// Mended to the new fact: the bound was 60 words for a paragraph of three sentences; the briefing says its facts and the most a Thread can add to them (its tools, how to ask the user, the
// visuals), so it is `MOST_WORDS`, and what was true of the paragraph and is still true is kept: nothing in it is of this one Thread (no digit, no folder of a machine, no time, no id, no
// variable of the shell outside the words that name the pane's variable on a screen), and the same agent and level give the same bytes however often they are asked (Codex refuses a changed
// text for a thread at work).
#[test]
fn no_variant_is_longer_than_the_most_words_or_has_a_number_or_a_folder_in_it_and_each_is_the_same_every_time() {
    for agent in [VendorId::Claude, VendorId::Codex] {
        for tools in LEVELS {
            for question_tool in [false, true] {
                let text = paragraph_with(agent, tools, question_tool, true).expect("words");
                let words = text.split_whitespace().count();
                assert!(words <= MOST_WORDS, "{agent:?}, {tools:?}: {words} words, past the {MOST_WORDS}: {text}");
                assert!(!text.chars().any(|letter| letter.is_ascii_digit() || matches!(letter, '\\' | '~' | '\r' | '\t')), "{agent:?}, {tools:?}: {text}");
                assert!(!text.contains("/Users") && !text.contains("$CURSIO_PANE"), "a Thread has no pane variable of its own to name: {text}");
                assert_eq!(text, text.trim(), "no space at either end");
                assert!(text.lines().all(|line| !line.trim().is_empty() && line.trim().ends_with(['.', ':', '`', ')'])), "a line for each fact: {text}");
                // The same bytes for the same agent and level, as many times as it is asked.
                for _ in 0..3 {
                    assert_eq!(paragraph_with(agent, tools, question_tool, true).as_deref(), Some(text.as_str()));
                }
            }
        }
    }
}

// Mended to the new fact: the Thread's words were written beside the hint's and one sentence of the two was held together; now both are the briefing's, so what is held is that the place is
// said in the surface's own terms and that everything else is the same words on every surface.
#[test]
fn a_thread_says_where_it_is_in_its_own_terms_and_every_other_fact_in_the_words_of_every_surface() {
    let terminal = fact_words(Fact::Where, Surface::Terminal);
    let thread = fact_words(Fact::Where, Surface::Thread);
    let (head, tail) = terminal.split_once("pane $CURSIO_PANE ").expect("a screen names the pane by its variable");
    assert!(thread.starts_with(head), "the first words are the screen's: {thread}");
    assert!(thread.contains(&format!("a Thread: a pane {tail}")), "the rest of the place is the screen's: {thread}");
    for fact in [Fact::Manual, Fact::Act, Fact::Plugins, Fact::Pictures, Fact::Who, Fact::Name] {
        assert_eq!(fact_words(fact, Surface::Thread), fact_words(fact, Surface::Terminal), "{fact:?}");
        assert_eq!(fact_words(fact, Surface::Thread), fact_words(fact, Surface::Either), "{fact:?}");
    }
    // The rule about other agents is the one that the Manager's brief puts under its words.
    assert!(paragraph(VendorId::Claude, ChatTools::None, false).unwrap().contains(crate::hint::ACT_LINE));
    // The tool that asks is named as the tool server names it, and Codex is told where its own is: in the Plan mode only.
    let ask = paragraph(VendorId::Codex, ChatTools::Panes, true).unwrap();
    assert!(ask.contains(crate::mcp::ask::NAME), "{ask}");
    let own = VendorId::Codex.spec().acp_quirks.question_tool_in_one_mode().expect("Codex has a question tool in one mode");
    assert!(ask.contains(&format!("Outside {} mode", own.mode)), "Codex's own tool is the one of the mode {}: {ask}", own.mode);
    assert!(VendorId::Codex.spec().lacks_question_tool && !VendorId::Claude.spec().lacks_question_tool, "the card says which of the two is given a question tool");
    // Mended to the new fact (2026-11-19, and again here): Cursor Agent is a third card that is given the question tool, and the only one whose model has no question tool of its own in ANY mode.
    // Its card names no tool of one mode, so its Thread says to ask with ours in every mode and says "Outside ... mode" of nothing. It is told in the note of its first turn (it does not advertise the
    // field), and the words that tell it of the tool at the door are the tool's own, the same in every mode (`acp::tests::doors` pins them).
    let cursor = VendorId::Cursor.spec();
    assert!(cursor.lacks_question_tool, "the card says that Cursor Agent is given a question tool");
    assert!(cursor.acp_quirks.question_tool_in_one_mode().is_none(), "no mode of Cursor Agent has a question tool of its own");
    for tools in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let said = thread_briefing(Some(cursor), tools, true, false, Kept::TODAY);
        let words = said.words_of(Fact::Ask).expect("Cursor Agent is told how to ask where it has the tool");
        assert!(words.contains(crate::mcp::ask::NAME) && !words.contains("Outside"), "{tools:?}: {words}");
        assert_eq!(paragraph(VendorId::Cursor, tools, true), None, "{tools:?}: it takes no system prompt, so it has no paragraph");
    }
    assert!(thread_briefing(Some(cursor), ChatTools::None, true, false, Kept::TODAY).words_of(Fact::Ask).is_none(), "no tools, no question tool to tell of");
}

#[test]
fn the_field_is_one_block_of_text_in_the_mode_append_and_never_override() {
    assert_eq!(system_prompt("Where."), appended("Where."));
    let field = system_prompt("Where.");
    assert_eq!(field["mode"], "append");
    assert_eq!(field["content"].as_array().map(Vec::len), Some(1), "one block, and the schema wants a list that is not empty");
    assert_eq!(field.as_object().map(|object| object.len()), Some(2), "the mode and the content, and nothing that says `override`");
    assert!(!field.to_string().contains("override"), "{field}");
}

#[test]
fn session_new_of_claude_code_and_codex_carries_the_paragraph_in_append_where_they_advertise_the_field() {
    for (name, agent, said) in [("claude", VendorId::Claude, claude_says()), ("codex", VendorId::Codex, codex_says())] {
        for tools in LEVELS {
            let talk = begun(thread_of(name, tools), takes(said.clone()));
            let new = request_of(&talk, "session/new");
            // The tool server of the request is a program here (neither agent said it takes an address), so no question tool is among them.
            let expected = paragraph(agent, tools, false).expect("words");
            assert_eq!(new["params"]["systemPrompt"], appended(&expected), "{name}, {tools:?}: {new}");
            assert_eq!(new["params"]["systemPrompt"]["mode"], "append");
            // Everything else of the request is as it was.
            assert_eq!(new["params"]["cwd"], "/work/project");
            assert_eq!(new["params"]["mcpServers"].as_array().map(Vec::len), Some(usize::from(tools != ChatTools::None)), "{name}, {tools:?}: {new}");
        }
    }
}

#[test]
fn what_it_says_of_the_tools_is_what_the_request_carries() {
    // Claude Code's Thread at each level: the words of that level.
    for tools in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let talk = begun(thread_of("claude", tools), takes(claude_says()));
        let text = request_of(&talk, "session/new")["params"]["systemPrompt"]["content"][0]["text"].as_str().expect("text").to_string();
        assert_eq!(Some(text), paragraph(VendorId::Claude, tools, false), "{tools:?}");
    }
    // A Thread that was given tools and whose agent refused them (pi-acp does, and others may) asks again with none, and tells the agent that.
    let mut talk = begun(thread_of("claude", ChatTools::Panes), takes(claude_says()));
    let first = request_of(&talk, "session/new").clone();
    assert_eq!(first["params"]["systemPrompt"], appended(&paragraph(VendorId::Claude, ChatTools::Panes, false).unwrap()));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "{}", talk.plain());
    let again = talk.sent.last().unwrap();
    assert_eq!(again["params"]["mcpServers"], json!([]), "asked again with none");
    assert_eq!(again["params"]["systemPrompt"], appended(&paragraph(VendorId::Claude, ChatTools::None, false).unwrap()), "and told that it has none: {again}");
}

#[test]
fn codex_is_told_to_ask_with_cursios_tool_where_the_request_gives_it_the_tool_and_not_where_it_does_not() {
    let tools = ChatTools::Panes;
    // Where Codex takes an address (the real one does), Cursio's tools are an address with a key, and the tool that asks the user is among them.
    let at_an_address = json!({"loadSession": true, "mcpCapabilities": {"http": true}, "sessionCapabilities": {"systemPrompt": codex_says()}});
    let talk = begun(thread_of("codex", tools), at_an_address);
    let new = request_of(&talk, "session/new");
    assert_eq!(new["params"]["mcpServers"][0]["type"], "http", "{new}");
    assert_eq!(new["params"]["systemPrompt"], appended(&paragraph(VendorId::Codex, tools, true).unwrap()), "{new}");
    assert!(new["params"]["systemPrompt"]["content"][0]["text"].as_str().unwrap().contains("ask_user_question"));
    // Where it takes none, it is given the program, which has no one to ask: it is not told of a tool it was not given.
    let talk = begun(thread_of("codex", tools), takes(codex_says()));
    let new = request_of(&talk, "session/new");
    assert!(new["params"]["mcpServers"][0].get("type").is_none(), "{new}");
    assert_eq!(new["params"]["systemPrompt"], appended(&paragraph(VendorId::Codex, tools, false).unwrap()), "{new}");
    assert!(!new["params"]["systemPrompt"]["content"][0]["text"].as_str().unwrap().contains("ask_user_question"));
    // Claude Code has its own question tool and is told nothing of ours, at an address or not.
    let at_an_address = json!({"mcpCapabilities": {"http": true}, "sessionCapabilities": {"systemPrompt": claude_says()}});
    let talk = begun(thread_of("claude", tools), at_an_address);
    assert!(!request_of(&talk, "session/new")["params"]["systemPrompt"]["content"][0]["text"].as_str().unwrap().contains("ask_user_question"));
}

/// The four requests that begin a session or go back to one, as one Thread (the same agent, the same tools) makes them: `session/new`, `session/fork`
/// for an agent that can fork, `session/load` for one that can load, and `session/resume` for one that can only go on from a session.
fn the_four_requests(name: &str, tools: ChatTools, said: &Value) -> Vec<(&'static str, Value)> {
    let fork = Options { fork: Some("source".into()), ..thread_of(name, tools) };
    // `Options` is not `Clone`: the Thread that goes back to a session is made once for each of its two requests.
    let back = || Options { resume: Some("old".into()), ..thread_of(name, tools) };
    let forks = json!({"sessionCapabilities": {"systemPrompt": said, "fork": {}}});
    let resumes = json!({"sessionCapabilities": {"systemPrompt": said, "resume": {}}});
    let mut sent = Vec::new();
    for (method, options, capabilities) in [
        ("session/new", thread_of(name, tools), takes(said.clone())),
        ("session/fork", fork, forks),
        ("session/load", back(), takes(said.clone())),
        ("session/resume", back(), resumes),
    ] {
        let talk = begun(options, capabilities);
        sent.push((method, request_of(&talk, method).clone()));
    }
    sent
}

#[test]
fn the_four_requests_of_one_thread_carry_the_same_bytes() {
    for (name, agent, said) in [("claude", VendorId::Claude, claude_says()), ("codex", VendorId::Codex, codex_says())] {
        for tools in LEVELS {
            let requests = the_four_requests(name, tools, &said);
            let expected = appended(&paragraph(agent, tools, false).expect("words"));
            for (method, request) in &requests {
                assert_eq!(request["params"]["systemPrompt"], expected, "{name}, {tools:?}, {method}: {request}");
            }
            let bytes: Vec<String> = requests.iter().map(|(_, request)| request["params"]["systemPrompt"].to_string()).collect();
            assert!(bytes.windows(2).all(|pair| pair[0] == pair[1]), "{name}, {tools:?}: {bytes:?}");
            assert_eq!(requests.iter().map(|(method, _)| *method).collect::<Vec<_>>(), ["session/new", "session/fork", "session/load", "session/resume"]);
        }
    }
}

#[test]
fn an_agent_that_does_not_advertise_the_field_is_sent_none_in_any_request() {
    let shapes: [(&str, Option<Value>); 5] = [
        ("no field", None),
        ("null", Some(Value::Null)),
        ("a string", Some(json!("append"))),
        ("an array", Some(json!(["append"]))),
        ("true", Some(json!(true))),
    ];
    for name in ["claude", "codex"] {
        for (what, shape) in &shapes {
            let mut sessions = json!({"resume": {}, "fork": {}});
            if let Some(shape) = shape {
                sessions["systemPrompt"] = shape.clone();
            }
            let capabilities = json!({"loadSession": true, "sessionCapabilities": sessions});
            // The request that begins a session, the one that forks, and the one that goes back.
            for options in [
                thread_of(name, ChatTools::Panes),
                Options { fork: Some("source".into()), ..thread_of(name, ChatTools::Panes) },
                Options { resume: Some("old".into()), ..thread_of(name, ChatTools::Panes) },
            ] {
                let talk = begun(options, capabilities.clone());
                let begins = talk.sent.get(1).unwrap_or_else(|| panic!("no request after initialize: {:?}", talk.sent_methods()));
                assert!(begins["method"].as_str().is_some_and(|method| method.starts_with("session/")), "{name}, {what}: {begins}");
                assert!(begins["params"].get("systemPrompt").is_none(), "{name}, {what}: {begins}");
            }
        }
    }
}

#[test]
fn an_agent_that_advertises_override_too_is_sent_append_and_never_override() {
    let talk = begun(thread_of("claude", ChatTools::Panes), takes(json!({"mode": {"override": {}, "append": {}}})));
    let new = request_of(&talk, "session/new");
    assert_eq!(new["params"]["systemPrompt"]["mode"], "append", "{new}");
    assert!(!new.to_string().contains("override"), "nothing of the request says `override`: {new}");
    // Claude Code's own recorded wording, which names the mode in a member, changes nothing either.
    let talk = begun(thread_of("claude", ChatTools::None), takes(claude_says()));
    assert!(!request_of(&talk, "session/new").to_string().contains("override"));
}

#[test]
fn a_thread_that_is_not_told_to_tell_where_it_runs_sends_none_to_an_agent_that_advertises_the_field() {
    // `client_prompt = "off"`: the switch is asked at each request and says no.
    for name in ["claude", "codex"] {
        let mut talk = Talk::new(thread_of(name, ChatTools::Panes));
        talk.engine.tells_where_by(|| false);
        up_with(&mut talk, takes(claude_says()));
        assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none(), "{name}: off sends none");
    }
    // An engine that nobody set the switch for (every test but these, and anything that is not `cursio acp`) sends none either.
    for name in ["claude", "codex"] {
        let mut talk = Talk::new(thread_of(name, ChatTools::Panes));
        up_with(&mut talk, takes(claude_says()));
        assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none(), "{name}: the engine's own answer is no");
    }
    // The switch is asked at each request, so a Thread that goes back to a session after it was turned off is sent none.
    let mut off = Talk::new(Options { resume: Some("old".into()), ..thread_of("claude", ChatTools::Panes) });
    off.engine.tells_where_by(|| false);
    up_with(&mut off, takes(claude_says()));
    assert!(request_of(&off, "session/load")["params"].get("systemPrompt").is_none());
}

#[test]
fn the_other_seven_agents_are_sent_none_though_they_advertise_the_field() {
    for name in ["omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh"] {
        let talk = begun(thread_of(name, ChatTools::Panes), takes(claude_says()));
        let begins = talk.sent.get(1).unwrap_or_else(|| panic!("{name}: no request after initialize: {:?}", talk.sent_methods()));
        assert!(begins["params"].get("systemPrompt").is_none(), "{name}: {begins}");
    }
    // An agent that no card knows is sent none too: the words are for the two that have them.
    let talk = begun(Options { name: None, ..thread_of("claude", ChatTools::Panes) }, takes(claude_says()));
    assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none());
}

#[test]
fn the_requests_that_do_not_begin_a_thread_have_none_even_where_the_agent_advertises_it() {
    // The hidden one-off session that writes a subject or a name (`write_within`) is a session of its own with no tools and no Thread: nothing is told, while the text-only shape of a one-off question
    // (`write::Shape`, which does send a system text of its own, in the mode that replaces) is off, as it is until the environment turns it on.
    #[cfg(feature = "gui")]
    {
        let mut scribe = crate::acp::write::Scribe::new("/tmp/folder-of-its-own", "write a subject").with_card(Some(VendorId::Claude.spec()));
        scribe.begin();
        let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": takes(claude_says())}});
        let said = scribe.hear(parse(&hello.to_string()).expect("a message"));
        let request: Value = serde_json::from_str(&said[0]).expect("a line of JSON");
        assert_eq!(request["method"], "session/new");
        assert!(request["params"].get("systemPrompt").is_none(), "{request}");
    }
    // The other requests of a session (a prompt, a mode, a model) are not the ones that begin or go back to one, and carry no such field.
    let mut talk = begun(thread_of("claude", ChatTools::Panes), takes(claude_says()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "hello".into(), files: Vec::new() });
    assert!(talk.sent_methods().contains(&"session/prompt".to_string()), "{:?}", talk.sent_methods());
    for line in talk.sent.iter().filter(|line| !matches!(line["method"].as_str(), Some("session/new" | "initialize"))) {
        assert!(line["params"].get("systemPrompt").is_none(), "{line}");
    }
}
