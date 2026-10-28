//! What the field of a Thread says while its agent is not up (build89, `s3`), as data with no window: `Connecting to` and the agent's name by its
//! card, found from the command that began the Thread, then from what the agent said it is, and `the agent` where nothing says.

use crate::chat_ui::cards::connecting_words;

#[test]
fn the_name_is_the_one_the_card_of_the_agent_gives_it() {
    assert_eq!(connecting_words("Claude Code", None), "Connecting to Claude");
    assert_eq!(connecting_words("Codex", None), "Connecting to Codex");
    assert_eq!(connecting_words("omp", None), "Connecting to omp");
    assert_eq!(connecting_words("OpenCode", None), "Connecting to OpenCode");
}

#[test]
fn the_command_of_the_thread_finds_the_card_when_the_agent_names_itself_in_its_own_way() {
    let command = "cursio acp --resume s-1 -- claude-agent-acp";
    assert_eq!(connecting_words("Claude Agent 0.2.1", Some(command)), "Connecting to Claude");
    assert_eq!(connecting_words("", Some(command)), "Connecting to Claude");
    assert_eq!(connecting_words("", Some("cursio acp --name \"Codex\" -- codex-acp")), "Connecting to Codex");
}

#[test]
fn an_agent_with_no_card_is_named_as_it_names_itself_and_one_that_says_nothing_is_the_agent() {
    assert_eq!(connecting_words("Some Tool 3", None), "Connecting to Some Tool 3");
    assert_eq!(connecting_words("   ", None), "Connecting to the agent");
    assert_eq!(connecting_words("", Some("cursio acp -- /opt/x/agent --acp")), "Connecting to the agent");
}
