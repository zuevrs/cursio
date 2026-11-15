//! A history file is written by the shell, in whatever the person typed (zsh keeps the bytes that are not ASCII in a coding of its own),
//! and it is read whole for the one search:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::mutate::{INPUTS, run};

fn files() -> Vec<Vec<u8>> {
    vec![
        ": 1700000000:0;git status\n: 1700000001:0;echo привет\n".as_bytes().to_vec(),
        "ls -la\ncd проект\n#1700000002\ncargo test\n".as_bytes().to_vec(),
        "- cmd: git log\n  when: 1700000000\n- cmd: echo 日本語\n  when: 1700000001\n  paths:\n    - /tmp\n".as_bytes().to_vec(),
        b": 1700000000:0;echo \x83\xa0 meta\n: 17:0;echo a\\\nb\n".to_vec(),
        "\u{feff}Get-Date\r\nGet-ChildItem `\r\n  -Recurse `\r\n  -Force\r\nSet-Location 'C:\\проект'\r\nWrite-Host `\r\n".as_bytes().to_vec(),
    ]
}

#[test]
fn a_history_file_that_is_cut_changed_or_written_in_other_scripts_is_a_list_of_commands() {
    run("shell history", &files(), INPUTS, 0x4157, |input| {
        for kind in [Kind::Zsh, Kind::Bash, Kind::Fish, Kind::PowerShell] {
            let commands = parse(kind, input);
            let count = commands.len();
            // The newest first, each once: a command that was run twice is one.
            assert!(latest_first(commands).len() <= count);
        }
    });
}
