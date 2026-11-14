//! A line of more than one command that is typed into a pane of Windows PowerShell (b1552). `a && b` is no statement of Windows PowerShell 5.1 (`The token '&&' is
//! not a valid statement separator in this version`), the PowerShell that most computers have, so the line that pi's card types to mend an old version,
//! `npm uninstall -g OLD && npm install -g NEW`, was a parse error where a person ran it. A pane's shell has its own joiner (`Typed::and_then`), and the line is typed
//! with it: each command is told apart where `&&` stands outside a quote, and goes through `cmd /c` where its program is a shim of npm, as a line of one command does
//! (`shim_tests`). `cmd`, a Git Bash and a Unix shell read `&&` as it stands.

use super::*;
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// The folder of npm: a script, a `.cmd` shim and a `.ps1` for each program that it leaves.
fn npm() -> Scratch {
    let folder = Scratch::new("joiner-npm");
    folder.create();
    for file in ["npm", "npm.cmd", "npm.ps1", "pi", "pi.cmd", "pi.ps1"] {
        std::fs::write(folder.join(file), "").unwrap();
    }
    folder
}

/// What `agents::find` says of a bare name in that folder on Windows: the file that has an ending of a program (a file with no ending is none there).
fn found_in(folder: &Scratch) -> impl Fn(&str) -> Option<PathBuf> + '_ {
    move |name| ["cmd", "bat"].iter().map(|ending| folder.join(format!("{name}.{ending}"))).find(|file| file.is_file())
}

/// The line that the card of pi types to mend a version that is known not to work: two commands of npm on one line.
fn pi_fix_line() -> &'static str {
    let row = crate::vendors::VendorId::Pi.spec().known_bad.first().expect("the card of pi has a row of versions that do not work");
    assert!(row.fix_line.contains(" && "), "it is the line of two commands: {:?}", row.fix_line);
    row.fix_line
}

#[test]
fn the_line_that_mends_an_old_pi_is_typed_into_powershell_with_the_joiner_of_powershell() {
    let fix = pi_fix_line();
    let (first, second) = fix.split_once(" && ").unwrap();
    let folder = npm();
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let typed = through_cmd_for(Path::new(shell), &format!("{fix}\r"), found_in(&folder));
        assert!(!typed.contains("&&"), "{shell}: Windows PowerShell 5.1 does not read this: {typed}");
        // `npm` is a `.ps1` that PowerShell would take first and the policy of most computers refuses, so each command goes through `cmd`, as one command does.
        let joined = PowerShell.and_then(&format!("cmd /c {first}"), &format!("cmd /c {second}"));
        assert_eq!(typed, format!("{joined}\r"), "{shell}");
    }
}

#[test]
fn a_line_of_two_commands_is_the_same_for_the_shells_that_read_and_and_as_it_was_typed_without_its_return() {
    let fix = pi_fix_line();
    let folder = npm();
    for shell in [CMD, GIT_BASH, "/bin/zsh", "bash"] {
        for line in [format!("{fix}\r"), fix.to_string()] {
            assert_eq!(through_cmd_for(Path::new(shell), &line, found_in(&folder)), line, "{shell}: {line:?}");
        }
    }
    // PowerShell without the Return types it as one line all the same.
    let typed = through_cmd_for(Path::new(WINDOWS_POWERSHELL), fix, found_in(&folder));
    assert!(typed.starts_with("cmd /c npm uninstall -g ") && typed.contains("; if ($?) { cmd /c npm install -g ") && !typed.ends_with('\r'), "{typed}");
}

#[test]
fn a_chain_is_joined_inside_out_and_what_is_not_a_command_of_its_own_is_left_alone() {
    let folder = npm();
    let go = |line: &str| through_cmd_for(Path::new(WINDOWS_POWERSHELL), line, found_in(&folder));
    // Three commands: the third is inside the braces of the second, so it is run only when the second was run and went well.
    assert_eq!(go("cd src && npm test && pi\r"), "cd src; if ($?) { cmd /c npm test; if ($?) { cmd /c pi } }\r");
    // A command that no shim stands for is typed as it is, and a `&&` in a quote is the person's own words.
    assert_eq!(go("cd src && ls\r"), "cd src; if ($?) { ls }\r");
    assert_eq!(go("pi 'fix a && b'\r"), "cmd /c pi 'fix a && b'\r");
    // What is more than one command in itself, or is none that this reads, is not taken apart: the line goes as it was.
    for line in [
        "npm test && pi | more\r",
        "npm test && (pi)\r",
        "npm test || pi\r",
        "npm test && pi; ls\r",
        "npm test && pi > out.txt\r",
        "&& pi\r",
        "npm test &&\r",
        "npm test && && pi\r",
        "npm test &&pi\r",
    ] {
        assert_eq!(go(line), line, "{line:?}");
    }
}
