//! `worktree new --agent` makes the task's folder BEFORE it starts the agent, so a helper that asks for more power than its Manager has
//! (build30_helper_power_down, the owner's `orch_power` A of 2026-10-24) has to be refused before that, or a refused start would leave a
//! folder and a branch behind (`new_task_in` asks the same of the orchestration caps: `a_refused_parent_cap_check...`). The server refuses the
//! launch itself too (`server_power_tests.rs`), but it comes after the folder.
//!
//! What is tried does not need git or a repository: the folder named is none, so a start that got past the cap ends at "is not in a git
//! repository" and one that made anything would have a folder to show for it. The Manager is a pane that no server has, which is an agent whose
//! words cannot be read, so the answer is the same on every computer, whatever panes it has.

use super::*;

fn config_with(command: &str) -> Config {
    let mut config = Config::default();
    config.agents.push(crate::config::AgentConfig { name: "wide-helper".into(), command: command.into() });
    config
}

fn arguments(repo: &std::path::Path) -> Vec<String> {
    ["--repo", &repo.to_string_lossy(), "--pane", "4000000000", "--agent", "wide-helper", "wide-task"].iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_helper_that_asks_for_more_than_its_manager_has_is_refused_before_anything_is_made() {
    let nowhere = std::env::temp_dir().join(format!("cursio-build30-worktree-{}", std::process::id()));
    let _ = fs::remove_dir_all(&nowhere);
    fs::create_dir_all(&nowhere).unwrap();
    let before = fs::read_dir(&nowhere).unwrap().count();

    // The agent's line is the person's own entry in `[[agents]]`, which can be as wide as the person likes.
    let said = new_task_in(&config_with("sh -c 'claude --dangerously-skip-permissions'"), &arguments(&nowhere)).unwrap_err();
    assert_eq!(
        said,
        "refused: a helper does not get more power than its Manager: it asked for full access and pane 4000000000 has less; ask the user to start it"
    );
    assert_eq!(fs::read_dir(&nowhere).unwrap().count(), before, "a refused start leaves no folder");

    // The same start with an agent that asks for nothing is not the cap's: it goes on, and ends at the folder that is no repository.
    let said = new_task_in(&config_with("sh"), &arguments(&nowhere)).unwrap_err();
    assert!(!said.starts_with("refused:"), "{said}");
    assert_eq!(fs::read_dir(&nowhere).unwrap().count(), before);
    let _ = fs::remove_dir_all(&nowhere);
}

#[test]
fn a_refusal_exits_with_the_code_of_a_refusal_and_any_other_fault_with_2() {
    let power = "refused: a helper does not get more power than its Manager: it asked for full access and lead has less; ask the user to start it";
    assert_eq!(code_of_error(power), crate::control::EXIT_REFUSED);
    assert_eq!(crate::control::EXIT_REFUSED, 5);
    // The orchestration caps' own refusal is told the same way now (it exited 2 here while `agent start` and `spawn` exited 5).
    assert_eq!(code_of_error("refused: lead already has 6 helpers"), 5);
    assert_eq!(code_of_error("--timeout wants a number, not 1e30"), 2);
    assert_eq!(code_of_error("no agent is called nobody (claude, codex, ...)"), 2);
    // A word that merely holds the letters is no refusal.
    assert_eq!(code_of_error("the helper was refused: by nobody"), 2);
}
