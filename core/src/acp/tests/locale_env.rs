//! The character set of what an agent runs (`cli::utf8_locale`): named where the app was given no locale at all (opened from the Dock or Finder) and left alone where the person's environment
//! names one. Other programs mended the same kind of fault for the shells they run (letters counted and cut by bytes). Nothing runs: the names and the command are read, so no real agent is
//! started and no value of the person's own is looked at.

use super::*;

#[test]
fn an_agent_is_given_a_utf8_character_set_where_the_app_has_no_locale_and_only_then() {
    let given = cli::utf8_locale(|_| false);
    if cfg!(unix) {
        let (name, value) = given.expect("no locale is named: the agent is given the letters of one");
        assert_eq!(name, "LC_CTYPE", "only the character set, so that the order of `sort` and the words programs say stay as they were");
        assert!(value.ends_with("UTF-8"), "{value}");
    } else {
        assert_eq!(given, None, "a Windows program has no use for one");
    }
    // Each of the three variables that name a locale is the person's, and any one of them is enough to leave it alone.
    for set in ["LANG", "LC_ALL", "LC_CTYPE"] {
        assert_eq!(cli::utf8_locale(|name| name == set), None, "{set} is set");
    }
    assert_eq!(cli::utf8_locale(|_| true), None);
    // A variable of another category of the locale says nothing of the letters: they are still given a character set.
    assert_eq!(cli::utf8_locale(|name| name == "LC_COLLATE" || name == "LC_MESSAGES"), given);
}

#[test]
fn the_command_that_starts_an_agent_carries_it_where_the_environment_that_runs_this_test_names_no_locale() {
    let cwd = std::env::temp_dir();
    let accounts = crate::testkit::scratch::fresh("locale-env-accounts");
    let own = |_: &str| false;
    // Whether the process of this test has a locale is all that is asked, never its value.
    let named = ["LC_ALL", "LC_CTYPE", "LANG"].iter().any(|name| std::env::var_os(name).is_some());
    for (command, omp_rpc) in [(&["omp", "--mode", "rpc-ui"][..], true), (&["opencode", "acp"][..], false), (&["claude-agent-acp"][..], false)] {
        let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let built = cli::agent_command(&cli::Start { command: &command, cwd: &cwd, omp_rpc, accounts: &accounts, own: &own, direct: false });
        let carried = built.cmd.get_envs().any(|(name, value)| name == "LC_CTYPE" && value.is_some());
        assert_eq!(carried, cfg!(unix) && !named, "{command:?}: the command carries a character set of its own only where nothing names one");
    }
}
