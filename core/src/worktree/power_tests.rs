//! `worktree new --agent` makes the task's folder BEFORE it starts the agent, so a helper that asks for more power than its Manager has
//! (build30_helper_power_down, the owner's `orch_power` A of 2026-10-24) has to be refused before that, or a refused start would leave a
//! folder and a branch behind (`new_task_in` asks the same of the orchestration caps: `a_refused_parent_cap_check...`). The server refuses the
//! launch itself too (`server_power_tests.rs`), but it comes after the folder.
//!
//! What is tried does not need git or a repository: the folder named is none, and `arguments` names the project twice (by `--repo` and by
//! `--pane`), so a start that got past the cap ends at that fault and one that made anything would have a folder to show for it. The Manager
//! is a pane that no server has, which is an agent whose words cannot be read, so the answer is the same on every computer, whatever panes
//! it has.

use super::*;

#[cfg(unix)]
fn config_with(command: &str) -> Config {
    let mut config = Config::default();
    config.agents.push(crate::config::AgentConfig { name: "wide-helper".into(), command: command.into() });
    config
}

#[cfg(unix)]
fn arguments(repo: &std::path::Path) -> Vec<String> {
    ["--repo", &repo.to_string_lossy(), "--pane", "4000000000", "--agent", "wide-helper", "wide-task"].iter().map(|word| word.to_string()).collect()
}

#[cfg(unix)]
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
        "refused: a worker does not get more power than its Manager: it asked for full access and pane 4000000000 has less; ask the user to start it"
    );
    assert_eq!(fs::read_dir(&nowhere).unwrap().count(), before, "a refused start leaves no folder");

    // The same start with an agent that asks for nothing is not the cap's: it goes on, and ends at a fault of its own (it names the project
    // twice, by --repo and by --pane).
    let said = new_task_in(&config_with("sh"), &arguments(&nowhere)).unwrap_err();
    assert!(!said.starts_with("refused:"), "{said}");
    assert_eq!(fs::read_dir(&nowhere).unwrap().count(), before);
    let _ = fs::remove_dir_all(&nowhere);
}

#[test]
fn a_refusal_exits_with_the_code_of_a_refusal_and_any_other_fault_with_2() {
    let power = "refused: a worker does not get more power than its Manager: it asked for full access and lead has less; ask the user to start it";
    assert_eq!(code_of_error(power), crate::control::EXIT_REFUSED);
    assert_eq!(crate::control::EXIT_REFUSED, 5);
    // The orchestration caps' own refusal is told the same way now (it exited 2 here while `agent start` and `spawn` exited 5).
    assert_eq!(code_of_error("refused: lead already has 6 helpers"), 5);
    assert_eq!(code_of_error("--timeout wants a number, not 1e30"), 2);
    assert_eq!(code_of_error("no agent is called nobody (claude, codex, \u{2026})"), 2);
    // A word that merely holds the letters is no refusal.
    assert_eq!(code_of_error("the helper was refused: by nobody"), 2);
}

// ---- what the command ends with (b193) ----------------------------------------------------------------------------------------------
//
// An agent that is refused a helper reads the exit code first: 5 says "refused, report it", 2 says "the command was wrong". It is the code of
// the very command that `main` runs (`command`, here `command_in` with a configuration of its own, because the person's is read from a file),
// not of `code_of_error` alone.

/// The command with the words a person types, with `new` made against `config`.
#[cfg(unix)]
fn run(words: &[&str], config: &Config) -> i32 {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    command_in(&words, &|rest| new_task_in(config, rest))
}

#[cfg(unix)]
fn made_nothing(dir: &std::path::Path, before: usize, what: &str) {
    assert_eq!(fs::read_dir(dir).unwrap().count(), before, "{what} leaves no folder");
}

#[cfg(unix)]
#[test]
fn the_command_exits_5_for_every_refusal_whole_and_2_for_a_wrong_command() {
    let nowhere = std::env::temp_dir().join(format!("cursio-build39-worktree-{}", std::process::id()));
    let _ = fs::remove_dir_all(&nowhere);
    fs::create_dir_all(&nowhere).unwrap();
    let before = fs::read_dir(&nowhere).unwrap().count();
    let repo = nowhere.to_string_lossy().to_string();
    let helper = ["new", "--repo", &repo, "--pane", "4000000000", "--agent", "wide-helper", "wide-task"];

    // A helper that asks for more power than its Manager has: refused whole, 5, and nothing made.
    assert_eq!(run(&helper, &config_with("sh -c 'claude --dangerously-skip-permissions'")), 5);
    made_nothing(&nowhere, before, "a helper of too much power");
    assert_eq!(run(&helper, &config_with("sh -c 'codex --full-auto'")), 5);
    made_nothing(&nowhere, before, "a helper that changes files unasked");

    // The orchestration caps' refusal, which exited 2 here before this: 5 as well, and nothing made.
    let mut off = config_with("sh");
    off.orchestration.enabled = false;
    assert_eq!(run(&helper, &off), 5);
    made_nothing(&nowhere, before, "a start that the caps refuse");

    // A wrong command is 2, whichever way it is wrong.
    let any = config_with("sh");
    for wrong in [
        vec!["new"],
        vec!["new", "--nonsense", "x"],
        vec!["new", "--wait", "x"],
        vec!["new", "--prompt", "hi", "x"],
        vec!["new", "x", "--timeout", "5"],
        vec!["new", "--repo", &repo, "--agent", "nobody-at-all", "x"],
        vec!["bogus"],
    ] {
        assert_eq!(run(&wrong, &any), 2, "{wrong:?}");
    }
    // A start that is none of these goes on past both looks and ends later at a fault of its own (the project is named twice, by --repo and
    // by --pane): 2, no refusal.
    assert_eq!(run(&helper, &any), 2);
    made_nothing(&nowhere, before, "a start that goes past the looks and fails");
    let _ = fs::remove_dir_all(&nowhere);
}

#[test]
fn the_help_of_the_command_says_what_it_exits_with() {
    let new = USAGE.split("       cursio worktree list").next().unwrap().split_whitespace().collect::<Vec<_>>().join(" ");
    for said in [
        "more power than its Manager has is refused whole before the worktree is made: exit 5, a line that begins `refused:`",
        "the Manager's person can start the wider worker by hand",
        "Every refusal exits 5, the orchestration caps' too (an older Cursio exited 2 for that), and a wrong command exits 2",
    ] {
        assert!(new.contains(said), "{said}: {new}");
    }
    assert!(USAGE.is_ascii());
}
