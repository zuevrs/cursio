//! A folder or a file with a blank in its name is found whole when the line quotes the blank, in each way that a shell quotes one (a name in quotes, a quote in the middle of a name, a quote that holds a part of it),
//! and is not made of a blank that nothing holds: the shell reads that as the end of the word, and so does the list. A name that has a blank and is no more than a name (`"My Docs"`) is as much a word of the program as
//! `build` is, and names no path until it has a separator or an ending.

use super::*;
use crate::testkit::{spelled_as_unix, whole};

/// The places that a line run in `/Users/me/work` names, in the order of its words, written as a Unix writes them, when every place is there; the folder is left out.
fn named_by(line: &str) -> Vec<String> {
    let (folder, home) = (whole("/Users/me/work"), PathBuf::from(whole("/Users/me")));
    let runs = [Run { at: 1, folder: folder.clone(), line: line.to_string(), exit: Some(0) }];
    let found = recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &|_| true);
    found.iter().map(|path| spelled_as_unix(&path.display().to_string())).filter(|path| *path != spelled_as_unix(&folder)).collect()
}

#[test]
fn a_blank_that_the_line_quotes_keeps_the_name_whole_in_each_way_of_quoting_it() {
    assert_eq!(
        named_by(r#"cd "My Docs/sub dir" && ls 'My Docs'/plan.md "~/My Docs/a.txt" My" "Docs/b.txt 'x y'/ 'a b.txt' "two  spaces/x.md""#),
        [
            "/Users/me/work/My Docs/sub dir",
            "/Users/me/work/My Docs/plan.md",
            "/Users/me/My Docs/a.txt",
            "/Users/me/work/My Docs/b.txt",
            "/Users/me/work/x y",
            "/Users/me/work/a b.txt",
            "/Users/me/work/two  spaces/x.md"
        ],
        "a name in quotes, a quote and a separator after it, `~` in quotes, a blank held in the middle of a name, a folder with its separator, a file with an ending, two blanks"
    );
    assert_eq!(
        named_by(r#"cargo test --manifest-path="My Docs/Cargo.toml" --target-dir='out dir/x' --config=a"#),
        ["/Users/me/work/My Docs/Cargo.toml", "/Users/me/work/out dir/x"],
        "an option that has a quote after its sign names the whole path in it"
    );
}

#[test]
fn a_name_with_a_blank_and_no_separator_or_ending_is_a_word_of_the_program_and_a_blank_that_nothing_holds_ends_the_word() {
    assert!(named_by(r#"cd "My Docs""#).is_empty(), "a bare name that has a blank in it names no path, as `build` names none");
    assert!(named_by(r#"git commit -m "Fix the build and the tests""#).is_empty(), "a message is no path");
    assert_eq!(named_by("cat My Docs/a.txt"), ["/Users/me/work/Docs/a.txt"], "the blank ends the word, as the shell reads the line");
    assert_eq!(words_as(r"cat My\ Docs/a.txt", true), ["cat", "My Docs/a.txt"], "a Unix shell holds the blank with a backslash");
    assert_eq!(words_as(r"cat My\ Docs/a.txt", false), ["cat", r"My\", "Docs/a.txt"], "a Windows shell has no such backslash: it is a letter of the name");
}

#[test]
fn the_blank_of_a_name_is_what_it_was_in_the_line_whatever_kind_of_blank_it_is() {
    let line = "cat 'caf\u{e9}\u{a0}menu.txt' 'wide\u{3000}space/x.md' \"em\u{2003}dash.txt\"";
    assert_eq!(
        named_by(line),
        ["/Users/me/work/caf\u{e9}\u{a0}menu.txt", "/Users/me/work/wide\u{3000}space/x.md", "/Users/me/work/em\u{2003}dash.txt"],
        "a no-break space, an ideographic space and an em space in quotes are letters of the name"
    );
    assert_eq!(words_as("cat a\u{a0}b.txt", true), ["cat", "a", "b.txt"], "bare, they end the word as any blank does");
}

/// What the line `line` names when the places that `there` holds are on the disk, as a Windows writes them, the folder `C:\work` left out.
#[cfg(windows)]
fn windows_named_by(line: &str, there: &[&str]) -> Vec<String> {
    let home = PathBuf::from(r"C:\Users\me");
    let there: HashSet<PathBuf> = there.iter().map(PathBuf::from).collect();
    let runs = [Run { at: 1, folder: r"C:\work".to_string(), line: line.to_string(), exit: Some(0) }];
    let found = recent(&Sources { panes: &[], runs: &runs, home: Some(&home) }, &|path| there.contains(path) || path == Path::new(r"C:\work"));
    found.iter().map(|path| path.display().to_string()).filter(|path| path != r"C:\work").collect()
}

#[cfg(windows)]
#[test]
fn a_folder_of_windows_with_blanks_is_found_in_the_quotes_of_each_of_the_shells_of_windows() {
    let places = [
        r"C:\Program Files (x86)\My Tool",
        r"D:\work app",
        r"D:\work app\sub",
        r"E:\my docs",
        r"C:\My Docs\a b.txt",
        r"C:\Users\me\My Docs\a.txt",
        r"C:\Program Files\Tool\x.exe",
        r"C:\Program Files\y.exe",
        r"C:\work\My Docs\z.md",
    ];
    for (line, want) in [
        (r#"cd "C:\Program Files (x86)\My Tool""#, places[0]),
        ("cd 'D:\\work app'", places[1]),
        ("Set-Location -LiteralPath 'D:\\work app\\sub'", places[2]),
        (r#"cd /d "E:\my docs\""#, places[3]),
        (r#"type "C:\My Docs\a b.txt""#, places[4]),
        (r#"notepad ~\"My Docs"\a.txt"#, places[5]),
        (r#""C:\Program Files"\Tool\x.exe --version"#, places[6]),
        (r#"C:\Program" "Files\y.exe"#, places[7]),
        (r#"code "My Docs\z.md""#, places[8]),
    ] {
        assert_eq!(windows_named_by(line, &places), [want], "{line}");
    }
}
