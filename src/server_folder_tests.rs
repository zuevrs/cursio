//! The folder that the server tells of a pane while an agent is in front (`fix181_agents_by_hand`, t5, b712): the decision as a table, and the one
//! reader of a process's folder against this very process. That a real agent that moves itself is not taken for the pane's folder, in a real pane, is
//! the script `agent_folder_cli.sh` of the Mac mini: a test here that opens a pseudo-terminal is not run by the unit tests of every Mac.

use super::pane_folder::to_tell;
use std::path::PathBuf;

const SHELLS: &str = "/work/app";
const MOVED_TO: &str = "/tmp";

fn told(in_front: &str, folder: Option<&str>, shell: Option<&str>, made_with_an_agent: bool) -> Option<PathBuf> {
    to_tell(in_front, folder.map(PathBuf::from), || shell.map(PathBuf::from), made_with_an_agent)
}

#[test]
fn an_agent_that_moved_itself_does_not_move_the_pane_the_shell_under_it_is_where_it_was() {
    assert_eq!(told("omp", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
}

#[test]
fn every_agent_of_the_cards_is_known_by_each_of_its_binaries() {
    let mut seen = 0;
    for &vendor in crate::vendors::all() {
        for binary in vendor.spec().binaries {
            seen += 1;
            assert_eq!(told(binary, Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)), "{binary}: its own folder is not the pane's");
        }
    }
    assert!(seen >= 9, "the nine cards have at least a binary each ({seen} were looked at)");
}

#[test]
fn a_program_that_is_no_agent_tells_its_own_folder_and_the_shell_is_not_even_asked() {
    for program in ["zsh", "bash", "vim", "cargo", "python3", "ssh", "cursio", "omp-notes", ""] {
        let mut asked = false;
        let said = to_tell(program, Some(PathBuf::from("/where/it/is")), || { asked = true; Some(PathBuf::from(SHELLS)) }, false);
        assert_eq!(said, Some(PathBuf::from("/where/it/is")), "{program:?}");
        assert!(!asked, "{program:?}: the shell is looked at only while an agent is in front, it costs a system call");
    }
}

#[test]
fn a_pane_that_was_made_with_an_agents_command_tells_the_agents_own_folder() {
    assert_eq!(told("omp", Some(MOVED_TO), Some(SHELLS), true), Some(PathBuf::from(MOVED_TO)));
}

#[test]
fn a_shell_that_cannot_be_asked_leaves_the_agents_folder_and_a_folder_of_neither_is_none() {
    assert_eq!(told("claude", Some("/where/it/is"), None, false), Some(PathBuf::from("/where/it/is")));
    assert_eq!(told("claude", None, None, false), None);
    assert_eq!(told("claude", None, Some(SHELLS), false), Some(PathBuf::from(SHELLS)), "the shell's folder is told even when the agent's could not be read");
}

#[test]
fn a_path_that_looks_like_an_agent_is_known_as_the_card_knows_it() {
    assert_eq!(told("/usr/local/bin/codex", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
    assert_eq!(told("claude-agent-acp@0.99.0", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
}

#[cfg(unix)]
#[test]
fn the_folder_of_a_process_is_read_from_the_system_and_a_process_that_is_not_there_has_none() {
    // A test of this binary may move the folder of the whole process for a moment (`set_current_dir`), so what the system says is looked for
    // among the folders the process had just before the question and just after it.
    let before = std::env::current_dir().expect("a folder this test runs in");
    let said = crate::procinfo::cwd_of(std::process::id() as i32).expect("the system tells the folder of this very process");
    let after = std::env::current_dir().expect("a folder this test runs in");
    let said = crate::os_fs::canonical(&said).expect("the folder it told is there");
    let known = [before, after].map(|folder| crate::os_fs::canonical(&folder).expect("a folder that is there"));
    assert!(known.contains(&said), "the system said {said:?}, the process was in {known:?}");
    assert_eq!(crate::procinfo::cwd_of(0), None, "no process has the number 0");
    assert_eq!(crate::procinfo::cwd_of(-1), None, "and none a negative one");
}
