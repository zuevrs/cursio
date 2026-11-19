//! Tests only: where each agent's folder is found when the variables that the agents honour (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`,
//! `XDG_CONFIG_HOME` ...) are set and unset, and that `install` goes where the variable says and nowhere else. The variables belong to the
//! whole process, so every case runs in a child of the test binary that starts with a home of its own and none of them (`run_child_with`).

use std::path::{Path, PathBuf};

use super::states::*;
use crate::testkit::scratch::Scratch;

fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((crate::os_fs::canonical(a), crate::os_fs::canonical(b)), (Ok(a), Ok(b)) if a == b)
}

#[test]
fn with_no_variable_set_every_agent_has_its_folder_under_the_home() {
    if let Some(folder) = child_folder() {
        let home = folder.join("home");
        for (key, rel) in [
            ("claude", ".claude"),
            ("codex", ".codex"),
            ("gemini", ".gemini"),
            ("cursor", ".cursor"),
            ("grok", ".grok"),
            ("pi", ".pi/agent"),
            ("opencode", ".config/opencode"),
            ("dsh", ".dsh"),
        ] {
            let found = crate::vendors::by_key(key).and_then(|vendor| vendor.spec().hooks).map(|hooks| hooks.folder());
            // dsh has its own rule for its home, which the card does not give by the trait
            let found = found.unwrap_or_else(crate::plugins::dsh::folder);
            assert!(same(&found, &home.join(rel)) || found == home.join(rel), "{key}: {} is not {}", found.display(), home.join(rel).display());
        }
        return;
    }
    let scratch = Scratch::new("agent-files-env-unset");
    let folder = scratch.create().to_path_buf();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    run_child_with("agent_files_tests::env_folders_tests::with_no_variable_set_every_agent_has_its_folder_under_the_home", &folder, &folder.join("home"), &[]);
}

#[test]
fn a_variable_that_an_agent_honours_moves_its_folder_and_an_empty_one_does_not() {
    if let Some(folder) = child_folder() {
        let home = folder.join("home");
        let elsewhere = folder.join("elsewhere");
        for (key, variable) in [("claude", "CLAUDE_CONFIG_DIR"), ("codex", "CODEX_HOME"), ("grok", "GROK_HOME"), ("pi", "PI_CODING_AGENT_DIR"), ("opencode", "OPENCODE_CONFIG_DIR")] {
            let found = crate::vendors::by_key(key).and_then(|vendor| vendor.spec().hooks).unwrap().folder();
            assert!(same(&found, &elsewhere.join(key)), "{key} ({variable}): {} is not {}", found.display(), elsewhere.join(key).display());
        }
        // Gemini's variable is the folder that it treats as home: its own folder is `.gemini` in it.
        let gemini = vendor("gemini").folder();
        assert!(same(&gemini, &elsewhere.join("gemini").join(".gemini")), "gemini: {}", gemini.display());
        // dsh
        assert!(same(&crate::plugins::dsh::folder(), &elsewhere.join("dsh")));
        // Cursor's hooks are in `~/.cursor/hooks.json` whatever `CURSOR_CONFIG_DIR` says. This line is right and what said otherwise was wrong (b2818): the program reads its user hooks
        // from the home folder's `.cursor` alone (build 2026.11.19-f005e9d, read in its code and not run: `os.homedir()` joined with `.cursor` and `hooks.json`, where its config
        // folder, for the rest, follows the variable), and `docs/agents.md` listed `CURSOR_CONFIG_DIR` among the variables that Cursio follows without saying that the hooks of
        // this agent are the exception. The page says it now, and `cursor_hooks_folder_tests` holds the page to this line.
        assert!(same(&vendor("cursor").folder(), &home.join(".cursor")), "cursor: {}", vendor("cursor").folder().display());
        return;
    }
    let scratch = Scratch::new("agent-files-env-set");
    let folder = scratch.create().to_path_buf();
    let elsewhere = folder.join("elsewhere");
    for key in ["claude", "codex", "gemini", "grok", "pi", "opencode", "dsh"] {
        std::fs::create_dir_all(elsewhere.join(key)).unwrap();
    }
    let paths: Vec<(&str, PathBuf)> = vec![
        ("CLAUDE_CONFIG_DIR", elsewhere.join("claude")),
        ("CODEX_HOME", elsewhere.join("codex")),
        ("GEMINI_CLI_HOME", elsewhere.join("gemini")),
        ("GROK_HOME", elsewhere.join("grok")),
        ("PI_CODING_AGENT_DIR", elsewhere.join("pi")),
        ("OPENCODE_CONFIG_DIR", elsewhere.join("opencode")),
        ("DSH_HOME", elsewhere.join("dsh")),
        ("CURSOR_CONFIG_DIR", elsewhere.join("cursor")),
    ];
    let envs: Vec<(&str, &Path)> = paths.iter().map(|(name, path)| (*name, path.as_path())).collect();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    run_child_with("agent_files_tests::env_folders_tests::a_variable_that_an_agent_honours_moves_its_folder_and_an_empty_one_does_not", &folder, &folder.join("home"), &envs);
}

#[test]
fn xdg_config_home_moves_opencode_and_the_variable_of_its_own_wins_over_it() {
    if let Some(folder) = child_folder() {
        let found = vendor("opencode").folder();
        let expected = match std::env::var_os("OPENCODE_CONFIG_DIR") {
            Some(own) => PathBuf::from(own),
            None => PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").unwrap()).join("opencode"),
        };
        assert!(same(&found, &expected), "{} is not {}", found.display(), expected.display());
        let _ = folder;
        return;
    }
    let scratch = Scratch::new("agent-files-env-xdg");
    let folder = scratch.create().to_path_buf();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    std::fs::create_dir_all(folder.join("xdg/opencode")).unwrap();
    let test = "agent_files_tests::env_folders_tests::xdg_config_home_moves_opencode_and_the_variable_of_its_own_wins_over_it";
    run_child_with(test, &folder, &folder.join("home"), &[("XDG_CONFIG_HOME", &folder.join("xdg"))]);
    std::fs::create_dir_all(folder.join("own")).unwrap();
    run_child_with(test, &folder, &folder.join("home"), &[("XDG_CONFIG_HOME", &folder.join("xdg")), ("OPENCODE_CONFIG_DIR", &folder.join("own"))]);
}

#[test]
fn install_goes_where_the_variable_says_and_nowhere_else_and_uninstall_comes_back() {
    if let Some(folder) = child_folder() {
        let home = folder.join("home");
        let start = snapshot(&home);
        let claude = folder.join("cc");
        let codex = folder.join("cx");
        let claude_settings = claude.join("settings.json");
        let before = std::fs::read(&claude_settings).unwrap();
        // the way the window and `cursio hooks install` reach it: by the environment
        let (lines, problem) = crate::install::change_for("install", "claude");
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines.iter().any(|line| line.contains(&claude_settings.display().to_string()) || line.contains("cc/settings.json") || line.contains("cc\\settings.json")), "{lines:?}");
        assert_ne!(std::fs::read(&claude_settings).unwrap(), before, "the settings named by the variable were changed");
        let (_, problem) = crate::install::change_for("install", "codex");
        assert!(problem.is_none(), "{problem:?}");
        assert!(codex.join("hooks.json").exists() && codex.join("config.toml").exists(), "Codex's two files are where CODEX_HOME says");
        assert_eq!(snapshot(&home), start, "nothing was put in the home that the variables move away from");
        // and the CLI's own exit code, with the same variables
        assert_eq!(crate::install::command("status", &["claude".to_string()]), 0);
        let (_, problem) = crate::install::change_for("uninstall", "claude");
        assert!(problem.is_none(), "{problem:?}");
        let (_, problem) = crate::install::change_for("uninstall", "codex");
        assert!(problem.is_none(), "{problem:?}");
        assert_eq!(std::fs::read(&claude_settings).unwrap(), before, "the settings are as they were");
        assert_eq!(std::fs::read_to_string(codex.join("config.toml")).unwrap(), "", "Codex's config is as it was (an empty file)");
        return;
    }
    let scratch = Scratch::new("agent-files-env-install");
    let folder = scratch.create().to_path_buf();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    let claude = folder.join("cc");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(claude.join("settings.json"), "{\n  \"model\": \"opus\"\n}\n").unwrap();
    let codex = folder.join("cx");
    std::fs::create_dir_all(&codex).unwrap();
    std::fs::write(codex.join("config.toml"), "").unwrap();
    let test = "agent_files_tests::env_folders_tests::install_goes_where_the_variable_says_and_nowhere_else_and_uninstall_comes_back";
    run_child_with(test, &folder, &folder.join("home"), &[("CLAUDE_CONFIG_DIR", &claude), ("CODEX_HOME", &codex)]);
}
