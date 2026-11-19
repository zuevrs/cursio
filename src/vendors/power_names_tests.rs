//! Whether a start line names an agent of a card (`power.rs`: `names_an_agent`), the question that a helper owed to its Manager asks of its line
//! (`server_ends`). Pure: no pane and no process.

use super::power::*;

#[test]
fn a_start_line_names_an_agent_by_its_program_a_path_to_it_a_package_or_a_spelling_with_quotes() {
    assert!(names_an_agent("claude --model sonnet"));
    assert!(names_an_agent("cd /tmp/work && /usr/local/bin/codex exec 'hello'"));
    assert!(names_an_agent("npx @anthropic-ai/claude-code@latest"));
    assert!(names_an_agent("cla''ude"));
    assert!(names_an_agent("echo hi; \"cla\"ude"));
}

#[test]
fn a_line_that_names_no_agent_or_only_a_word_that_holds_one_does_not() {
    assert!(!names_an_agent(""));
    assert!(!names_an_agent("ls -la; echo claudette"));
    assert!(!names_an_agent("cat notes-about-claude.txt"));
}

#[test]
fn a_word_longer_than_any_program_is_not_taken_for_one() {
    let long = format!("{}claude", "a".repeat(5000));
    assert!(!names_an_agent(&long));
    assert!(names_an_agent(&format!("{long} claude")));
}
