//! What a shell of Windows says of a program that it could not start is read as what the shells of the other systems say (`shell_start_error`): the start ends
//! at once, in the shell's own words, and not after the whole wait for a program to come up (`COMING_UP`).

use super::*;

#[test]
fn a_program_that_cmd_and_powershell_do_not_find_is_told_in_their_words() {
    for sample in [
        "'nonexistent' is not recognized as an internal or external command,\r\noperable program or batch file.\r\n",
        "nonexistent : The term 'nonexistent' is not recognized as the name of a cmdlet, function, script file, or operable program. Check the\r\nspelling of the name, or if a path was included, verify that the path is correct and try again.\r\nAt line:1 char:1\r\n",
        "nonexistent: The term 'nonexistent' is not recognized as a name of a cmdlet, function, script file, or executable program.\r\n",
    ] {
        let said = shell_start_error(sample);
        assert!(said.as_deref().is_some_and(|line| line.contains("nonexistent") && !line.contains('\r')), "must detect {sample:?}, in one line: {said:?}");
    }
}

#[test]
fn what_a_windows_shell_shows_when_it_has_started_is_no_failure() {
    for screen in [
        "Microsoft Windows [Version 10.0.26200.1]\r\n(c) Microsoft Corporation. All rights reserved.\r\n\r\nC:\\work>",
        "PowerShell 7.5.0\r\nPS C:\\work> ",
        "Windows PowerShell\r\nCopyright (C) Microsoft Corporation. All rights reserved.\r\n\r\nPS C:\\work> ",
    ] {
        assert_eq!(shell_start_error(screen), None, "{screen:?}");
    }
}
