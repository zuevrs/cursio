//! The programs of `LOOKS` only look, whatever they are given (the words above the list): a program that writes the file it is told is not one of them,
//! and a remembered one would have covered a write to any file, in the project or out of it.

use super::*;

fn run(command: &str) -> Vec<Detail> {
    vec![Detail::Output(format!("$ {command}"))]
}

#[test]
fn a_program_that_writes_the_last_file_it_is_given_is_not_one_that_only_looks() {
    // `uniq INPUT OUTPUT` writes what it keeps of INPUT to OUTPUT.
    for command in ["uniq in.txt out.txt", "uniq -c in.txt Cargo.toml", "uniq in.txt /work/other/out.txt"] {
        assert_eq!(safe_command(command), None, "{command}");
        assert_eq!(category("execute", command, &run(command), &[], "/work/app"), None, "{command} is asked about every time");
    }
}

#[test]
fn the_programs_that_do_only_look_are_still_remembered() {
    for command in ["ls -la src", "cat README.md", "head -n 5 README.md", "wc -l src/main.rs", "grep -rn fn src", "diff a.txt b.txt", "stat Cargo.toml"] {
        assert!(safe_command(command).is_some(), "{command}");
    }
}
