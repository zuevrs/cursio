//! The line that asks an agent to name its tab is a command, and the agent types it into a shell. `$CURSIO_PANE` is the pane's number where the agent is in a pane and nothing where it is not (the
//! agent of a Thread has no pane of its own, and one that runs outside Cursio has none at all). A bare empty variable vanishes from the line, and the name steps into the place of the pane: `cursio name
//! fix-login-form` asks to take the name away from the pane that is called `fix-login-form`. With the quotes the word stays, empty, and `cursio` refuses it in words (`control::find` of an empty word).

use super::*;
use std::process::Command;

/// The command that the line tells the agent to run: the first thing in backticks.
fn the_command(line: &str) -> &str {
    line.split('`').nth(1).expect("the command is in backticks")
}

/// What a shell makes of the command when `cursio` is a program that prints the words it was given, each in brackets; `pane` is the variable's value, or None where no pane is set.
fn words_given(command: &str, pane: Option<&str>) -> String {
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(command.replacen("cursio", "printf '[%s]'", 1)).env_remove("CURSIO_PANE");
    if let Some(pane) = pane {
        shell.env("CURSIO_PANE", pane);
    }
    String::from_utf8_lossy(&shell.output().expect("sh runs").stdout).into_owned()
}

#[test]
fn the_pane_in_the_line_that_asks_for_a_name_keeps_its_place_where_no_pane_is_set() {
    for surface in [Surface::Terminal, Surface::Thread, Surface::Either] {
        let line = fact_words(Fact::Name, surface);
        let command = the_command(&line);
        assert_eq!(command, "cursio name \"$CURSIO_PANE\" fix-login-form", "the command is typed as it is said");
        assert_eq!(words_given(command, Some("7")), "[name][7][fix-login-form]", "in a pane: the pane, then the name");
        assert_eq!(words_given(command, None), "[name][][fix-login-form]", "in none: the pane is an empty word, and the name stays the name");
    }
    // What the line was before: the empty variable went, and the name stood where the pane's word is.
    assert_eq!(words_given("cursio name $CURSIO_PANE fix-login-form", None), "[name][fix-login-form]");
}
