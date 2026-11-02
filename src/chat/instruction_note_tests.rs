//! The words of the note that says an instruction file changed after the session began (`fix172` t5), and how the window knows them: the names of at most
//! three files and how many more, `it` for one and `them` for more, and no other words that are taken for the note.

use super::*;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

#[test]
fn one_file_is_named_and_read_as_it() {
    assert_eq!(
        instruction_note(&names(&["AGENTS.md"]), 0),
        "AGENTS.md changed after this session began; the agent reads it only when a session begins"
    );
}

#[test]
fn two_files_and_three_are_joined_with_and_and_are_read_as_them() {
    assert_eq!(
        instruction_note(&names(&["AGENTS.md", "CLAUDE.md"]), 0),
        "AGENTS.md and CLAUDE.md changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_note(&names(&["AGENTS.md", "CLAUDE.md", "GEMINI.md"]), 0),
        "AGENTS.md, CLAUDE.md and GEMINI.md changed after this session began; the agent reads them only when a session begins"
    );
}

#[test]
fn what_is_left_of_the_names_is_counted_and_the_words_are_for_more_than_one() {
    assert_eq!(
        instruction_note(&names(&["a.md", "b.md", "c.md"]), 4),
        "a.md, b.md, c.md and 4 more changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_note(&names(&["a.md"]), 1),
        "a.md and 1 more changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_note(&[], 2),
        "2 instruction files changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_note(&[], 0),
        "An instruction file changed after this session began; the agent reads it only when a session begins"
    );
}

#[test]
fn the_window_knows_the_note_by_its_words_and_takes_nothing_else_for_it() {
    for note in [
        instruction_note(&names(&["AGENTS.md"]), 0),
        instruction_note(&names(&["AGENTS.md", "CLAUDE.md"]), 0),
        instruction_note(&names(&["a.md", "b.md", "c.md"]), 9),
        instruction_note(&[], 3),
    ] {
        assert!(is_instruction_note(&note), "{note}");
    }
    for other in [
        "",
        "AGENTS.md changed",
        "The agent reads it only when a session begins",
        "A file changed after this session began",
        "AGENTS.md changed after this session began",
        "the agent reads it only when a session begins",
        "AGENTS.md changed after this session began; the agent reads it when it likes",
        "Model set to Claude Opus 4.1.",
    ] {
        assert!(!is_instruction_note(other), "{other}");
    }
}

#[test]
fn the_note_is_a_note_of_the_conversation_like_any_other_and_stays_when_the_agent_is_up() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    log.apply(Event::Note { text: instruction_note(&names(&["AGENTS.md"]), 0), bad: false });
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    let lines = log.describe();
    assert_eq!(lines.iter().filter(|line| line.starts_with("note") && line.contains("AGENTS.md changed")).count(), 1, "{lines:?}");
}
