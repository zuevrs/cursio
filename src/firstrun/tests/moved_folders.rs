//! A program of an agent is asked what it says of itself with the folders that the person moved its files to. A window that was opened from the Dock has none of the variables that the person's shell
//! exports (`moved_homes`), and an agent that was asked without them looked in its default folder and said that nobody was signed in. The stand-ins are shell scripts of the test's own, never an agent.
#![cfg(unix)]

use super::*;

#[test]
fn a_program_that_is_asked_is_given_the_folders_that_the_shell_exports_and_the_process_has_not() {
    // A test that was started with one of the variables has it in the process, which a program inherits and which comes before what the shell says.
    if crate::moved_homes::HOMES.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let dir = temp("moved-folders");
    let says = stand_in(&dir, "says", "printf '%s|%s' \"$CODEX_HOME\" \"$CLAUDE_CONFIG_DIR\"");
    let _shell = crate::moved_homes::pin_in_test(&[("CODEX_HOME", "/moved/codex")]);
    let (ran, said) = run_said(&says, &[], Duration::from_secs(20));
    assert!(matches!(ran, Ran::Ended { code: Some(0), .. }), "{ran:?}");
    assert_eq!(said, "/moved/codex|", "the folder that the shell exports, and none that it does not");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_program_is_given_no_folder_where_the_shell_says_none() {
    if crate::moved_homes::HOMES.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let dir = temp("moved-folders-none");
    let says = stand_in(&dir, "says", "printf '%s|%s' \"$CODEX_HOME\" \"$CLAUDE_CONFIG_DIR\"");
    let (ran, said) = run_said(&says, &[], Duration::from_secs(20));
    assert!(matches!(ran, Ran::Ended { code: Some(0), .. }), "{ran:?}");
    assert_eq!(said, "|", "nothing is made up for a person who moved nothing");
    let _ = std::fs::remove_dir_all(dir);
}
