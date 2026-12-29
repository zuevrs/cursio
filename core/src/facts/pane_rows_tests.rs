//! The card of a tab of several panes lists EVERY pane (`pane_rows`, `build147` t4): a shell at its prompt has its row, which the list of programs
//! never gave it, and an agent's row keeps the word of how it stands.

use super::*;

const HOME: &str = "/Users/me";

fn shell(pane: u32, folder: &str) -> PaneLine<u32> {
    PaneLine { pane, mark: pane, program: Some("zsh".to_string()), agent: None, folder: Some(folder.to_string()), exited: None, parent: None, called: None }
}

fn agent(pane: u32, name: &str, state: Option<AgentState>) -> PaneLine<u32> {
    PaneLine {
        pane,
        mark: pane,
        program: Some(name.to_lowercase()),
        agent: Some(AgentLine { name: name.to_string(), state, said: None, held: None, how: None }),
        folder: Some(format!("{HOME}/projects/alpha")),
        exited: None,
        parent: None,
        called: None,
    }
}

fn rows(lines: &[PaneLine<u32>], own: &[u32]) -> Vec<ProgramRow<u32>> {
    pane_rows_at(lines, own, Some(Path::new(HOME)))
}

#[test]
fn a_tab_of_a_shell_and_two_agents_has_a_row_for_each_pane_and_the_shell_has_no_word() {
    let lines = [shell(1, "/private/tmp"), agent(2, "OpenCode", Some(AgentState::Working)), agent(3, "omp", Some(AgentState::Done))];
    let found = rows(&lines, &[1, 2, 3]);
    assert_eq!(found.iter().map(|row| row.pane).collect::<Vec<_>>(), [1, 2, 3], "one row for each pane, in the order the lines are");
    assert_eq!(found.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["zsh", "OpenCode", "omp"]);
    assert_eq!(found.iter().map(|row| row.word.as_deref()).collect::<Vec<_>>(), [None, Some("Working"), Some("Done")], "a shell stands at nothing");
    assert_eq!(found[0].folder.as_deref(), Some("/private/tmp"), "a folder outside home is as it is");
    assert_eq!(found[1].folder.as_deref(), Some("~/projects/alpha"), "and one inside it is written from home");
    // The list of programs is what this replaces for a tab with a shell in it: it never had the shell.
    assert_eq!(programs_at(&lines, Some(Path::new(HOME))).len(), 2);
}

#[test]
fn a_tab_with_one_pane_has_no_list_and_a_pane_of_another_tab_is_a_step_in() {
    assert!(rows(&[shell(1, "/tmp")], &[1]).is_empty(), "what one pane says of itself is the line of how the tab stands");
    let kid = PaneLine { parent: Some(1), ..agent(9, "Codex", Some(AgentState::Working)) };
    let found = rows(&[shell(1, "/tmp"), shell(2, "/tmp"), kid], &[1, 2]);
    assert_eq!(found.iter().map(|row| row.kid).collect::<Vec<_>>(), [false, false, true]);
}

// Mended to the new fact (his A1146e/f): an agent that has said nothing is `Idle`, the word the list gives it, so a helper's row in the card reads as it does in the list.
#[test]
fn a_program_that_ended_says_so_and_an_agent_that_said_nothing_is_idle() {
    let ended = PaneLine { exited: Some(3), ..shell(1, "/tmp") };
    let found = rows(&[ended, agent(2, "OpenCode", None)], &[1, 2]);
    assert_eq!(found[0].word.as_deref(), Some("Failed (exit 3)"));
    assert_eq!(found[0].tone, Tone::Failing);
    assert_eq!(found[1].word.as_deref(), Some("Idle"));
    assert_eq!(found[1].tone, Tone::Calm);
}

#[test]
fn a_long_folder_loses_its_middle_and_keeps_the_name_it_ends_in() {
    let long = "/Users/me/projects/some/very/deeply/nested/place/worktree-name";
    let found = rows(&[shell(1, long), shell(2, "/tmp")], &[1, 2]);
    let folder = found[0].folder.as_deref().expect("a folder");
    assert!(folder.chars().count() <= PROGRAM_FOLDER, "{folder} is cut to the width a row keeps");
    assert!(folder.ends_with("worktree-name"), "{folder} keeps the name of the folder it ends in");
}
