//! The list of the shells that a new tab can open: the shell a pane starts with stands first and its row says so, none is in the list twice, and the finder reads a PATH and the
//! folders of Windows (a table of a PC that a test makes) and starts nothing.
use super::list::{ListedShell, with_default_first};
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

fn names(shells: &[ListedShell]) -> Vec<&str> {
    shells.iter().map(|shell| shell.name.as_str()).collect()
}

#[test]
fn the_shell_a_new_pane_starts_with_stands_first_and_says_so_and_no_shell_is_there_twice() {
    // A person whose `SHELL` is Git Bash: its row stands first and is marked, and the rest keep the order they had.
    let list = with_default_first(four(), Some("Git Bash"));
    assert_eq!(names(&list), ["Git Bash", "PowerShell", "Windows PowerShell", "Command Prompt"]);
    assert_eq!(list.iter().filter(|shell| shell.default).count(), 1, "{list:?}");
    assert!(list[0].default, "{list:?}");
    // The line under its name says so, and still says where the program is; the others say the place only.
    assert_ne!(list[0].detail(), list[0].place());
    assert!(list[0].detail().contains(&list[0].place()), "{}", list[0].detail());
    assert!(list[1..].iter().all(|shell| shell.detail() == shell.place()), "{list:?}");
    // The shell that stands first already is marked and stays where it is.
    let first = with_default_first(four(), Some("PowerShell"));
    assert_eq!(names(&first), names(&four()));
    assert!(first[0].default && first[1..].iter().all(|shell| !shell.default), "{first:?}");
    // No shell is in the list twice, whichever is the default.
    for name in names(&four()) {
        let mut seen = names(&with_default_first(four(), Some(name))).into_iter().map(str::to_string).collect::<Vec<_>>();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 4, "{name}");
    }
    // A name that no shell of the list has (an MSYS bash, a program that no name is known for) marks none and leaves the list as it was.
    assert_eq!(with_default_first(four(), Some("Nushell")), four());
    assert_eq!(with_default_first(four(), None), four());
    assert!(with_default_first(Vec::new(), Some("PowerShell")).is_empty());
}

/// The row of the palette for the shell that is the default says so under its name, as the line of the `+` menu does (both read `ListedShell::detail`).
#[cfg(feature = "gui")]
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

#[cfg(windows)]
#[test]
fn the_finder_reads_a_path_and_the_folders_of_windows_and_offers_only_the_shells_that_are_files_there() {
    use super::list::found_in;
    use crate::testkit::scratch::Scratch;
    use std::ffi::OsString;

    let root = Scratch::new("os-shell-default-finder");
    root.create();
    let pc = root.join("pc");
    // A table of a PC: PowerShell 7 in a folder of the PATH, the two shells of Windows in its system folder, and Git where its setup puts it. Every one is an empty file: it is not
    // run, so a finder that started a shell to ask its version would fail here.
    let make = |below: &[&str], file: &str| -> PathBuf {
        let mut dir = pc.clone();
        dir.extend(below);
        std::fs::create_dir_all(&dir).expect("a folder for a shell");
        let file = dir.join(file);
        std::fs::write(&file, b"").expect("a file for a shell");
        file
    };
    let on_path = pc.join("tools");
    let pwsh = make(&["tools"], "pwsh.exe");
    make(&["windows", "System32", "WindowsPowerShell", "v1.0"], "powershell.exe");
    make(&["windows", "System32"], "cmd.exe");
    make(&["files", "Git", "bin"], "bash.exe");
    let var = |name: &str| match name {
        "SystemRoot" => Some(OsString::from(pc.join("windows"))),
        "ProgramFiles" => Some(OsString::from(pc.join("files"))),
        _ => None,
    };
    let found = found_in(std::slice::from_ref(&on_path), var, None, None);
    assert_eq!(names(&found), ["PowerShell", "Windows PowerShell", "Command Prompt", "Git Bash"]);
    assert!(found.iter().all(|shell| shell.program.is_file() && !shell.default), "{found:?}");
    assert_eq!(found[0].program, pwsh);
    // The shell a pane starts with stands first, once.
    let by_default = found_in(std::slice::from_ref(&on_path), var, None, Some("Command Prompt"));
    assert_eq!(names(&by_default), ["Command Prompt", "PowerShell", "Windows PowerShell", "Git Bash"]);
    assert!(by_default[0].default && by_default[1..].iter().all(|shell| !shell.default), "{by_default:?}");
    // A shell that was taken away is not offered, and one the PATH does not reach is not either.
    assert_eq!(names(&found_in(&[], var, None, None)), ["Windows PowerShell", "Command Prompt", "Git Bash"]);
    std::fs::remove_file(&pwsh).expect("take PowerShell 7 away");
    assert_eq!(names(&found_in(&[on_path], var, None, None)), ["Windows PowerShell", "Command Prompt", "Git Bash"]);
}
