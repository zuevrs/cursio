//! What a Thread is told when a signal ends the program of its agent (the system's kill for want of memory, a Stop from outside). Such a program leaves no exit code of its
//! own, and the Thread could say only that the agent stopped; it is told the code that a shell shows for it, 128 and the signal, and the band names what happened by it
//! (`thread_states::ended`). No agent runs: the stand-in is a shell script that kills itself.

use super::drive::{Drive, drive, script};
use super::warm::options_for;

/// An agent that answers `initialize` and is killed by a signal when the Thread says its next word.
const KILLED_AT_THE_NEXT_WORD: &str = r#"IFS= read -r first || exit 1
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}'
IFS= read -r second
kill -KILL $$
"#;

#[cfg(unix)]
#[test]
fn a_program_that_a_signal_ends_is_told_to_the_engine_with_the_code_that_a_shell_shows_for_it() {
    let command = script("signal_end", KILLED_AT_THE_NEXT_WORD);
    let said = drive(options_for(command.clone()), Drive::default());
    let code = 128 + libc::SIGKILL;
    assert!(said.iter().any(|line| line.contains(&format!("exit code {code}"))), "the end of the agent carries the code of the kill: {said:#?}");
    let _ = std::fs::remove_file(&command[1]);
}
