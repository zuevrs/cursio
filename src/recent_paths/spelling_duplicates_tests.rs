//! One place written in many ways. A dot, a `..` and a doubled separator are worked out of a path as its words say them; on Windows a `/` is a `\`, the case of a letter is no difference, and `\\?\` in front is no part of
//! the place, and the list has the place once, as the newest line (or the pane) wrote it, and asks the disk once about it. The places that differ by a name, an ending, a folder or a drive stay apart, and so do two
//! paths that a Unix tells apart by case.

use super::chosen::Chosen;
use super::*;
use crate::testkit::{spelled_as_unix, whole};
use std::cell::RefCell;

fn ran(folder: &str, line: &str) -> Run {
    Run { at: 1, folder: folder.to_string(), line: line.to_string(), exit: Some(0) }
}

/// The list for these panes and runs when everything is there, each path as the text that it was listed with, and the paths that the disk was asked about, in the order that it was asked.
fn listed(panes: &[PathBuf], runs: &[Run], home: Option<&Path>) -> (Vec<String>, Vec<String>) {
    let asked = RefCell::new(Vec::new());
    let exists = |path: &Path| {
        asked.borrow_mut().push(path.to_string_lossy().into_owned());
        true
    };
    let list = recent(&Sources { panes, runs, home }, &exists);
    (list.iter().map(|path| path.to_string_lossy().into_owned()).collect(), asked.into_inner())
}

#[test]
fn one_file_written_with_dots_and_doubled_separators_is_one_place_listed_once_and_asked_about_once() {
    let (folder, file) = (whole("/w/app"), whole("/w/app/src/main.rs"));
    let spellings = [
        "src/main.rs".to_string(),
        "./src/main.rs".to_string(),
        "src//main.rs".to_string(),
        "src/./main.rs".to_string(),
        "lib/../src/main.rs".to_string(),
        "../app/src/main.rs".to_string(),
        whole("/w/app/src/main.rs"),
        whole("/w/app/src/../src/main.rs"),
        whole("/w//app/src/main.rs"),
    ];
    for spelling in &spellings {
        for newest_is_the_spelling in [true, false] {
            let (spelled, plain) = (ran(&folder, &format!("vim {spelling}")), ran(&folder, "vim src/main.rs"));
            let runs = if newest_is_the_spelling { [plain, spelled] } else { [spelled, plain] };
            let (list, asked) = listed(&[], &runs, None);
            assert_eq!(list, [file.clone(), folder.clone()], "{spelling:?}");
            assert_eq!(asked, list, "{spelling:?}: each place is asked about once");
        }
    }
}

#[test]
fn places_that_differ_by_a_name_an_ending_or_a_folder_are_listed_each_in_the_order_that_the_line_names_them() {
    let runs = [ran(&whole("/w/app"), "vim a.md a.md.bak ./a sub/a.md ../app2/a.md A2.md")];
    let (list, _) = listed(&[], &runs, None);
    let said: Vec<String> = list.iter().map(|path| spelled_as_unix(path)).collect();
    assert_eq!(said, ["/w/app/a.md", "/w/app/a.md.bak", "/w/app/a", "/w/app/sub/a.md", "/w/app2/a.md", "/w/app/A2.md", "/w/app"]);
}

#[test]
fn a_path_that_was_chosen_again_is_kept_once_as_the_newest_and_the_others_stay_in_the_order_they_were_chosen() {
    let chosen = Chosen::in_memory();
    for name in ["/w/a.md", "/w/b.md", "/w/a.md", "/w/c.md", "/w/b.md"] {
        chosen.choose(Path::new(&whole(name)));
    }
    let said: Vec<String> = chosen.listed().iter().map(|path| spelled_as_unix(&path.to_string_lossy())).collect();
    assert_eq!(said, ["/w/b.md", "/w/c.md", "/w/a.md"]);
    assert!(chosen.forget(Path::new(&whole("/w/c.md"))));
    assert!(!chosen.forget(Path::new(&whole("/w/c.md"))), "it is not in the list a second time");
    assert_eq!(chosen.listed().len(), 2);
}

#[cfg(windows)]
mod on_windows {
    use super::*;

    const HOME: &str = r"C:\Users\me";
    const FOLDER: &str = r"C:\Users\me\Work";
    const FILE: &str = r"C:\Users\me\Work\notes.md";

    /// Each way to write `FILE` that a shell of Windows reads (the folder it is run in is `FOLDER`, the home folder is `HOME`) and the path that the list makes of it: as it was written, with its separators
    /// made `\` and its dots worked out.
    const SPELLINGS: &[(&str, &str)] = &[
        (r"C:\Users\me\Work\notes.md", FILE),
        ("C:/Users/me/Work/notes.md", FILE),
        (r"C:\Users\me/Work\notes.md", FILE),
        (r"c:\users\me\work\NOTES.MD", r"c:\users\me\work\NOTES.MD"),
        (r"C:\USERS\ME\WORK\notes.md", r"C:\USERS\ME\WORK\notes.md"),
        (r"C:\Users\me\Work\.\notes.md", FILE),
        (r"C:\Users\me\Work\sub\..\notes.md", FILE),
        (r"C:\Users\me\Work/..\..\me\Work/notes.md", FILE),
        (r"C:\Users\me\Work\\notes.md", FILE),
        (r"\\?\C:\Users\me\Work\notes.md", r"\\?\C:\Users\me\Work\notes.md"),
        (r"~\Work\notes.md", FILE),
        ("~/Work/notes.md", FILE),
        (r"~/Work\notes.md", FILE),
        (r".\notes.md", FILE),
        ("./notes.md", FILE),
        ("notes.md", FILE),
    ];

    #[test]
    fn one_file_in_every_spelling_of_windows_is_listed_once_as_the_newest_line_wrote_it_and_asked_about_once() {
        let home = Path::new(HOME);
        for (spelling, shown) in SPELLINGS {
            // The spelling is the newest line and the plain path is older: the list has the spelling.
            let runs = [ran(FOLDER, &format!("vim {FILE}")), ran(FOLDER, &format!("vim {spelling}"))];
            let (list, asked) = listed(&[], &runs, Some(home));
            assert_eq!(list, [shown.to_string(), FOLDER.to_string()], "{spelling} as the newest line");
            assert_eq!(asked, list, "{spelling} as the newest line: each place is asked about once");
            // The plain path is the newest and the spelling is older: the list has the plain path.
            let runs = [ran(FOLDER, &format!("vim {spelling}")), ran(FOLDER, &format!("vim {FILE}"))];
            let (list, asked) = listed(&[], &runs, Some(home));
            assert_eq!(list, [FILE.to_string(), FOLDER.to_string()], "{spelling} as the older line");
            assert_eq!(asked, list, "{spelling} as the older line: each place is asked about once");
        }
    }

    #[test]
    fn a_folder_that_a_pane_and_a_line_write_differently_is_listed_once_as_the_pane_writes_it() {
        let panes = [PathBuf::from(r"c:\users\ME\work")];
        let runs = [ran(r"C:\Temp", r"cd C:\Users\me\Work\ & dir C:/USERS/me/work")];
        let (list, _) = listed(&panes, &runs, None);
        assert_eq!(list, [r"c:\users\ME\work", r"C:\Temp"]);
    }

    #[test]
    fn places_that_differ_by_a_drive_a_folder_or_an_ending_are_not_one() {
        let runs = [ran(r"C:\Work", r"type C:\Work\a.md D:\Work\a.md C:\Work2\a.md C:\Work\a.md.bak c:\work\b.md")];
        let (list, _) = listed(&[], &runs, None);
        assert_eq!(list, [r"C:\Work\a.md", r"D:\Work\a.md", r"C:\Work2\a.md", r"C:\Work\a.md.bak", r"c:\work\b.md", r"C:\Work"]);
    }

    #[test]
    fn a_place_that_was_chosen_in_two_spellings_is_one_entry_the_newest_and_is_forgotten_by_either() {
        let chosen = Chosen::in_memory();
        for path in [r"C:\Work\a.md", r"C:\Work\b.md", "c:/work/A.MD"] {
            chosen.choose(Path::new(path));
        }
        let texts = |chosen: &Chosen| chosen.listed().iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(texts(&chosen), ["c:/work/A.MD", r"C:\Work\b.md"], "the place is in the list once, as it was chosen last");
        assert!(chosen.forget(Path::new(r"C:\WORK\a.md")), "it was in the list, and the spelling is no matter");
        assert_eq!(texts(&chosen), [r"C:\Work\b.md"]);
        assert!(!chosen.forget(Path::new(r"C:\Work\a.md")));
    }

    #[test]
    fn the_folder_of_a_row_is_said_from_the_home_folder_whichever_way_the_two_are_written() {
        let home = Some(Path::new(HOME));
        for path in [r"C:\Users\me\Work\a.md", "C:/Users/me/Work/a.md", r"c:\Users\me\Work\a.md", r"C:\users\ME\Work\a.md", r"c:\USERS\me/Work/a.md", r"\\?\C:\Users\me\Work\a.md"] {
            assert_eq!(shown_folder(Path::new(path), home), "~/Work", "{path}");
        }
        for path in [r"C:\Users\me\a.md", r"C:\users\ME\a.md"] {
            assert_eq!(shown_folder(Path::new(path), home), "~", "{path}");
        }
        // A folder that only begins as home does is not below it, and a path of another drive is not either.
        assert_eq!(shown_folder(Path::new(r"C:\Users\me2\Work\a.md"), home), r"C:\Users\me2\Work");
        assert_eq!(shown_folder(Path::new(r"D:\Users\me\Work\a.md"), home), r"D:\Users\me\Work");
    }
}
