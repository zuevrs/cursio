//! The rows `New Tab: SHELL` of the palette (b2507): one for each shell that a PC has (`os_shell::list`), titled by the shell's name as Windows Terminal says it, with the
//! place of its program under it. A person finds a row by the name, by the name of the file (`pwsh`, `cmd`, `bash`) and by what it is (`shell`); picking one is kept by the shell's
//! name, the row is of the kind of the commands, and a script names it by the shell, so that it takes no place among the commands'.
use super::*;
use crate::os_shell::list::ListedShell;

fn listed(name: &str, program: &str, args: &[&str]) -> ListedShell {
    ListedShell { name: name.to_string(), program: PathBuf::from(program), args: args.iter().map(|word| word.to_string()).collect(), default: false, distribution: None }
}

/// The four shells that a PC with PowerShell 7 and Git can have, in the order of the list.
fn four() -> Vec<ListedShell> {
    vec![
        listed("PowerShell", r"C:\Program Files\PowerShell\7\pwsh.exe", &[]),
        listed("Windows PowerShell", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", &[]),
        listed("Command Prompt", r"C:\Windows\System32\cmd.exe", &[]),
        listed("Git Bash", r"C:\Program Files\Git\bin\bash.exe", &["--login", "-i"]),
    ]
}

fn rows() -> Vec<Entry> {
    four().iter().map(Entry::shell).collect()
}

/// The titles of the rows that `query` finds, best first.
fn found(query: &str) -> Vec<String> {
    let rows = rows();
    rank(&rows, query).iter().map(|hit| rows[hit.entry].title.clone()).collect()
}

#[test]
fn a_shell_of_the_pc_is_a_row_new_tab_with_its_name_and_under_it_the_place_of_its_program() {
    let rows = rows();
    let titles: Vec<&str> = rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["New Tab: PowerShell", "New Tab: Windows PowerShell", "New Tab: Command Prompt", "New Tab: Git Bash"]);
    for (row, shell) in rows.iter().zip(four()) {
        assert_eq!(row.choice, Choice::Shell(shell.clone()));
        assert_eq!(row.detail.as_deref(), Some(crate::os_paths::shown(&shell.program).as_str()), "{}", shell.name);
        assert!(!row.urgent && row.tint.is_none() && row.show == Show::Nothing && row.copy.is_none() && row.logo.is_none(), "{}", shell.name);
    }
}

#[test]
fn a_row_of_a_shell_is_of_the_kind_of_the_commands_wears_the_terminals_picture_and_is_kept_by_the_name_of_the_shell() {
    for (row, name) in rows().iter().zip(["PowerShell", "Windows PowerShell", "Command Prompt", "Git Bash"]) {
        assert_eq!(row.choice.kind(), Some(Kind::Command), "{name}");
        assert_eq!(icon_of(row), assets::TERMINAL, "{name}");
        assert_eq!(row.choice.key(), Some(format!("shell:{name}")), "{name}: what was picked lately is kept by it");
    }
    // A script asks for a row by the shell, and the shells take no place among the commands' own (`palette-command-N` stays where it was).
    let mut counts = HashMap::new();
    let names: Vec<String> = rows().iter().map(|row| probe_name(&row.choice, &mut counts)).collect();
    assert_eq!(names, ["palette-shell-powershell", "palette-shell-windows-powershell", "palette-shell-command-prompt", "palette-shell-git-bash"]);
    assert!(counts.is_empty(), "{counts:?}");
}

#[test]
fn a_shell_is_found_by_its_name_by_the_name_of_its_file_and_by_what_it_is() {
    for (query, first) in [
        ("pwsh", "New Tab: PowerShell"),
        ("cmd", "New Tab: Command Prompt"),
        ("command prompt", "New Tab: Command Prompt"),
        ("bash", "New Tab: Git Bash"),
        ("git bash", "New Tab: Git Bash"),
        ("windows powershell", "New Tab: Windows PowerShell"),
    ] {
        assert_eq!(found(query).first().map(String::as_str), Some(first), "{query}");
    }
    // Both PowerShells are found by the word they share; the others are not.
    let mut both = found("powershell");
    both.sort();
    assert_eq!(both, ["New Tab: PowerShell", "New Tab: Windows PowerShell"]);
    // What the four are is found by every one of them, and so is the title they begin with.
    for query in ["shell", "terminal", "new tab"] {
        assert_eq!(found(query).len(), 4, "{query}");
    }
    assert_eq!(found("zsh"), Vec::<String>::new());
}

fn wsl(name: &str) -> ListedShell {
    ListedShell {
        name: format!("WSL ({name})"),
        program: PathBuf::from(r"C:\Windows\System32\wsl.exe"),
        args: vec!["-d".to_string(), name.to_string()],
        default: false,
        distribution: Some(name.to_string()),
    }
}

#[test]
fn the_shell_that_a_new_tab_starts_with_is_found_by_the_word_default_and_a_distribution_of_wsl_by_the_word_linux() {
    let mut shells = four();
    shells[1].default = true;
    shells.push(wsl("Ubuntu"));
    let rows: Vec<Entry> = shells.iter().map(Entry::shell).collect();
    let has = |row: &Entry, word: &str| row.keywords.split_whitespace().any(|each| each == word);
    assert_eq!(rows.iter().map(|row| has(row, "default")).collect::<Vec<_>>(), [false, true, false, false, false], "only the default shell is found by its being the default");
    assert_eq!(rows.iter().map(|row| has(row, "linux")).collect::<Vec<_>>(), [false, false, false, false, true], "only a distribution is found by its being Linux");
    let first = |query: &str| rank(&rows, query).first().map(|hit| rows[hit.entry].title.clone());
    assert_eq!(first("default").as_deref(), Some("New Tab: Windows PowerShell"));
    assert_eq!(first("linux").as_deref(), Some("New Tab: WSL (Ubuntu)"));
}

/// The row of the palette for the shell that is the default says so under its name, as the line of the `+` menu does (both read `ListedShell::detail`). The list is as
/// `os_shell::list` leaves it for a person whose shell is Command Prompt: that one first and marked, the rest in the order they had.
#[test]
fn the_palette_row_of_the_default_shell_says_so_in_its_second_line_and_the_others_give_the_place() {
    let mut list = four();
    let default = list.remove(2);
    list.insert(0, ListedShell { default: true, ..default });
    let rows: Vec<Entry> = list.iter().map(Entry::shell).collect();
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
