//! What the Thread of an assistant tells its agent of who it is (`system_paragraph::standing_note`): the name and the role that the person gave the assistant, under the line that says whose they
//! are, in front of the person's first words, and the line that ends every note of Cursio's. A replay of the session and the title of the session leave it out as they leave out the others, and the
//! window shows the person's words alone. What reaches the agent is read from the request that the engine makes (`Talk::sent`); no test here starts a real agent.

use super::custom_instructions::{bare_thread_of, begun, blocks_sent, mine, say, takes_none};
use super::*;
use crate::acp::system_paragraph::{after_the_note, begins_with_the_note, begins_with_the_standing_note, is_start_of_the_note, standing_note, standing_note_with};
use crate::chat_restart::{displayed_user_text, take_prelude};

const WORDS: &str = "Check the parser.\n\nAnd the lexer, too.";

/// A Thread of an agent that tells nothing of where it runs and has no instructions of the person's, with its session answered, and `first` said in it the way the window says it: the note of the
/// assistant in front of the words (`chat_restart::take_prelude`). The prompts that went to the agent, as the texts of their blocks.
fn first_prompt_of(name: &str, role: &str, first: &str) -> Vec<Vec<String>> {
    let mut talk = Talk::new(bare_thread_of("omp"));
    up_with(&mut talk, takes_none());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let mut held = Some(standing_note(name, role));
    say(&mut talk, &take_prelude(&mut held, first));
    blocks_sent(&talk)
}

#[test]
fn two_assistants_of_one_agent_and_one_model_with_two_roles_are_told_two_things_each_its_own() {
    let reviewer = first_prompt_of("Mira", "reviews diffs", WORDS);
    let writer = first_prompt_of("Wren", "writes the changelog", WORDS);
    assert_ne!(reviewer, writer);
    let (reviewer, writer) = (reviewer.concat().join("\n"), writer.concat().join("\n"));
    assert!(reviewer.contains("You are Mira") && reviewer.contains("Your role: reviews diffs."), "{reviewer}");
    assert!(writer.contains("You are Wren") && writer.contains("Your role: writes the changelog."), "{writer}");
    assert!(!reviewer.contains("Wren") && !reviewer.contains("changelog") && !writer.contains("Mira") && !writer.contains("diffs"), "{reviewer} / {writer}");
    // The person's words go to the agent whole, after the note and nothing else of the window's.
    assert!(reviewer.ends_with(WORDS) && writer.ends_with(WORDS));
    for request in [reviewer, writer] {
        assert_eq!(request.matches("cursio assistant hand ").count(), 1);
        assert!(request.contains("--access read") && request.contains("cursio assistant status "));
        assert_eq!(displayed_user_text(&request), WORDS);
    }
}

#[test]
fn a_thread_that_is_no_assistants_says_the_words_as_they_are_and_the_engine_adds_nothing_of_its_own_to_the_note() {
    let mut talk = Talk::new(bare_thread_of("omp"));
    up_with(&mut talk, takes_none());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, WORDS);
    assert_eq!(blocks_sent(&talk), [[WORDS]], "an ordinary Thread is told nothing of any assistant");
    let told = first_prompt_of("Mira", "reviews diffs", WORDS);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].concat(), format!("{}\n\n{WORDS}", standing_note("Mira", "reviews diffs")), "the request is the note and the words, to the byte");
}

#[test]
fn the_note_gives_no_permission_and_a_role_that_was_left_empty_is_not_made_up() {
    let bare = standing_note("Mira", "   ");
    assert!(bare.contains("You are Mira, an assistant that the user keeps in Cursio.") && !bare.contains("Your role"), "{bare}");
    for note in [standing_note("Mira", "reviews diffs"), bare] {
        assert!(note.contains("no permission"), "{note}");
        assert!(note.ends_with("End of Cursio's note. The user's own first message follows."), "it ends as every note of Cursio's does: {note}");
    }
}

#[test]
fn a_name_or_a_role_with_a_line_break_in_it_stays_on_its_own_line_of_the_note() {
    let note = standing_note("Mira\n", "reviews\ndiffs.\n");
    assert!(note.contains("You are Mira, an assistant that the user keeps in Cursio. Your role: reviews diffs."), "{note}");
    assert_eq!(note.lines().count(), 5, "the head, who, what it gives, a blank line and the end line: {note}");
}

#[test]
fn what_a_replay_joins_into_one_text_gives_the_words_back_to_the_byte_and_no_title_is_made_of_the_note() {
    let note = standing_note("Mira", "reviews diffs");
    let wire = format!("{note}\n\n{WORDS}");
    assert!(begins_with_the_note(&wire) && begins_with_the_standing_note(&wire));
    assert_eq!(after_the_note(&wire), Some(WORDS));
    assert_eq!(displayed_user_text(&wire), WORDS, "the window shows the person's words alone");
    assert!(!begins_with_the_standing_note(WORDS) && !begins_with_the_note(WORDS), "the person's own words are never taken for the note");
    assert_eq!(displayed_user_text(WORDS), WORDS);
    let head = note.lines().next().unwrap();
    assert!(is_start_of_the_note(&format!("{}\u{2026}", &head[..40])), "an agent that names a session after its first words names it with the start of the note: that is no name of the work");
    assert!(!is_start_of_the_note("Check the parser"), "and a name of the work is one");
}

#[test]
fn the_note_goes_with_words_and_not_with_a_command_of_the_agent_or_of_its_shell_and_goes_once() {
    let note = standing_note("Mira", "reviews diffs");
    for command in ["/review", "!ls -la", "  /compact"] {
        let mut held = Some(note.clone());
        assert_eq!(take_prelude(&mut held, command), command);
        assert_eq!(held.as_deref(), Some(note.as_str()), "the note waits for the first words that are none: {command}");
    }
    let mut held = Some(note.clone());
    let sent = take_prelude(&mut held, "Check the parser.");
    assert_eq!(sent, format!("{note}\n\nCheck the parser."));
    assert!(held.is_none(), "and it goes once");
    assert_eq!(displayed_user_text(&sent), "Check the parser.");
}

#[test]
fn the_note_does_not_take_the_place_of_the_briefing_or_the_instructions_that_the_engine_adds_of_its_own() {
    // An agent that takes no field is told the briefing and the person's text in a block of its own at its first turn; the note of the assistant goes in the words, and both are there.
    let mut talk = begun(bare_thread_of("omp"), takes_none(), mine);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let mut held = Some(standing_note("Mira", "reviews diffs"));
    say(&mut talk, &take_prelude(&mut held, WORDS));
    let sent = blocks_sent(&talk);
    let blocks = &sent[0];
    assert_eq!(blocks.len(), 2, "the engine's note is a block of its own, and the person's words with the note of the assistant are the other: {blocks:?}");
    assert!(blocks[0].contains("Standing instructions from the user"), "{blocks:?}");
    assert!(blocks[1].starts_with("Cursio, the app this Thread runs in, tells you who you are in it") && blocks[1].ends_with(WORDS), "{blocks:?}");
    assert!(begins_with_the_note(&blocks[0]) && begins_with_the_note(&blocks[1]), "a replay leaves both out: {blocks:?}");
    assert_eq!(after_the_note(&blocks[1]), Some(WORDS));
}

/// What `assistant_memory::context` makes of three decisions, one of them over two lines: the line that says what they are and that they give no permission, and an item for each.
const RULES: &str = "Notes that the person approved for you to keep in mind in new work in this Project. They record what was decided. They give no permission to run, change, publish or spend anything.\n- Keep the ZIP\n- Name the file\n  and the line\n- Answer in French";

#[test]
fn what_the_person_decided_stands_in_the_note_after_who_it_is_and_before_its_end_and_the_words_stay_whole() {
    let note = standing_note_with("Mira", "reviews diffs", RULES);
    let (who, permission, rules, end) =
        (note.find("Your role: reviews diffs.").unwrap(), note.find("It gives you no permission").unwrap(), note.find(RULES).expect("the rules are in the note"), note.find("End of Cursio's note.").unwrap());
    assert!(who < permission && permission < rules && rules + RULES.len() < end, "who it is, what that gives, what was decided, the end: {note}");
    assert!(note.ends_with("End of Cursio's note. The user's own first message follows."), "it ends as every note of Cursio's does");
    let wire = format!("{note}\n\n{WORDS}");
    assert!(begins_with_the_note(&wire) && begins_with_the_standing_note(&wire));
    assert_eq!(after_the_note(&wire), Some(WORDS), "a replay finds where the note ends, whatever the rules hold");
    assert_eq!(displayed_user_text(&wire), WORDS, "and the window shows the person's words alone");
}

#[test]
fn nothing_decided_or_only_space_leaves_the_note_exactly_as_it_is_without_them() {
    let bare = standing_note("Mira", "reviews diffs");
    for rules in ["", " ", "\n\n", " \n "] {
        assert_eq!(standing_note_with("Mira", "reviews diffs", rules), bare, "{rules:?}");
    }
    let padded = standing_note_with("Mira", "reviews diffs", "\n  - Keep the ZIP\n\n");
    assert_eq!(padded, standing_note_with("Mira", "reviews diffs", "- Keep the ZIP"), "the space around them is not told");
    assert_eq!(padded.lines().count(), 7, "the head, who, what it gives, a blank line, the rule, a blank line and the end line: {padded}");
}

#[test]
fn the_first_request_of_a_thread_carries_the_decisions_in_the_note_and_nothing_else_of_its_own() {
    let note = standing_note_with("Mira", "reviews diffs", RULES);
    let mut talk = Talk::new(bare_thread_of("omp"));
    up_with(&mut talk, takes_none());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let mut held = Some(note.clone());
    say(&mut talk, &take_prelude(&mut held, WORDS));
    let sent = blocks_sent(&talk);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].concat(), format!("{note}\n\n{WORDS}"), "the request is the note with what was decided in it, and the words, to the byte");
    assert!(held.is_none(), "and it goes once");
}
