//! What Explorer is started with for a path, as one line (`explorer_command_line`), and what it is shown for a path that it does not read for its length (`windows_door`): text only, the same on every system.
//! The runs of Explorer for real, which found both (a folder called `a,b` was shown as the Desktop, a path of 260 units as the Desktop too), are `windows_run_tests.rs`'s.

use super::*;
use crate::testkit::scratch::Scratch;
use std::ffi::OsString;

fn line_of(arguments: &[&str]) -> String {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    explorer_command_line(&arguments).to_string_lossy().into_owned()
}

/// What Explorer is given for a path that is not there (so that the disk says neither file nor folder), shown selected.
fn shown(path: &str) -> String {
    explorer_command_line(&open_arguments_as(true, Path::new(path), Open::Show)).to_string_lossy().into_owned()
}

/// What Explorer is given to open a path that is not there, a file of a kind that does not run, as `shown` says it for showing the path selected.
fn opened(path: &str) -> String {
    explorer_command_line(&open_arguments_as(true, Path::new(path), Open::Default)).to_string_lossy().into_owned()
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// What Explorer is started with for these arguments, which `wanted` is.
fn is(given: &[&str], wanted: &str) {
    assert_eq!(line_of(given), wanted, "{given:?}");
}

#[test]
fn every_path_is_given_to_explorer_in_quotes_and_the_switch_as_it_is() {
    is(&["/select,", r"C:\work\a.txt"], r#"/select, "C:\work\a.txt""#);
    is(&["/select,", r"C:\work\my files\a b.txt"], r#"/select, "C:\work\my files\a b.txt""#);
    is(&["/select,", r"C:\work\a & b\c.txt"], r#"/select, "C:\work\a & b\c.txt""#);
    is(&["/select,", r"C:\work\a,b\c.txt"], r#"/select, "C:\work\a,b\c.txt""#);
    is(&["/select,", r"C:\work\a;b=c'd\(1) [x].txt"], r#"/select, "C:\work\a;b=c'd\(1) [x].txt""#);
    is(&["/select,", "C:\\work\\\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442} \u{fc}\\\u{444}.txt"], "/select, \"C:\\work\\\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442} \u{fc}\\\u{444}.txt\"");
    is(&["/select,", r"D:\Data\x y.txt"], r#"/select, "D:\Data\x y.txt""#);
    is(&["/select,", r"\\host\share\a,b.txt"], r#"/select, "\\host\share\a,b.txt""#);
    is(&[r"C:\work\a,b"], r#""C:\work\a,b""#);
    is(&[r"C:\work\a b"], r#""C:\work\a b""#);
}
#[test]
fn a_backslash_at_the_end_would_escape_the_closing_quote_so_it_is_left_off_but_for_the_root_of_a_disk() {
    assert_eq!(line_of(&[r"C:\work\a,b\"]), r#""C:\work\a,b""#);
    assert_eq!(line_of(&[r"\\host\share\"]), r#""\\host\share""#);
    assert_eq!(line_of(&[r"C:\"]), r"C:\", "the root of a disk has nothing that needs quotes, and a backslash and a quote make an escape");
}

#[test]
fn the_line_of_a_path_is_the_same_whichever_way_it_is_asked_for_and_spelled() {
    let scratch = Scratch::new("explorer-line");
    let folder = scratch.create().join("comma,only");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("x y.txt");
    std::fs::write(&file, "x\n").unwrap();
    let spelled = |path: &Path| path.display().to_string().replace('/', "\\");
    let shown_file = explorer_command_line(&open_arguments_as(true, &file, Open::Show)).to_string_lossy().into_owned();
    assert_eq!(shown_file, format!("/select, \"{}\"", spelled(&file)));
    for how in [Open::Show, Open::Default, Open::Text] {
        let opened = explorer_command_line(&open_arguments_as(true, &folder, how)).to_string_lossy().into_owned();
        assert_eq!(opened, format!("\"{}\"", spelled(&folder)), "{how:?}: a folder is opened, and its name has a comma and no space");
    }
    assert_eq!(shown(r"D:/Data/no such/x y.txt"), r#"/select, "D:\Data\no such\x y.txt""#, "a path that was joined with a slash is spelled with the other");
    assert_eq!(shown(r"\\?\D:\Data\no,such\x.txt"), r#"/select, "D:\Data\no,such\x.txt""#, "`\\\\?\\` in front of a drive is not read as a place");
}

#[test]
fn a_path_that_explorer_reads_is_shown_as_it_is_and_one_that_it_does_not_read_by_the_last_folder_above_it_that_it_does() {
    // Explorer reads 259 units and opens the Desktop (to show a file) or Documents (to open a folder) for 260: `C:\` and a name of 256 units, and one of 257.
    let reads = format!(r"C:\{}", "a".repeat(256));
    let too_long = format!(r"C:\{}", "a".repeat(257));
    assert_eq!((units(&reads), units(&too_long)), (259, 260));
    assert_eq!(shown(&reads), format!("/select, \"{reads}\""), "259 is read");
    assert_eq!(shown(&too_long), r"C:\", "260 is not: the root of the disk is what is shown, and it is not quoted");
    // A path of many names: the longest folder above it that is within 259 units, and nothing shorter.
    let names: Vec<String> = (0..12).map(|count| format!("level-{count:02}-{}", "x".repeat(20))).collect();
    let file = format!(r"C:\work\{}\f.txt", names.join("\\"));
    assert!(units(&file) > 259, "{}", units(&file));
    let shown_for_file = shown(&file);
    let folder = shown_for_file.trim_matches('"');
    assert!(file.starts_with(folder) && file[folder.len()..].starts_with('\\'), "a folder above the file: {folder}");
    assert!(units(folder) <= 259, "{}", units(folder));
    let next = file[folder.len() + 1..].split('\\').next().unwrap();
    assert!(units(folder) + 1 + units(next) > 259, "the next name down would be past what Explorer reads: {folder} {next}");
    assert!(!shown_for_file.starts_with('/'), "a folder is opened, and no file is selected in it: {shown_for_file}");
    assert_eq!(opened(&file), shown_for_file, "a file that does not run, opened, is given the same folder: no path of that length is read to be opened");
    // A path of a share: the same, from the root of the share (not asked of the disk: a name of a host is looked for on the network).
    let share = format!(r"\\host\share\{}\f.txt", names.join("\\"));
    assert!(folder_explorer_reads(&share).starts_with(r"\\host\share\level-00-"), "{}", folder_explorer_reads(&share));
    assert_eq!(folder_explorer_reads(&format!(r"\\host\share\{}", "b".repeat(300))), r"\\host\share", "no name of the share is read: the share is");
}
