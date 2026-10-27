//! The first message of a Thread that was continued in its own pane (`build77_thread_first`, t3): what `carried_from` reads back out of the words
//! that `first_prompt` writes, and that no other message is taken for it. The window shows such a message as a small card, so a message of a
//! person's that is taken for one would be hidden from them.

use super::*;
use crate::testkit::hostile;
use std::path::Path;

const BRIEF: &str = "/data/handoffs/2026-10-27-claude-code-to-codex.md";

#[test]
fn the_prompt_that_names_a_file_is_read_back_with_the_agent_the_folder_and_the_file() {
    let prompt = first_prompt("Claude Code", "/work/app", Where::File(Path::new(BRIEF)));
    let carried = carried_from(&prompt).expect("a prompt of ours is read");
    assert_eq!(carried, Carried { from: "Claude Code".into(), folder: "/work/app".into(), file: Some(PathBuf::from(BRIEF)) });
}

#[test]
fn the_prompt_that_has_the_brief_in_it_is_read_back_with_no_file() {
    let prompt = first_prompt("Codex", "/work/app", Where::Inline("# Handoff brief\n\n## Goal\n\nfix the parser\n"));
    let carried = carried_from(&prompt).expect("the inline form is read too");
    assert_eq!(carried, Carried { from: "Codex".into(), folder: "/work/app".into(), file: None });
}

#[test]
fn an_inline_brief_that_holds_an_older_pointer_stays_an_inline_message() {
    let older = first_prompt("Claude Code", "/old", Where::File(Path::new(BRIEF)));
    let prompt = first_prompt("Codex", "/work/app", Where::Inline(&format!("# Handoff brief\n\n- asked: {older}\n")));
    let carried = carried_from(&prompt).expect("read");
    assert_eq!(carried, Carried { from: "Codex".into(), folder: "/work/app".into(), file: None }, "the brief is inside the message, there is no file");
}

#[test]
fn what_a_person_typed_is_no_pointer_even_where_it_begins_like_one() {
    let lead = "You are continuing work that was started in";
    let texts = [
        String::new(),
        "continue with the parser".to_string(),
        lead.to_string(),
        format!("{lead} Claude Code"),
        format!("{lead} Claude Code, in /w"),
        format!("{lead} Claude Code, in /w. Read the handoff brief at {BRIEF}"),
        format!("{lead} Claude Code, in /w. Read the handoff brief at  first: it says what was asked, which files"),
        format!("{lead} Claude Code, in /w. Read the handoff brief at /x\n first: it says what was asked,"),
        format!("{lead} , in /w. The handoff brief follows: it says"),
        format!("{lead} Claude Code, in /w. And then look at the brief."),
        format!(" {lead} Claude Code, in /w. The handoff brief follows:"),
    ];
    for text in &texts {
        assert_eq!(carried_from(text), None, "{text:?} is no pointer");
    }
    // The head of the second form is all that is read of it: what follows the colon is the brief, which the card does not show.
    let head = format!("{lead} Claude, in /w. The handoff brief follows:");
    assert_eq!(carried_from(&head).map(|carried| carried.from), Some("Claude".to_string()));
}

#[test]
fn a_name_that_runs_over_a_line_or_is_too_long_is_no_agent() {
    let long = "A".repeat(81);
    assert!(carried_from(&first_prompt(&long, "/w", Where::File(Path::new(BRIEF)))).is_none());
    assert!(carried_from(&first_prompt("Two\nlines", "/w", Where::File(Path::new(BRIEF)))).is_none());
    assert!(carried_from(&first_prompt(&"A".repeat(80), "/w", Where::File(Path::new(BRIEF)))).is_some(), "eighty letters are a name");
}

#[test]
fn hostile_text_in_every_place_never_panics_and_what_is_read_is_what_went_in() {
    for (name, text) in hostile::texts() {
        let plain_name = !text.trim().is_empty() && text.chars().count() <= 80 && !text.contains('\n');
        // As the agent's name.
        match carried_from(&first_prompt(&text, "/w", Where::File(Path::new(BRIEF)))) {
            Some(carried) => {
                assert!(plain_name, "{name}: {text:?} is no name of an agent");
                assert_eq!((carried.from.as_str(), carried.folder.as_str()), (text.as_str(), "/w"), "{name}");
            }
            None => assert!(!plain_name, "{name}: {text:?} is a name and was not read"),
        }
        // As the folder, in both forms.
        let by_file = carried_from(&first_prompt("Codex", &text, Where::File(Path::new(BRIEF)))).unwrap_or_else(|| panic!("{name}: a folder is read"));
        assert_eq!((by_file.folder.as_str(), by_file.file.as_deref()), (text.as_str(), Some(Path::new(BRIEF))), "{name}");
        let inline = carried_from(&first_prompt("Codex", &text, Where::Inline(&text))).unwrap_or_else(|| panic!("{name}: the inline form is read"));
        assert_eq!((inline.folder.as_str(), inline.file), (text.as_str(), None), "{name}");
        // As the path of the brief: a path that is blank or runs over a line is none.
        let path_ok = !text.trim().is_empty() && !text.contains('\n');
        let by_path = carried_from(&first_prompt("Codex", "/w", Where::File(Path::new(&text))));
        assert_eq!(by_path.is_some(), path_ok, "{name}: {text:?}");
        // And as a whole message, which is no pointer.
        assert!(carried_from(&text).is_none(), "{name}");
    }
}

#[test]
fn a_very_long_message_costs_no_more_than_a_look_at_its_start() {
    let said = "word ".repeat(200_000);
    assert!(carried_from(&said).is_none());
    let inline = first_prompt("Codex", "/w", Where::Inline(&said));
    assert_eq!(carried_from(&inline).map(|carried| carried.from), Some("Codex".to_string()));
}
