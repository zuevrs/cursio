//! Paths that are typed with the backslashes of Windows (`C:\Users\me\notes.md`, `~\todo.md`): the list of recent paths finds them whole, and says a folder with one kind of
//! separator. A line that was read as a Unix shell reads it took each `\` for a quote of the letter after it, so `C:\Users\me\notes.md` was `C:Usersmenotes.md`, a path that
//! is not there, and a row of the list was never made of a command that was typed on Windows.

use super::*;

#[cfg(windows)]
fn run(folder: &str, line: &str) -> Run {
    Run { at: 1, folder: folder.to_string(), line: line.to_string(), exit: Some(0) }
}

#[cfg(windows)]
#[test]
fn a_path_that_a_line_names_with_backslashes_is_found_whole_with_quotes_and_without_and_from_the_home_folder() {
    let home = PathBuf::from(r"C:\Users\me");
    let runs = [run(r"C:\Users\me\work", r#"notepad C:\Users\me\work\notes.md "C:\Users\me\My Docs\a b.txt" ~\todo.md"#)];
    let there: HashSet<PathBuf> =
        [r"C:\Users\me\work\notes.md", r"C:\Users\me\My Docs\a b.txt", r"C:\Users\me\todo.md", r"C:\Users\me\work"].iter().map(PathBuf::from).collect();
    let found = recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &|path| there.contains(path));
    let found: Vec<String> = found.iter().map(|path| path.display().to_string()).collect();
    assert_eq!(
        found,
        [r"C:\Users\me\work\notes.md", r"C:\Users\me\My Docs\a b.txt", r"C:\Users\me\todo.md", r"C:\Users\me\work"],
        "the paths of the line in the order of its words, then the folder it was run in"
    );
}

#[cfg(windows)]
#[test]
fn the_folder_of_a_row_below_the_home_folder_is_said_with_one_kind_of_separator() {
    let home = PathBuf::from(r"C:\Users\me");
    assert_eq!(shown_folder(Path::new(r"C:\Users\me\work\app\src\a.rs"), Some(&home)), "~/work/app/src");
    assert_eq!(shown_folder(Path::new(r"C:\Users\me\todo.md"), Some(&home)), "~");
    assert_eq!(shown_folder(Path::new(r"C:\work\a.rs"), Some(&home)), r"C:\work", "a folder that is not below the home folder is said as it is");
}

#[test]
fn a_command_line_of_a_windows_shell_keeps_its_backslashes_and_one_of_a_unix_shell_takes_them_for_quotes() {
    let line = r#"notepad C:\Users\me\notes.md "C:\Users\me\My Docs\a b.txt" ~\todo.md"#;
    assert_eq!(words_as(line, false), ["notepad", r"C:\Users\me\notes.md", r"C:\Users\me\My Docs\a b.txt", r"~\todo.md"], "a Windows shell: a backslash is a letter of the path");
    assert_eq!(words_as(line, true)[1], "C:Usersmenotes.md", "a Unix shell takes each backslash for a quote of the letter after it, which is why a Windows line was never found whole");
    assert_eq!(words_as(r#"echo "a b" 'c d' e"#, false), ["echo", "a b", "c d", "e"], "quotes hold a blank on both");
}