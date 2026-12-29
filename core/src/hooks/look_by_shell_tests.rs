//! What `cursio hooks look` says to a window on another computer counts the agents that only the login shell of that computer finds: a session that ssh opens has none of the PATH of a
//! terminal, and an agent that a version manager or a startup file put on it is there all the same. Only the programs that no folder of the places of programs has are put to the shell.
#![cfg(unix)]

use super::*;
use crate::testkit::programs_first;
use std::collections::HashSet;

#[test]
fn only_the_agents_that_no_folder_has_are_put_to_the_login_shell_and_what_it_has_is_told_in_order() {
    let _places = programs_first::with(&["claude"]);
    let asked = std::cell::RefCell::new(Vec::<String>::new());
    let shell = |names: &[String]| -> HashSet<String> {
        asked.borrow_mut().extend(names.iter().cloned());
        names.iter().cloned().collect()
    };
    let found = found_by_the_login_shell(&shell);
    let asked = asked.into_inner();
    assert!(!asked.iter().any(|name| name == "claude"), "a program that a folder of the places has is not put to the shell: {asked:?}");
    let mut want = asked.clone();
    want.sort();
    assert_eq!(found, want, "what the shell has is told in the order of the names");
}

#[test]
fn a_shell_that_has_none_of_them_tells_none_and_a_computer_that_has_every_program_asks_no_shell() {
    let none = |_: &[String]| -> HashSet<String> { HashSet::new() };
    assert_eq!(found_by_the_login_shell(&none), Vec::<String>::new());
    let every: Vec<&str> = crate::welcome::Agent::all().iter().map(|agent| agent.word()).collect();
    let _places = programs_first::with(&every);
    let asked = std::cell::Cell::new(false);
    let shell = |_: &[String]| -> HashSet<String> {
        asked.set(true);
        HashSet::new()
    };
    assert_eq!(found_by_the_login_shell(&shell), Vec::<String>::new());
    assert!(!asked.get(), "with every program found there is nothing to ask the shell");
}
