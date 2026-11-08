//! A Windows computer as the other end of a window on a Mac or a Linux (build182 t4): what is asked of it is not a line of `sh`.

use super::*;
use crate::remote_windows::tests::decoded;

fn windows_pc() -> MachineConfig {
    MachineConfig { name: "pc".into(), host: "pc".into(), command: Some("cursio.exe".into()), ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_windows_program_is_not_started_by_sh_which_a_windows_computer_has_not() {
    // The OpenSSH of Windows gives what it is sent to `cmd`, which has no `sh` (`'sh' is not recognized as an internal or external command`).
    for command in ["cursio.exe", r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.cmd"] {
        let line = remote_command(Some(command));
        assert!(!line.starts_with("sh "), "{command}: {line}");
        assert!(line.starts_with("powershell -NoProfile -NonInteractive -EncodedCommand "), "{command}: {line}");
    }
    // What a Mac or a Linux computer is told is what it always was.
    assert!(remote_command(Some("~/bin/cursio")).starts_with("sh -c '"));
    assert!(remote_command(None).starts_with("sh -c '"));
}

#[test]
fn each_word_given_to_a_windows_computer_is_one_word_there_and_a_unix_one_is_told_as_it_was() {
    let words = ["git".to_string(), "--root".to_string(), r"C:\work\my repo".to_string(), "it's".to_string()];
    for command in ["cursio.exe", r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.cmd", r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd"] {
        let script = decoded(&remote_command_with(Some(command), &words));
        assert!(script.starts_with(crate::remote_windows::MARK), "{script}");
        // One line of arguments, as a Windows program reads it back (the space in a word is kept by `"`), and in it as a string of PowerShell.
        assert!(script.contains(r#"$i.Arguments = 'git --root "C:\work\my repo" it''s'"#), "{command}: {script}");
    }
    // The ssh arguments of a Computer that is a Windows one end in that line, after the host and the `--` that no word of it can pass.
    let args = exec_args(&windows_pc(), &words);
    assert!(args.last().is_some_and(|line| line.starts_with("powershell -NoProfile -NonInteractive -EncodedCommand ")), "{args:?}");
    assert_eq!(args[args.len() - 3..args.len() - 1], ["--", "pc"], "{args:?}");
    // A Computer that is not one is asked in `sh`, each word in `'`.
    let line = remote_command_with(Some("~/bin/cursio"), &words);
    assert!(line.starts_with("sh -c '") && line.contains(r"exec ~/bin/cursio '"), "{line}");
}

#[test]
fn the_same_build_check_of_a_windows_computer_asks_its_program_for_its_build_and_reads_the_line_ends_of_windows() {
    // `build_there` asks with `--build`, as `exec` does for any computer, and what the program prints ends its lines with CR LF there.
    let args = exec_args(&windows_pc(), &["--build".to_string()]);
    let script = decoded(args.last().unwrap());
    assert!(script.contains("$i.Arguments = '--build'") && script.contains("$p.WaitForExit()") && script.contains("exit $p.ExitCode"), "{script}");
    assert_eq!(Build::of_answer(0, "9d8b40f12\r\n", "9d8b40f12"), Build::Same);
    assert_eq!(Build::of_answer(0, "9d8b40f12\r\n", "0f0f0f0f0"), Build::Other("9d8b40f12".into()));
    // A program that is not there ends with 127 and says so, which is not a build.
    assert_eq!(Build::of_answer(127, "", "9d8b40f12"), Build::Older);
}

#[test]
fn a_script_that_begins_with_the_mark_is_sent_as_powershell_and_any_other_as_sh() {
    let windows = format!("{}Write-Output 'x'\n", crate::remote_windows::MARK);
    assert_eq!(decoded(&remote_line(&windows)), windows);
    let unix = "echo 'x'; exit 3";
    assert_eq!(remote_line(unix), format!("sh -c {}", quote(unix)));
}

#[test]
fn no_sh_at_a_computer_is_read_as_the_cursio_that_is_not_there_and_no_other_word_with_sh_in_it_is() {
    for said in [
        // `cmd`, the shell that the OpenSSH of Windows gives a line to, in English.
        "'sh' is not recognized as an internal or external command,\r\noperable program or batch file.\r\n",
        // A PowerShell that an administrator made the shell of the account.
        "sh : The term 'sh' is not recognized as the name of a cmdlet, function, script file, or operable program.",
    ] {
        assert_eq!(needs_of(said), Some(Needs::Cursio), "{said}");
    }
    assert_eq!(needs_of("'shell' is not recognized as an internal or external command"), None);
    assert_eq!(needs_of("Permission denied (publickey)."), Some(Needs::Login));
}

#[cfg(windows)]
#[test]
fn this_pc_says_of_itself_what_a_windows_computer_says_of_itself_to_an_update() {
    let own = own_platform();
    assert!(own.starts_with("Windows "), "{own}");
    let parsed = crate::remote_update::Platform::parse(&own);
    assert_eq!(parsed, Some(crate::remote_update::Platform::own()));
    assert_eq!(parsed.map(|platform| platform.os), Some("Windows".to_string()));
}
