//! The person's own instructions, one text set in Settings that every agent is told (b2751): in the `systemPrompt` field in the mode `append` for
//! the two agents that take it (Claude Code and Codex), after the paragraph that says where they run, and as a note at the first turn of the Thread
//! for every other agent and for those two where they did not advertise the field. An empty text sends nothing, and the text is read once by an
//! engine, so the four requests of a Thread and each start of its agent say the same bytes.
//!
//! The shapes an agent advertises are the real adapters' own (`system_paragraph.rs`). A stand-in says them in `initialize`; no test here starts a real agent.

use super::*;
use crate::acp::system_paragraph::paragraph;
use crate::briefing::thread_briefing;
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::VendorId;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the person wrote: two lines and a quotation mark, so that nothing is mended on the way.
pub(super) const TEXT: &str = "Answer in French. Keep replies short.\n\nNever use the word \"delve\".";

// Mended to the new fact (`pack_agents_one_briefing_1128`, rule 8): a Thread that has no field to carry the words is given, at its first turn, the briefing of its Thread AND the person's text, in ONE block, the
// briefing first (it was the text alone: the Thread told the eleven agents that take no field nothing of where they are). The two lines that say whose each part is are written out here and not made by
// the engine, so a change of one word of what a model is given shows; the briefing is asked of the one source for the agent and its tools, as the engine asks it.

// Mended to the new fact (b4360, rule 8): the note now ends with a line of its own, so that a replay that joined the note and the person's words into one chunk can be cut there. The line is written out here as the
// other two are, so that a change of one word of what a model is given shows.
const NOTE_ENDS: &str = "End of Cursio's note. The user's own first message follows.";

/// What a Thread of `agent` that has `tools` is told in the note of its first turn, with the person's `text` after the briefing.
pub(super) fn note_of(agent: VendorId, tools: ChatTools, text: &str) -> String {
    format!("{}\n\nStanding instructions from the user, set in Cursio's Settings for every agent:\n\n{text}\n\n{NOTE_ENDS}", briefing_part_of(agent, tools))
}

/// The same where the person has written nothing: the briefing alone, and the line that ends the note.
fn briefing_note_of(agent: VendorId, tools: ChatTools) -> String {
    format!("{}\n\n{NOTE_ENDS}", briefing_part_of(agent, tools))
}

/// The head line and the briefing, which both notes begin with.
fn briefing_part_of(agent: VendorId, tools: ChatTools) -> String {
    let said = thread_briefing(Some(agent.spec()), tools, false, false, Kept::TODAY).text();
    format!("Cursio, the app this Thread runs in, tells you the following before the user's first message. It is not a message from the user:\n{said}")
}

pub(super) fn mine() -> String {
    TEXT.to_string()
}

fn none() -> String {
    String::new()
}

fn claude_says() -> Value {
    json!({"mode": {"override": {}}})
}

fn codex_says() -> Value {
    json!({})
}

/// What an agent that takes a system prompt, as `said`, says in `initialize` besides: that it can go back to a session in both ways.
fn takes(said: Value) -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"systemPrompt": said, "resume": {}}})
}

/// What an agent that does not take the field says in `initialize`.
pub(super) fn takes_none() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"resume": {}}})
}

/// A Thread of the agent that the card `name` is for, at the level of tools that the window gives it with a tool server that is a program.
fn thread_of(name: &str) -> Options {
    Options { name: Some(name.into()), tools: ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() }
}

/// A Thread of an agent that has no words of its own for the paragraph, with no tools: what the note tests need and no more.
pub(super) fn bare_thread_of(name: &str) -> Options {
    Options { name: Some(name.into()), ..chatty() }
}

/// A Thread that tells where it runs, whose text is `custom`, and that has heard `capabilities`: the request that begins its session is out.
pub(super) fn begun(options: Options, capabilities: Value, custom: fn() -> String) -> Talk {
    let mut talk = Talk::new(options);
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(custom);
    up_with(&mut talk, capabilities);
    talk
}

/// The same, with the session answered: ready for the first message.
fn ready(options: Options, capabilities: Value, custom: fn() -> String) -> Talk {
    let mut talk = begun(options, capabilities, custom);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

/// The field as the schema words it for the mode `append`: one block of text.
fn appended(text: &str) -> Value {
    json!({"mode": "append", "content": [{"type": "text", "text": text}]})
}

pub(super) fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The agent ends the turn that is at work well.
pub(super) fn finish(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// The blocks of each prompt that went to the agent, in the order they went, as the texts they carry.
pub(super) fn blocks_sent(talk: &Talk) -> Vec<Vec<String>> {
    talk.sent
        .iter()
        .filter(|line| line["method"] == "session/prompt")
        .map(|line| {
            line["params"]["prompt"].as_array().expect("blocks").iter().map(|block| block["text"].as_str().unwrap_or_default().to_string()).collect()
        })
        .collect()
}

/// Whether any line that went to the agent carries `words`, as JSON writes them.
fn carries(talk: &Talk, words: &str) -> bool {
    talk.sent.iter().any(|line| line.to_string().contains(&words.replace('"', "\\\"").replace('\n', "\\n")))
}

#[test]
fn claude_code_and_codex_are_given_the_text_in_the_system_prompt_after_the_paragraph_that_says_where_they_run() {
    for (name, agent, said) in [("claude", VendorId::Claude, claude_says()), ("codex", VendorId::Codex, codex_says())] {
        let mut talk = ready(thread_of(name), takes(said), mine);
        let new = request_of(&talk, "session/new");
        let where_words = paragraph(agent, ChatTools::Panes, false).expect("words");
        assert_eq!(new["params"]["systemPrompt"], appended(&format!("{where_words}\n\n{TEXT}")), "{name}: {new}");
        assert_eq!(new["params"]["systemPrompt"]["mode"], "append", "{name}: the mode is never override");
        assert!(!new.to_string().contains("override"), "{name}: {new}");
        // The field took it, so the first turn is the person's words and nothing else: the text is told once.
        say(&mut talk, "fix the build");
        assert_eq!(blocks_sent(&talk), [["fix the build"]], "{name}");
        assert!(!carries(&talk, &note_of(agent, ChatTools::Panes, TEXT)), "{name}: no note where the field carries the text");
        assert!(!carries(&talk, "tells you the following before the user's first message"), "{name}: nor the briefing's own, which the field carries");
    }
}

#[test]
fn the_four_requests_of_one_thread_carry_the_same_bytes_with_the_text_in_them() {
    for (name, said) in [("claude", claude_says()), ("codex", codex_says())] {
        let fork = Options { fork: Some("source".into()), ..thread_of(name) };
        let back = || Options { resume: Some("old".into()), ..thread_of(name) };
        let forks = json!({"sessionCapabilities": {"systemPrompt": said, "fork": {}}});
        let resumes = json!({"sessionCapabilities": {"systemPrompt": said, "resume": {}}});
        let mut fields = Vec::new();
        for (method, options, capabilities) in [
            ("session/new", thread_of(name), takes(said.clone())),
            ("session/fork", fork, forks),
            ("session/load", back(), takes(said.clone())),
            ("session/resume", back(), resumes),
        ] {
            let talk = begun(options, capabilities, mine);
            fields.push((method, request_of(&talk, method)["params"]["systemPrompt"].clone()));
        }
        for (method, field) in &fields {
            assert!(field["content"][0]["text"].as_str().is_some_and(|text| text.ends_with(TEXT)), "{name}, {method}: {field}");
            assert_eq!(*field, fields[0].1, "{name}, {method}: the same bytes in each of the four");
        }
    }
}

#[test]
fn with_the_paragraph_switched_off_the_text_goes_alone_and_with_no_text_the_paragraph_goes_alone() {
    for (name, said) in [("claude", claude_says()), ("codex", codex_says())] {
        // `client_prompt = "off"` is a switch about where the Thread runs, and takes nothing from the person's own words.
        let mut talk = Talk::new(thread_of(name));
        talk.engine.tells_where_by(|| false);
        talk.engine.custom_instructions_by(mine);
        up_with(&mut talk, takes(said.clone()));
        assert_eq!(request_of(&talk, "session/new")["params"]["systemPrompt"], appended(TEXT), "{name}");
        // And the other way: the paragraph with no text is the paragraph as it was, to the byte.
        let talk = begun(thread_of(name), takes(said), none);
        let agent = if name == "claude" { VendorId::Claude } else { VendorId::Codex };
        assert_eq!(request_of(&talk, "session/new")["params"]["systemPrompt"], appended(&paragraph(agent, ChatTools::Panes, false).unwrap()), "{name}");
    }
}

#[test]
fn an_empty_text_sends_nothing_not_even_a_blank_line() {
    let blanks: [fn() -> String; 3] = [none, || "  \n\t \r\n ".to_string(), || "\u{a0}\u{2003}".to_string()];
    for blank in blanks {
        for (name, agent, said) in [("claude", VendorId::Claude, claude_says()), ("codex", VendorId::Codex, codex_says())] {
            let mut talk = ready(thread_of(name), takes(said.clone()), blank);
            let new = request_of(&talk, "session/new");
            assert_eq!(new["params"]["systemPrompt"], appended(&paragraph(agent, ChatTools::Panes, false).unwrap()), "{name}: {new}");
            // Where the field is not advertised, a blank text is no part of the note: it is the briefing alone, with no line of the text's and no blank one after it.
            let mut bare = ready(thread_of(name), takes_none(), blank);
            assert!(request_of(&bare, "session/new")["params"].get("systemPrompt").is_none());
            say(&mut bare, "first");
            say(&mut talk, "first");
            assert_eq!(blocks_sent(&bare), [vec![briefing_note_of(agent, ChatTools::Panes), "first".to_string()]], "{name}");
            assert_eq!(blocks_sent(&talk), [["first"]], "{name}");
        }
        for agent in VendorId::ALL.into_iter().filter(|agent| !matches!(agent, VendorId::Claude | VendorId::Codex)) {
            let mut talk = ready(bare_thread_of(agent.spec().key), takes_none(), blank);
            say(&mut talk, "first");
            assert_eq!(blocks_sent(&talk), [vec![briefing_note_of(agent, ChatTools::None), "first".to_string()]], "{agent:?}");
            assert!(!blocks_sent(&talk)[0][0].contains("Standing instructions"), "{agent:?}: a blank text has no line of its own");
        }
    }
}

#[test]
fn every_other_agent_is_given_the_text_as_a_note_at_its_first_turn_and_never_the_field() {
    for agent in VendorId::ALL.into_iter().filter(|agent| !matches!(agent, VendorId::Claude | VendorId::Codex)) {
        // Whether or not it says it takes the field: Cursio words the field for two agents, and a field that goes where it was not tried is a session lost.
        for (what, capabilities) in [("no field", takes_none()), ("the field advertised", takes(claude_says()))] {
            let mut talk = ready(bare_thread_of(agent.spec().key), capabilities, mine);
            assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none(), "{agent:?}, {what}: {}", request_of(&talk, "session/new"));
            say(&mut talk, "fix the build");
            assert_eq!(blocks_sent(&talk), [vec![note_of(agent, ChatTools::None, TEXT), "fix the build".to_string()]], "{agent:?}, {what}: the note goes before the person's words");
            // Only the first turn: the second is the person's words alone.
            finish(&mut talk);
            say(&mut talk, "and now the tests");
            let sent = blocks_sent(&talk);
            assert_eq!(sent.len(), 2, "{agent:?}, {what}: {:?}", talk.sent_methods());
            assert_eq!(sent[1], ["and now the tests"], "{agent:?}, {what}");
            // What the window is told is what the person said, with no note in it.
            assert!(talk.chat.iter().all(|event| !format!("{event:?}").contains("Standing instructions")), "{agent:?}, {what}: the Thread shows the person's own words");
        }
    }
}

#[test]
fn claude_code_and_codex_that_did_not_advertise_the_field_are_given_the_note_instead() {
    for (name, agent) in [("claude", VendorId::Claude), ("codex", VendorId::Codex)] {
        let mut talk = ready(thread_of(name), takes_none(), mine);
        assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none(), "{name}");
        say(&mut talk, "hello");
        assert_eq!(blocks_sent(&talk), [vec![note_of(agent, ChatTools::Panes, TEXT), "hello".to_string()]], "{name}");
    }
}

#[test]
fn a_first_turn_that_is_a_command_of_the_agent_goes_as_it_is_and_the_note_goes_with_the_next_turn() {
    let mut talk = ready(bare_thread_of("omp"), takes_none(), mine);
    say(&mut talk, "/review");
    assert_eq!(blocks_sent(&talk), [["/review"]], "a command is read from the first character of its message, so nothing goes before it");
    finish(&mut talk);
    say(&mut talk, "hello");
    assert_eq!(blocks_sent(&talk)[1], [note_of(VendorId::Omp, ChatTools::None, TEXT), "hello".to_string()], "{:?}", talk.sent_methods());
    finish(&mut talk);
    say(&mut talk, "again");
    assert_eq!(blocks_sent(&talk)[2], ["again"]);
    // The bang of a shell line is a command in the same way: it is read from its first character.
    let mut talk = ready(bare_thread_of("omp"), takes_none(), mine);
    say(&mut talk, "!ls");
    assert_eq!(blocks_sent(&talk), [["!ls"]]);
}

// Mended to the new fact (b5880, rule 8): a session that was gone back to is not told again only where its load told a message of the person, which is what says that it had its first turn; a load that
// told none is the session of a Thread that was never spoken to, and it is told (`resume_note.rs`). The resume here tells the first message of the session, as every agent that loads one does.
#[test]
fn a_thread_that_goes_back_to_a_session_that_told_its_first_turn_or_forks_one_is_not_told_again_at_its_first_turn() {
    for (what, options) in [
        ("resume", Options { resume: Some("old".into()), ..bare_thread_of("omp") }),
        ("fork", Options { fork: Some("source".into()), ..bare_thread_of("omp") }),
    ] {
        let capabilities = json!({"loadSession": true, "sessionCapabilities": {"resume": {}, "fork": {}}});
        let mut talk = begun(options, capabilities, mine);
        let begins = talk.sent.iter().find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt")).expect("a request").clone();
        let before = talk.sent.len();
        if what == "resume" {
            in_session(&mut talk, "old", user_said("m1", "fix the parser"));
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": {"sessionId": "s1"}}));
        // A fork is gone back to what it made, so that what was said in it is shown: one more request to answer before the first message goes.
        if talk.sent.len() > before && talk.sent_methods().last().map(String::as_str) == Some("session/load") {
            let load = talk.sent.last().unwrap()["id"].clone();
            talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
        }
        say(&mut talk, "carry on");
        assert_eq!(blocks_sent(&talk), [["carry on"]], "{what}: the session has had its first turn already");
    }
}

#[test]
fn a_turn_that_is_sent_again_after_a_failure_carries_the_note_it_was_sent_with() {
    let mut talk = ready(bare_thread_of("omp"), takes_none(), mine);
    talk.engine.tries_again_by(|| true, None);
    say(&mut talk, "fix the build");
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    // The first wait is over whatever the Thread's session moved it to: 8 s and a fifth of it, to whole seconds.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let sent = blocks_sent(&talk);
    assert_eq!(sent.len(), 2, "sent again: {:?}", talk.sent_methods());
    assert_eq!(sent[0], [note_of(VendorId::Omp, ChatTools::None, TEXT), "fix the build".to_string()]);
    assert_eq!(sent[1], sent[0], "as it was, with the note in it, and not a second note");
}

#[test]
fn the_text_is_read_once_by_an_engine_so_a_changed_setting_never_changes_a_thread_that_is_at_work() {
    static READS: AtomicUsize = AtomicUsize::new(0);
    fn first_and_then_another() -> String {
        if READS.fetch_add(1, Ordering::SeqCst) == 0 { "First words.".to_string() } else { "Other words.".to_string() }
    }
    // A Thread whose agent refused the tools asks again with none: two requests of one engine, and a person who changed the setting between them.
    let mut talk = begun(thread_of("claude"), takes(claude_says()), first_and_then_another);
    assert!(request_of(&talk, "session/new")["params"]["systemPrompt"]["content"][0]["text"].as_str().unwrap().ends_with("First words."));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "{}", talk.plain());
    let again = talk.sent.last().unwrap();
    assert!(again["params"]["systemPrompt"]["content"][0]["text"].as_str().unwrap().ends_with("First words."), "{again}");
    assert!(!again.to_string().contains("Other words."), "{again}");
    assert_eq!(READS.load(Ordering::SeqCst), 1, "the config is read one time for an engine");
}

#[test]
fn a_thread_that_was_not_told_about_the_text_sends_none_and_the_agent_is_asked_nothing_of_the_setting() {
    // `cursio acp` is what tells an engine to read the setting (`custom_instructions_by`); an engine that nobody told reads nothing, as one that is not told
    // to say where it runs (`tells_where_by`) says nothing of where.
    for (name, said) in [("claude", claude_says()), ("codex", codex_says())] {
        let mut talk = Talk::new(thread_of(name));
        up_with(&mut talk, takes(said));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none(), "{name}");
        say(&mut talk, "hello");
        assert_eq!(blocks_sent(&talk), [["hello"]], "{name}");
    }
}
