//! A folder that the pane is in and a path that a line of a command names are spelled as they were written: the pane's by the shell that said it (`OSC 7`), the line's by the
//! hand that typed it. Windows reads `C:\Users\me\Work\App` and `c:/users/me/work/app` as one place, and a list that says "once" lists it once. On a Unix two spellings are two names.

use super::*;

#[test]
fn a_folder_that_the_pane_and_a_line_spell_in_two_ways_is_listed_once_where_the_system_reads_them_as_one() {
    let (home, pane, line, folder) = if cfg!(windows) {
        (r"C:\Users\me", r"C:\Users\me\Work\App", "cd c:/users/me/work/app", r"C:\Users\me")
    } else {
        ("/home/me", "/home/me/Work/App", "cd /home/me/work/app", "/home/me")
    };
    let runs = [Run { at: 1, folder: folder.to_string(), line: line.to_string(), exit: Some(0) }];
    let panes = [PathBuf::from(pane)];
    let home = PathBuf::from(home);
    let found = recent(&Sources { panes: &panes, runs: &runs, home: Some(&home) }, &|_| true);
    let found: Vec<String> = found.iter().map(|path| path.display().to_string()).collect();
    assert_eq!(found.len(), if cfg!(windows) { 2 } else { 3 }, "{found:?}");
    assert_eq!(found[0], pane, "the folder of the pane is first, as it was said");
    assert_eq!(found.last().map(String::as_str), Some(folder), "the folder the line was run in is last for it");
}
