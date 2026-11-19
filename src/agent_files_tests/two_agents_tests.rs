//! `cursio hooks install|uninstall|status` takes one agent. A second word was read as nothing and the first agent alone was done, so `hooks install claude codex` set up Claude Code and
//! said nothing of Codex. It is words that the command does not know, which is the person's mistake and code 2 (`exit_codes_tests`), and nothing is written for the first. The command
//! finds the files from the home of the process, so the case runs in a child with a home of its own (`run_child_with`).

use super::states::{child_folder, run_child_with};

fn code(verb: &str, args: &[&str]) -> i32 {
    crate::install::command(verb, &args.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn two_agents_named_are_words_that_it_does_not_know_and_the_first_is_not_done_either() {
    if let Some(folder) = child_folder() {
        let claude = folder.join("home").join(".claude").join("settings.json");
        std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
        std::fs::write(&claude, "{}\n").unwrap();
        for verb in ["install", "uninstall", "status"] {
            assert_eq!(code(verb, &["claude", "codex"]), 2, "{verb} with two agents named");
            assert_eq!(code(verb, &["codex", "claude"]), 2, "{verb} with them the other way round");
        }
        assert_eq!(code("install", &["claude", "claude"]), 2, "the same agent twice is two words");
        assert_eq!(code("install", &["claude", "--dry-run", "codex"]), 2, "a flag between them does not make them one");
        assert_eq!(std::fs::read_to_string(&claude).unwrap(), "{}\n", "nothing was done for the first");
        assert!(!folder.join("home").join(".codex").exists(), "or made for the second");
        // One agent, as it always was: done.
        assert_eq!(code("install", &["claude"]), 0);
        assert_ne!(std::fs::read_to_string(&claude).unwrap(), "{}\n", "one agent is set up");
        return;
    }
    let folder = std::env::temp_dir().join(format!("cursio-agent-files-two-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home")).unwrap();
    run_child_with("agent_files_tests::two_agents_tests::two_agents_named_are_words_that_it_does_not_know_and_the_first_is_not_done_either", &folder, &folder.join("home"), &[]);
    let _ = std::fs::remove_dir_all(&folder);
}
