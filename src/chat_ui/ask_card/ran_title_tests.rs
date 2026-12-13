//! What a permission asks of a command that its agent titled by what it did (Devin 3000.14 words every command as `Ran` and the names of its programs, `Ran ls, test, echo`, in the
//! request for leave too). The command has not run when it is asked about, so a question that begins `Ran` is in the wrong tense and says only the programs; the command is in the block
//! under the question, and the question is the one that every other command has (`permission_head`).

use super::*;

/// The question that a card puts over a command of this title, with the command in the block under it as the engine puts it.
fn head(title: &str, command: &str) -> String {
    permission_head("execute", title, &[Detail::Output(format!("$ {command}"))])
}

#[test]
fn a_command_titled_by_the_programs_it_ran_is_asked_as_the_command_under_the_question() {
    assert_eq!(head("Ran python3", "python3 -c \"print(1)\""), "Run this command?");
    assert_eq!(head("Ran ls, test, echo", "ls -la && test -f a.txt && echo ok"), "Run this command?");
    assert_eq!(head("Ran cargo", "/usr/local/bin/cargo test"), "Run this command?");
}

#[test]
fn a_title_that_says_more_than_the_programs_of_the_command_stays_the_question() {
    // Words of the agent's own about the call say what the block does not.
    assert_eq!(head("Ran the migration", "python3 migrate.py"), "Ran the migration?");
    // A name that the command does not run, among the ones that it does.
    assert_eq!(head("Ran python3, ruby", "python3 a.py"), "Ran python3, ruby?");
    // A title that only starts like it.
    assert_eq!(head("Random python3", "python3 a.py"), "Random python3?");
}
