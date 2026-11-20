//! What a person on Windows writes for a shell and for a place, and how the history reads it. Windows tells names apart by their letters and not by their case (`PWSH.EXE` is the
//! program that `pwsh.exe` is), and reads `\` and `/` as one between the names of a place (`os_paths::tilde_below`: `~\history.txt` is `~/history.txt`); a Mac or a Linux has a name
//! for each case and a letter of a name for the `\`.

use super::*;

#[test]
fn a_shell_is_known_by_its_name_in_any_case_on_windows_and_by_the_case_it_has_where_cases_are_told_apart() {
    let windows = cfg!(windows);
    for (program, kind) in [
        ("PWSH.EXE", Kind::PowerShell),
        ("PowerShell", Kind::PowerShell),
        (r"C:\Windows\System32\WindowsPowerShell\v1.0\PowerShell.exe", Kind::PowerShell),
        (r"C:\Program Files\Git\bin\BASH.EXE", Kind::Bash),
        ("Zsh.exe", Kind::Zsh),
        ("FISH", Kind::Fish),
    ] {
        assert_eq!(Kind::of(program), windows.then_some(kind), "{program}");
    }
    // What was a shell before still is, and what is no shell is none in any case.
    assert_eq!(Kind::of("pwsh.exe").is_some(), windows);
    assert_eq!(Kind::of("CMD.EXE"), None);
    assert_eq!(Kind::of("Nu"), None);
}
