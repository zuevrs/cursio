//! The line that a person who typed `cursio acp` at a shell is told while the program of the agent is spawned (`list::quiet::starting_line`, `say_starting`): the agent's name as the window knows it,
//! one line, and no word that a terminal would act on. The pane of a Thread is told nothing of the kind (`run` says it only to a screen that has no chat key); that is the one call in `cli.rs`.
//!
//! The tests hold WHICH name is said (the card's, else the pane's, else the program's file) and that the line is plain; the words around the name are the line's own and are pinned by nothing.

use crate::acp::list::quiet::{say_starting, starting_line};
use crate::sessions::Product;

fn line(command: &[&str], name: Option<&str>) -> String {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    starting_line(&command, name)
}

#[test]
fn the_line_names_the_agent_as_the_window_does_by_its_command_and_by_the_name_of_the_pane() {
    let by_the_adapter = line(&["npx", "-y", "@zed-industries/claude-agent-acp"], None);
    assert!(by_the_adapter.contains(Product::Claude.name()), "{by_the_adapter}");
    let by_the_program = line(&["codex-acp"], None);
    assert!(by_the_program.contains(Product::Codex.name()), "{by_the_program}");
    // A program that the card does not know by its command is known by the name that the pane was given.
    let by_the_pane = line(&["sh", "-c", "exec agent"], Some(Product::Gemini.name()));
    assert!(by_the_pane.contains(Product::Gemini.name()), "{by_the_pane}");
    assert!(by_the_pane.ends_with('\u{2026}'), "{by_the_pane}");
}

#[test]
fn a_program_that_no_card_knows_is_named_by_the_pane_and_else_by_its_own_file_and_else_the_agent() {
    let named = line(&["sh", "-c", "exec agent"], Some("  My helper "));
    assert!(named.contains("My helper") && !named.contains("  "), "{named:?}: the pane's name, trimmed");
    let by_file = line(&["/opt/tools/frobnicate", "acp"], None);
    assert!(by_file.contains("frobnicate") && !by_file.contains("/opt"), "{by_file:?}: the file's own name and no path");
    assert_eq!(line(&["/opt/tools/frobnicate", "acp"], Some("")), by_file, "a name of no letter is no name");
    let nothing = line(&[], None);
    assert!(!nothing.contains("frobnicate") && nothing.ends_with('\u{2026}'), "{nothing:?}");
    assert_eq!(line(&[""], Some("  ")), nothing, "no program and no name say what none says");
}

#[test]
fn a_name_with_a_control_character_or_a_line_break_is_one_plain_line() {
    let said = line(&["sh"], Some("bad\x1b[31m\nname\u{7}"));
    assert!(!said.chars().any(char::is_control), "{said:?}");
    assert!(said.contains("bad") && said.contains("name") && said.ends_with('\u{2026}'), "{said:?}");
    assert!(!said.contains('\n') && !said.contains('\r'), "{said:?}");
}

#[test]
fn the_line_ends_with_a_carriage_return_on_a_screen_and_a_plain_line_break_elsewhere() {
    let command = vec!["codex-acp".to_string()];
    let (mut screen, mut file): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    say_starting(&mut screen, true, &command, None);
    say_starting(&mut file, false, &command, None);
    let said = starting_line(&command, None);
    assert_eq!(String::from_utf8(screen).unwrap(), format!("{said}\r\n"));
    assert_eq!(String::from_utf8(file).unwrap(), format!("{said}\n"));
}
