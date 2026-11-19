//! What each agent in a tab said last, on its own row of the card's list of programs: two agents in one tab are told apart by their own
//! words, and a program that is no agent has none. (The sentence comes from the window, one for each pane, and is only carried here.)

use super::*;

fn agent(pane: u32, state: Option<AgentState>, said: Option<&str>) -> PaneLine<u32> {
    PaneLine {
        pane,
        mark: pane,
        program: Some("claude".to_string()),
        agent: Some(AgentLine { name: "Claude Code".to_string(), state, said: said.map(str::to_string), held: None, how: None }),
        folder: Some("/Users/me/projects/alpha".to_string()),
        exited: None,
        parent: None,
        called: None,
    }
}

fn program(pane: u32, name: &str) -> PaneLine<u32> {
    PaneLine { pane, mark: pane, program: Some(name.to_string()), agent: None, folder: None, exited: None, parent: None, called: None }
}

fn rows(lines: &[PaneLine<u32>]) -> Vec<ProgramRow<u32>> {
    programs_at(lines, Some(Path::new("/Users/me")))
}

fn said(rows: &[ProgramRow<u32>]) -> Vec<Option<&str>> {
    rows.iter().map(|row| row.said.as_deref()).collect()
}

#[test]
fn two_agents_in_a_tab_each_have_what_they_said_on_their_own_row_in_the_order_the_rows_stand() {
    let found = rows(&[
        agent(3, Some(AgentState::Done), Some("delivered 5 lorem ipsum paragraphs")),
        agent(4, Some(AgentState::Working), Some("Actioning the lorem request")),
    ]);
    assert_eq!(said(&found), [Some("delivered 5 lorem ipsum paragraphs"), Some("Actioning the lorem request")]);
    // The row still says how each stands and where it works, as before: the sentence is one more thing in it.
    assert_eq!(found.iter().map(|row| row.word.as_deref()).collect::<Vec<_>>(), [Some("Done"), Some("Working")]);
    assert_eq!(found[0].folder.as_deref(), Some("~/projects/alpha"));
}

#[test]
fn an_agent_that_began_another_keeps_its_sentence_and_so_does_the_one_that_stands_under_it() {
    let kid = PaneLine { parent: Some(1), ..agent(2, Some(AgentState::Working), Some("Reading the tests")) };
    let found = rows(&[agent(1, Some(AgentState::Working), Some("Planning the split")), kid]);
    assert_eq!(found.iter().map(|row| row.kid).collect::<Vec<_>>(), [false, true]);
    assert_eq!(said(&found), [Some("Planning the split"), Some("Reading the tests")]);
}

#[test]
fn one_agent_alone_has_no_list_so_what_it_said_is_the_tabs_last_row_and_no_row_carries_it() {
    assert!(rows(&[agent(1, Some(AgentState::Done), Some("All set"))]).is_empty());
    // A shell at its prompt beside it has no row either, so it is still one program.
    assert!(rows(&[agent(1, Some(AgentState::Done), Some("All set")), program(2, "zsh")]).is_empty());
}

#[test]
fn a_program_that_is_no_agent_has_no_sentence_and_nor_has_an_agent_that_said_nothing() {
    let found = rows(&[agent(1, Some(AgentState::Done), Some("All set")), program(2, "vim"), agent(3, Some(AgentState::Working), None)]);
    assert_eq!(said(&found), [Some("All set"), None, None]);
    // A pane that ended has a row for the program, and no sentence of an agent it never had.
    let ended = PaneLine { exited: Some(3), ..program(4, "deploy") };
    assert_eq!(said(&rows(&[ended, agent(5, None, Some("Hello"))])), [None, Some("Hello")]);
}

#[test]
fn a_sentence_is_kept_as_the_window_cut_it_with_the_blanks_round_it_taken_off_and_a_blank_one_is_none() {
    let found = rows(&[
        agent(1, Some(AgentState::Done), Some("  Refactored the parser \n")),
        agent(2, Some(AgentState::Done), Some("   ")),
        agent(3, Some(AgentState::Done), Some("")),
    ]);
    assert_eq!(said(&found), [Some("Refactored the parser"), None, None]);
}

fn last(text: &str) -> Last {
    Last { text: text.to_string(), who: "claude".to_string(), at: Some(100) }
}

#[test]
fn the_last_row_is_said_by_the_rows_when_one_of_them_has_its_words_so_it_is_not_said_twice() {
    let found = rows(&[
        agent(3, Some(AgentState::Done), Some("delivered 5 lorem ipsum paragraphs")),
        agent(4, Some(AgentState::Working), Some("Actioning the lorem request")),
    ]);
    // The sentence of the pane that works is on its row, whichever pane was in front when the tab's `Last` was taken.
    assert!(rows_say(&found, &last("Actioning the lorem request")));
    // The blanks round the words of `Last` do not tell them apart.
    assert!(rows_say(&found, &last("  Actioning the lorem request ")));
    // MENDED to the new fact (his A1013d): a row of an agent that is done is one line and does not carry its sentence, so the `Last` row says it (it was said by both).
    assert!(!rows_say(&found, &last("delivered 5 lorem ipsum paragraphs")));
}

#[test]
fn only_an_agent_that_works_has_a_sentence_for_the_second_line_of_its_row_and_every_row_still_carries_what_was_said() {
    let found = rows(&[
        agent(1, Some(AgentState::Done), Some("delivered 5 lorem ipsum paragraphs")),
        agent(2, Some(AgentState::Working), Some("Actioning the lorem request")),
        agent(3, Some(AgentState::Waiting), Some("Allow Bash(git push)?")),
        agent(4, Some(AgentState::Error), Some("The build failed")),
        agent(5, None, Some("Hello")),
        program(6, "vim"),
    ]);
    assert_eq!(found.iter().map(ProgramRow::works).collect::<Vec<_>>(), [false, true, false, false, false, false]);
    // Only the second is drawn: a card of three sentences and a question is a wall of text; the question is in the head, the others in `Last`.
    assert_eq!(found.iter().map(ProgramRow::said_line).collect::<Vec<_>>(), [None, Some("Actioning the lorem request"), None, None, None, None]);
    assert_eq!(said(&found).iter().flatten().count(), 5, "what each agent said is still the row's own: the words are kept, the card draws one");
}

#[test]
fn the_last_row_stays_when_no_row_has_its_words_or_there_is_no_list() {
    let found = rows(&[agent(1, Some(AgentState::Done), Some("All set")), program(2, "vim")]);
    // Words that no row carries: the pane that said them is past the cut of the list or is not in it.
    assert!(!rows_say(&found, &last("Something else")));
    // Part of a sentence is not the sentence: a row says its own words whole or does not say them.
    assert!(!rows_say(&found, &last("All")));
    // A list that no agent has said anything on says nothing for `Last`, and neither does a blank one.
    let plain = rows(&[program(1, "vim"), agent(2, Some(AgentState::Working), None)]);
    assert!(!rows_say(&plain, &last("All set")));
    assert!(!rows_say(&found, &last("  ")));
    // One program has no list, so there are no rows to say it: `Last` is the only place.
    assert!(!rows_say(&rows(&[agent(1, Some(AgentState::Done), Some("All set"))]), &last("All set")));
}
