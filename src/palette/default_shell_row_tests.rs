//! The row of the palette for the shell that a new tab starts with: it says so under its name, as the line of the `+` menu does (both read `ListedShell::detail`). The test is of the
//! window and not of the list of shells, so it is here (the list's own tests name nothing of the window).

use crate::os_shell::list::{ListedShell, with_default_first};
use std::path::PathBuf;

fn shell(name: &str, program: &str) -> ListedShell {
    ListedShell { name: name.to_string(), program: PathBuf::from(program), args: Vec::new(), default: false, distribution: None }
}

/// The four shells that a PC with PowerShell 7 and Git can have, in the order of the list.
fn four() -> Vec<ListedShell> {
    vec![
        shell("PowerShell", r"C:\Program Files\PowerShell\7\pwsh.exe"),
        shell("Windows PowerShell", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"),
        shell("Command Prompt", r"C:\Windows\System32\cmd.exe"),
        shell("Git Bash", r"C:\Program Files\Git\bin\bash.exe"),
    ]
}

#[test]
fn the_palette_row_of_the_default_shell_says_so_in_its_second_line_and_the_others_give_the_place() {
    let list = with_default_first(four(), Some("Command Prompt"));
    let rows: Vec<crate::palette::Entry> = list.iter().map(crate::palette::Entry::shell).collect();
    assert_eq!(rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>(), ["New Tab: Command Prompt", "New Tab: PowerShell", "New Tab: Windows PowerShell", "New Tab: Git Bash"]);
    for (row, shell) in rows.iter().zip(&list) {
        assert_eq!(row.detail.as_deref(), Some(shell.detail().as_str()), "{}", shell.name);
    }
    let place = crate::os_paths::shown(&list[0].program);
    assert_ne!(rows[0].detail.as_deref(), Some(place.as_str()), "the default says that it is");
    assert!(rows[0].detail.as_deref().is_some_and(|detail| detail.contains(&place)), "{:?}", rows[0].detail);
    for (row, shell) in rows[1..].iter().zip(&list[1..]) {
        assert_eq!(row.detail.as_deref(), Some(crate::os_paths::shown(&shell.program).as_str()), "{}", shell.name);
    }
}
