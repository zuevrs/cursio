//! The way back from an agent's own screen to its Thread is there for every agent that has a Thread, from what the pane is called when the program is in front and from nothing else: not from a
//! session the pane was told of, not from a status the program sent. A Terminal pane that was opened from a Hermes Agent Thread had no `Show Thread` because its launcher is a Python program given
//! on the command line, which the list of processes calls `python3`, so the pane was no agent's (`vendors::named_by_inline_code`).

use super::{Form, Switch, switchable_form};
use crate::sessions::Product;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn every_agent_with_a_thread_is_found_in_its_own_screen_by_its_name_and_goes_back_to_the_thread() {
    for &product in Product::all() {
        let spec = product.spec();
        // The name of the program in front of the pane, as a person types it, with no session known and nothing said by the program.
        let found = switchable_form(false, false, None, Some(spec.tui_binary), None);
        assert_eq!(found, Some((product, Form::Terminal)), "{}: the pane that runs `{}` is the screen of the agent", spec.key, spec.tui_binary);
        // The agent says its name in its status and the process is another (an interpreter, a wrapper): it is found by what it said.
        assert_eq!(switchable_form(false, false, None, Some("python3"), Some(spec.display_name)), Some((product, Form::Terminal)), "{}: by what it said", spec.key);
        let switch = Switch { product, from: Form::Terminal, session: None, working: false, cwd: None };
        assert_eq!(switch.goes_to(true), Some(Form::Chat), "{}: the way back from the screen, on this computer", spec.key);
        assert_eq!(switch.goes_to(false), Some(Form::Chat), "{}: the way back from the screen, on another computer", spec.key);
    }
}

#[test]
fn the_screen_of_hermes_that_its_launcher_starts_is_the_screen_of_the_agent() {
    // The process that the shell script of 0.23.6 leaves in front of the pane, as the system lists it: the Python of Hermes' own tools with the launcher given as its code.
    let program = "import os, sys\nsys.path.insert(0, '/Users/me/.hermes/hermes-agent')\nfrom hermes_cli.main import main\nsys.exit(main())\n";
    let list = args(&["/Users/me/.hermes/tools/python-3.14.9+20261021-darwin-arm64/bin/python3", "-I", "-c", program, "--resume", "local-0123"]);
    let name = crate::procinfo::friendly_name(&list, "python3");
    assert_eq!(switchable_form(false, false, None, Some(&name), None), Some((Product::Hermes, Form::Terminal)));
    // Another program that a person runs through Python is no agent's, and shows no switch.
    let other = crate::procinfo::friendly_name(&args(&["/usr/bin/python3", "-I", "-c", "print(1)"]), "python3");
    assert_eq!(switchable_form(false, false, None, Some(&other), None), None);
}
