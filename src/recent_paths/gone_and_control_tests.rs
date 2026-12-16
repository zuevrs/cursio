//! Places that are gone and names that hold a control character. What was named and is no longer there is not listed, and what the same line names beside it, or the folder that it was run in, is judged on its own; a name
//! that holds a control character is left out wherever it stands (a word of a line, the folder a command was run in, the folder of a pane, the home folder) and the disk is never asked about one; and no line, however it is
//! made of quotes and backslashes and signs of the shell, makes a path that is not whole, a share of Windows, or one that holds a control character.

use super::*;
use crate::testkit::{spelled_as_unix, whole};
use std::cell::RefCell;

fn ran(folder: &str, line: &str) -> Run {
    Run { at: 1, folder: whole(folder), line: line.to_string(), exit: Some(0) }
}

/// The paths of a list, said as a Unix says them.
fn said(list: &[PathBuf]) -> Vec<String> {
    list.iter().map(|path| spelled_as_unix(&path.display().to_string())).collect()
}

/// A list that the disk has `there` of, and the paths that the disk was asked about, each as the text that it was asked with.
fn made(panes: &[PathBuf], runs: &[Run], home: Option<&Path>, there: &dyn Fn(&Path) -> bool) -> (Vec<PathBuf>, Vec<String>) {
    let asked = RefCell::new(Vec::new());
    let exists = |path: &Path| {
        asked.borrow_mut().push(path.to_string_lossy().into_owned());
        there(path)
    };
    let found = recent(&Sources { panes, runs, home }, &exists);
    (found, asked.into_inner())
}

#[test]
fn a_place_that_is_gone_is_dropped_and_what_the_same_line_names_beside_it_and_the_folders_are_judged_on_their_own() {
    let runs = [ran("/w/old", "vim old.txt"), ran("/w/new", "cat gone.txt kept.txt")];
    let there: HashSet<PathBuf> = ["/w/old", "/w/new/kept.txt"].iter().map(|path| PathBuf::from(whole(path))).collect();
    let (found, _) = made(&[], &runs, None, &|path| there.contains(path));
    assert_eq!(said(&found), ["/w/new/kept.txt", "/w/old"], "the file of the newest line is there and its folder is not; the folder of the older line is there and its file is not");
    // Nothing is there: nothing is listed, and a place that a hundred lines name is asked about once.
    let runs: Vec<Run> = (0..100).map(|_| ran("/w/new", "cat gone.txt")).collect();
    let (found, asked) = made(&[PathBuf::from(whole("/w/pane"))], &runs, None, &|_| false);
    assert!(found.is_empty());
    assert_eq!(asked.len(), 3, "the pane's folder, the file and the folder of the lines, once each: {asked:?}");
}

/// The marks of the controls: the first and last of each block that `char::is_control` has, and the ones that a line or a key is made of.
const CONTROLS: [char; 14] = ['\u{0}', '\u{1}', '\u{7}', '\u{8}', '\t', '\n', '\u{b}', '\u{c}', '\r', '\u{1b}', '\u{7f}', '\u{80}', '\u{85}', '\u{9b}'];

fn holds_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

#[test]
fn a_name_that_holds_a_control_character_is_left_out_wherever_it_stands_and_the_disk_is_never_asked_about_one() {
    let home = PathBuf::from(whole("/h/me"));
    for control in CONTROLS {
        // In a word of the line: bare, a control that is no blank is a letter of the word; in quotes any of them is.
        let line = format!("cat 'a{control}b.txt' --out=\"c{control}d/e.md\" ok.txt");
        let (found, asked) = made(&[], &[ran("/w", &line)], Some(&home), &|_| true);
        assert_eq!(said(&found), ["/w/ok.txt", "/w"], "{control:?} in a word");
        assert!(!asked.iter().any(|path| holds_control(path)), "{control:?}: the disk was asked about {asked:?}");
        // In the folder that the command was run in: the folder is not listed, and nothing named from it is, for it is in each path.
        let runs = [ran(&format!("/w/d{control}x"), "cat ok.txt ./sub/a.md ~/n.md")];
        let (found, asked) = made(&[], &runs, Some(&home), &|_| true);
        assert_eq!(said(&found), ["/h/me/n.md"], "{control:?} in the folder of a run: only the path that does not begin there");
        assert!(!asked.iter().any(|path| holds_control(path)), "{control:?}: the disk was asked about {asked:?}");
        // In the folder of a pane.
        let panes = [PathBuf::from(whole(&format!("/w/p{control}q"))), PathBuf::from(whole("/w/fine"))];
        let (found, asked) = made(&panes, &[], None, &|_| true);
        assert_eq!(said(&found), ["/w/fine"], "{control:?} in the folder of a pane");
        assert!(!asked.iter().any(|path| holds_control(path)), "{control:?}: the disk was asked about {asked:?}");
        // In the home folder: what is named from it is not listed.
        let home = PathBuf::from(whole(&format!("/h{control}me")));
        let (found, asked) = made(&[], &[ran("/w", "cat ~/x.txt ~ ok.txt")], Some(&home), &|_| true);
        assert_eq!(said(&found), ["/w/ok.txt", "/w"], "{control:?} in the home folder");
        assert!(!asked.iter().any(|path| holds_control(path)), "{control:?}: the disk was asked about {asked:?}");
    }
}

#[test]
fn what_is_typed_for_a_name_that_holds_a_control_character_holds_none_and_no_line_is_made_to_go_there() {
    for control in CONTROLS {
        let path = PathBuf::from(whole(&format!("/w/a{control}b")));
        assert_eq!(cd_input(&path), None, "{control:?}: a key in the name would reach the shell as a key");
        for for_agent in [false, true] {
            assert!(!holds_control(&typed(&path, for_agent)), "{control:?}: typed for {} it holds a control character", if for_agent { "an agent" } else { "a shell" });
        }
    }
}

#[test]
fn a_blank_or_a_mark_that_is_no_control_is_a_letter_of_the_name_and_a_blank_that_is_a_control_parts_the_words() {
    let there = |_: &Path| true;
    for letter in ['\u{a0}', '\u{ad}', '\u{200b}', '\u{feff}', '\u{1f4c1}', '\u{43f}'] {
        let (found, _) = made(&[], &[ran("/w", &format!("cat 'a{letter}b.txt'"))], None, &there);
        assert_eq!(said(&found), [format!("/w/a{letter}b.txt"), "/w".to_string()], "{letter:?} is part of the name");
    }
    // A tab and a vertical tab part the words of a line bare (`a` is no path), where in quotes they are kept in the word and make it a name that is left out.
    let (found, _) = made(&[], &[ran("/w", "cat a\tb.txt\u{b}c.txt 'd\te.txt'")], None, &there);
    assert_eq!(said(&found), ["/w/b.txt", "/w/c.txt", "/w"]);
}

/// Every line of up to four signs of this alphabet, which has the quotes, the backslash, the separators, the signs of a shell and a drive's colon and a control: none of them may make a path that the disk should
/// not be asked about, and none may make the list do more than it says.
#[test]
fn no_line_of_quotes_and_signs_makes_a_path_that_is_not_whole_or_is_far_or_holds_a_control_character() {
    const SIGNS: [char; 14] = ['a', '/', '.', ' ', '\'', '"', '\\', '$', '~', '*', '\u{1b}', '-', '=', ':'];
    let home = PathBuf::from(whole("/h/me"));
    let mut lines = vec![String::new()];
    let mut from = 0;
    for _ in 0..4 {
        let to = lines.len();
        for at in from..to {
            for sign in SIGNS {
                lines.push(format!("{}{sign}", lines[at]));
            }
        }
        from = to;
    }
    assert!(lines.len() > 40_000);
    let line = RefCell::new(String::new());
    let exists = |path: &Path| {
        let text = path.to_string_lossy();
        assert!(path.is_absolute() && !holds_control(&text) && !crate::os_fs::is_far(path), "{:?} makes the disk be asked about {text:?}", line.borrow());
        true
    };
    for text in &lines {
        line.borrow_mut().clone_from(text);
        let runs = [Run { at: 1, folder: whole("/w/app"), line: text.clone(), exit: Some(0) }];
        let found = recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &exists);
        assert!(found.len() <= MOST, "{text:?}");
        assert!(found.iter().all(|path| path.is_absolute() && !holds_control(&path.to_string_lossy())), "{text:?} makes {found:?}");
    }
}

/// The same for the folders that a record that was damaged, or a shell that says a folder of its own, could give: none, one that is not whole, a drive alone, a share, a device, a volume, the root, one that goes above the root;
/// for the folder of a run, of a pane and the home folder. No line, up to three signs, makes the disk be asked about a path that is not whole, far or holding a control character in any of them, and none of the paths that come
/// out of it is a trouble for the rows and the lines that are made from them.
#[test]
fn no_strange_folder_makes_a_line_ask_the_disk_about_a_path_that_is_not_whole_or_is_far_or_holds_a_control_character() {
    const SIGNS: [char; 12] = ['a', '/', '.', ' ', '\'', '"', '\\', '$', '~', ':', '-', '='];
    const FOLDERS: [&str; 19] = [
        "",
        "rel/path",
        "C:",
        "C:rel",
        r"\\server\share\x",
        r"\\?\C:\x",
        "/",
        r"\",
        "~",
        r"C:\",
        "//server/share/x",
        r"\\.\COM1",
        r"\\?\UNC\srv\sh\x",
        "C:/a/../..",
        r"c:\",
        r"C:\a\..\..\..",
        r"\\?\C:\..\x",
        r"C:\Work\",
        r"\\?\Volume{1234}\x",
    ];
    let homes = [None, Some(PathBuf::from(whole("/Users/me"))), Some(PathBuf::new()), Some(PathBuf::from("rel")), Some(PathBuf::from(r"\\srv\sh\me"))];
    let mut lines = vec![String::new()];
    let mut from = 0;
    for _ in 0..3 {
        let to = lines.len();
        for at in from..to {
            for sign in SIGNS {
                lines.push(format!("{}{sign}", lines[at]));
            }
        }
        from = to;
    }
    let (line, folder) = (RefCell::new(String::new()), RefCell::new(""));
    let exists = |path: &Path| {
        let text = path.to_string_lossy();
        assert!(path.is_absolute() && !holds_control(&text) && !crate::os_fs::is_far(path), "folder {:?}, line {:?} makes the disk be asked about {text:?}", folder.borrow(), line.borrow());
        true
    };
    let mut listed = 0;
    for strange in FOLDERS {
        *folder.borrow_mut() = strange;
        for home in &homes {
            for text in &lines {
                line.borrow_mut().clone_from(text);
                let runs = [Run { at: 1, folder: strange.to_string(), line: text.clone(), exit: Some(0) }];
                let panes = [PathBuf::from(strange)];
                let found = recent(&Sources { panes: &panes, runs: &runs, home: home.as_deref() }, &exists);
                assert!(found.len() <= MOST, "{strange:?} {text:?}");
                listed += found.len();
                for path in &found {
                    assert!(!shown_folder(path, home.as_deref()).is_empty(), "{strange:?} {text:?}: {path:?} is shown with no folder");
                    assert!(!holds_control(&typed(path, false)) && !holds_control(&typed(path, true)), "{strange:?} {text:?}: {path:?} is typed with a control character");
                }
            }
        }
    }
    assert!(listed > 0, "the lines make some paths in some of the folders: the test looks at something");
}
