//! A name that holds a mark of the shell (`(`, `&`, `;`, `[`, `{`) is a path when the line quotes it, as `C:\Program Files (x86)\Tool` and `Reports & Notes (old)` are, and a word that has
//! the same mark bare is syntax of the shell and names no path. The marks were read as syntax in every word, so a path with one in its name was never offered by the list of recent paths.

use super::*;
use crate::testkit::{spelled_as_unix, whole};

/// What the list holds for a `line` that ran in a folder of the person's, when every path is there.
fn listed(line: &str) -> Vec<String> {
    let runs = [Run { at: 1, folder: whole("/Users/me/work"), line: line.to_string(), exit: Some(0) }];
    recent(&Sources { panes: &[], runs: &runs, home: None }, &|_| true).iter().map(|path| spelled_as_unix(&path.display().to_string())).collect()
}

#[test]
fn a_name_with_marks_of_the_shell_in_it_is_a_path_when_the_line_quotes_it_and_not_when_it_is_bare() {
    assert_eq!(
        listed(r#"cp "Reports & Notes (old)/a;b [1].txt" 'c {x}/d.txt' g(h)/i.txt j;k/l.txt $HOME/m.txt "$HOME/n.txt""#),
        ["/Users/me/work/Reports & Notes (old)/a;b [1].txt", "/Users/me/work/c {x}/d.txt", "/Users/me/work"],
        "what the quotes hold, then the folder: bare, the same marks are the shell's, and a `$` is a variable even in double quotes"
    );
}

#[cfg(windows)]
#[test]
fn a_folder_of_windows_with_a_parenthesis_in_its_name_is_found_when_the_line_quotes_it() {
    let runs = [Run { at: 1, folder: r"C:\work".to_string(), line: r#"notepad "C:\Program Files (x86)\Tool\a b.txt" C:\Tool(2)\c.txt"#.to_string(), exit: Some(0) }];
    let found: Vec<String> = recent(&Sources { panes: &[], runs: &runs, home: None }, &|_| true).iter().map(|path| path.display().to_string()).collect();
    assert_eq!(found, [r"C:\Program Files (x86)\Tool\a b.txt", r"C:\work"], "the quoted one, and not the bare one");
}

/// PowerShell completes the path of a folder with an apostrophe in its name as `'C:\Users\O''Brien\a b.md'`: inside single quotes two apostrophes are one. A shell of Windows reads them so
/// (`backslash_quotes` is false), and a Unix one reads `'a''b'` as the two quoted runs `a` and `b` that join to `ab`.
#[test]
fn two_apostrophes_in_single_quotes_are_the_one_of_the_name_where_a_windows_shell_reads_the_line_and_two_runs_where_a_unix_one_does() {
    assert_eq!(words_as(r"notepad 'C:\Users\O''Brien\a b.md' '' 'x'''", false), ["notepad", r"C:\Users\O'Brien\a b.md", "", "x'"]);
    assert_eq!(words_as("echo 'a''b' ''", true), ["echo", "ab", ""], "joined, as a Unix shell joins them");
}

#[cfg(windows)]
#[test]
fn a_file_in_the_folder_of_an_account_with_an_apostrophe_is_found_when_powershell_completed_its_path() {
    let runs = [Run { at: 1, folder: r"C:\work".to_string(), line: r"notepad 'C:\Users\O''Brien\a b.md'".to_string(), exit: Some(0) }];
    let found: Vec<String> = recent(&Sources { panes: &[], runs: &runs, home: None }, &|_| true).iter().map(|path| path.display().to_string()).collect();
    assert_eq!(found, [r"C:\Users\O'Brien\a b.md", r"C:\work"], "the name with its apostrophe, and not the one without it");
}
