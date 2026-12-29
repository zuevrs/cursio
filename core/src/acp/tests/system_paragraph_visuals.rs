//! The fact that the briefing of a Thread has about visuals while `draw_visuals` is on (`briefing::Fact::Visuals`): it comes after the other facts but the name of the tab, only for the two agents that
//! have a paragraph, within a hundred words with no number, path or line in it, in the same bytes every time, and a session carries it only where the engine was told that the switch is on (and the
//! paragraph is sent at all).

use super::*;
use crate::acp::system_paragraph::{paragraph, paragraph_with};
use crate::briefing::{Fact, Surface, fact_words};
use crate::config::ChatTools;
use crate::vendors::VendorId;

const LEVELS: [ChatTools; 4] = [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All];

/// The sentence as it is written here, so that a change of one word of what a model is given shows.
const SAID: &str = "To draw a chart, mockup or demo in your reply, write one small page of HTML in a fenced block whose language is visual: it is shown in place with no network, so it must hold everything it needs.";

fn claude_says() -> Value {
    json!({"mode": {"override": {}}})
}

fn takes(said: Value) -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"systemPrompt": said, "resume": {}}})
}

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

/// A Thread that is told to tell where it runs, and, as `visuals` says, told that the visuals are on (`Some(true)`), off (`Some(false)`) or nothing (`None`: the engine's own answer).
fn begun(options: Options, capabilities: Value, visuals: Option<bool>) -> Talk {
    let mut talk = Talk::new(options);
    talk.engine.tells_where_by(|| true);
    match visuals {
        Some(true) => talk.engine.tells_visuals_by(|| true),
        Some(false) => talk.engine.tells_visuals_by(|| false),
        None => {}
    }
    up_with(&mut talk, capabilities);
    talk
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

fn appended(text: &str) -> Value {
    json!({"mode": "append", "content": [{"type": "text", "text": text}]})
}

#[test]
fn the_sentence_comes_after_the_rest_and_only_where_it_is_asked_for() {
    for agent in [VendorId::Claude, VendorId::Codex] {
        for tools in LEVELS {
            for question_tool in [false, true] {
                let plain = paragraph(agent, tools, question_tool).expect("words");
                assert_eq!(paragraph_with(agent, tools, question_tool, false).as_deref(), Some(plain.as_str()), "{agent:?}, {tools:?}: with no visuals it is the paragraph that it was");
                // Mended to the new fact: the briefing is a line for each fact, so the fact comes on a line of its own after the others and not after a space.
                assert_eq!(paragraph_with(agent, tools, question_tool, true), Some(format!("{plain}\n{SAID}")), "{agent:?}, {tools:?}: the fact is the last line of it");
            }
        }
    }
    // The other seven have none, with the visuals on as without.
    for agent in VendorId::ALL.into_iter().filter(|agent| !matches!(agent, VendorId::Claude | VendorId::Codex)) {
        for tools in LEVELS {
            assert_eq!(paragraph_with(agent, tools, true, true), None, "{agent:?}, {tools:?}");
        }
    }
}

// Mended to the new fact: the bound of a hundred words, and of no digit, path, line or quotation mark, was the whole paragraph's; the whole is a briefing of six facts and more (the bounds of its
// words are in `system_paragraph.rs`), and what is held here is the fact of the visuals: within a hundred words, with none of those in it, and the same bytes every time it is asked.
#[test]
fn the_fact_of_the_visuals_is_at_most_a_hundred_words_and_has_no_number_path_or_line_and_is_the_same_every_time() {
    for surface in Surface::ALL {
        let text = fact_words(Fact::Visuals, surface);
        let words = text.split_whitespace().count();
        assert!(words <= 100, "{surface:?}: {words} words: {text}");
        assert!(!text.chars().any(|letter| letter.is_ascii_digit() || matches!(letter, '/' | '\\' | '$' | '~' | '\n' | '\r' | '\t' | '`')), "{surface:?}: {text}");
        assert_eq!(text, text.trim(), "no space at either end");
        assert!(text.ends_with('.'), "a sentence: {text}");
        assert_eq!(text, SAID, "the same words on every surface: only a Thread draws, so only a Thread tells it");
    }
    for agent in [VendorId::Claude, VendorId::Codex] {
        for tools in LEVELS {
            for question_tool in [false, true] {
                let text = paragraph_with(agent, tools, question_tool, true).expect("words");
                assert!(text.ends_with(SAID) && text.matches(SAID).count() == 1, "{agent:?}, {tools:?}: told once, last");
                for _ in 0..3 {
                    assert_eq!(paragraph_with(agent, tools, question_tool, true).as_deref(), Some(text.as_str()));
                }
            }
        }
    }
}

#[test]
fn the_sentence_names_the_block_and_says_that_it_has_no_network() {
    // The words are looked for in what a Thread whose visuals are on gives its agent, and not only in the copy of the sentence above, which no change of the sentence would touch.
    let given = paragraph_with(VendorId::Claude, ChatTools::None, false, true).expect("words");
    for word in ["chart", "mockup", "demo", "HTML", "fenced block", "language is visual", "no network", "hold everything it needs"] {
        assert!(SAID.contains(word), "{word}: {SAID}");
        assert!(given.contains(word), "{word}: {given}");
    }
    // An ordinary paragraph never mentions the block: only the switch brings it in.
    for agent in [VendorId::Claude, VendorId::Codex] {
        for tools in LEVELS {
            assert!(!paragraph(agent, tools, true).expect("words").to_lowercase().contains("visual"), "{agent:?}, {tools:?}");
        }
    }
}

#[test]
fn a_session_carries_the_sentence_where_the_engine_was_told_the_visuals_are_on_and_not_otherwise() {
    for (name, agent) in [("claude", VendorId::Claude), ("codex", VendorId::Codex)] {
        for tools in [ChatTools::None, ChatTools::Panes] {
            let on = begun(thread_of(name, tools), takes(claude_says()), Some(true));
            assert_eq!(request_of(&on, "session/new")["params"]["systemPrompt"], appended(&paragraph_with(agent, tools, false, true).unwrap()), "{name}, {tools:?}: on");
            for visuals in [Some(false), None] {
                let off = begun(thread_of(name, tools), takes(claude_says()), visuals);
                assert_eq!(request_of(&off, "session/new")["params"]["systemPrompt"], appended(&paragraph(agent, tools, false).unwrap()), "{name}, {tools:?}: {visuals:?}");
                assert!(!request_of(&off, "session/new").to_string().to_lowercase().contains("visual"), "{name}, {tools:?}: {visuals:?}");
            }
        }
    }
}

#[test]
fn the_visuals_do_not_bring_a_paragraph_where_there_is_none() {
    // The switch of the visuals is on and the one that tells where the Thread runs is off: nothing is sent.
    let mut talk = Talk::new(thread_of("claude", ChatTools::Panes));
    talk.engine.tells_where_by(|| false);
    talk.engine.tells_visuals_by(|| true);
    up_with(&mut talk, takes(claude_says()));
    assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none());
    // An agent that has no words, or that does not advertise the field, is sent none either.
    for name in ["omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh"] {
        let talk = begun(thread_of(name, ChatTools::Panes), takes(claude_says()), Some(true));
        let begins = talk.sent.get(1).unwrap_or_else(|| panic!("{name}: no request after initialize: {:?}", talk.sent_methods()));
        assert!(begins["params"].get("systemPrompt").is_none(), "{name}: {begins}");
    }
    let talk = begun(thread_of("claude", ChatTools::Panes), json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}), Some(true));
    assert!(request_of(&talk, "session/new")["params"].get("systemPrompt").is_none());
}
