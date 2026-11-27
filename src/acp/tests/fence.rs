//! The program that a Thread's engine starts, inside the fence or not (`fence`, b1702): `agent_command` builds it for the engine and for the holder of a warm adapter alike.

use super::*;
use std::ffi::OsStr;

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// What `agent_command` builds for `command` in `cwd`, with no account and nothing set by the person.
fn built(command: &[String], omp_rpc: bool, cwd: &Path) -> std::process::Command {
    let accounts = crate::testkit::scratch::fresh("fence-accounts");
    let own = |_: &str| false;
    cli::agent_command(&cli::Start { command, cwd, omp_rpc, accounts: &accounts, own: &own, direct: false }).cmd
}

fn envs(cmd: &std::process::Command) -> Vec<(String, Option<String>)> {
    let mut envs: Vec<_> =
        cmd.get_envs().map(|(name, value)| (name.to_string_lossy().into_owned(), value.map(|value| value.to_string_lossy().into_owned()))).collect();
    envs.sort();
    envs
}

fn args(cmd: &std::process::Command) -> Vec<String> {
    cmd.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect()
}

fn ground(scene: &Path) -> crate::fence::Ground {
    crate::fence::Ground { home: scene.join("home"), profile: scene.join("data/fence/agent.sb") }
}

#[test]
fn an_agent_with_no_fence_of_its_own_starts_behind_the_fence_and_everything_else_is_as_it_was() {
    let scene = crate::testkit::scratch::fresh("fence-thread");
    let cwd = scene.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    let project = crate::os_fs::canonical(&cwd).unwrap();
    for (command, omp_rpc) in [(words(&["opencode", "acp"]), false), (words(&["omp", "--mode", "rpc-ui"]), true), (words(&["npx", "-y", "pi-acp"]), false)] {
        let plain = built(&command, omp_rpc, &cwd);
        let fenced = {
            let _ground = crate::fence::ground_in_test(ground(&scene));
            built(&command, omp_rpc, &cwd)
        };
        assert_eq!(fenced.get_program(), OsStr::new(crate::fence::SANDBOX_EXEC), "{command:?}");
        let fenced_args = args(&fenced);
        let behind = fenced_args
            .iter()
            .position(|arg| OsStr::new(arg) == plain.get_program())
            .unwrap_or_else(|| panic!("{command:?}: the program is among the words: {fenced_args:?}"));
        assert_eq!(&fenced_args[..2], ["-f", scene.join("data/fence/agent.sb").to_str().unwrap()], "{command:?}");
        assert!(fenced_args[..behind].contains(&format!("WORKTREE={}", project.display())), "{command:?}: {fenced_args:?}");
        assert_eq!(fenced_args[behind + 1..], args(&plain)[..], "{command:?}: the program's own words follow it, as they were");
        assert_eq!(envs(&fenced), envs(&plain), "{command:?}: the same environment, what was taken out of it too");
        assert_eq!(fenced.get_current_dir(), plain.get_current_dir(), "{command:?}");
    }
}

#[test]
fn an_agent_that_has_a_fence_of_its_own_starts_as_it_always_did() {
    let scene = crate::testkit::scratch::fresh("fence-thread-others");
    let cwd = scene.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    let _ground = crate::fence::ground_in_test(ground(&scene));
    for command in [
        words(&["codex-acp"]),
        words(&["npx", "-y", "@agentclientprotocol/claude-agent-acp"]),
        words(&["gemini", "--experimental-acp"]),
        words(&["cursor-agent", "acp"]),
    ] {
        let cmd = built(&command, false, &cwd);
        assert_ne!(cmd.get_program(), OsStr::new(crate::fence::SANDBOX_EXEC), "{command:?}");
    }
}

#[test]
fn a_start_that_is_not_to_be_fenced_is_the_start_that_was_always_made() {
    let scene = crate::testkit::scratch::fresh("fence-thread-off");
    let cmd = built(&words(&["opencode", "acp"]), false, &scene);
    assert_ne!(cmd.get_program(), OsStr::new(crate::fence::SANDBOX_EXEC), "no ground: the setting is off, or this is not a Mac");
    assert_eq!(args(&cmd), ["acp"]);
}

#[test]
fn what_the_environment_of_a_command_holds_is_what_was_set_on_it_and_not_what_was_taken_out() {
    let mut cmd = crate::os_exec::command("x");
    cmd.env("FENCE_TEST_SET", "1").env_remove("PATH");
    assert_eq!(cli::env_of(&cmd, "FENCE_TEST_SET").as_deref(), Some(OsStr::new("1")));
    assert_eq!(cli::env_of(&cmd, "PATH"), None, "taken out of the command's environment, whatever this process has");
    assert_eq!(cli::env_of(&cmd, "HOME"), std::env::var_os("HOME"), "not told: what this process has");
}

#[test]
fn a_command_behind_the_fence_keeps_its_program_arguments_environment_and_folder() {
    let mut cmd = crate::os_exec::command("agent-program");
    cmd.args(["one", "two words"]).env("KEPT", "yes").env_remove("TAKEN").current_dir("/tmp");
    let fenced = cli::fenced(cmd, &words(&["/usr/bin/sandbox-exec", "-f", "profile.sb"]), Path::new("/tmp"));
    assert_eq!(fenced.get_program(), OsStr::new("/usr/bin/sandbox-exec"));
    assert_eq!(args(&fenced), ["-f", "profile.sb", "agent-program", "one", "two words"]);
    assert_eq!(envs(&fenced), [("KEPT".to_string(), Some("yes".to_string())), ("TAKEN".to_string(), None)]);
    assert_eq!(fenced.get_current_dir(), Some(Path::new("/tmp")));
}
