//! Where an agent opens when the door that opens it names no form (`opens_in`, `opening_in`, `Agent::line_in`): a Thread where nothing is said, the person's word for the agent first
//! (`[agent_start.KEY] open_in`), the older lists where the agent has no word, and the palette's row in the form that is chosen. The words of a file are `config/agent_start_open_in_tests.rs`'s.

use super::*;
use crate::config::Config;

const CHAT: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";

fn config(text: &str) -> Config {
    Config::parse(text).unwrap()
}

fn both() -> Agent {
    Agent { name: "Claude Code".to_string(), command: "claude".to_string(), listed: false, twin: Some(CHAT.to_string()) }
}

#[test]
fn where_nothing_is_said_every_agent_opens_as_a_thread_and_the_terminal_is_a_choice() {
    let quiet = config("");
    for name in ["Claude Code", "Codex", "OpenCode", "omp", "dsh", "Some Agent Of Mine"] {
        assert_eq!(opens_in(&quiet, name), Form::Chat, "{name}");
    }
}

#[test]
fn the_word_of_the_agent_is_heard_by_its_card_and_beats_the_older_lists() {
    let said = config("acp_agents = [\"Codex\"]\nown_screen_agents = [\"Claude Code\"]\n\n[agent_start.claude]\nopen_in = \"thread\"\n\n[agent_start.codex]\nopen_in = \"terminal\"\n");
    assert_eq!(opens_in(&said, "Claude Code"), Form::Chat, "the word beats the list that said the other");
    assert_eq!(opens_in(&said, "Codex"), Form::Terminal);
    assert_eq!(opens_in(&said, "OpenCode"), Form::Chat, "an agent that nothing was said of");
}

#[test]
fn the_older_lists_are_heard_where_the_agent_has_no_word() {
    let lists = config("acp_agents = [\"Gemini CLI\"]\nown_screen_agents = [\"omp\", \"Some Agent Of Mine\"]\n");
    assert_eq!(opens_in(&lists, "Gemini CLI"), Form::Chat);
    assert_eq!(opens_in(&lists, "omp"), Form::Terminal, "omp is a Thread unless the list keeps it in its own screen");
    assert_eq!(opens_in(&lists, "Some Agent Of Mine"), Form::Terminal, "an agent that has no card has only the lists to say it");
    assert_eq!(opens_in(&lists, "Codex"), Form::Chat);
}

#[test]
fn what_the_person_said_of_an_agent_is_told_from_the_thread_that_every_agent_has_where_nothing_is_said() {
    let said = config("acp_agents = [\"Gemini CLI\"]\nown_screen_agents = [\"omp\"]\n\n[agent_start.codex]\nopen_in = \"terminal\"\n");
    assert_eq!(opens_in_said(&said, "Gemini CLI"), Some(Form::Chat));
    assert_eq!(opens_in_said(&said, "omp"), Some(Form::Terminal));
    assert_eq!(opens_in_said(&said, "Codex"), Some(Form::Terminal), "the word of its card");
    assert_eq!(opens_in_said(&said, "OpenCode"), None, "nothing was said of it, and it opens as a Thread all the same");
    assert_eq!(opens_in(&said, "OpenCode"), Form::Chat);
}

#[test]
fn an_agent_has_a_line_for_each_form_it_has_and_none_for_the_form_it_has_not() {
    let agent = both();
    assert_eq!(agent.line_in(Form::Terminal), Some("claude"));
    assert_eq!(agent.line_in(Form::Chat), Some(CHAT));
    let screen = Agent { twin: None, ..both() };
    assert_eq!(screen.line_in(Form::Terminal), Some("claude"));
    assert_eq!(screen.line_in(Form::Chat), None, "an agent with one form has no line for the other");
    let thread = Agent { command: CHAT.to_string(), twin: None, ..both() };
    assert_eq!(thread.line_in(Form::Terminal), None);
}

#[test]
fn a_row_of_the_palette_is_the_form_that_its_person_chose_where_the_agent_has_both() {
    let nothing = opening_in(&config(""), both());
    assert_eq!((nothing.command.as_str(), nothing.twin.as_deref()), (CHAT, Some("claude")), "a Thread where nothing is said, and the screen is a key away");
    let chose = config("[agent_start.claude]\nopen_in = \"terminal\"\n");
    let screen = opening_in(&chose, both());
    assert_eq!((screen.command.as_str(), screen.twin.as_deref()), ("claude", Some(CHAT)), "the Terminal where that was chosen");
}

#[test]
fn an_agent_with_one_form_and_one_that_is_named_in_the_config_are_as_they_are() {
    let chose = config("[agent_start.claude]\nopen_in = \"terminal\"\n");
    let thread = Agent { command: CHAT.to_string(), twin: None, ..both() };
    assert_eq!(opening_in(&chose, thread.clone()), thread, "no screen to open: the Thread stays");
    let screen = Agent { twin: None, ..both() };
    assert_eq!(opening_in(&config(""), screen.clone()), screen, "no Thread to open: the screen stays");
    let named = Agent { listed: true, ..both() };
    assert_eq!(opening_in(&config(""), named.clone()), named, "a row the config names is as the config wrote it");
}
