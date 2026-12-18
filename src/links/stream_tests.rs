//! What the paths that a program prints are, in a pane whose folder has blanks and Cyrillic letters in its name and moves (`links::file_at`), when the pane is read as a pipe gives it: the folder is what the
//! shell said in the stream (`OSC 7`, or on Windows the `OSC 9;9` of PowerShell and `cmd`), whole or cut in two wherever the pipe cut it; the paths come out of the cells of the screen; and what the
//! stream says of a share or a device is never a place that the program asks the network about. The folders are made in the scratch folder of the tests, and no computer that is named here is looked up.

use super::*;
use crate::marks;
use crate::term_stream_replay_tests::Pane;
use crate::testkit::odd::Odd;
use alacritty_terminal::index::{Column, Line};

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

/// The cell that is `inside` letters after the first letter of a text that `Pane::find` found (its line and its column).
fn cell(found: (i32, usize), inside: usize) -> Point {
    at(found.0, found.1 + inside)
}

/// The words that a shell says its folder with: `OSC 7` as a shell of Unix says it (ended with `ST` and with `BEL`, the letters of the name in percent-encoding), and on Windows the `OSC 9;9` of the prompt
/// of PowerShell (in quotes, with the letters as they are) and of a `PROMPT` of `cmd` (as it is).
fn sayings(folder: &Path) -> Vec<(&'static str, String)> {
    let uri = crate::acp::file_uri(folder);
    let mut all = vec![("osc 7 with ST", format!("\x1b]7;{uri}\x1b\\")), ("osc 7 with BEL", format!("\x1b]7;{uri}\x07"))];
    if cfg!(windows) {
        all.push(("osc 9;9 in quotes", format!("\x1b]9;9;\"{}\"\x07", folder.display())));
        all.push(("osc 9;9 as it is", format!("\x1b]9;9;{}\x1b\\", folder.display())));
    }
    all
}

/// Whether the folder that a pane has taken from the stream is `folder`, by the places that the words name.
fn is_folder(said: Option<&str>, folder: &Path) -> bool {
    said.is_some_and(|said| Path::new(said) == folder)
}

/// What each of `needles` is, as a file, where the pane has it: the file that its path names, and the line and the column written after it.
fn files_at(pane: &Pane, folder: &Path, needles: &[&str]) -> Vec<Option<FileAt>> {
    needles.iter().map(|needle| file_at(&pane.term, cell(pane.find(needle), 2), folder).and_then(|link| link.file)).collect()
}

#[test]
fn a_path_that_a_program_prints_is_the_file_of_the_folder_that_the_shell_said_wherever_the_reads_are_cut() {
    let odd = Odd::new("stream-links");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    std::fs::create_dir_all(project.join("src")).unwrap();
    let main = odd.file(&project.join("src"), "main.rs", "fn main() {}\n");
    let notes = odd.file(&project, "заметки на завтра.txt", "x\n");
    // What a compiler on Windows prints (a path with `\`), what the same compiler prints elsewhere (a path with `/`), and a name that has blanks and is in quotes.
    let mut printed = String::from("error[E0425]: cannot find value `x` in this scope\r\n  --> src/main.rs:12:5\r\n");
    let mut needles = vec!["src/main.rs", "заметки на завтра.txt"];
    let mut files = vec![Some(FileAt { path: main.clone(), line: Some(12), column: Some(5) }), Some(FileAt { path: notes, line: None, column: None })];
    if cfg!(windows) {
        printed.push_str("  --> src\\main.rs:13:6\r\n");
        needles.insert(1, "src\\main.rs");
        files.insert(1, Some(FileAt { path: main, line: Some(13), column: Some(6) }));
    }
    printed.push_str("could not read \"заметки на завтра.txt\"\r\n");
    for (how, said) in sayings(&project) {
        let stream = format!("{said}{printed}");
        let bytes = stream.as_bytes();
        // Whole, and then cut in two at every byte of the saying and of the first words after it: the folder and the cells are the same, and what is cut in the middle of a letter of the name of the folder
        // is not another folder.
        let mut cuts: Vec<usize> = (0..=said.len() + 12).collect();
        cuts.push(bytes.len());
        for cut in cuts {
            let mut pane = Pane::new(100, 12, 50);
            pane.read(&bytes[..cut]);
            pane.read(&bytes[cut..]);
            assert!(is_folder(pane.taps.cwd.as_deref(), &project), "{how}, cut at {cut}: the folder that the shell said is {:?}", pane.taps.cwd);
            assert!(pane.text().contains("could not read \"заметки на завтра.txt\""), "{how}, cut at {cut}: {}", pane.text());
        }
        // The disk is asked for a few cuts only: the cells are the same at every cut (that is `term_stream_replay_tests`), and the folder has been seen to be.
        for cut in [0, said.len() / 2, said.len(), said.len() + 40, bytes.len()] {
            let mut pane = Pane::new(100, 12, 50);
            pane.read(&bytes[..cut]);
            pane.read(&bytes[cut..]);
            let folder = PathBuf::from(pane.taps.cwd.clone().unwrap_or_default());
            assert_eq!(files_at(&pane, &folder, &needles), files, "{how}, cut at {cut}");
        }
    }
}

/// How a prompt of a shell with integration says its folder and where its line is, in `OSC 7` as a shell of any system can.
fn prompt_in(folder: &Path) -> String {
    format!("\x1b]7;{}\x1b\\\x1b]133;A\x07$ \x1b]133;B\x07", crate::acp::file_uri(folder))
}

#[test]
fn after_the_shell_changes_folder_a_path_is_looked_for_in_the_folder_that_its_prompt_said() {
    let odd = Odd::new("stream-cd");
    // Two folders that have what a name of a person's folder has: a blank and Cyrillic letters in one, a blank, a `'` and a `&` in the other.
    let (first, second) = (crate::os_fs::canonical(odd.project()).unwrap(), crate::os_fs::canonical(odd.home()).unwrap());
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder.join("src")).unwrap();
    }
    let in_first = odd.file(&first.join("src"), "main.rs", "// first\n");
    let in_second = odd.file(&second.join("src"), "main.rs", "// second\n");
    let only_first = odd.file(&first, "only_in_first.txt", "x\n");
    let only_second = odd.file(&second, "only_in_second.txt", "x\n");
    let mut stream = prompt_in(&first);
    stream.push_str("cargo build\r\n  --> src/main.rs:3:1\r\nsee only_in_first.txt\r\n");
    stream.push_str(&prompt_in(&second));
    stream.push_str("cargo build\r\n  --> src/main.rs:4:2\r\nsee only_in_second.txt\r\n");
    // Played in the reads of a pipe: a read that ends in the middle of the words of a folder is not another folder.
    let mut pane = Pane::new(100, 20, 50);
    let bytes = stream.as_bytes();
    for read in bytes.chunks(37) {
        pane.read(read);
    }
    assert!(is_folder(pane.taps.cwd.as_deref(), &second), "the pane is in the folder that the last prompt said: {:?}", pane.taps.cwd);
    let marks = marks::marks(&pane.term);
    assert_eq!(marks.len(), 2, "a mark for each prompt: {marks:?}");
    assert!(is_folder(marks[0].cwd.as_deref(), &first) && is_folder(marks[1].cwd.as_deref(), &second), "each prompt has the folder that it said: {marks:?}");
    // The folder of what was printed on a row is the folder of the last prompt above it.
    let folder_of = |line: i32| marks.iter().rev().find(|mark| mark.line.0 <= line).and_then(|mark| mark.cwd.clone()).map(PathBuf::from).expect("a prompt above the row");
    let mains = pane.finds("src/main.rs");
    assert_eq!(mains.len(), 2, "{}", pane.text());
    for (found, want) in mains.iter().zip([&in_first, &in_second]) {
        let folder = folder_of(found.0);
        let link = file_at(&pane.term, cell(*found, 2), &folder).unwrap_or_else(|| panic!("a file at {found:?} in {folder:?}"));
        assert_eq!(link.file.map(|file| file.path).as_ref(), Some(want), "the file that the program meant, in the folder that the shell was in then");
    }
    for (needle, want) in [("only_in_first.txt", &only_first), ("only_in_second.txt", &only_second)] {
        let found = pane.find(needle);
        let link = file_at(&pane.term, cell(found, 2), &folder_of(found.0)).unwrap_or_else(|| panic!("a file at {needle}"));
        assert_eq!(link.file.map(|file| file.path).as_ref(), Some(want), "{needle}");
    }
    // What the window does today: it asks `file_at` for the folder that the pane is in NOW (`View::file_link_at`), which is the second, for every row of the pane. What was printed before the `cd` is
    // looked for there: the file of the same name (the first `src/main.rs`) is the other project's, and a file that only the first folder has (`only_in_first.txt`) is no link at all. Said, not
    // asserted: this is not a fault of the parse, and a test that held it would hold the fault as well.
    let before = |needle: &str| pane.finds(needle).first().map(|found| file_at(&pane.term, cell(*found, 2), &second).and_then(|link| link.file).map(|file| file.path));
    eprintln!("LINK-FOLDER: printed before a cd and looked for in the folder that the pane is in after it: src/main.rs -> {:?}, only_in_first.txt -> {:?}", before("src/main.rs"), before("only_in_first.txt"));
}

/// The shell's words about a folder on a share or a device, in the spellings that `OSC 9;9` and `OSC 7` can have it in (`host` is a computer that is made up).
#[cfg(windows)]
fn far_sayings(host: &str) -> Vec<String> {
    vec![
        format!("\x1b]9;9;\"\\\\{host}\\share\\work\"\x07"),
        format!("\x1b]9;9;//{host}/share/work\x07"),
        format!("\x1b]9;9;\\\\?\\UNC\\{host}\\share\\work\x07"),
        format!("\x1b]9;9;\\\\.\\pipe\\{host}\x07"),
        format!("\x1b]7;file://{host}/share/work\x07"),
        format!("\x1b]7;file:////{host}/share/work\x07"),
        format!("\x1b]7;file://localhost//{host}/share/work\x1b\\"),
        format!("\x1b]7;file:///%2F%2F{host}/share/work\x1b\\"),
    ]
}

#[cfg(windows)]
#[test]
fn a_share_is_neither_the_folder_of_a_pane_nor_a_place_that_a_printed_path_asks_the_network_about() {
    let odd = Odd::new("stream-share");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    odd.file(&project, "inside.rs", "x\n");
    let host = format!("probe-stream-{}", std::process::id());
    let share = PathBuf::from(format!(r"\\{host}\share"));
    // Every place below the share that the program asks the disk about is written down, and is answered "not found" with no call of the system.
    let watch = crate::testkit::disk_watch::Watch::on(&share);
    let mut pane = Pane::new(120, 16, 50);
    pane.read(format!("\x1b]9;9;\"{}\"\x07", project.display()).as_bytes());
    assert!(is_folder(pane.taps.cwd.as_deref(), &project));
    for said in far_sayings(&host) {
        // As one read, and cut in the middle of the saying, where the host is.
        for cut in [0, said.len() / 2, said.len()] {
            pane.read(&said.as_bytes()[..cut]);
            pane.read(&said.as_bytes()[cut..]);
            assert!(is_folder(pane.taps.cwd.as_deref(), &project), "{said:?}, cut at {cut}: the folder is the one of this computer still, and not {:?}", pane.taps.cwd);
        }
    }
    // What a program writes of a share, a device or a long name, with the line and the column that a compiler adds: not a file of the pane, and the disk is not asked.
    let written = [
        format!(r"\\{host}\share\work\a.rs:4:2"),
        format!("//{host}/share/work/a.rs:4:2"),
        format!(r"\\?\UNC\{host}\share\work\a.rs:4:2"),
        format!(r"\\.\pipe\{host}:4"),
        format!("\"\\\\{host}\\share\\my file.rs\""),
    ];
    for text in &written {
        // The path without its quotes and without what is after it (`:4:2`).
        let name = text.trim_matches('"').split(':').next().unwrap_or(text);
        let mut shown = Pane::new(120, 4, 10);
        shown.read(format!("  --> {text}\r\n").as_bytes());
        let found = shown.find(name);
        for inside in [0, 2, 6] {
            assert!(file_at(&shown.term, cell(found, inside), &project).is_none(), "{text}, at {inside}: no file");
        }
        assert!(paths::resolve(name, Some(project.as_path()), None).is_none(), "{text}: no file for the words either");
    }
    // A link that the program marks to a share is no file either: `local_file` would ask the disk.
    let mut marked = Pane::new(120, 4, 10);
    marked.read(format!("\x1b]8;;file://{host}/share/a.txt\x1b\\a.txt on a share\x1b]8;;\x1b\\\r\n").as_bytes());
    assert!(link_at(&marked.term, at(0, 2)).is_none());
    assert!(local_file(&format!("file://{host}/share/a.txt")).is_none() && local_file(&format!("file:////{host}/share/a.txt")).is_none());
    assert_eq!(watch.take(), Vec::<PathBuf>::new(), "nothing below the share was given to the disk");
    // The folder of this computer is still found, in the same pane, after all of it.
    let mut after = Pane::new(120, 4, 10);
    after.read(format!("\x1b]9;9;\"{}\"\x07  --> inside.rs:1:1\r\n", project.display()).as_bytes());
    let folder = PathBuf::from(after.taps.cwd.clone().unwrap());
    assert!(files_at(&after, &folder, &["inside.rs"]).iter().all(Option::is_some), "the file of the folder of this computer is found");
}

#[test]
fn a_link_whose_first_row_the_history_dropped_is_the_rest_of_it_and_no_row_has_a_link_that_is_not_its() {
    // Ten rows of history and six of screen: sixteen rows are kept of the forty-seven that are printed, and the first row of the long link (the 31st) is not one of them.
    let mut pane = Pane::new(40, 6, 10);
    for number in 0..30 {
        pane.read(format!("\x1b]8;;https://old.example/{number}\x1b\\row {number:02}\x1b]8;;\x1b\\\r\n").as_bytes());
    }
    let long = "x".repeat(100);
    pane.read(format!("\x1b]8;;https://long.example/\x1b\\{long}\x1b]8;;\x1b\\\r\n").as_bytes());
    for number in 0..13 {
        pane.read(format!("plain {number}\r\n").as_bytes());
    }
    let top = pane.term.grid().topmost_line().0;
    assert_eq!(top, -10, "the history is full");
    // What the rows that are kept have: the two rows that are left of the long link, with the address of it, and no other row has a link.
    let uri = "https://long.example/".to_string();
    assert_eq!(pane.link_runs(), vec![(top, "x".repeat(40), uri.clone()), (top + 1, "x".repeat(20), uri.clone())]);
    for column in [0, 17, 39] {
        let link = link_at(&pane.term, at(top, column)).unwrap_or_else(|| panic!("the link at column {column} of the first row that is kept"));
        assert_eq!((link.uri.as_str(), link.span.start, link.span.end), (uri.as_str(), at(top, 0), at(top + 1, 19)), "column {column}: the span is what is kept of it, and starts at the first row there is");
    }
    assert_eq!(link_at(&pane.term, at(top + 1, 19)).map(|link| link.uri), Some(uri));
    assert!(link_at(&pane.term, at(top + 1, 20)).is_none(), "the cells after the end of it");
    for (line, column) in pane.finds("plain") {
        assert!(link_at(&pane.term, at(line, column + 1)).is_none(), "plain text, line {line}");
    }
    // Not a file as well: letters with no `/` and no `.` in them are no path, whatever folder the pane is in.
    assert!(file_at(&pane.term, at(top, 3), &std::env::temp_dir()).is_none());
}
