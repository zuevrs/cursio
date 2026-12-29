//! What the process of Droid is given besides what it inherits (`cli::agent_env`, from the card of Droid): the two variables that its registry entry gives with its line, so that it does not
//! update itself in the middle of a Thread. What the person set is theirs and is left as it is, and no other program is given them. Nothing runs: the names and the command are read, so
//! no real agent is started and no value of the person's own is looked at.

use super::*;

/// What `agent_env` gives a start of `program`, where the person has set the names in `set`.
fn given(program: &str, set: &[&str]) -> Vec<(&'static str, &'static str)> {
    cli::agent_env(program, |name| set.contains(&name))
}

const WANTED: [(&str, &str); 2] = [("DROID_DISABLE_AUTO_UPDATE", "true"), ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")];

#[test]
fn droid_is_told_not_to_update_itself_and_the_card_holds_the_two_variables() {
    assert_eq!(given("droid", &[]), WANTED);
    // The card is where they are written, and they are the two of its registry entry: nothing else is put into its environment, and no key.
    assert_eq!(crate::vendors::droid::START_ENV, WANTED);
    assert!(crate::vendors::droid::START_ENV.iter().all(|(name, _)| !name.contains("KEY") && !name.contains("TOKEN")));
    // By the name of the program, wherever it is and however Windows spells it.
    for program in ["/Users/me/.local/bin/droid", "droid.exe", "DROID.CMD"] {
        assert_eq!(given(program, &[]), WANTED, "{program}");
    }
}

#[test]
fn what_the_person_set_is_theirs_and_the_other_is_still_given_and_no_other_program_gets_either() {
    assert_eq!(given("droid", &["DROID_DISABLE_AUTO_UPDATE"]), [("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")]);
    assert_eq!(given("droid", &["FACTORY_DROID_AUTO_UPDATE_ENABLED"]), [("DROID_DISABLE_AUTO_UPDATE", "true")]);
    assert!(given("droid", &["DROID_DISABLE_AUTO_UPDATE", "FACTORY_DROID_AUTO_UPDATE_ENABLED"]).is_empty());
    // A program that only has the name in it is another program, and so is every other agent's.
    for program in ["droid-acp", "my-droid", "factory-droid", "grok", "gemini"] {
        let names: Vec<&str> = given(program, &[]).into_iter().map(|(name, _)| name).collect();
        assert!(!names.iter().any(|name| name.contains("DROID")), "{program}: {names:?}");
    }
}

#[test]
fn the_command_that_starts_droid_carries_what_the_card_holds_where_the_person_has_set_nothing() {
    let command: Vec<String> = ["droid", "exec", "--output-format", "acp-daemon"].iter().map(|word| word.to_string()).collect();
    let cwd = std::env::temp_dir();
    let accounts = crate::testkit::scratch::fresh("droid-env-accounts");
    let own = |_: &str| false;
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false };
    let built = cli::agent_command(&start);
    let carried: Vec<(String, String)> =
        built.cmd.get_envs().filter_map(|(name, value)| Some((name.to_string_lossy().into_owned(), value?.to_string_lossy().into_owned()))).collect();
    for (name, value) in crate::vendors::droid::START_ENV {
        // Where the environment that runs this test has the name already, the command leaves it as it is: whether it has is all that is asked, never its value.
        let on_the_command = carried.iter().any(|(carried_name, carried_value)| carried_name == name && carried_value == value);
        assert!(on_the_command || std::env::var_os(name).is_some(), "{name} is on the command that starts Droid: {carried:?}");
    }
}
