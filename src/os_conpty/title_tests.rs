//! MEASUREMENT (l4 of `build206_win_launch_identity`): the title that the console of this Windows gives a program that has not said one, which is
//! what a tab, the head of a pane and the title of the window read first. The program is `cmd.exe`, which every Windows has, started the way a pane
//! starts a shell (by its path, and by its bare name), and ended at once; the bytes are read raw, as `server::read_pane` reads them. What is asserted
//! is the answer on the Windows that runs it: that the title is the path of the program, and that `os_shell::profile` takes that for no word of the
//! program and gives the name of the profile in its place, so that a Windows whose console says something else fails here with what it said.

use super::passthrough_tests::{commands, shown};
use super::win::spawn;
use super::win_tests::{cmd_exe, environment, read_to_the_end, MAKING_A_CONSOLE};
use crate::os_shell::profile::split_title;
use std::sync::PoisonError;

/// Every title (`OSC 0` and `OSC 2`) that the console said while `program /c exit` ran, in the order it said them.
fn titles_said_for(program: &str) -> (Vec<String>, Vec<u8>) {
    let arguments: Vec<String> = ["/c", "exit"].iter().map(|word| word.to_string()).collect();
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let made = {
        let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
        spawn(program, &arguments, None, &environment(), 120, 30)
    };
    let (mut process, handle) = made.expect("a console and a program on it");
    let raw = read_to_the_end(&handle).expect("the screen of a program that has ended does end");
    process.wait().expect("the program ended");
    let titles = commands(&raw)
        .into_iter()
        .filter_map(|(_, body, _)| body.strip_prefix("0;").or_else(|| body.strip_prefix("2;")).map(str::to_string))
        .collect();
    (titles, raw)
}

#[test]
fn what_the_console_of_this_windows_says_of_a_program_that_has_said_no_title_is_its_path_and_a_pane_names_it_for_its_profile() {
    let by_path = cmd_exe();
    for program in [by_path.as_str(), "cmd.exe", "cmd"] {
        let (titles, raw) = titles_said_for(program);
        println!("started as {program:?}: titles said {titles:?}");
        let first = titles.first().unwrap_or_else(|| panic!("started as {program:?} the console said no title at all: {}", shown(&raw)));
        assert_eq!(
            split_title(Some(first)),
            (None, Some("Command Prompt".to_string())),
            "started as {program:?} the console said {first:?}: that is neither the path of a program nor a word that this table can name"
        );
    }
}
