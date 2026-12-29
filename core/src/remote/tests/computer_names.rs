//! A line that says a Computer by its name says the config's text, which can be anything: a person may write an escape or a return in a name (in the file, or in the page of Settings) as in any other text, and a terminal
//! reads what it is given as it reads a command. So no line says a name as it is: `one_line` is what each says it with. Held to it here: the sentence of a Computer that has no Cursio (`not_there_words`), the name that no
//! Computer has (`find_machine`), a Computer that is not reached (`connect_to`), and what a command that is run on a Computer says of it (`on_machine_with`).

use super::*;
use crate::config::Config;

/// A name that sets the title of a terminal, clears the screen, turns the line round, rings a bell, and writes over the line with a return.
const HOSTILE: &str = "box\u{1b}]0;owned\u{7}\u{1b}[2J\u{202e}x\ry\u{7}z";

/// What is left of it: its letters, and a space where a return or a bell was.
const LEFT: &str = "boxx y z";

/// Whether `text` holds nothing that a terminal would read: no escape, no control character but the line ends that the sentence has of its own, and no mark that turns the line round.
fn is_plain(text: &str) -> bool {
    !text.chars().any(|ch| (ch.is_control() && ch != '\n') || ch == '\u{202e}')
}

/// A Computer whose name, place and command are `HOSTILE`'s.
fn hostile() -> MachineConfig {
    MachineConfig { name: HOSTILE.into(), host: format!("me@{HOSTILE}.example.com"), command: None, ..machine() }
}

fn config_with(machines: Vec<MachineConfig>) -> impl Fn() -> (Config, Option<String>) {
    move || (Config { machines: machines.clone(), ..Config::default() }, None)
}

#[test]
fn a_name_is_said_as_one_line_of_words_with_nothing_in_it_for_a_terminal_to_read() {
    assert_eq!(one_line(HOSTILE), LEFT);
    assert_eq!(one_line("two\nlines\r\nend"), "two lines  end");
    assert!(is_plain(&one_line("\u{1b}[31mred\u{1b}[0m\u{9b}1m\u{85}")), "{:?}", one_line("\u{1b}[31mred\u{1b}[0m\u{9b}1m\u{85}"));
    // A name of letters, in any, is said as it is.
    for name in ["devbox", "build-01.example.com", "caf\u{e9}", "\u{441}\u{435}\u{440}\u{432}\u{435}\u{440}", "me@nas:22", "a b"] {
        assert_eq!(one_line(name), name);
    }
}

#[test]
fn the_sentence_of_a_computer_that_has_no_cursio_says_its_name_its_place_and_its_command_without_marks() {
    let said = not_there_words(&hostile(), 127, &format!("{HOSTILE}: cursio: command not found\n"));
    assert!(is_plain(&said), "{said:?}");
    // Three lines, as the sentence is: no mark in a name makes another.
    assert_eq!(said.lines().count(), 3, "{said:?}");
    assert!(said.contains(&format!("me@{LEFT}.example.com ended with exit 127 and said: {LEFT}: cursio: command not found")), "{said:?}");
    assert!(said.contains(&format!("`cursio machine update {LEFT}`")), "{said:?}");
    // With a program of its own to run there: the same for it.
    let own = MachineConfig { command: Some(format!("{HOSTILE}-cursio")), ..hostile() };
    let said = not_there_words(&own, 127, "");
    assert!(is_plain(&said), "{said:?}");
    assert_eq!(said.lines().count(), 3, "{said:?}");
    assert!(said.contains(&format!("Its `command` is `{LEFT}-cursio`")) && said.contains("`cursio machine update boxx y z`") && said.contains("and said nothing"), "{said:?}");
    // And words that are only marks are no words: the Computer said nothing.
    assert!(not_there_words(&machine(), 127, "\u{1b}[2J\n").contains("and said nothing"));
    // What is plain is said as it was.
    let said = not_there_words(&machine(), 127, "zsh: command not found: cursio");
    assert!(said.contains("me@devbox.example.com ended with exit 127 and said: zsh: command not found: cursio"), "{said:?}");
    assert!(said.contains("`cursio machine update devbox`"), "{said:?}");
}

#[test]
fn a_name_that_no_computer_has_is_said_without_marks_with_the_names_that_there_are() {
    let config = Config { machines: vec![hostile(), machine()], ..Config::default() };
    let error = crate::control::find_machine(&config, &format!("none{HOSTILE}")).unwrap_err();
    assert!(is_plain(&error), "{error:?}");
    assert_eq!(error, format!("no machine is called none{LEFT} ({LEFT}, devbox)"));
    // The Computer is found by the name as it is written, and the names that it is not are as they were.
    assert!(crate::control::find_machine(&config, HOSTILE).is_ok());
    assert_eq!(crate::control::find_machine(&config, "other").unwrap_err(), "no machine is called other (boxx y z, devbox)");
}

#[test]
fn a_command_that_names_a_computer_that_is_not_there_says_the_name_without_marks() {
    let mut err = Vec::new();
    let named = ["--machine".to_string(), format!("none{HOSTILE}")];
    // No ssh is run: the Computer is looked for first.
    let ended = crate::remote::on_machine_with("ssh-is-not-run", &config_with(vec![hostile()]), "ps", &named, &mut err);
    assert_eq!(ended, Some(2));
    let said = String::from_utf8_lossy(&err).into_owned();
    assert!(is_plain(&said), "{said:?}");
    assert_eq!(said, format!("cursio: no machine is called none{LEFT} ({LEFT})\n"));
}

#[cfg(windows)]
#[test]
fn a_command_run_on_a_computer_says_its_name_without_marks_where_cursio_is_not_there_and_where_ssh_fails() {
    let ask = ["--machine".to_string(), HOSTILE.to_string()];
    for (what, script) in [("not there", "err zsh: command not found: cursio\nexit 127"), ("refused", "err me@devbox: Permission denied (publickey).\nexit 255")] {
        let fake = stand_in_windows::StandIn::new(&format!("names-run-{}", what.replace(' ', "-")), script);
        let mut err = Vec::new();
        let ended = crate::remote::on_machine_with(fake.program(), &config_with(vec![hostile()]), "ps", &ask, &mut err);
        assert!(ended.is_some(), "{what}");
        let said = String::from_utf8_lossy(&err).into_owned();
        assert!(is_plain(&said), "{what}: {said:?}");
        assert!(said.starts_with(&format!("cursio: {LEFT}: ")), "{what}: {said:?}");
    }
}

#[cfg(windows)]
#[test]
fn a_computer_that_is_not_reached_is_said_by_its_name_without_marks() {
    let fake = stand_in_windows::StandIn::new("names-connect", "err me@devbox: Permission denied (publickey).\nexit 255");
    let _through = program_in_test(fake.program());
    let Err(said) = crate::control::connect_to(Some(&hostile()), false) else { panic!("it was reached") };
    assert!(is_plain(&said), "{said:?}");
    assert!(said.starts_with(&format!("{LEFT}: ")) && said.contains("Permission denied (publickey)"), "{said:?}");
}
