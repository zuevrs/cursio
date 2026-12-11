//! The line that brings a Thread back says whether anyone ever spoke in it (`SavedAgent::spoken`): an agent that only resumes a session tells nothing of what was said, so the Thread's own record goes on the
//! line as `--unspoken`, and the engine gives such a session the briefing and the standing instructions with the first words (`acp::tests::resume_note`).

use super::*;

fn thread(product: Product, session: &str, command: Option<&str>, spoken: bool) -> SavedAgent {
    SavedAgent {
        product: Some(product),
        agent: product.name().to_string(),
        session: Some(session.to_string()),
        chat: true,
        command: command.map(str::to_string),
        spoken,
        ..SavedAgent::default()
    }
}

fn line_of(saved: &SavedAgent) -> String {
    match decide(saved, |_| true, |_, _| true) {
        WhatToDo::Chat { command, .. } => command,
        other => panic!("a Thread goes back as a Thread: {other:?}"),
    }
}

#[test]
fn a_thread_that_nobody_spoke_in_goes_back_with_the_word_that_says_so_before_the_agents_own_words() {
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::OpenCode] {
        let spoken = line_of(&thread(product, "sess-1", None, true));
        let unspoken = line_of(&thread(product, "sess-1", None, false));
        assert!(!spoken.contains("--unspoken"), "{product:?}: {spoken}");
        assert_eq!(unspoken, spoken.replacen(" -- ", " --unspoken -- ", 1), "{product:?}");
        assert!(unspoken.contains(" --resume sess-1 --unspoken -- "), "{product:?}: {unspoken}");
    }
}

#[test]
fn the_line_of_an_agent_of_the_persons_own_says_it_too_and_the_agents_own_words_stay_as_they_were() {
    let own = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- \"/path/to/claude\" --fast";
    let line = line_of(&thread(Product::Claude, "sess-claude-custom", Some(own), false));
    assert_eq!(line, "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-claude-custom --unspoken -- \"/path/to/claude\" --fast");
}

#[test]
fn a_line_that_was_brought_back_with_the_word_does_not_carry_it_into_the_next_one() {
    // The pane's saved line is the line that it was started with: the word before the agent's own is dropped when the line is read again, and said again only where the record still says that nobody spoke.
    let back = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 --unspoken -- \"/path/to/claude\"";
    let spoken = line_of(&thread(Product::Claude, "sess-1", Some(back), true));
    assert!(!spoken.contains("--unspoken"), "{spoken}");
    let unspoken = line_of(&thread(Product::Claude, "sess-1", Some(back), false));
    assert_eq!(unspoken.matches("--unspoken").count(), 1, "{unspoken}");
}
