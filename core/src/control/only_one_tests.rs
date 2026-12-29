//! A command about ONE pane or tab is given one word to name it (`only_one`). A second is refused before the server is asked anything, and is not dropped in
//! silence: `close 3 4` closed pane 3 and left 4 open and working, with nothing said.

use super::*;

fn args(items: &[&str]) -> Args {
    let items: Vec<String> = items.iter().map(|item| item.to_string()).collect();
    Args::read(&items, &["--subtree", "--json"], &["--timeout"]).unwrap()
}

#[test]
fn a_second_pane_is_refused_and_not_dropped_in_silence() {
    let said = only_one(&args(&["3", "4", "5"]), "close", "pane").unwrap_err();
    assert!(said.contains("close") && said.contains('4') && !said.contains('5'), "the first word that is not wanted is the one that is told: {said}");
}

#[test]
fn one_word_or_none_is_left_to_the_command_that_looks_for_it() {
    assert!(only_one(&args(&["3", "--subtree"]), "close", "pane").is_ok());
    assert!(only_one(&args(&[]), "agent explain", "pane").is_ok(), "no word is the pane the command runs in, or `which pane?`, said by the one that looks");
}

#[test]
fn a_name_typed_in_pieces_is_not_taken_for_its_first_piece() {
    assert!(only_one(&args(&["my", "pane"]), "restart", "pane").is_err());
}

#[test]
fn whoami_is_about_one_pane_and_a_second_is_refused_before_the_server_is_asked() {
    let said = whoami(&["3".to_string(), "4".to_string()]).unwrap_err();
    assert!(said.contains("whoami is about one pane") && said.contains('4'), "{said}");
}
